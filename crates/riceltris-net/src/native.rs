use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use str0m::channel::{ChannelConfig, ChannelId};
use str0m::config::Fingerprint;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, IceCreds, Input, Output, Rtc};

use crate::code::{self, Address, CodeError, Description, Setup};
use crate::protocol::{LinkId, Match, Room};

pub const CHANNEL_LABEL: &str = "riceltris";
pub const CHANNEL_ID: u16 = 0;
const UFRAG_CHARS: usize = 6;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const CLOSE_GRACE: Duration = Duration::from_secs(2);
const MAX_WAIT: Duration = Duration::from_millis(250);
const RECV_BUFFER: usize = 2048;

#[derive(Debug)]
pub enum NetError {
    Code(CodeError),
    Io(io::Error),
    Rtc(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Code(e) => write!(f, "{e}"),
            NetError::Io(e) => write!(f, "network error: {e}"),
            NetError::Rtc(e) => write!(f, "connection setup failed: {e}"),
        }
    }
}

impl std::error::Error for NetError {}

impl From<CodeError> for NetError {
    fn from(e: CodeError) -> Self {
        NetError::Code(e)
    }
}

impl From<io::Error> for NetError {
    fn from(e: io::Error) -> Self {
        NetError::Io(e)
    }
}

fn rtc_err(e: impl fmt::Display) -> NetError {
    NetError::Rtc(e.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Connecting,
    Connected,
    Closed(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostOptions {
    pub port: u16,
    pub public_ip: Option<IpAddr>,
}

pub type InviteId = u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub id: InviteId,
    pub code: String,
}

pub struct Host {
    endpoint: Endpoint,
    public_ip: Option<IpAddr>,
    invites: HashMap<InviteId, Peer>,
    next_invite: InviteId,
}

impl Host {
    pub fn new() -> Result<Self, NetError> {
        Self::with_options(HostOptions::default())
    }

    pub fn with_options(options: HostOptions) -> Result<Self, NetError> {
        let endpoint = Endpoint::bind(options.port)?;
        Ok(Self { endpoint, public_ip: options.public_ip, invites: HashMap::new(), next_invite: 1 })
    }

    pub fn port(&self) -> u16 {
        self.endpoint.port
    }

    pub fn invite(&mut self) -> Result<Invite, NetError> {
        let mut peer = Peer::new(true, &self.endpoint.local)?;
        if let Some(ip) = self.public_ip {
            peer.advertise(SocketAddr::new(ip, self.endpoint.port));
        }
        let code = peer.description(Setup::ActPass).to_code();
        let id = self.next_invite;
        self.next_invite += 1;
        self.invites.insert(id, peer);
        Ok(Invite { id, code })
    }

    pub fn cancel(&mut self, invite: InviteId) {
        self.invites.remove(&invite);
    }

    pub fn accept(&mut self, invite: InviteId, answer_code: &str) -> Result<Conn, NetError> {
        let answer = Description::from_code(answer_code)?;
        if answer.is_offer() {
            return Err(CodeError::NotAnswer.into());
        }
        let mut peer = self.invites.remove(&invite).ok_or_else(|| NetError::Rtc("this invite was already used".into()))?;
        if let Err(e) = peer.apply_remote(&answer) {
            self.invites.insert(invite, peer);
            return Err(e);
        }
        self.endpoint.start(peer, answer.setup == Setup::Passive)
    }
}

pub fn join(offer_code: &str) -> Result<(Conn, String), NetError> {
    let offer = Description::from_code(offer_code)?;
    if !offer.is_offer() {
        return Err(CodeError::NotOffer.into());
    }
    let endpoint = Endpoint::bind(0)?;
    let mut peer = Peer::new(false, &endpoint.local)?;
    peer.apply_remote(&offer)?;
    let answer = peer.description(Setup::Active).to_code();
    Ok((endpoint.start(peer, true)?, answer))
}

pub fn pump(conn: &Conn, m: &mut Match) {
    while let Some(bytes) = conn.try_recv() {
        m.receive(&String::from_utf8_lossy(&bytes));
    }
    for msg in m.take_outgoing() {
        conn.send(msg.as_bytes());
    }
    if let State::Closed(reason) = conn.state() {
        m.disconnected(&reason);
    }
}

pub fn pump_room(conns: &mut BTreeMap<LinkId, Conn>, room: &mut Room) {
    for (&link, conn) in conns.iter() {
        while let Some(bytes) = conn.try_recv() {
            room.receive(link, &String::from_utf8_lossy(&bytes));
        }
    }
    let closed: Vec<(LinkId, String)> = conns
        .iter()
        .filter_map(|(&l, c)| match c.state() {
            State::Closed(r) => Some((l, r)),
            _ => None,
        })
        .collect();
    for (link, reason) in closed {
        room.disconnect(link, &reason);
        conns.remove(&link);
    }
    for (link, text) in room.take_outgoing() {
        if let Some(c) = conns.get(&link) {
            c.send(text.as_bytes());
        }
    }
    for link in room.take_dropped() {
        conns.remove(&link);
    }
}

struct Endpoint {
    cmd_tx: Sender<Cmd>,
    wake: Arc<UdpSocket>,
    port: u16,
    local: Vec<SocketAddr>,
    next_slot: Arc<Mutex<u32>>,
}

impl Endpoint {
    fn bind(port: u16) -> Result<Self, NetError> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let port = socket.local_addr()?.port();
        let wake = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        wake.connect((Ipv4Addr::LOCALHOST, port))?;
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let local: Vec<SocketAddr> = lan_ips().into_iter().map(|ip| SocketAddr::new(ip, port)).collect();
        let worker = Worker {
            socket,
            port,
            wake_addr: wake.local_addr()?,
            slots: Vec::new(),
            cmd_rx,
            routes: HashMap::new(),
            orphaned: false,
        };
        thread::Builder::new().name("riceltris-net".into()).spawn(move || worker.run())?;
        Ok(Self { cmd_tx, wake: Arc::new(wake), port, local, next_slot: Arc::new(Mutex::new(0)) })
    }

    fn start(&self, mut peer: Peer, dtls_active: bool) -> Result<Conn, NetError> {
        let channel = peer.rtc.direct_api().create_data_channel(ChannelConfig {
            label: CHANNEL_LABEL.into(),
            negotiated: Some(CHANNEL_ID),
            ..ChannelConfig::default()
        });
        let id = {
            let mut n = self.next_slot.lock().map_err(|_| NetError::Rtc("network thread stopped".into()))?;
            *n += 1;
            *n
        };
        let (in_tx, in_rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::Connecting));
        let deadline = peer.controlling.then(|| Instant::now() + CONNECT_TIMEOUT);
        let slot = Slot {
            id,
            peer,
            channel,
            open: false,
            in_tx,
            state: state.clone(),
            outbox: VecDeque::new(),
            deadline,
            closing: None,
            dtls_pending: Some(dtls_active),
            next_timeout: Instant::now(),
        };
        self.cmd_tx.send(Cmd::Add(Box::new(slot))).map_err(|_| NetError::Rtc("network thread stopped".into()))?;
        let _ = self.wake.send(&[]);
        Ok(Conn { id, cmd_tx: self.cmd_tx.clone(), in_rx, state, wake: self.wake.clone() })
    }
}

struct Peer {
    rtc: Rtc,
    local: Vec<SocketAddr>,
    advertised: Vec<SocketAddr>,
    controlling: bool,
}

impl Peer {
    fn new(controlling: bool, local: &[SocketAddr]) -> Result<Self, NetError> {
        let mut rtc = Rtc::new(Instant::now());
        let creds = IceCreds::new();
        rtc.direct_api()
            .set_local_ice_credentials(IceCreds { ufrag: creds.ufrag[..UFRAG_CHARS].to_string(), pass: creds.pass });
        rtc.direct_api().set_ice_controlling(controlling);
        let mut peer = Self { rtc, local: Vec::new(), advertised: Vec::new(), controlling };
        for &addr in local {
            peer.add_local(addr)?;
        }
        Ok(peer)
    }

    fn advertise(&mut self, addr: SocketAddr) {
        if !self.local.contains(&addr) && !self.advertised.contains(&addr) {
            self.advertised.push(addr);
        }
    }

    fn add_local(&mut self, addr: SocketAddr) -> Result<(), NetError> {
        if !self.local.contains(&addr) {
            self.rtc.add_local_candidate(Candidate::host(addr, "udp").map_err(rtc_err)?);
            self.local.push(addr);
        }
        Ok(())
    }

    fn description(&mut self, setup: Setup) -> Description {
        let api = self.rtc.direct_api();
        let creds = api.local_ice_credentials();
        let mut fingerprint = [0u8; 32];
        let fp = api.local_dtls_fingerprint();
        let n = fp.bytes.len().min(32);
        fingerprint[..n].copy_from_slice(&fp.bytes[..n]);
        Description {
            ufrag: creds.ufrag,
            pwd: creds.pass,
            fingerprint,
            setup,
            candidates: self
                .advertised
                .iter()
                .chain(&self.local)
                .map(|a| code::Candidate { address: Address::Ip(a.ip()), port: a.port() })
                .collect(),
        }
    }

    fn apply_remote(&mut self, d: &Description) -> Result<(), NetError> {
        let mut api = self.rtc.direct_api();
        api.set_remote_ice_credentials(IceCreds { ufrag: d.ufrag.clone(), pass: d.pwd.clone() });
        api.set_remote_fingerprint(Fingerprint { hash_func: "sha-256".into(), bytes: d.fingerprint.to_vec() });
        for c in &d.candidates {
            if let Address::Ip(ip @ IpAddr::V4(_)) = c.address {
                self.rtc.add_remote_candidate(Candidate::host(SocketAddr::new(ip, c.port), "udp").map_err(rtc_err)?);
            }
        }
        Ok(())
    }
}

fn lan_ips() -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .map(|i| i.ip())
        .filter(|ip| ip.is_ipv4() && !ip.is_loopback() && !ip.is_unspecified())
        .collect();
    ips.sort_by_key(|ip| !is_private(ip));
    ips.dedup();
    if ips.is_empty() {
        ips.push(IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
    ips
}

fn is_private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private() || v4.is_link_local() || a == 100 && (64..128).contains(&b)
        }
        IpAddr::V6(_) => false,
    }
}

fn route_to(ip: IpAddr) -> Option<IpAddr> {
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    probe.connect((ip, 9)).ok()?;
    Some(probe.local_addr().ok()?.ip())
}

enum Cmd {
    Add(Box<Slot>),
    Send(u32, Vec<u8>),
    Close(u32),
}

pub struct Conn {
    id: u32,
    cmd_tx: Sender<Cmd>,
    in_rx: Receiver<Vec<u8>>,
    state: Arc<Mutex<State>>,
    wake: Arc<UdpSocket>,
}

impl Conn {
    pub fn send(&self, data: &[u8]) {
        if self.cmd_tx.send(Cmd::Send(self.id, data.to_vec())).is_ok() {
            let _ = self.wake.send(&[]);
        }
    }

    pub fn try_recv(&self) -> Option<Vec<u8>> {
        self.in_rx.try_recv().ok()
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_else(|_| State::Closed("network thread stopped".into()))
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(Cmd::Close(self.id));
        let _ = self.wake.send(&[]);
    }
}

struct Slot {
    id: u32,
    peer: Peer,
    channel: ChannelId,
    open: bool,
    in_tx: Sender<Vec<u8>>,
    state: Arc<Mutex<State>>,
    outbox: VecDeque<Vec<u8>>,
    deadline: Option<Instant>,
    closing: Option<Instant>,
    dtls_pending: Option<bool>,
    next_timeout: Instant,
}

impl Slot {
    fn drain(&mut self, socket: &UdpSocket) -> Result<(), NetError> {
        loop {
            match self.peer.rtc.poll_output().map_err(rtc_err)? {
                Output::Timeout(t) => {
                    self.next_timeout = t;
                    return Ok(());
                }
                Output::Transmit(t) => {
                    let _ = socket.send_to(&t.contents, t.destination);
                }
                Output::Event(e) => self.event(e)?,
            }
        }
    }

    fn event(&mut self, e: Event) -> Result<(), NetError> {
        match e {
            Event::IceConnectionStateChange(IceConnectionState::Connected | IceConnectionState::Completed) => {
                if let Some(active) = self.dtls_pending.take() {
                    let mut api = self.peer.rtc.direct_api();
                    api.start_dtls(active).map_err(rtc_err)?;
                    api.start_sctp(active);
                }
            }
            Event::ChannelOpen(id, _) if id == self.channel => {
                self.open = true;
                self.deadline = None;
                self.set(State::Connected);
            }
            Event::ChannelData(d) if d.id == self.channel => {
                let _ = self.in_tx.send(d.data);
            }
            Event::Closed => {
                self.open = false;
                self.set(State::Closed("the connection was closed".into()))
            }
            Event::ChannelClose(id) if id == self.channel => {
                self.open = false;
                self.set(State::Closed("the connection was closed".into()))
            }
            Event::IceConnectionStateChange(IceConnectionState::Disconnected) if self.open => {
                self.set(State::Closed("lost the connection to the other player".into()))
            }
            _ => {}
        }
        Ok(())
    }

    fn flush_outbox(&mut self, socket: &UdpSocket) -> Result<(), NetError> {
        while self.open {
            let Some(data) = self.outbox.front() else { break };
            let Some(mut ch) = self.peer.rtc.channel(self.channel) else { break };
            let text = std::str::from_utf8(data).is_ok();
            if !ch.write(!text, data).map_err(rtc_err)? {
                break;
            }
            self.outbox.pop_front();
            self.drain(socket)?;
        }
        Ok(())
    }

    fn begin_close(&mut self, socket: &UdpSocket) {
        if self.closing.is_some() {
            return;
        }
        let _ = self.flush_outbox(socket);
        self.closing = Some(Instant::now() + CLOSE_GRACE);
        if self.open {
            self.peer.rtc.direct_api().close_data_channel(self.channel);
            let _ = self.drain(socket);
        }
        let _ = self.peer.rtc.close();
    }

    fn finished(&self) -> bool {
        match self.closing {
            Some(t) => !self.peer.rtc.is_alive() || Instant::now() >= t,
            None => self.closed(),
        }
    }

    fn set(&self, s: State) {
        if let Ok(mut st) = self.state.lock()
            && !matches!(*st, State::Closed(_))
        {
            *st = s;
        }
    }

    fn closed(&self) -> bool {
        matches!(self.state.lock().map(|s| s.clone()), Ok(State::Closed(_)) | Err(_))
    }

    fn close(&self, reason: String) {
        self.set(State::Closed(reason));
    }
}

struct Worker {
    socket: UdpSocket,
    port: u16,
    wake_addr: SocketAddr,
    slots: Vec<Slot>,
    cmd_rx: Receiver<Cmd>,
    routes: HashMap<IpAddr, IpAddr>,
    orphaned: bool,
}

impl Worker {
    fn run(mut self) {
        let mut buf = vec![0u8; RECV_BUFFER];
        loop {
            self.commands();
            let now = Instant::now();
            for slot in &mut self.slots {
                if let Err(e) = slot.drain(&self.socket) {
                    slot.close(format!("connection failed: {e}"));
                }
                if slot.deadline.is_some_and(|d| now >= d) {
                    slot.close("could not reach the other player; check the network and the codes".into());
                }
                if let Err(e) = slot.flush_outbox(&self.socket) {
                    slot.close(format!("connection failed: {e}"));
                }
            }
            self.slots.retain(|s| !s.finished());
            if self.orphaned && self.slots.is_empty() {
                return;
            }
            let next = self.slots.iter().map(|s| s.next_timeout).min().unwrap_or(now + MAX_WAIT);
            let wait = next.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), MAX_WAIT);
            if self.socket.set_read_timeout(Some(wait)).is_err() {
                return self.fail("network socket stopped working");
            }
            match self.socket.recv_from(&mut buf) {
                Ok((_, from)) if from == self.wake_addr => continue,
                Ok((n, source)) => self.packet(source, &buf[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::ConnectionReset) => {}
                Err(e) => return self.fail(&format!("network error: {e}")),
            }
            let now = Instant::now();
            for slot in &mut self.slots {
                if let Err(e) = slot.peer.rtc.handle_input(Input::Timeout(now)) {
                    slot.close(format!("connection failed: {e}"));
                }
            }
        }
    }

    fn commands(&mut self) {
        loop {
            match self.cmd_rx.try_recv() {
                Ok(Cmd::Add(slot)) => self.slots.push(*slot),
                Ok(Cmd::Send(id, data)) => {
                    if let Some(s) = self.slots.iter_mut().find(|s| s.id == id) {
                        s.outbox.push_back(data);
                    }
                }
                Ok(Cmd::Close(id)) => {
                    if let Some(s) = self.slots.iter_mut().find(|s| s.id == id) {
                        s.begin_close(&self.socket);
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.orphaned = true;
                    return;
                }
            }
        }
    }

    fn packet(&mut self, source: SocketAddr, data: &[u8]) {
        let fallback = self.slots.first().and_then(|s| s.peer.local.first()).map_or(IpAddr::V4(Ipv4Addr::LOCALHOST), |a| a.ip());
        let ip = *self.routes.entry(source.ip()).or_insert_with(|| route_to(source.ip()).unwrap_or(fallback));
        let destination = SocketAddr::new(ip, self.port);
        let Ok(contents) = data.try_into() else { return };
        let input = Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination, contents });
        let Some(slot) = self.slots.iter_mut().find(|s| s.closing.is_none() && s.peer.rtc.accepts(&input)) else {
            return;
        };
        if !slot.peer.local.contains(&destination) && slot.peer.add_local(destination).is_ok() {
            let _ = slot.drain(&self.socket);
        }
        if let Err(e) = slot.peer.rtc.handle_input(input) {
            slot.close(format!("connection failed: {e}"));
        }
    }

    fn fail(&mut self, reason: &str) {
        for s in &self.slots {
            s.close(reason.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_for(conn: &Conn, want: State) {
        let until = Instant::now() + Duration::from_secs(15);
        while conn.state() != want {
            assert!(Instant::now() < until, "state stuck at {:?}", conn.state());
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn recv(conn: &Conn) -> Vec<u8> {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(m) = conn.try_recv() {
                return m;
            }
            assert!(Instant::now() < until, "no message arrived");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn free_port() -> u16 {
        UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap().local_addr().unwrap().port()
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn two_native_peers_connect_through_codes() {
        let mut host = Host::new().unwrap();
        let invite = host.invite().unwrap();
        assert!(invite.code.len() < 150, "{}", invite.code);
        let (joined, answer) = join(&invite.code).unwrap();
        assert!(answer.len() < 150, "{answer}");
        let hosted = host.accept(invite.id, &answer).unwrap();
        assert!(host.accept(invite.id, &answer).is_err());
        wait_for(&hosted, State::Connected);
        wait_for(&joined, State::Connected);
        hosted.send(b"hello from host");
        joined.send("hello from joiner".as_bytes());
        assert_eq!(recv(&joined), b"hello from host");
        assert_eq!(recv(&hosted), b"hello from joiner");
        for i in 0..200u32 {
            hosted.send(format!("{i}").as_bytes());
        }
        for i in 0..200u32 {
            assert_eq!(recv(&joined), format!("{i}").into_bytes());
        }
        drop(hosted);
        wait_for(&joined, State::Closed("the connection was closed".into()));
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn forwarded_port_and_public_address_go_into_the_code() {
        let port = free_port();
        let public: IpAddr = "203.0.113.7".parse().unwrap();
        let mut host = Host::with_options(HostOptions { port, public_ip: Some(public) }).unwrap();
        let invite = host.invite().unwrap();
        let offer = Description::from_code(&invite.code).unwrap();
        let first = &offer.candidates[0];
        assert_eq!((first.address.clone(), first.port), (Address::Ip(public), port));
        assert!(offer.candidates.iter().all(|c| c.port == port));
        let (joined, answer) = join(&invite.code).unwrap();
        let hosted = host.accept(invite.id, &answer).unwrap();
        wait_for(&hosted, State::Connected);
        wait_for(&joined, State::Connected);
        hosted.send(b"through a fixed port");
        assert_eq!(recv(&joined), b"through a fixed port");
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn one_fixed_port_serves_three_joiners() {
        let port = free_port();
        let mut host = Host::with_options(HostOptions { port, public_ip: None }).unwrap();
        let invites: Vec<Invite> = (0..3).map(|_| host.invite().unwrap()).collect();
        let codes: Vec<Description> = invites.iter().map(|i| Description::from_code(&i.code).unwrap()).collect();
        assert!(codes.iter().all(|d| d.candidates.iter().all(|c| c.port == port)));
        assert!(codes[0].ufrag != codes[1].ufrag && codes[0].fingerprint != codes[1].fingerprint);
        let joined: Vec<(Conn, String)> = invites.iter().map(|i| join(&i.code).unwrap()).collect();
        let hosted: Vec<Conn> =
            invites.iter().rev().zip(joined.iter().rev()).map(|(i, (_, answer))| host.accept(i.id, answer).unwrap()).collect();
        let hosted: Vec<Conn> = hosted.into_iter().rev().collect();
        for (h, (j, _)) in hosted.iter().zip(&joined) {
            wait_for(h, State::Connected);
            wait_for(j, State::Connected);
        }
        for round in 0..50u32 {
            for (k, (h, (j, _))) in hosted.iter().zip(&joined).enumerate() {
                h.send(format!("to {k} #{round}").as_bytes());
                j.send(format!("from {k} #{round}").as_bytes());
            }
        }
        for round in 0..50u32 {
            for (k, (h, (j, _))) in hosted.iter().zip(&joined).enumerate() {
                assert_eq!(recv(j), format!("to {k} #{round}").into_bytes());
                assert_eq!(recv(h), format!("from {k} #{round}").into_bytes());
            }
        }
        let mut hosted = hosted;
        drop(hosted.remove(1));
        wait_for(&joined[1].0, State::Closed("the connection was closed".into()));
        hosted[1].send(b"still here");
        assert_eq!(recv(&joined[2].0), b"still here");
        drop(host);
        hosted[0].send(b"after the host object is gone");
        assert_eq!(recv(&joined[0].0), b"after the host object is gone");
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn a_room_of_four_plays_over_one_port() {
        use crate::protocol::{HOST_LINK, Passthrough, Room, RoomPhase};
        use riceltris_core::{ActionEvent, Config, GameAction};
        let port = free_port();
        let mut host = Host::with_options(HostOptions { port, public_ip: None }).unwrap();
        let cfg = Config::default();
        let mut room = Room::host("Host", &cfg, 7, Passthrough::Full);
        let mut links: BTreeMap<LinkId, Conn> = BTreeMap::new();
        let mut joiners = Vec::new();
        for k in 0..3u32 {
            let invite = host.invite().unwrap();
            let (conn, answer) = join(&invite.code).unwrap();
            let link = k + 1;
            links.insert(link, host.accept(invite.id, &answer).unwrap());
            room.connect(link);
            let mut conns = BTreeMap::new();
            conns.insert(HOST_LINK, conn);
            joiners.push((Room::join(&format!("J{k}"), &cfg), conns));
        }
        let step = |room: &mut Room, links: &mut BTreeMap<LinkId, Conn>, joiners: &mut Vec<(Room, BTreeMap<LinkId, Conn>)>, dt: f64| {
            room.tick(dt);
            pump_room(links, room);
            for (r, c) in joiners.iter_mut() {
                r.tick(dt);
                pump_room(c, r);
            }
            thread::sleep(Duration::from_millis(5));
        };
        let until = Instant::now() + Duration::from_secs(20);
        while room.players().len() < 4 || joiners.iter().any(|(r, _)| r.players().len() < 4) {
            assert!(Instant::now() < until, "only {} players", room.players().len());
            step(&mut room, &mut links, &mut joiners, 0.0);
        }
        joiners[1].0.chat("hello over udp");
        room.start().unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            for r in std::iter::once(&mut room).chain(joiners.iter_mut().map(|(r, _)| r)) {
                r.push_input(ActionEvent { action: GameAction::HardDrop, pressed: true, source_id: 0 });
                r.push_input(ActionEvent { action: GameAction::HardDrop, pressed: false, source_id: 0 });
            }
            step(&mut room, &mut links, &mut joiners, 0.016);
        }
        let caught_up = |room: &Room, joiners: &Vec<(Room, BTreeMap<LinkId, Conn>)>| {
            let all: Vec<&Room> = std::iter::once(room).chain(joiners.iter().map(|(r, _)| r)).collect();
            all.iter().all(|owner| {
                let me = owner.me().unwrap();
                let Some(real) = owner.game() else { return false };
                all.iter().filter(|v| v.me() != Some(me)).all(|v| {
                    v.mirror(me).is_some_and(|m| m.stats().pieces == real.stats().pieces && m.board_bytes() == real.board_bytes())
                })
            })
        };
        let settle = Instant::now();
        while !caught_up(&room, &joiners) {
            assert!(settle.elapsed() < Duration::from_secs(10), "mirrors never caught up");
            step(&mut room, &mut links, &mut joiners, 0.0);
        }
        assert!(room.game().unwrap().stats().pieces > 3);
        assert_ne!(room.phase(), RoomPhase::Lobby);
        for (r, _) in &joiners {
            assert!(r.chat_log().any(|l| l.text == "hello over udp"), "{:?}", r.me());
        }
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn a_match_runs_over_the_native_transport() {
        use crate::protocol::Phase;
        use riceltris_core::board::TOTAL_HEIGHT;
        use riceltris_core::{ActionEvent, Config, GameAction};
        let mut host = Host::new().unwrap();
        let invite = host.invite().unwrap();
        let (jc, answer) = join(&invite.code).unwrap();
        let hc = host.accept(invite.id, &answer).unwrap();
        let cfg = Config::default();
        let (mut hm, mut jm) = (Match::host("Host", &cfg, 9, crate::protocol::Passthrough::Full), Match::join("Joiner", &cfg));
        let until = Instant::now() + Duration::from_secs(20);
        while !(hm.phase() == Phase::Playing && jm.phase() == Phase::Playing && jm.opponent().is_some() && hm.opponent().is_some()) {
            assert!(Instant::now() < until, "{:?} / {:?}", hm.phase(), jm.phase());
            pump(&hc, &mut hm);
            pump(&jc, &mut jm);
            thread::sleep(Duration::from_millis(5));
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            hm.push_input(ActionEvent { action: GameAction::HardDrop, pressed: true, source_id: 0 });
            hm.push_input(ActionEvent { action: GameAction::HardDrop, pressed: false, source_id: 0 });
            hm.update(0.016);
            jm.update(0.016);
            pump(&hc, &mut hm);
            pump(&jc, &mut jm);
            thread::sleep(Duration::from_millis(16));
        }
        let settle = Instant::now();
        let caught_up = |hm: &Match, jm: &Match| {
            let (real, mirror) = (hm.game().unwrap(), jm.opponent().unwrap());
            real.stats().pieces == mirror.stats().pieces && (0..TOTAL_HEIGHT).all(|y| real.board().row(y) == mirror.board().row(y))
        };
        while !caught_up(&hm, &jm) {
            assert!(settle.elapsed() < Duration::from_secs(5), "mirror never caught up");
            hm.update(0.0);
            jm.update(0.0);
            pump(&hc, &mut hm);
            pump(&jc, &mut jm);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(hm.game().unwrap().stats().pieces > 3);
    }
}

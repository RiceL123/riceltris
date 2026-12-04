use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use str0m::channel::{ChannelConfig, ChannelId};
use str0m::config::Fingerprint;
use str0m::crypto::dtls::DtlsCert;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, IceCreds, Input, Output, Rtc};

use crate::code::{self, Address, CodeError, Description, ROOM_PWD, ROOM_UFRAG, Setup};
use crate::protocol::{LinkId, Match, Room};

pub const CHANNEL_LABEL: &str = "riceltris";
pub const CHANNEL_ID: u16 = 0;
const UFRAG_CHARS: usize = 6;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_PENDING: usize = 16;
const MAX_PENDING_PER_IP: usize = 4;
const CLOSE_GRACE: Duration = Duration::from_secs(2);
const MAX_WAIT: Duration = Duration::from_millis(250);
const RECV_BUFFER: usize = 2048;
const STUN_BINDING_REQUEST: [u8; 2] = [0, 1];
const STUN_MAGIC_COOKIE: [u8; 4] = [0x21, 0x12, 0xA4, 0x42];
const STUN_USERNAME: u16 = 6;

#[derive(Debug)]
pub enum NetError {
    Code(CodeError),
    Address(String),
    Io(io::Error),
    Rtc(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Code(e) => write!(f, "{e}"),
            NetError::Address(text) => {
                write!(f, "\"{text}\" is neither a riceltris code nor a host address like 192.168.1.20:7777")
            }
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

pub struct Host {
    endpoint: Endpoint,
    code: String,
    addresses: Vec<SocketAddr>,
    joined: Receiver<Joined>,
}

impl Host {
    pub fn new() -> Result<Self, NetError> {
        Self::with_options(HostOptions::default())
    }

    pub fn with_options(options: HostOptions) -> Result<Self, NetError> {
        let cert = str0m::crypto::from_feature_flags()
            .dtls_provider
            .generate_certificate()
            .ok_or_else(|| NetError::Rtc("could not make a DTLS certificate".into()))?;
        let mut fingerprint = [0u8; 32];
        let mut probe = Rtc::builder().set_dtls_cert(cert.clone()).build(Instant::now());
        let fp = probe.direct_api().local_dtls_fingerprint().bytes.clone();
        let n = fp.len().min(32);
        fingerprint[..n].copy_from_slice(&fp[..n]);
        let (tx, joined) = mpsc::channel();
        let endpoint = Endpoint::bind(options.port, Some(Listener { cert, joined: tx }))?;
        let mut addresses: Vec<SocketAddr> = options.public_ip.map(|ip| SocketAddr::new(ip, endpoint.port)).into_iter().collect();
        for a in &endpoint.local {
            if !addresses.contains(a) {
                addresses.push(*a);
            }
        }
        let candidates = addresses.iter().map(|a| code::Candidate { address: Address::Ip(a.ip()), port: a.port() }).collect();
        let code = Description::room(fingerprint, candidates).to_code();
        Ok(Self { endpoint, code, addresses, joined })
    }

    pub fn port(&self) -> u16 {
        self.endpoint.port
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn addresses(&self) -> &[SocketAddr] {
        &self.addresses
    }

    pub fn poll_joined(&mut self) -> Option<Conn> {
        let j = self.joined.try_recv().ok()?;
        Some(Conn { id: j.id, cmd_tx: self.endpoint.cmd_tx.clone(), in_rx: j.in_rx, state: j.state, wake: self.endpoint.wake.clone() })
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.endpoint.cmd_tx.send(Cmd::Unlisten);
        let _ = self.endpoint.wake.send(&[]);
    }
}

pub fn join(target: &str) -> Result<(Conn, Option<String>), NetError> {
    if code::is_code(target) {
        let offer = Description::from_code(target)?;
        if !offer.is_offer() {
            return Err(CodeError::NotOffer.into());
        }
        return join_offer(&offer, true);
    }
    let text = target.trim();
    let addr = text
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.find(SocketAddr::is_ipv4))
        .ok_or_else(|| NetError::Address(text.to_string()))?;
    let room = Description::room([0; 32], vec![code::Candidate { address: Address::Ip(addr.ip()), port: addr.port() }]);
    join_offer(&room, false)
}

fn join_offer(offer: &Description, verify: bool) -> Result<(Conn, Option<String>), NetError> {
    let endpoint = Endpoint::bind(0, None)?;
    let creds = IceCreds::new();
    let rtc = Rtc::builder()
        .set_local_ice_credentials(IceCreds { ufrag: creds.ufrag[..UFRAG_CHARS].to_string(), pass: creds.pass })
        .set_fingerprint_verification(verify)
        .build(Instant::now());
    let mut peer = Peer::new(rtc, offer.lite, &endpoint.local)?;
    peer.apply_remote(offer)?;
    let answer = (!offer.lite).then(|| peer.description(Setup::Active).to_code());
    let deadline = offer.lite.then_some(CONNECT_TIMEOUT);
    Ok((endpoint.start(peer, true, deadline)?, answer))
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

struct Listener {
    cert: DtlsCert,
    joined: Sender<Joined>,
}

struct Joined {
    id: u32,
    in_rx: Receiver<Vec<u8>>,
    state: Arc<Mutex<State>>,
}

struct Endpoint {
    cmd_tx: Sender<Cmd>,
    wake: Arc<UdpSocket>,
    port: u16,
    local: Vec<SocketAddr>,
    next_slot: Arc<AtomicU32>,
}

impl Endpoint {
    fn bind(port: u16, listener: Option<Listener>) -> Result<Self, NetError> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let port = socket.local_addr()?.port();
        let wake = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        wake.connect((Ipv4Addr::LOCALHOST, port))?;
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let local: Vec<SocketAddr> = lan_ips().into_iter().map(|ip| SocketAddr::new(ip, port)).collect();
        let next_slot = Arc::new(AtomicU32::new(1));
        let worker = Worker {
            socket,
            port,
            local: local.clone(),
            wake_addr: wake.local_addr()?,
            slots: Vec::new(),
            cmd_rx,
            routes: HashMap::new(),
            orphaned: false,
            listener,
            next_slot: next_slot.clone(),
        };
        thread::Builder::new().name("riceltris-net".into()).spawn(move || worker.run())?;
        Ok(Self { cmd_tx, wake: Arc::new(wake), port, local, next_slot })
    }

    fn start(&self, peer: Peer, dtls_active: bool, timeout: Option<Duration>) -> Result<Conn, NetError> {
        let id = self.next_slot.fetch_add(1, Ordering::Relaxed);
        let (slot, in_rx, state) = Slot::new(id, peer, dtls_active, timeout);
        self.cmd_tx.send(Cmd::Add(Box::new(slot))).map_err(|_| NetError::Rtc("network thread stopped".into()))?;
        let _ = self.wake.send(&[]);
        Ok(Conn { id, cmd_tx: self.cmd_tx.clone(), in_rx, state, wake: self.wake.clone() })
    }
}

struct Peer {
    rtc: Rtc,
    local: Vec<SocketAddr>,
}

impl Peer {
    fn new(mut rtc: Rtc, controlling: bool, local: &[SocketAddr]) -> Result<Self, NetError> {
        rtc.direct_api().set_ice_controlling(controlling);
        let mut peer = Self { rtc, local: Vec::new() };
        for &addr in local {
            peer.add_local(addr)?;
        }
        Ok(peer)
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
            lite: false,
            candidates: self.local.iter().map(|a| code::Candidate { address: Address::Ip(a.ip()), port: a.port() }).collect(),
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

fn room_binding_from(data: &[u8]) -> Option<String> {
    if data.len() < 20 || data[..2] != STUN_BINDING_REQUEST || data[4..8] != STUN_MAGIC_COOKIE {
        return None;
    }
    let mut rest = &data[20..];
    while rest.len() >= 4 {
        let kind = u16::from_be_bytes([rest[0], rest[1]]);
        let len = u16::from_be_bytes([rest[2], rest[3]]) as usize;
        let value = rest.get(4..4 + len)?;
        if kind == STUN_USERNAME {
            let (local, remote) = std::str::from_utf8(value).ok()?.split_once(':')?;
            return (local == ROOM_UFRAG && !remote.is_empty()).then(|| remote.to_string());
        }
        rest = rest.get((4 + len).next_multiple_of(4)..)?;
    }
    None
}

enum Cmd {
    Add(Box<Slot>),
    Send(u32, Vec<u8>),
    Close(u32),
    Unlisten,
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
    unannounced: Option<(IpAddr, Receiver<Vec<u8>>)>,
}

impl Slot {
    fn new(id: u32, mut peer: Peer, dtls_active: bool, timeout: Option<Duration>) -> (Self, Receiver<Vec<u8>>, Arc<Mutex<State>>) {
        let channel = peer.rtc.direct_api().create_data_channel(ChannelConfig {
            label: CHANNEL_LABEL.into(),
            negotiated: Some(CHANNEL_ID),
            ..ChannelConfig::default()
        });
        let (in_tx, in_rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::Connecting));
        let now = Instant::now();
        let slot = Slot {
            id,
            peer,
            channel,
            open: false,
            in_tx,
            state: state.clone(),
            outbox: VecDeque::new(),
            deadline: timeout.map(|t| now + t),
            closing: None,
            dtls_pending: Some(dtls_active),
            next_timeout: now,
            unannounced: None,
        };
        (slot, in_rx, state)
    }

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
    local: Vec<SocketAddr>,
    wake_addr: SocketAddr,
    slots: Vec<Slot>,
    cmd_rx: Receiver<Cmd>,
    routes: HashMap<IpAddr, IpAddr>,
    orphaned: bool,
    listener: Option<Listener>,
    next_slot: Arc<AtomicU32>,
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
                if slot.open
                    && let Some((_, in_rx)) = slot.unannounced.take()
                {
                    let joined = Joined { id: slot.id, in_rx, state: slot.state.clone() };
                    if self.listener.as_ref().is_none_or(|l| l.joined.send(joined).is_err()) {
                        slot.begin_close(&self.socket);
                    }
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
                Ok(Cmd::Unlisten) => self.unlisten(),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.orphaned = true;
                    self.unlisten();
                    return;
                }
            }
        }
    }

    fn unlisten(&mut self) {
        self.listener = None;
        for s in self.slots.iter_mut().filter(|s| s.unannounced.is_some()) {
            s.begin_close(&self.socket);
        }
    }

    fn packet(&mut self, source: SocketAddr, data: &[u8]) {
        let fallback = self.local.first().map_or(IpAddr::V4(Ipv4Addr::LOCALHOST), |a| a.ip());
        let ip = *self.routes.entry(source.ip()).or_insert_with(|| route_to(source.ip()).unwrap_or(fallback));
        let destination = SocketAddr::new(ip, self.port);
        let Ok(contents) = data.try_into() else { return };
        let input = Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination, contents });
        let index = match self.slots.iter().position(|s| s.closing.is_none() && s.peer.rtc.accepts(&input)) {
            Some(i) => i,
            None => match self.admit(source, data, &input) {
                Some(slot) => {
                    self.slots.push(slot);
                    self.slots.len() - 1
                }
                None => return,
            },
        };
        let slot = &mut self.slots[index];
        if !slot.peer.local.contains(&destination) && slot.peer.add_local(destination).is_ok() {
            let _ = slot.drain(&self.socket);
        }
        if let Err(e) = slot.peer.rtc.handle_input(input) {
            slot.close(format!("connection failed: {e}"));
        }
    }

    fn admit(&self, source: SocketAddr, data: &[u8], input: &Input) -> Option<Slot> {
        let listener = self.listener.as_ref()?;
        let remote_ufrag = room_binding_from(data)?;
        let pending: Vec<IpAddr> = self.slots.iter().filter_map(|s| s.unannounced.as_ref().map(|(ip, _)| *ip)).collect();
        if pending.len() >= MAX_PENDING || pending.iter().filter(|&&ip| ip == source.ip()).count() >= MAX_PENDING_PER_IP {
            return None;
        }
        let rtc = Rtc::builder()
            .set_ice_lite(true)
            .set_fingerprint_verification(false)
            .set_dtls_cert(listener.cert.clone())
            .set_local_ice_credentials(IceCreds { ufrag: ROOM_UFRAG.into(), pass: ROOM_PWD.into() })
            .build(Instant::now());
        if !rtc.accepts(input) {
            return None;
        }
        let mut peer = Peer::new(rtc, false, &self.local).ok()?;
        let mut api = peer.rtc.direct_api();
        api.set_remote_ice_credentials(IceCreds { ufrag: remote_ufrag, pass: String::new() });
        api.set_remote_fingerprint(Fingerprint { hash_func: "sha-256".into(), bytes: vec![0; 32] });
        let id = self.next_slot.fetch_add(1, Ordering::Relaxed);
        let (mut slot, in_rx, _) = Slot::new(id, peer, false, Some(JOIN_TIMEOUT));
        slot.unannounced = Some((source.ip(), in_rx));
        Some(slot)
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

    fn joined(host: &mut Host, n: usize) -> Vec<Conn> {
        let until = Instant::now() + Duration::from_secs(15);
        let mut out = Vec::new();
        while out.len() < n {
            assert!(Instant::now() < until, "only {} of {n} players joined", out.len());
            match host.poll_joined() {
                Some(c) => out.push(c),
                None => thread::sleep(Duration::from_millis(5)),
            }
        }
        out
    }

    fn stun_request(username: &str) -> Vec<u8> {
        let mut m = vec![0, 1, 0, 0, 0x21, 0x12, 0xA4, 0x42];
        m.extend_from_slice(&[7; 12]);
        m.extend_from_slice(&[0x80, 0x2A, 0, 8]);
        m.extend_from_slice(&[1; 8]);
        m.extend_from_slice(&STUN_USERNAME.to_be_bytes());
        m.extend_from_slice(&(username.len() as u16).to_be_bytes());
        m.extend_from_slice(username.as_bytes());
        m.resize(m.len().next_multiple_of(4), 0);
        let len = (m.len() - 20) as u16;
        m[2..4].copy_from_slice(&len.to_be_bytes());
        m
    }

    #[test]
    fn only_binding_requests_for_the_room_are_admitted() {
        assert_eq!(room_binding_from(&stun_request(&format!("{ROOM_UFRAG}:Ab12+/"))), Some("Ab12+/".into()));
        assert_eq!(room_binding_from(&stun_request("other:Ab12")), None);
        assert_eq!(room_binding_from(&stun_request(&format!("{ROOM_UFRAG}:"))), None);
        let mut response = stun_request(&format!("{ROOM_UFRAG}:x"));
        response[1] = 0x01;
        response[0] = 0x01;
        assert_eq!(room_binding_from(&response), None);
        assert_eq!(room_binding_from(&[0; 12]), None);
    }

    #[test]
    fn bare_text_that_is_no_address_is_rejected() {
        for bad in ["", "hello", "192.168.1.20", "RT1-!!"] {
            assert!(join(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn one_room_code_serves_three_joiners_on_one_port() {
        let port = free_port();
        let mut host = Host::with_options(HostOptions { port, public_ip: None }).unwrap();
        let room = Description::from_code(host.code()).unwrap();
        assert!(room.is_room() && room.candidates.iter().all(|c| c.port == port));
        assert!(host.code().len() <= 110, "{}", host.code());
        let joiners: Vec<Conn> = (0..3)
            .map(|_| {
                let (conn, answer) = join(host.code()).unwrap();
                assert_eq!(answer, None);
                conn
            })
            .collect();
        for j in &joiners {
            wait_for(j, State::Connected);
        }
        let mut hosted = joined(&mut host, 3);
        assert!(host.poll_joined().is_none());
        for h in &hosted {
            assert_eq!(h.state(), State::Connected);
        }
        for (k, j) in joiners.iter().enumerate() {
            j.send(format!("I am {k}").as_bytes());
        }
        let order: Vec<usize> = hosted
            .iter()
            .map(|h| String::from_utf8(recv(h)).unwrap().trim_start_matches("I am ").parse().unwrap())
            .collect();
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2]);
        for round in 0..50u32 {
            for (h, &k) in hosted.iter().zip(&order) {
                h.send(format!("to {k} #{round}").as_bytes());
                joiners[k].send(format!("from {k} #{round}").as_bytes());
            }
        }
        for round in 0..50u32 {
            for (h, &k) in hosted.iter().zip(&order) {
                assert_eq!(recv(&joiners[k]), format!("to {k} #{round}").into_bytes());
                assert_eq!(recv(h), format!("from {k} #{round}").into_bytes());
            }
        }
        let gone = order[1];
        drop(hosted.remove(1));
        wait_for(&joiners[gone], State::Closed("the connection was closed".into()));
        drop(host);
        hosted[0].send(b"after the host object is gone");
        assert_eq!(recv(&joiners[order[0]]), b"after the host object is gone");
        let (late, _) = join(&Description::from_code(&room.to_code()).unwrap().to_code()).unwrap();
        thread::sleep(Duration::from_millis(500));
        assert_eq!(late.state(), State::Connecting);
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn players_can_join_by_address_alone() {
        let port = free_port();
        let mut host = Host::with_options(HostOptions { port, public_ip: None }).unwrap();
        let targets = [host.addresses()[0].to_string(), format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        let mut joiners = Vec::new();
        for t in &targets {
            let (conn, answer) = join(t).unwrap();
            assert_eq!(answer, None);
            wait_for(&conn, State::Connected);
            joiners.push(conn);
        }
        let hosted = joined(&mut host, targets.len());
        for (i, (h, j)) in hosted.iter().zip(&joiners).enumerate() {
            h.send(format!("welcome {i}").as_bytes());
            assert_eq!(recv(j), format!("welcome {i}").into_bytes());
        }
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn forwarded_port_and_public_address_go_into_the_code() {
        let port = free_port();
        let public: IpAddr = "203.0.113.7".parse().unwrap();
        let mut host = Host::with_options(HostOptions { port, public_ip: Some(public) }).unwrap();
        let offer = Description::from_code(host.code()).unwrap();
        let first = &offer.candidates[0];
        assert_eq!((first.address.clone(), first.port), (Address::Ip(public), port));
        assert_eq!(host.addresses()[0], SocketAddr::new(public, port));
        assert!(offer.candidates.iter().all(|c| c.port == port));
        let (joiner, _) = join(host.code()).unwrap();
        let hosted = joined(&mut host, 1).remove(0);
        wait_for(&joiner, State::Connected);
        hosted.send(b"through a fixed port");
        assert_eq!(recv(&joiner), b"through a fixed port");
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn a_wrong_fingerprint_in_the_code_is_refused() {
        let mut host = Host::new().unwrap();
        let mut d = Description::from_code(host.code()).unwrap();
        d.fingerprint[0] ^= 1;
        let (joiner, _) = join(&d.to_code()).unwrap();
        let until = Instant::now() + Duration::from_secs(15);
        while !matches!(joiner.state(), State::Closed(_)) {
            assert!(Instant::now() < until, "a forged host was accepted");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(host.poll_joined().is_none());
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
            let (conn, _) = join(host.code()).unwrap();
            let mut conns = BTreeMap::new();
            conns.insert(HOST_LINK, conn);
            joiners.push((Room::join(&format!("J{k}"), &cfg), conns));
        }
        for (k, conn) in joined(&mut host, 3).into_iter().enumerate() {
            let link = k as LinkId + 1;
            links.insert(link, conn);
            room.connect(link);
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
        let (jc, _) = join(host.code()).unwrap();
        let hc = joined(&mut host, 1).remove(0);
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

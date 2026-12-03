use std::collections::{HashMap, VecDeque};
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
use crate::protocol::Match;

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

pub struct Host {
    peer: Option<Box<Peer>>,
    offer: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostOptions {
    pub port: u16,
    pub public_ip: Option<IpAddr>,
}

impl Host {
    pub fn new() -> Result<Self, NetError> {
        Self::with_options(HostOptions::default())
    }

    pub fn with_options(options: HostOptions) -> Result<Self, NetError> {
        let mut peer = Peer::new(true, options.port)?;
        if let Some(ip) = options.public_ip {
            peer.advertise(SocketAddr::new(ip, peer.port()?));
        }
        let offer = peer.description(Setup::ActPass).to_code();
        Ok(Self { peer: Some(Box::new(peer)), offer })
    }

    pub fn offer_code(&self) -> &str {
        &self.offer
    }

    pub fn accept(&mut self, answer_code: &str) -> Result<Conn, NetError> {
        let answer = Description::from_code(answer_code)?;
        if answer.is_offer() {
            return Err(CodeError::NotAnswer.into());
        }
        let mut peer = self.peer.take().ok_or_else(|| NetError::Rtc("this host code was already used".into()))?;
        peer.apply_remote(&answer)?;
        (*peer).start(answer.setup == Setup::Passive)
    }
}

pub fn join(offer_code: &str) -> Result<(Conn, String), NetError> {
    let offer = Description::from_code(offer_code)?;
    if !offer.is_offer() {
        return Err(CodeError::NotOffer.into());
    }
    let mut peer = Peer::new(false, 0)?;
    peer.apply_remote(&offer)?;
    let answer = peer.description(Setup::Active).to_code();
    Ok((peer.start(true)?, answer))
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

struct Peer {
    rtc: Rtc,
    socket: UdpSocket,
    local: Vec<SocketAddr>,
    advertised: Vec<SocketAddr>,
    controlling: bool,
}

impl Peer {
    fn new(controlling: bool, port: u16) -> Result<Self, NetError> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let port = socket.local_addr()?.port();
        let mut rtc = Rtc::new(Instant::now());
        let creds = IceCreds::new();
        rtc.direct_api()
            .set_local_ice_credentials(IceCreds { ufrag: creds.ufrag[..UFRAG_CHARS].to_string(), pass: creds.pass });
        rtc.direct_api().set_ice_controlling(controlling);
        let mut peer = Self { rtc, socket, local: Vec::new(), advertised: Vec::new(), controlling };
        for ip in lan_ips() {
            peer.add_local(SocketAddr::new(ip, port))?;
        }
        Ok(peer)
    }

    fn port(&self) -> Result<u16, NetError> {
        Ok(self.socket.local_addr()?.port())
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

    fn start(mut self, dtls_active: bool) -> Result<Conn, NetError> {
        let channel = self.rtc.direct_api().create_data_channel(ChannelConfig {
            label: CHANNEL_LABEL.into(),
            negotiated: Some(CHANNEL_ID),
            ..ChannelConfig::default()
        });
        let wake = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        wake.connect((Ipv4Addr::LOCALHOST, self.socket.local_addr()?.port()))?;
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (in_tx, in_rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::Connecting));
        let deadline = self.controlling.then(|| Instant::now() + CONNECT_TIMEOUT);
        let worker = Worker {
            port: self.socket.local_addr()?.port(),
            wake_addr: wake.local_addr()?,
            peer: self,
            channel,
            open: false,
            cmd_rx,
            in_tx,
            state: state.clone(),
            routes: HashMap::new(),
            outbox: VecDeque::new(),
            deadline,
            closing: None,
            dtls_pending: Some(dtls_active),
        };
        thread::Builder::new().name("riceltris-net".into()).spawn(move || worker.run())?;
        Ok(Conn { cmd_tx, in_rx, state, wake })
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
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(_) => false,
    }
}

fn route_to(ip: IpAddr) -> Option<IpAddr> {
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    probe.connect((ip, 9)).ok()?;
    Some(probe.local_addr().ok()?.ip())
}

enum Cmd {
    Send(Vec<u8>),
    Close,
}

pub struct Conn {
    cmd_tx: Sender<Cmd>,
    in_rx: Receiver<Vec<u8>>,
    state: Arc<Mutex<State>>,
    wake: UdpSocket,
}

impl Conn {
    pub fn send(&self, data: &[u8]) {
        if self.cmd_tx.send(Cmd::Send(data.to_vec())).is_ok() {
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
        let _ = self.cmd_tx.send(Cmd::Close);
        let _ = self.wake.send(&[]);
    }
}

struct Worker {
    peer: Peer,
    port: u16,
    wake_addr: SocketAddr,
    channel: ChannelId,
    open: bool,
    cmd_rx: Receiver<Cmd>,
    in_tx: Sender<Vec<u8>>,
    state: Arc<Mutex<State>>,
    routes: HashMap<IpAddr, IpAddr>,
    outbox: VecDeque<Vec<u8>>,
    deadline: Option<Instant>,
    closing: Option<Instant>,
    dtls_pending: Option<bool>,
}

impl Worker {
    fn run(mut self) {
        let mut buf = vec![0u8; RECV_BUFFER];
        loop {
            let timeout = match self.drain() {
                Ok(t) => t,
                Err(e) => return self.close(format!("connection failed: {e}")),
            };
            if self.closed() && self.closing.is_none() {
                return;
            }
            if self.deadline.is_some_and(|d| Instant::now() >= d) {
                return self.close("could not reach the other player; check that both are on the same network".into());
            }
            loop {
                match self.cmd_rx.try_recv() {
                    Ok(Cmd::Send(data)) => self.outbox.push_back(data),
                    Ok(Cmd::Close) | Err(TryRecvError::Disconnected) if self.closing.is_none() => {
                        let _ = self.flush_outbox();
                        self.closing = Some(Instant::now() + CLOSE_GRACE);
                        if self.open {
                            self.peer.rtc.direct_api().close_data_channel(self.channel);
                            let _ = self.drain();
                        }
                        let _ = self.peer.rtc.close();
                        break;
                    }
                    Ok(_) => {}
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }
            if self.closing.is_some_and(|t| !self.peer.rtc.is_alive() || Instant::now() >= t) {
                return;
            }
            if let Err(e) = self.flush_outbox() {
                return self.close(format!("connection failed: {e}"));
            }
            let wait = timeout.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), MAX_WAIT);
            if self.peer.socket.set_read_timeout(Some(wait)).is_err() {
                return self.close("network socket stopped working".into());
            }
            let input = match self.peer.socket.recv_from(&mut buf) {
                Ok((_, from)) if from == self.wake_addr => continue,
                Ok((n, source)) => {
                    let destination = self.destination(source);
                    match buf[..n].try_into() {
                        Ok(contents) => {
                            Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination, contents })
                        }
                        Err(_) => continue,
                    }
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Input::Timeout(Instant::now()),
                Err(e) if e.kind() == ErrorKind::ConnectionReset => continue,
                Err(e) => return self.close(format!("network error: {e}")),
            };
            if let Err(e) = self.peer.rtc.handle_input(input) {
                return self.close(format!("connection failed: {e}"));
            }
        }
    }

    fn destination(&mut self, source: SocketAddr) -> SocketAddr {
        let fallback = self.peer.local.first().map_or(IpAddr::V4(Ipv4Addr::LOCALHOST), |a| a.ip());
        let ip = *self.routes.entry(source.ip()).or_insert_with(|| route_to(source.ip()).unwrap_or(fallback));
        let addr = SocketAddr::new(ip, self.port);
        if !self.peer.local.contains(&addr) && self.peer.add_local(addr).is_ok() {
            let _ = self.drain();
        }
        addr
    }

    fn drain(&mut self) -> Result<Instant, NetError> {
        loop {
            match self.peer.rtc.poll_output().map_err(rtc_err)? {
                Output::Timeout(t) => return Ok(t),
                Output::Transmit(t) => {
                    let _ = self.peer.socket.send_to(&t.contents, t.destination);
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

    fn flush_outbox(&mut self) -> Result<(), NetError> {
        while self.open {
            let Some(data) = self.outbox.front() else { break };
            let Some(mut ch) = self.peer.rtc.channel(self.channel) else { break };
            let text = std::str::from_utf8(data).is_ok();
            if !ch.write(!text, data).map_err(rtc_err)? {
                break;
            }
            self.outbox.pop_front();
            self.drain()?;
        }
        Ok(())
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

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn two_native_peers_connect_through_codes() {
        let mut host = Host::new().unwrap();
        let offer = host.offer_code().to_string();
        assert!(offer.len() < 150, "{offer}");
        let (joined, answer) = join(&offer).unwrap();
        assert!(answer.len() < 150, "{answer}");
        let hosted = host.accept(&answer).unwrap();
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
        let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
        let public: IpAddr = "203.0.113.7".parse().unwrap();
        let mut host = Host::with_options(HostOptions { port, public_ip: Some(public) }).unwrap();
        let offer = Description::from_code(host.offer_code()).unwrap();
        let first = &offer.candidates[0];
        assert_eq!((first.address.clone(), first.port), (Address::Ip(public), port));
        assert!(offer.candidates.iter().all(|c| c.port == port));
        let (joined, answer) = join(host.offer_code()).unwrap();
        let hosted = host.accept(&answer).unwrap();
        wait_for(&hosted, State::Connected);
        wait_for(&joined, State::Connected);
        hosted.send(b"through a fixed port");
        assert_eq!(recv(&joined), b"through a fixed port");
    }

    #[test]
    #[ignore = "opens real UDP sockets"]
    fn a_match_runs_over_the_native_transport() {
        use riceltris_core::board::TOTAL_HEIGHT;
        use riceltris_core::{ActionEvent, Config, GameAction};
        use crate::protocol::Phase;
        let mut host = Host::new().unwrap();
        let (jc, answer) = join(host.offer_code()).unwrap();
        let hc = host.accept(&answer).unwrap();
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

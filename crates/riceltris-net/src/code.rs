//! Connection codes: `RT1-` followed by base64url (no padding) of
//!
//! | bytes      | field                                                              |
//! |------------|--------------------------------------------------------------------|
//! | 1          | DTLS setup: 0 actpass (offer), 1 active, 2 passive, 3 room (an     |
//! |            | ICE-lite actpass offer anyone can answer; no reply is needed)      |
//! | 1 + n      | ICE ufrag: char count, then the chars as 6-bit base64 indices;     |
//! |            | absent in room codes, which use ROOM_UFRAG                         |
//! | 1 + n      | ICE pwd, same packing; absent in room codes (ROOM_PWD)             |
//! | 32         | SHA-256 DTLS certificate fingerprint                               |
//! | repeated   | candidate: kind (4 IPv4, 6 IPv6, 1 UUID mDNS name, 2 other name    |
//! |            | with a length byte), address, UDP port (big endian)                |

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const PREFIX: &str = "RT1-";
pub const ROOM_UFRAG: &str = "rtroom";
pub const ROOM_PWD: &str = "riceltris+room+v1+open+udp";
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const ICE_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const FINGERPRINT_LEN: usize = 32;
const KIND_V4: u8 = 4;
const KIND_V6: u8 = 6;
const KIND_UUID: u8 = 1;
const KIND_NAME: u8 = 2;
const ROLE_ROOM: u8 = 3;
const MAX_MESSAGE_SIZE: u32 = 262_144;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeError {
    Prefix,
    Encoding,
    Truncated,
    Field(&'static str),
    Missing(&'static str),
    NoCandidates,
    NotOffer,
    NotAnswer,
}

impl fmt::Display for CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodeError::Prefix => write!(f, "not a riceltris code (it should start with {PREFIX})"),
            CodeError::Encoding => write!(f, "the code contains characters that do not belong in it"),
            CodeError::Truncated => write!(f, "the code is incomplete; copy all of it"),
            CodeError::Field(what) => write!(f, "the code has an invalid {what}"),
            CodeError::Missing(what) => write!(f, "the session description has no {what}"),
            CodeError::NoCandidates => write!(f, "the code lists no network address"),
            CodeError::NotOffer => write!(f, "that is an answer code; paste the host's code"),
            CodeError::NotAnswer => write!(f, "that is a host code; paste the code shown by the joining player"),
        }
    }
}

impl std::error::Error for CodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    ActPass,
    Active,
    Passive,
}

impl Setup {
    fn name(self) -> &'static str {
        match self {
            Setup::ActPass => "actpass",
            Setup::Active => "active",
            Setup::Passive => "passive",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    Ip(IpAddr),
    Name(String),
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Address::Ip(ip) => write!(f, "{ip}"),
            Address::Name(n) => f.write_str(n),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub address: Address,
    pub port: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Description {
    pub ufrag: String,
    pub pwd: String,
    pub fingerprint: [u8; FINGERPRINT_LEN],
    pub setup: Setup,
    pub lite: bool,
    pub candidates: Vec<Candidate>,
}

pub fn is_code(text: &str) -> bool {
    text.contains(PREFIX)
}

pub fn offer_sdp(code: &str) -> Result<String, CodeError> {
    let d = Description::from_code(code)?;
    if d.setup != Setup::ActPass {
        return Err(CodeError::NotOffer);
    }
    Ok(d.to_sdp())
}

pub fn answer_sdp(code: &str) -> Result<String, CodeError> {
    let d = Description::from_code(code)?;
    if d.setup == Setup::ActPass {
        return Err(CodeError::NotAnswer);
    }
    Ok(d.to_sdp())
}

pub fn sdp_code(sdp: &str) -> Result<String, CodeError> {
    Ok(Description::from_sdp(sdp)?.to_code())
}

pub fn add_address(code: &str, ip: IpAddr) -> Result<String, CodeError> {
    let mut d = Description::from_code(code)?;
    let mut ports: Vec<u16> = d.candidates.iter().map(|c| c.port).collect();
    ports.dedup();
    let mut candidates: Vec<Candidate> = ports.into_iter().map(|port| Candidate { address: Address::Ip(ip), port }).collect();
    for c in std::mem::take(&mut d.candidates) {
        if !candidates.contains(&c) {
            candidates.push(c);
        }
    }
    d.candidates = candidates;
    Ok(d.to_code())
}

impl Description {
    pub fn room(fingerprint: [u8; FINGERPRINT_LEN], candidates: Vec<Candidate>) -> Self {
        Self { ufrag: ROOM_UFRAG.into(), pwd: ROOM_PWD.into(), fingerprint, setup: Setup::ActPass, lite: true, candidates }
    }

    pub fn is_offer(&self) -> bool {
        self.setup == Setup::ActPass
    }

    pub fn is_room(&self) -> bool {
        self.lite && self.setup == Setup::ActPass && self.ufrag == ROOM_UFRAG && self.pwd == ROOM_PWD
    }

    pub fn to_code(&self) -> String {
        let room = self.is_room();
        let mut b = vec![match self.setup {
            _ if room => ROLE_ROOM,
            Setup::ActPass => 0,
            Setup::Active => 1,
            Setup::Passive => 2,
        }];
        if !room {
            pack_ice(&mut b, &self.ufrag);
            pack_ice(&mut b, &self.pwd);
        }
        b.extend_from_slice(&self.fingerprint);
        for c in &self.candidates {
            match &c.address {
                Address::Ip(IpAddr::V4(ip)) => {
                    b.push(KIND_V4);
                    b.extend_from_slice(&ip.octets());
                }
                Address::Ip(IpAddr::V6(ip)) => {
                    b.push(KIND_V6);
                    b.extend_from_slice(&ip.octets());
                }
                Address::Name(name) => match uuid_name(name) {
                    Some(uuid) => {
                        b.push(KIND_UUID);
                        b.extend_from_slice(&uuid);
                    }
                    None => {
                        b.push(KIND_NAME);
                        b.push(name.len() as u8);
                        b.extend_from_slice(name.as_bytes());
                    }
                },
            }
            b.extend_from_slice(&c.port.to_be_bytes());
        }
        format!("{PREFIX}{}", base64url(&b))
    }

    pub fn from_code(code: &str) -> Result<Self, CodeError> {
        let code: String = code.chars().filter(|c| c.is_ascii() && !c.is_ascii_whitespace()).collect();
        let body = code.strip_prefix(PREFIX).ok_or(CodeError::Prefix)?;
        let bytes = unbase64url(body).ok_or(CodeError::Encoding)?;
        let mut r = Reader(&bytes);
        let role = r.byte()?;
        let setup = match role {
            0 | ROLE_ROOM => Setup::ActPass,
            1 => Setup::Active,
            2 => Setup::Passive,
            _ => return Err(CodeError::Field("role")),
        };
        let lite = role == ROLE_ROOM;
        let (ufrag, pwd) =
            if lite { (ROOM_UFRAG.to_string(), ROOM_PWD.to_string()) } else { (unpack_ice(&mut r)?, unpack_ice(&mut r)?) };
        let fingerprint: [u8; FINGERPRINT_LEN] = r.take(FINGERPRINT_LEN)?.try_into().map_err(|_| CodeError::Truncated)?;
        let mut candidates = Vec::new();
        while !r.0.is_empty() {
            let address = match r.byte()? {
                KIND_V4 => {
                    let o: [u8; 4] = r.take(4)?.try_into().map_err(|_| CodeError::Truncated)?;
                    Address::Ip(IpAddr::V4(Ipv4Addr::from(o)))
                }
                KIND_V6 => {
                    let o: [u8; 16] = r.take(16)?.try_into().map_err(|_| CodeError::Truncated)?;
                    Address::Ip(IpAddr::V6(Ipv6Addr::from(o)))
                }
                KIND_UUID => Address::Name(format_uuid(r.take(16)?)),
                KIND_NAME => {
                    let n = r.byte()? as usize;
                    let name = std::str::from_utf8(r.take(n)?).map_err(|_| CodeError::Field("host name"))?;
                    if !valid_host(name) {
                        return Err(CodeError::Field("host name"));
                    }
                    Address::Name(name.to_string())
                }
                _ => return Err(CodeError::Field("address")),
            };
            let p = r.take(2)?;
            candidates.push(Candidate { address, port: u16::from_be_bytes([p[0], p[1]]) });
        }
        if candidates.is_empty() {
            return Err(CodeError::NoCandidates);
        }
        Ok(Self { ufrag, pwd, fingerprint, setup, lite, candidates })
    }

    pub fn to_sdp(&self) -> String {
        let session = u64::from_be_bytes(self.fingerprint[..8].try_into().unwrap_or_default()) >> 2;
        let fingerprint: Vec<String> = self.fingerprint.iter().map(|b| format!("{b:02X}")).collect();
        let lite = if self.lite { "a=ice-lite\r\n" } else { "" };
        let mut s = format!(
            "v=0\r\no=- {session} 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n{lite}a=group:BUNDLE 0\r\n\
             m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\nc=IN IP4 0.0.0.0\r\n\
             a=ice-ufrag:{}\r\na=ice-pwd:{}\r\na=fingerprint:sha-256 {}\r\na=setup:{}\r\na=mid:0\r\n\
             a=sctp-port:5000\r\na=max-message-size:{MAX_MESSAGE_SIZE}\r\n",
            self.ufrag,
            self.pwd,
            fingerprint.join(":"),
            self.setup.name()
        );
        for (i, c) in self.candidates.iter().enumerate() {
            let priority = (126u32 << 24) | ((65_535 - i as u32) << 8) | 255;
            s.push_str(&format!("a=candidate:{} 1 udp {priority} {} {} typ host\r\n", i + 1, c.address, c.port));
        }
        s.push_str("a=end-of-candidates\r\n");
        s
    }

    pub fn from_sdp(sdp: &str) -> Result<Self, CodeError> {
        let (mut ufrag, mut pwd, mut fingerprint, mut setup, mut lite) = (None, None, None, None, false);
        let mut candidates: Vec<Candidate> = Vec::new();
        for line in sdp.lines().map(str::trim) {
            let Some(attr) = line.strip_prefix("a=") else { continue };
            let (key, value) = attr.split_once(':').unwrap_or((attr, ""));
            match key {
                "ice-ufrag" if ufrag.is_none() => ufrag = Some(value.to_string()),
                "ice-pwd" if pwd.is_none() => pwd = Some(value.to_string()),
                "ice-lite" => lite = true,
                "fingerprint" if fingerprint.is_none() => fingerprint = parse_fingerprint(value),
                "setup" if setup.is_none() => {
                    setup = Some(match value {
                        "actpass" => Setup::ActPass,
                        "active" => Setup::Active,
                        "passive" => Setup::Passive,
                        _ => return Err(CodeError::Field("DTLS setup")),
                    })
                }
                "candidate" => {
                    if let Some(c) = parse_candidate(value)
                        && !candidates.contains(&c)
                    {
                        candidates.push(c);
                    }
                }
                _ => {}
            }
        }
        let ice = |v: Option<String>, what| v.filter(|s| is_ice(s)).ok_or(CodeError::Missing(what));
        if candidates.is_empty() {
            return Err(CodeError::NoCandidates);
        }
        Ok(Self {
            ufrag: ice(ufrag, "ICE ufrag")?,
            pwd: ice(pwd, "ICE password")?,
            fingerprint: fingerprint.ok_or(CodeError::Missing("sha-256 fingerprint"))?,
            setup: setup.ok_or(CodeError::Missing("DTLS setup"))?,
            lite,
            candidates,
        })
    }
}

fn parse_fingerprint(value: &str) -> Option<[u8; FINGERPRINT_LEN]> {
    let (alg, hex) = value.split_once(' ')?;
    if !alg.eq_ignore_ascii_case("sha-256") {
        return None;
    }
    let bytes: Option<Vec<u8>> = hex.trim().split(':').map(|h| u8::from_str_radix(h, 16).ok()).collect();
    bytes?.try_into().ok()
}

fn parse_candidate(value: &str) -> Option<Candidate> {
    let f: Vec<&str> = value.split_whitespace().collect();
    let (component, transport, address, port) = (*f.get(1)?, *f.get(2)?, *f.get(4)?, *f.get(5)?);
    let typ = f.iter().position(|&w| w == "typ").and_then(|i| f.get(i + 1))?;
    if component != "1" || !transport.eq_ignore_ascii_case("udp") || !matches!(*typ, "host" | "srflx" | "prflx") {
        return None;
    }
    let port = port.parse().ok()?;
    let address = match address.parse::<IpAddr>() {
        Ok(ip) => Address::Ip(ip),
        Err(_) if valid_host(address) => Address::Name(address.to_string()),
        Err(_) => return None,
    };
    Some(Candidate { address, port })
}

fn valid_host(name: &str) -> bool {
    !name.is_empty() && name.len() < 256 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

fn uuid_name(name: &str) -> Option<[u8; 16]> {
    let uuid = name.strip_suffix(".local")?;
    let groups: Vec<&str> = uuid.split('-').collect();
    if groups.iter().map(|g| g.len()).collect::<Vec<_>>() != [8, 4, 4, 4, 12] {
        return None;
    }
    let hex: String = groups.concat();
    if !hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    let mut out = [0u8; 16];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn format_uuid(b: &[u8]) -> String {
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}.local", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

fn is_ice(s: &str) -> bool {
    !s.is_empty() && s.len() < 256 && s.bytes().all(|b| ICE_CHARS.contains(&b))
}

fn pack_ice(out: &mut Vec<u8>, s: &str) {
    out.push(s.len() as u8);
    let (mut acc, mut bits) = (0u32, 0);
    for b in s.bytes() {
        acc = (acc << 6) | ICE_CHARS.iter().position(|&c| c == b).unwrap_or(0) as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    if bits > 0 {
        out.push((acc << (8 - bits)) as u8);
    }
}

fn unpack_ice(r: &mut Reader) -> Result<String, CodeError> {
    let n = r.byte()? as usize;
    let packed = r.take((n * 6).div_ceil(8))?;
    let mut s = String::with_capacity(n);
    let (mut acc, mut bits, mut bytes) = (0u32, 0, packed.iter());
    while s.len() < n {
        if bits < 6 {
            acc = (acc << 8) | *bytes.next().ok_or(CodeError::Truncated)? as u32;
            bits += 8;
        }
        bits -= 6;
        s.push(ICE_CHARS[((acc >> bits) & 63) as usize] as char);
    }
    if n == 0 {
        return Err(CodeError::Field("ICE credential"));
    }
    Ok(s)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], CodeError> {
        if self.0.len() < n {
            return Err(CodeError::Truncated);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn byte(&mut self) -> Result<u8, CodeError> {
        Ok(self.take(1)?[0])
    }
}

fn base64url(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, &b)| acc | (b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            s.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}

fn unbase64url(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        acc = (acc << 6) | B64.iter().position(|&b| b == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    (s.len() % 4 != 1).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME_OFFER: &str = "v=0\r\n\
o=- 4611731400430051336 2 IN IP4 127.0.0.1\r\n\
s=-\r\n\
t=0 0\r\n\
a=group:BUNDLE 0\r\n\
a=extmap-allow-mixed\r\n\
a=msid-semantic: WMS\r\n\
m=application 51234 UDP/DTLS/SCTP webrtc-datachannel\r\n\
c=IN IP4 0.0.0.0\r\n\
a=candidate:2999745851 1 udp 2113937151 4f1c2a3b-9d8e-4f00-a1b2-c3d4e5f60718.local 51234 typ host generation 0 network-cost 999\r\n\
a=candidate:1234567890 1 udp 2113939711 0a1b2c3d-0000-4fff-8888-123456789abc.local 51235 typ host generation 0 network-cost 999\r\n\
a=candidate:842163049 1 tcp 1518280447 4f1c2a3b-9d8e-4f00-a1b2-c3d4e5f60718.local 9 typ host tcptype active generation 0 network-cost 999\r\n\
a=ice-ufrag:Xk9+\r\n\
a=ice-pwd:aB3/dEf+GhIjKlMnOpQrSt\r\n\
a=ice-options:trickle\r\n\
a=fingerprint:sha-256 3C:4E:9A:01:22:FF:10:AB:CD:EF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:01:23:45:67:89:AB\r\n\
a=setup:actpass\r\n\
a=mid:0\r\n\
a=sctp-port:5000\r\n\
a=max-message-size:262144\r\n";

    fn sample() -> Description {
        Description {
            ufrag: "Ab12+/".into(),
            pwd: "0123456789abcdefghijkl".into(),
            fingerprint: std::array::from_fn(|i| i as u8 * 7),
            setup: Setup::Passive,
            lite: false,
            candidates: vec![
                Candidate { address: Address::Ip("192.168.1.20".parse().unwrap()), port: 40000 },
                Candidate { address: Address::Ip("fd00::1:2".parse().unwrap()), port: 1 },
                Candidate { address: Address::Name("printer.local".into()), port: 65535 },
            ],
        }
    }

    #[test]
    fn chrome_offer_round_trips() {
        let d = Description::from_sdp(CHROME_OFFER).unwrap();
        assert_eq!(d.ufrag, "Xk9+");
        assert_eq!(d.pwd, "aB3/dEf+GhIjKlMnOpQrSt");
        assert_eq!(d.setup, Setup::ActPass);
        assert_eq!(d.fingerprint[0], 0x3C);
        assert_eq!(d.candidates.len(), 2, "tcp candidate dropped");
        let code = d.to_code();
        assert!(code.starts_with(PREFIX));
        assert!(code.len() < 150, "{} chars: {code}", code.len());
        let back = Description::from_code(&code).unwrap();
        assert_eq!(back, d);
        let sdp = back.to_sdp();
        for needle in [
            "m=application 9 UDP/DTLS/SCTP webrtc-datachannel",
            "a=group:BUNDLE 0",
            "a=mid:0",
            "a=sctp-port:5000",
            "a=max-message-size:",
            "a=ice-ufrag:Xk9+",
            "a=ice-pwd:aB3/dEf+GhIjKlMnOpQrSt",
            "a=fingerprint:sha-256 3C:4E:9A:01:22:FF:10:AB:CD:EF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:01:23:45:67:89:AB",
            "a=setup:actpass",
            " udp ",
            "4f1c2a3b-9d8e-4f00-a1b2-c3d4e5f60718.local 51234 typ host",
            "0a1b2c3d-0000-4fff-8888-123456789abc.local 51235 typ host",
        ] {
            assert!(sdp.contains(needle), "missing {needle:?} in\n{sdp}");
        }
        assert_eq!(Description::from_sdp(&sdp).unwrap(), d);
        assert_eq!(offer_sdp(&code).unwrap(), sdp);
        assert_eq!(answer_sdp(&code), Err(CodeError::NotAnswer));
    }

    #[test]
    fn every_address_kind_round_trips() {
        let d = sample();
        let code = d.to_code();
        assert_eq!(Description::from_code(&code).unwrap(), d);
        assert_eq!(Description::from_sdp(&d.to_sdp()).unwrap(), d);
        let spaced: String = code.chars().enumerate().flat_map(|(i, c)| [c].into_iter().chain((i % 7 == 6).then_some('\n'))).collect();
        assert_eq!(Description::from_code(&format!("  {spaced} ")).unwrap(), d);
        let boxed = format!("│ {} │\n│ {} │", &code[..50], &code[50..]);
        assert_eq!(Description::from_code(&boxed).unwrap(), d);
        assert_eq!(offer_sdp(&code), Err(CodeError::NotOffer));
    }

    #[test]
    fn typical_native_offer_is_short() {
        let d = Description {
            ufrag: "q8Zr2W".into(),
            pwd: "Hk3lPq9ZrT7mWx2YbN4vC8".into(),
            fingerprint: [0xAB; 32],
            setup: Setup::ActPass,
            lite: false,
            candidates: vec![
                Candidate { address: Address::Ip("192.168.0.31".parse().unwrap()), port: 51000 },
                Candidate { address: Address::Ip("10.8.0.2".parse().unwrap()), port: 51000 },
            ],
        };
        let code = d.to_code();
        assert!(code.len() <= 100, "{} chars: {code}", code.len());
    }

    #[test]
    fn bad_codes_are_rejected() {
        let code = sample().to_code();
        assert_eq!(Description::from_code("hello"), Err(CodeError::Prefix));
        assert_eq!(Description::from_code(&format!("{code}!")), Err(CodeError::Encoding));
        assert!(Description::from_code(&code[..code.len() - 12]).is_err());
        assert_eq!(Description::from_code(&code[..PREFIX.len() + 20]), Err(CodeError::Truncated));
        assert!(Description::from_sdp("v=0\r\n").is_err());
    }

    #[test]
    fn base64url_round_trips_all_lengths() {
        for n in 0..40u8 {
            let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37) ^ 0x5a).collect();
            assert_eq!(unbase64url(&base64url(&data)).unwrap(), data);
        }
    }

    #[test]
    fn added_address_pairs_with_every_port_and_comes_first() {
        let d = Description {
            ufrag: "abcd".into(),
            pwd: "0123456789abcdefghijkl".into(),
            fingerprint: [7; FINGERPRINT_LEN],
            setup: Setup::ActPass,
            lite: false,
            candidates: vec![
                Candidate { address: Address::Name("1f2e3d4c-0000-4000-8000-000000000000.local".into()), port: 50000 },
                Candidate { address: Address::Name("2f2e3d4c-0000-4000-8000-000000000000.local".into()), port: 50002 },
            ],
        };
        let vpn: IpAddr = "10.6.0.2".parse().unwrap();
        let out = Description::from_code(&add_address(&d.to_code(), vpn).unwrap()).unwrap();
        assert_eq!(out.candidates[0], Candidate { address: Address::Ip(vpn), port: 50000 });
        assert_eq!(out.candidates[1], Candidate { address: Address::Ip(vpn), port: 50002 });
        assert_eq!(out.candidates.len(), 4);
        assert_eq!((out.ufrag, out.setup), (d.ufrag, d.setup));
    }

    #[test]
    fn room_codes_are_short_and_make_ice_lite_offers() {
        let d = Description::room(
            std::array::from_fn(|i| 255 - i as u8),
            vec![
                Candidate { address: Address::Ip("203.0.113.7".parse().unwrap()), port: 7777 },
                Candidate { address: Address::Ip("192.168.0.31".parse().unwrap()), port: 7777 },
            ],
        );
        assert!(d.is_room() && d.is_offer());
        let code = d.to_code();
        assert!(code.len() <= 80, "{} chars: {code}", code.len());
        let back = Description::from_code(&code).unwrap();
        assert_eq!(back, d);
        let sdp = offer_sdp(&code).unwrap();
        let (session, media) = sdp.split_once("m=application").unwrap();
        assert!(session.contains("a=ice-lite\r\n"), "{sdp}");
        for needle in [&format!("a=ice-ufrag:{ROOM_UFRAG}"), &format!("a=ice-pwd:{ROOM_PWD}"), "a=setup:actpass", "203.0.113.7 7777 typ host"] {
            assert!(media.contains(needle), "missing {needle:?} in\n{sdp}");
        }
        assert_eq!(Description::from_sdp(&sdp).unwrap(), d);
        assert_eq!(answer_sdp(&code), Err(CodeError::NotAnswer));
        let vpn: IpAddr = "10.6.0.2".parse().unwrap();
        let more = Description::from_code(&add_address(&code, vpn).unwrap()).unwrap();
        assert!(more.is_room());
        assert_eq!(more.candidates[0], Candidate { address: Address::Ip(vpn), port: 7777 });
    }

    #[test]
    fn two_way_codes_are_unchanged() {
        let old = "RT1-AAarxmvZYBYeTeU-r1mtPuZbHZhs3i8LwDxOmgEi_xCrze8AESIzRFVmd4iZqrvM3e7_ASNFZ4mrBMCoAB_HOAQKCAACxzg";
        let d = Description::from_code(old).unwrap();
        assert!(!d.lite && !d.is_room() && d.is_offer());
        assert_eq!(d.to_code(), old);
        assert!(!offer_sdp(old).unwrap().contains("ice-lite"));
        let mut sample = sample();
        sample.lite = true;
        assert!(!sample.is_room());
        assert_eq!(Description::from_code(&sample.to_code()).unwrap(), Description { lite: false, ..sample });
        assert!(is_code(&format!("  {old}\n")) && !is_code("192.168.1.4:7777"));
    }
}

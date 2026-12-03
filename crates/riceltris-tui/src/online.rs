use std::io::Write;
use std::time::Instant;

use riceltris_core::{ClearInfo, Config, Game, GameEvent};
use riceltris_net::native::{self, Conn, Host, HostOptions, State};
use riceltris_net::protocol::{Match, Passthrough, Phase};

pub const CODE_MAX_CHARS: usize = 1024;
pub const CHOICES: usize = 4;
pub const PORT_ROW: usize = 2;
pub const PUBLIC_ROW: usize = 3;

pub enum Stage {
    Choose(usize),
    Host(Host),
    Join,
    Waiting { code: Option<String> },
}

pub struct Lobby {
    pub stage: Stage,
    pub input: String,
    pub error: Option<String>,
    pub copied: bool,
}

pub struct Online {
    pub conn: Conn,
    pub m: Match,
    pub flashes: Vec<(Vec<u8>, Instant)>,
    pub callout: Option<(ClearInfo, Instant)>,
}

impl Lobby {
    pub fn new() -> Self {
        Self { stage: Stage::Choose(0), input: String::new(), error: None, copied: false }
    }

    pub fn shown_code(&self) -> Option<&str> {
        match &self.stage {
            Stage::Host(h) => Some(h.offer_code()),
            Stage::Waiting { code } => code.as_deref(),
            _ => None,
        }
    }

    pub fn typing(&self) -> bool {
        matches!(self.stage, Stage::Host(_) | Stage::Join)
    }

    pub fn editing_field(&self) -> Option<usize> {
        match self.stage {
            Stage::Choose(sel @ (PORT_ROW | PUBLIC_ROW)) => Some(sel),
            _ => None,
        }
    }

    pub fn type_text(&mut self, text: &str) {
        if !self.typing() {
            return;
        }
        let room = CODE_MAX_CHARS.saturating_sub(self.input.len());
        self.input.extend(text.chars().filter(|c| !c.is_control()).take(room));
        self.error = None;
    }

    pub fn back(&mut self) -> bool {
        match self.stage {
            Stage::Choose(_) => false,
            _ => {
                *self = Lobby::new();
                true
            }
        }
    }

    pub fn choose(&mut self, options: Result<HostOptions, String>) {
        let Stage::Choose(sel) = self.stage else { return };
        self.error = None;
        self.input.clear();
        match sel {
            1 => {
                self.stage = Stage::Join;
                return;
            }
            0 => {}
            _ => return,
        }
        let options = match options {
            Ok(o) => o,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        match Host::with_options(options) {
            Ok(h) => {
                self.copied = copy_to_clipboard(h.offer_code());
                self.stage = Stage::Host(h);
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn submit(&mut self, name: &str, config: &Config, seed: u64, passthrough: Passthrough) -> Option<Online> {
        let code = self.input.trim().to_string();
        if code.is_empty() {
            return None;
        }
        match std::mem::replace(&mut self.stage, Stage::Waiting { code: None }) {
            Stage::Host(mut h) => match h.accept(&code) {
                Ok(conn) => Some(Online::new(conn, Match::host(name, config, seed, passthrough))),
                Err(e) => {
                    self.stage = Stage::Host(h);
                    self.error = Some(e.to_string());
                    None
                }
            },
            Stage::Join => match native::join(&code) {
                Ok((conn, answer)) => {
                    self.copied = copy_to_clipboard(&answer);
                    self.stage = Stage::Waiting { code: Some(answer) };
                    Some(Online::new(conn, Match::join(name, config)))
                }
                Err(e) => {
                    self.stage = Stage::Join;
                    self.error = Some(e.to_string());
                    None
                }
            },
            other => {
                self.stage = other;
                None
            }
        }
    }

    pub fn copy(&mut self) {
        if let Some(code) = self.shown_code().map(str::to_string) {
            self.copied = copy_to_clipboard(&code);
        }
    }
}

impl Online {
    fn new(conn: Conn, m: Match) -> Self {
        Self { conn, m, flashes: Vec::new(), callout: None }
    }

    pub fn status(&self) -> State {
        self.conn.state()
    }

    pub fn step(&mut self, dt: f64) {
        native::pump(&self.conn, &mut self.m);
        self.m.update(dt);
        native::pump(&self.conn, &mut self.m);
        let now = Instant::now();
        for ev in self.m.drain_opponent_events() {
            match ev {
                GameEvent::LinesCleared { rows } => self.flashes.push((rows, now)),
                GameEvent::Clear(info) => self.callout = Some((info, now)),
                _ => {}
            }
        }
        self.flashes.retain(|(_, t)| now - *t < crate::ui::FLASH_TIME);
    }

    pub fn started(&self) -> bool {
        self.m.game().is_some()
    }

    pub fn game(&self) -> Option<&Game> {
        self.m.game()
    }

    pub fn leave(&mut self) {
        self.m.leave();
        native::pump(&self.conn, &mut self.m);
    }

    pub fn closed(&self) -> Option<String> {
        match self.m.phase() {
            Phase::Closed(r) => Some(r),
            _ => None,
        }
    }
}

pub fn player_name() -> String {
    ["RICELTRIS_NAME", "USER", "USERNAME"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.trim().is_empty()))
        .unwrap_or_else(|| "Player".into())
}

fn copy_to_clipboard(text: &str) -> bool {
    let mut out = std::io::stdout().lock();
    write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes())).and_then(|_| out.flush()).is_ok()
}

fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, &b)| acc | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            s.push(if i <= chunk.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn osc52_payload_is_standard_base64() {
        assert_eq!(super::base64(b"RT1-ab"), "UlQxLWFi");
        assert_eq!(super::base64(b"RT1-a"), "UlQxLWE=");
        assert_eq!(super::base64(b"RT1-"), "UlQxLQ==");
    }
}

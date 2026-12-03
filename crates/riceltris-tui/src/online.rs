use std::collections::BTreeMap;
use std::io::Write;
use std::time::Instant;

use riceltris_core::{ClearInfo, Config, Game, GameEvent};
use riceltris_net::native::{self, Conn, Host, HostOptions, Invite};
use riceltris_net::protocol::{HOST_LINK, LinkId, MAX_CHAT_CHARS, Mode, Passthrough, PlayerId, Room, RoomPhase};

pub const CODE_MAX_CHARS: usize = 1024;
pub const CHOICES: usize = 4;
pub const PORT_ROW: usize = 2;
pub const PUBLIC_ROW: usize = 3;
pub const MODES: [Mode; 5] = [
    Mode::FreeForAll,
    Mode::Teams { count: 2 },
    Mode::Teams { count: 3 },
    Mode::Teams { count: 4 },
    Mode::Knockout { first_to: 1 },
];

pub enum Stage {
    Choose(usize),
    Join,
}

pub struct Lobby {
    pub stage: Stage,
    pub input: String,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Invite,
    Mode,
    FirstTo,
    Passthrough,
    Start,
    Ready,
    Chat,
    Player(PlayerId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typing {
    Chat,
    Answer,
}

pub struct Online {
    pub room: Room,
    host: Option<Host>,
    conns: BTreeMap<LinkId, Conn>,
    next_link: LinkId,
    pub invite: Option<Invite>,
    pub answer: Option<String>,
    pub input: String,
    pub typing: Option<Typing>,
    pub sel: usize,
    pub error: Option<String>,
    pub copied: bool,
    pub flashes: BTreeMap<PlayerId, Vec<(Vec<u8>, Instant)>>,
    pub callouts: BTreeMap<PlayerId, (ClearInfo, Instant)>,
}

impl Lobby {
    pub fn new() -> Self {
        Self { stage: Stage::Choose(0), input: String::new(), error: None }
    }

    pub fn typing(&self) -> bool {
        matches!(self.stage, Stage::Join)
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

    pub fn choose(&mut self, name: &str, config: &Config, seed: u64, passthrough: Passthrough, options: Result<HostOptions, String>) -> Option<Online> {
        let Stage::Choose(sel) = self.stage else { return None };
        self.error = None;
        self.input.clear();
        match sel {
            1 => {
                self.stage = Stage::Join;
                return None;
            }
            0 => {}
            _ => return None,
        }
        let host = match options.and_then(|o| Host::with_options(o).map_err(|e| e.to_string())) {
            Ok(h) => h,
            Err(e) => {
                self.error = Some(e);
                return None;
            }
        };
        Some(Online::new(Room::host(name, config, seed, passthrough), Some(host), BTreeMap::new(), None))
    }

    pub fn submit(&mut self, name: &str, config: &Config) -> Option<Online> {
        let code = self.input.trim().to_string();
        if code.is_empty() {
            return None;
        }
        match native::join(&code) {
            Ok((conn, answer)) => {
                let mut conns = BTreeMap::new();
                conns.insert(HOST_LINK, conn);
                let mut o = Online::new(Room::join(name, config), None, conns, Some(answer.clone()));
                o.copied = copy_to_clipboard(&answer);
                Some(o)
            }
            Err(e) => {
                self.error = Some(e.to_string());
                None
            }
        }
    }
}

impl Online {
    fn new(room: Room, host: Option<Host>, conns: BTreeMap<LinkId, Conn>, answer: Option<String>) -> Self {
        Self {
            room,
            host,
            conns,
            next_link: 1,
            invite: None,
            answer,
            input: String::new(),
            typing: None,
            sel: 0,
            error: None,
            copied: false,
            flashes: BTreeMap::new(),
            callouts: BTreeMap::new(),
        }
    }

    pub fn is_host(&self) -> bool {
        self.room.is_host()
    }

    pub fn port(&self) -> Option<u16> {
        self.host.as_ref().map(|h| h.port())
    }

    pub fn panel(&self) -> bool {
        self.room.closed().is_some() || !self.room.welcomed() || self.room.phase() != RoomPhase::Playing || self.invite.is_some()
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.room.closed().is_some() {
            return rows;
        }
        if self.is_host() {
            let idle = self.room.phase() != RoomPhase::Playing;
            rows.push(Row::Invite);
            if idle {
                rows.push(Row::Mode);
                if matches!(self.room.mode(), Mode::Knockout { .. }) {
                    rows.push(Row::FirstTo);
                }
                rows.push(Row::Passthrough);
                rows.push(Row::Start);
            }
        } else if self.room.welcomed() && self.room.phase() != RoomPhase::Playing {
            rows.push(Row::Ready);
        }
        if self.room.welcomed() {
            rows.push(Row::Chat);
        }
        if self.is_host() {
            rows.extend(self.room.players().iter().filter(|p| p.id != self.room.me().unwrap_or(0)).map(|p| Row::Player(p.id)));
        }
        rows
    }

    pub fn selected(&self) -> Option<Row> {
        let rows = self.rows();
        rows.get(self.sel.min(rows.len().saturating_sub(1))).copied()
    }

    pub fn nav(&mut self, dir: i32) {
        let n = self.rows().len().max(1) as i32;
        self.sel = (self.sel.min(n as usize - 1) as i32 + dir).rem_euclid(n) as usize;
    }

    pub fn adjust(&mut self, dir: i32) {
        let result = match self.selected() {
            Some(Row::Mode) => {
                let mode = self.room.mode();
                let i = MODES
                    .iter()
                    .position(|m| *m == mode || matches!((m, mode), (Mode::Knockout { .. }, Mode::Knockout { .. })))
                    .unwrap_or(0);
                self.room.set_mode(MODES[(i as i32 + dir).rem_euclid(MODES.len() as i32) as usize])
            }
            Some(Row::FirstTo) => match self.room.mode() {
                Mode::Knockout { first_to } => {
                    let n = (first_to as i32 + dir).clamp(1, Mode::MAX_FIRST_TO as i32) as u8;
                    self.room.set_mode(Mode::Knockout { first_to: n })
                }
                _ => Ok(()),
            },
            Some(Row::Passthrough) => {
                let next = match self.room.passthrough() {
                    Passthrough::Full => Passthrough::Zero,
                    Passthrough::Zero => Passthrough::Full,
                };
                self.room.set_passthrough(next)
            }
            Some(Row::Player(id)) => match self.room.mode() {
                Mode::Teams { count } => {
                    let team = self.room.player(id).map_or(0, |p| p.team) as i32;
                    self.room.set_team(id, (team + dir).rem_euclid(count as i32) as u8)
                }
                _ => Ok(()),
            },
            Some(Row::Ready) => {
                self.room.set_ready(!self.room.ready());
                Ok(())
            }
            _ => Ok(()),
        };
        self.error = result.err();
    }

    pub fn activate(&mut self) {
        self.error = None;
        match self.selected() {
            Some(Row::Invite) => self.new_invite(),
            Some(Row::Start) => {
                if let Err(e) = self.room.start() {
                    self.error = Some(e);
                }
            }
            Some(Row::Ready) => self.room.set_ready(!self.room.ready()),
            Some(Row::Chat) => self.begin_chat(),
            Some(Row::Mode | Row::FirstTo | Row::Passthrough | Row::Player(_)) => self.adjust(1),
            None => {}
        }
    }

    pub fn kick_selected(&mut self) {
        if let Some(Row::Player(id)) = self.selected() {
            self.error = self.room.kick(id).err();
        }
    }

    fn new_invite(&mut self) {
        let Some(host) = &mut self.host else { return };
        if let Some(old) = self.invite.take() {
            host.cancel(old.id);
        }
        match host.invite() {
            Ok(inv) => {
                self.copied = copy_to_clipboard(&inv.code);
                self.invite = Some(inv);
                self.input.clear();
                self.typing = Some(Typing::Answer);
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn begin_chat(&mut self) {
        self.room.release_all();
        self.input.clear();
        self.typing = Some(Typing::Chat);
    }

    pub fn type_text(&mut self, text: &str) {
        let limit = match self.typing {
            Some(Typing::Chat) => MAX_CHAT_CHARS,
            Some(Typing::Answer) => CODE_MAX_CHARS,
            None => return,
        };
        let room = limit.saturating_sub(self.input.chars().count());
        self.input.extend(text.chars().filter(|c| !c.is_control()).take(room));
    }

    pub fn cancel_typing(&mut self) {
        if self.typing == Some(Typing::Answer)
            && let (Some(host), Some(inv)) = (&mut self.host, self.invite.take())
        {
            host.cancel(inv.id);
        }
        self.typing = None;
        self.input.clear();
    }

    pub fn submit(&mut self) {
        let text = std::mem::take(&mut self.input);
        match self.typing.take() {
            Some(Typing::Chat) => self.room.chat(&text),
            Some(Typing::Answer) => {
                let (Some(host), Some(inv)) = (&mut self.host, self.invite.as_ref()) else { return };
                match host.accept(inv.id, text.trim()) {
                    Ok(conn) => {
                        let link = self.next_link;
                        self.next_link += 1;
                        self.conns.insert(link, conn);
                        self.room.connect(link);
                        self.invite = None;
                        self.error = None;
                    }
                    Err(e) => {
                        self.error = Some(e.to_string());
                        self.input = text;
                        self.typing = Some(Typing::Answer);
                    }
                }
            }
            None => {}
        }
    }

    pub fn shown_code(&self) -> Option<&str> {
        match (&self.invite, &self.answer) {
            (Some(inv), _) => Some(&inv.code),
            (None, Some(a)) if !self.room.welcomed() => Some(a),
            _ => None,
        }
    }

    pub fn copy(&mut self) {
        if let Some(code) = self.shown_code().map(str::to_string) {
            self.copied = copy_to_clipboard(&code);
        }
    }

    pub fn connecting(&self) -> usize {
        self.conns.values().filter(|c| c.state() == native::State::Connecting).count()
    }

    pub fn step(&mut self, dt: f64) {
        native::pump_room(&mut self.conns, &mut self.room);
        self.room.tick(dt);
        native::pump_room(&mut self.conns, &mut self.room);
        if !self.is_host() && self.conns.is_empty() && self.room.closed().is_none() {
            self.room.disconnect(HOST_LINK, "the connection was closed");
        }
        let now = Instant::now();
        let ids: Vec<PlayerId> = self.room.participants().to_vec();
        for id in ids {
            for ev in self.room.drain_mirror_events(id) {
                match ev {
                    GameEvent::LinesCleared { rows } => self.flashes.entry(id).or_default().push((rows, now)),
                    GameEvent::Clear(info) => {
                        self.callouts.insert(id, (info, now));
                    }
                    _ => {}
                }
            }
        }
        for f in self.flashes.values_mut() {
            f.retain(|(_, t)| now - *t < crate::ui::FLASH_TIME);
        }
        self.room.take_events();
        let n = self.rows().len();
        if n > 0 && self.sel >= n {
            self.sel = n - 1;
        }
    }

    pub fn game(&self) -> Option<&Game> {
        self.room.game()
    }

    pub fn focus(&self) -> Option<PlayerId> {
        let parts = self.room.participants();
        self.room.me().filter(|m| parts.contains(m)).or_else(|| parts.first().copied())
    }

    pub fn duel_opponent(&self) -> Option<PlayerId> {
        let focus = self.focus()?;
        match self.room.participants() {
            [a, b] => Some(if *a == focus { *b } else { *a }),
            _ => None,
        }
    }

    pub fn others(&self) -> Vec<PlayerId> {
        let focus = self.focus();
        self.room.participants().iter().copied().filter(|p| Some(*p) != focus).collect()
    }

    pub fn leave(&mut self) {
        self.room.leave();
        native::pump_room(&mut self.conns, &mut self.room);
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

use std::collections::VecDeque;

use riceltris_core::replay::{Entry, Op};
use riceltris_core::game::{INSTANT_GRAVITY_MS, MAX_ATTACK_PERCENT, MAX_PREVIEWS, NO_GRAVITY_MS};
use riceltris_core::{ActionEvent, Config, Game, GameAction, GameMode, GarbageStyle, Randomizer, maps};
use serde::{Deserialize, Serialize};

mod bracket;
mod duel;
mod room;
#[cfg(test)]
mod tests;

pub use bracket::{Bracket, Pairing};
pub use duel::{Match, Outcome, Phase};
pub use room::{ChatLine, HOST_LINK, HOST_PLAYER, LinkId, Mode, Player, PlayerId, Room, RoomEvent, RoomInfo, RoomPhase};

pub const PROTOCOL_VERSION: u32 = 3;
/// The newest room rules this build plays by: 1 added rooms without hold, with fewer previews and with instant
/// gravity. A build that says nothing is at 0, and can still join any room that doesn't use what it lacks.
pub const RULES_REVISION: u32 = 1;
pub const ATTACK_PERCENT_STEPS: [u32; 9] = [0, 25, 50, 75, 100, 125, 150, 200, 300];
/// Milliseconds for a piece to fall one row, slowest first.
pub const GRAVITY_STEPS: [u32; 9] = [NO_GRAVITY_MS as u32, 2000, 1000, 500, 250, 100, 50, 20, INSTANT_GRAVITY_MS as u32];

pub fn gravity_name(ms: u32) -> String {
    match ms {
        _ if ms as f64 >= NO_GRAVITY_MS => "Off".into(),
        _ if ms as f64 <= INSTANT_GRAVITY_MS => "Instant".into(),
        _ => format!("{}/s", (100_000.0 / ms as f64).round() / 100.0),
    }
}

pub fn gravity_about(ms: u32) -> &'static str {
    match ms {
        _ if ms as f64 >= NO_GRAVITY_MS => "pieces only fall when you drop them",
        _ if ms as f64 <= INSTANT_GRAVITY_MS => "pieces appear on the ground",
        _ => "rows a piece falls in a second",
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomSettings {
    pub randomizer: String,
    pub attack_percent: u32,
    pub garbage: String,
    pub map: String,
    pub gravity_ms: u32,
    pub previews: u32,
    pub hold: bool,
}

impl Default for RoomSettings {
    fn default() -> Self {
        Self::of(&Config::default())
    }
}

impl RoomSettings {
    /// The rules a room starts with when its host plays by `c`.
    pub fn of(c: &Config) -> Self {
        Self {
            randomizer: c.randomizer.id().into(),
            attack_percent: 100,
            garbage: GarbageStyle::Clean.id().into(),
            map: String::new(),
            gravity_ms: finite(c.gravity_ms, INSTANT_GRAVITY_MS, NO_GRAVITY_MS) as u32,
            previews: c.previews.min(MAX_PREVIEWS),
            hold: c.hold,
        }
    }

    /// The `RULES_REVISION` a build needs to play by these rules.
    pub fn revision(&self) -> u32 {
        u32::from(!self.hold || self.previews != MAX_PREVIEWS || self.gravity_ms as f64 <= INSTANT_GRAVITY_MS)
    }

    pub fn validated(mut self) -> Result<Self, String> {
        Randomizer::from_id(&self.randomizer).ok_or_else(|| format!("unknown piece bag {:?}", self.randomizer))?;
        GarbageStyle::from_id(&self.garbage).ok_or_else(|| format!("unknown garbage style {:?}", self.garbage))?;
        if self.attack_percent > MAX_ATTACK_PERCENT {
            return Err(format!("damage can be at most {MAX_ATTACK_PERCENT}%"));
        }
        if self.previews > MAX_PREVIEWS {
            return Err(format!("at most {MAX_PREVIEWS} next pieces can be shown"));
        }
        self.gravity_ms = self.gravity_ms.min(NO_GRAVITY_MS as u32);
        self.map = maps::text(&maps::parse(&self.map)?);
        Ok(self)
    }

    pub fn map_name(&self) -> String {
        maps::preset_name(&self.map).map_or_else(|| "Custom".into(), str::to_string)
    }

    fn parts(&self) -> [String; 7] {
        let bag = Randomizer::from_id(&self.randomizer).map_or("?", |r| r.name());
        let garbage = GarbageStyle::from_id(&self.garbage).map_or("?", |g| g.name());
        [
            bag.into(),
            format!("{}% damage", self.attack_percent),
            format!("{garbage} garbage"),
            format!("map {}", self.map_name()),
            format!("gravity {}", gravity_name(self.gravity_ms)),
            format!("previews {}", self.previews),
            format!("hold {}", if self.hold { "on" } else { "off" }),
        ]
    }

    pub fn summary(&self) -> String {
        self.parts().join(" · ")
    }

    /// Only what these rules change from `old`.
    fn changes(&self, old: &Self) -> String {
        let changed: Vec<String> =
            self.parts().into_iter().zip(old.parts()).filter(|(new, old)| new != old).map(|(new, _)| new).collect();
        // One drawn map and another have the same name.
        if changed.is_empty() { "a new map".into() } else { changed.join(" · ") }
    }
}
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAX_NAME_CHARS: usize = 24;
pub const MAX_PLAYERS: usize = 8;
pub const MAX_CHAT_CHARS: usize = 200;
const MAX_MIRROR_STEPS_PER_UPDATE: u64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Handling {
    pub das_ms: f64,
    pub arr_ms: f64,
    pub sdf: Option<f64>,
}

impl Handling {
    pub fn of(c: &Config) -> Self {
        Self { das_ms: c.das_ms, arr_ms: c.arr_ms, sdf: c.sdf.is_finite().then_some(c.sdf) }
    }

    fn apply(self, c: &mut Config) {
        c.das_ms = finite(self.das_ms, 0.0, 10_000.0);
        c.arr_ms = finite(self.arr_ms, 0.0, 10_000.0);
        c.sdf = self.sdf.map_or(f64::INFINITY, |s| finite(s, 1.0, 1e6));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Passthrough {
    #[default]
    Full,
    Zero,
}

impl Passthrough {
    pub const ALL: [Passthrough; 2] = [Passthrough::Full, Passthrough::Zero];

    pub fn name(self) -> &'static str {
        match self {
            Passthrough::Full => "Full",
            Passthrough::Zero => "Zero",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Passthrough::Full => "attacks that cross in flight both land",
            Passthrough::Zero => "attacks that cross in flight cancel out",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    pub randomizer: String,
    pub gravity_ms: f64,
    pub lock_delay_ms: f64,
    pub lock_reset_limit: u32,
    pub countdown_steps: u32,
    pub countdown_step_ms: f64,
    pub step_ms: f64,
    pub passthrough: Passthrough,
    pub attack_percent: u32,
    pub garbage: String,
    pub map: String,
    #[serde(default = "all_previews")]
    pub previews: u32,
    #[serde(default = "hold_on")]
    pub hold: bool,
}

fn all_previews() -> u32 {
    MAX_PREVIEWS
}

fn hold_on() -> bool {
    true
}

impl Rules {
    pub fn of(c: &Config) -> Self {
        Self {
            randomizer: c.randomizer.id().into(),
            gravity_ms: c.gravity_ms,
            lock_delay_ms: c.lock_delay_ms,
            lock_reset_limit: c.lock_reset_limit,
            countdown_steps: c.countdown_steps,
            countdown_step_ms: c.countdown_step_ms,
            step_ms: c.step_ms,
            passthrough: Passthrough::Full,
            attack_percent: 100,
            garbage: GarbageStyle::Clean.id().into(),
            map: String::new(),
            previews: c.previews,
            hold: c.hold,
        }
    }

    fn adopt(&mut self, s: &RoomSettings) {
        self.randomizer = s.randomizer.clone();
        self.attack_percent = s.attack_percent;
        self.garbage = s.garbage.clone();
        self.map = s.map.clone();
        self.gravity_ms = s.gravity_ms as f64;
        self.previews = s.previews;
        self.hold = s.hold;
    }

    fn config(&self, handling: Handling) -> Result<Config, String> {
        let randomizer =
            Randomizer::from_id(&self.randomizer).ok_or_else(|| format!("unknown randomizer {:?}", self.randomizer))?;
        let mut c = Config {
            mode: GameMode::Versus,
            randomizer,
            gravity_ms: finite(self.gravity_ms, INSTANT_GRAVITY_MS, NO_GRAVITY_MS),
            lock_delay_ms: finite(self.lock_delay_ms, 0.0, 1e9),
            lock_reset_limit: self.lock_reset_limit,
            countdown_steps: self.countdown_steps.min(10),
            countdown_step_ms: finite(self.countdown_step_ms, 0.0, 10_000.0),
            step_ms: finite(self.step_ms, 0.25, 100.0),
            attack_percent: self.attack_percent.min(MAX_ATTACK_PERCENT),
            garbage: GarbageStyle::from_id(&self.garbage).ok_or_else(|| format!("unknown garbage style {:?}", self.garbage))?,
            map: maps::parse(&self.map)?,
            previews: self.previews.min(MAX_PREVIEWS),
            hold: self.hold,
            ..Config::default()
        };
        handling.apply(&mut c);
        Ok(c)
    }
}

fn finite(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { lo }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Hello {
        protocol: u32,
        game: String,
        name: String,
        #[serde(default)]
        rules: u32,
    },
    Welcome {
        you: PlayerId,
    },
    Roster {
        room: RoomInfo,
    },
    Ready {
        ready: bool,
    },
    Start {
        round: u32,
        seed: u64,
        rules: Rules,
        players: Vec<PlayerId>,
        targets: Vec<(PlayerId, PlayerId)>,
    },
    Play {
        round: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<PlayerId>,
        handling: Handling,
    },
    Frame {
        round: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<PlayerId>,
        step: u64,
        ops: Vec<String>,
    },
    Attack {
        round: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<PlayerId>,
        to: PlayerId,
        lines: u32,
        seen: u32,
    },
    Target {
        round: u32,
        player: PlayerId,
        target: PlayerId,
    },
    Chat {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<PlayerId>,
        text: String,
    },
    Notice {
        text: String,
    },
    Ping,
    Bye {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

impl Message {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

struct Mirror {
    game: Game,
    queue: VecDeque<Entry>,
    target: u64,
    handling: Handling,
}

impl Mirror {
    fn new(rules: &Rules, seed: u64, handling: Handling) -> Result<Self, String> {
        Ok(Self { game: Game::new(rules.config(handling)?, seed), queue: VecDeque::new(), target: 0, handling })
    }

    fn feed(&mut self, step: u64, ops: &[String]) -> Result<(), String> {
        let mut parsed = Vec::with_capacity(ops.len());
        for text in ops {
            let entry = text
                .split_once(' ')
                .and_then(|(s, op)| Some(Entry { step: s.parse::<u64>().ok()?, op: Op::from_text(op)? }))
                .filter(|e| e.step >= self.target && !restarts(e.op));
            parsed.push(entry.ok_or_else(|| format!("a malformed move: {text:?}"))?);
        }
        self.queue.extend(parsed);
        self.target = self.target.max(step);
        Ok(())
    }

    fn advance(&mut self) {
        let mut budget = MAX_MIRROR_STEPS_PER_UPDATE;
        loop {
            while let Some(e) = self.queue.front().filter(|e| e.step <= self.game.steps()) {
                e.op.apply(&mut self.game);
                self.queue.pop_front();
            }
            if self.game.steps() >= self.target || budget == 0 {
                break;
            }
            self.game.step_once();
            budget -= 1;
        }
        self.game.take_outgoing();
    }

    fn backlog(&self) -> Vec<String> {
        self.game.log().iter().chain(&self.queue).map(op_line).collect()
    }
}

fn op_line(e: &Entry) -> String {
    format!("{} {}", e.step, e.op.to_text())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Ledger {
    sent: u32,
    received: u32,
    cancelled: u32,
    consumed_to: u32,
}

impl Ledger {
    fn cancel(&mut self, lines: u32, seen: u32) -> u32 {
        let from = self.consumed_to.max(seen);
        let cancel = lines.min(self.sent.saturating_sub(from));
        self.consumed_to = from + cancel;
        self.cancelled += cancel;
        cancel
    }
}

fn restarts(op: Op) -> bool {
    matches!(op, Op::Input(ActionEvent { action: GameAction::Restart, .. }))
}

fn clean_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(MAX_NAME_CHARS).collect::<String>().trim().to_string()
}

pub fn clean_chat(text: &str) -> String {
    let words: Vec<&str> = text.split(|c: char| c.is_control() || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(MAX_CHAT_CHARS).collect::<String>().trim_end().to_string()
}

fn splitmix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

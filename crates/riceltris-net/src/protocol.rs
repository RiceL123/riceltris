use std::collections::VecDeque;

use riceltris_core::replay::{Entry, Op};
use riceltris_core::{ActionEvent, Config, Game, GameAction, GameEvent, GameMode, GameState, Randomizer};
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAX_NAME_CHARS: usize = 24;
const FRAME_INTERVAL_MS: f64 = 16.0;
const MAX_MIRROR_STEPS_PER_UPDATE: u64 = 60_000;
const SILENCE_LIMIT_MS: f64 = 10_000.0;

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
        }
    }

    fn config(&self, handling: Handling) -> Result<Config, String> {
        let randomizer =
            Randomizer::from_id(&self.randomizer).ok_or_else(|| format!("unknown randomizer {:?}", self.randomizer))?;
        let mut c = Config {
            mode: GameMode::Versus,
            randomizer,
            gravity_ms: finite(self.gravity_ms, 1.0, 1e9),
            lock_delay_ms: finite(self.lock_delay_ms, 0.0, 1e9),
            lock_reset_limit: self.lock_reset_limit,
            countdown_steps: self.countdown_steps.min(10),
            countdown_step_ms: finite(self.countdown_step_ms, 0.0, 10_000.0),
            step_ms: finite(self.step_ms, 0.25, 100.0),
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
    Hello { protocol: u32, game: String, name: String },
    Start { round: u32, seed: u64, rules: Rules },
    Play { round: u32, handling: Handling },
    Frame { round: u32, step: u64, ops: Vec<String> },
    Attack { round: u32, lines: u32, seen: u32 },
    Rematch { round: u32 },
    Bye,
}

impl Message {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    Draw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Waiting,
    Playing,
    RoundOver(Outcome),
    Closed(String),
}

struct Mirror {
    game: Game,
    queue: VecDeque<Entry>,
    target: u64,
}

impl Mirror {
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
    }
}

pub struct Match {
    host: bool,
    name: String,
    handling: Handling,
    rules: Rules,
    seed: u64,
    peer: Option<String>,
    round: u32,
    game: Option<Game>,
    mirror: Option<Mirror>,
    sent_ops: usize,
    sent_step: u64,
    outbox: Vec<String>,
    closed: Option<String>,
    want_rematch: bool,
    peer_rematch: u32,
    score: (u32, u32),
    scored: (bool, bool),
    quiet_ms: f64,
    attacks: Ledger,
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

impl Match {
    pub fn host(name: &str, config: &Config, seed: u64, passthrough: Passthrough) -> Self {
        let mut m = Self::new(true, name, config, seed);
        m.rules.passthrough = passthrough;
        m
    }

    pub fn join(name: &str, config: &Config) -> Self {
        Self::new(false, name, config, 0)
    }

    fn new(host: bool, name: &str, config: &Config, seed: u64) -> Self {
        let mut m = Self {
            host,
            name: clean_name(name),
            handling: Handling::of(config),
            rules: Rules::of(config),
            seed,
            peer: None,
            round: 0,
            game: None,
            mirror: None,
            sent_ops: 0,
            sent_step: 0,
            outbox: Vec::new(),
            closed: None,
            want_rematch: false,
            peer_rematch: 0,
            score: (0, 0),
            scored: (false, false),
            quiet_ms: 0.0,
            attacks: Ledger::default(),
        };
        m.send(&Message::Hello { protocol: PROTOCOL_VERSION, game: GAME_VERSION.into(), name: m.name.clone() });
        m
    }

    pub fn passthrough(&self) -> Passthrough {
        self.rules.passthrough
    }

    pub fn is_host(&self) -> bool {
        self.host
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn peer_name(&self) -> Option<&str> {
        self.peer.as_deref()
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn score(&self) -> (u32, u32) {
        self.score
    }

    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }

    pub fn opponent(&self) -> Option<&Game> {
        self.mirror.as_ref().map(|m| &m.game)
    }

    pub fn set_handling(&mut self, config: &Config) {
        self.handling = Handling::of(config);
    }

    pub fn phase(&self) -> Phase {
        if let Some(reason) = &self.closed {
            return Phase::Closed(reason.clone());
        }
        let Some(game) = &self.game else { return Phase::Waiting };
        match game.state() {
            GameState::Countdown | GameState::Playing => Phase::Playing,
            GameState::Finished => Phase::RoundOver(Outcome::Won),
            GameState::TopOut if self.opponent().is_some_and(|o| o.state() == GameState::TopOut) => {
                Phase::RoundOver(Outcome::Draw)
            }
            GameState::TopOut => Phase::RoundOver(Outcome::Lost),
        }
    }

    pub fn rematch_requested(&self) -> (bool, bool) {
        (self.want_rematch, self.round > 0 && self.peer_rematch == self.round)
    }

    pub fn take_outgoing(&mut self) -> Vec<String> {
        std::mem::take(&mut self.outbox)
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        self.game.as_mut().map(|g| g.drain_events().collect()).unwrap_or_default()
    }

    pub fn drain_opponent_events(&mut self) -> Vec<GameEvent> {
        self.mirror.as_mut().map(|m| m.game.drain_events().collect()).unwrap_or_default()
    }

    pub fn push_input(&mut self, ev: ActionEvent) {
        if ev.action == GameAction::Restart || self.closed.is_some() {
            return;
        }
        if let Some(g) = &mut self.game {
            g.push_input(ev);
        }
    }

    pub fn resume_hold(&mut self, action: GameAction, source_id: u8, held_ms: f64) {
        if action == GameAction::Restart || self.closed.is_some() {
            return;
        }
        if let Some(g) = &mut self.game {
            g.resume_hold(action, source_id, held_ms);
        }
    }

    pub fn release_all(&mut self) {
        if let Some(g) = &mut self.game {
            g.release_all();
        }
    }

    pub fn request_rematch(&mut self) {
        if self.closed.is_some() || !matches!(self.phase(), Phase::RoundOver(_)) || self.want_rematch {
            return;
        }
        self.want_rematch = true;
        if !self.host {
            self.send(&Message::Rematch { round: self.round });
        }
        self.maybe_start();
    }

    pub fn leave(&mut self) {
        if self.closed.is_none() {
            self.send(&Message::Bye);
            self.closed = Some("you left the match".into());
        }
    }

    pub fn disconnected(&mut self, reason: &str) {
        if self.closed.is_none() {
            self.closed = Some(reason.into());
        }
    }

    pub fn update(&mut self, dt: f64) {
        if self.closed.is_some() {
            return;
        }
        if self.peer.is_some() {
            self.quiet_ms += dt * 1000.0;
            if self.quiet_ms > SILENCE_LIMIT_MS {
                self.closed = Some("the opponent stopped responding".into());
                return;
            }
        }
        if let Some(g) = &mut self.game {
            g.tick(dt);
        }
        self.settle();
        self.flush();
        self.maybe_start();
    }

    fn settle(&mut self) {
        if let Some(m) = &mut self.mirror {
            m.advance();
            m.game.take_outgoing();
        }
        let opponent_out = self.opponent().is_some_and(|o| o.state() == GameState::TopOut);
        if let Some(g) = &mut self.game
            && opponent_out
            && g.state() == GameState::Playing
        {
            g.declare_win();
        }
        self.tally();
    }

    pub fn receive(&mut self, text: &str) {
        if self.closed.is_some() {
            return;
        }
        self.quiet_ms = 0.0;
        let msg = match serde_json::from_str::<Message>(text) {
            Ok(m) => m,
            Err(e) => return self.fail(format!("unreadable message from the opponent ({e})")),
        };
        if self.peer.is_none() && !matches!(msg, Message::Hello { .. } | Message::Bye) {
            return self.fail("the opponent did not introduce itself".into());
        }
        match msg {
            Message::Hello { protocol, game, name } => {
                if protocol != PROTOCOL_VERSION {
                    return self.fail(format!(
                        "the opponent speaks multiplayer protocol v{protocol}, this build speaks v{PROTOCOL_VERSION}; both players need the same riceltris version"
                    ));
                }
                if game != GAME_VERSION {
                    return self.fail(format!(
                        "the opponent runs riceltris {game}, you run {GAME_VERSION}; both players need the same version"
                    ));
                }
                let name = clean_name(&name);
                self.peer = Some(if name.is_empty() { "Opponent".into() } else { name });
                if self.host && self.round == 0 {
                    self.start_round();
                }
            }
            Message::Start { round, seed, rules } if !self.host && round > self.round => {
                match rules.config(self.handling) {
                    Ok(config) => {
                        self.settle();
                        self.flush();
                        self.rules = rules;
                        self.begin(round, Game::new(config, seed));
                    }
                    Err(e) => self.fail(format!("the host sent rules this build cannot play: {e}")),
                }
            }
            Message::Play { round, handling } if round == self.round => match self.rules.config(handling) {
                Ok(config) => {
                    let seed = self.game.as_ref().map_or(0, |g| g.seed());
                    self.mirror = Some(Mirror { game: Game::new(config, seed), queue: VecDeque::new(), target: 0 });
                }
                Err(e) => self.fail(e),
            },
            Message::Frame { round, step, ops } if round == self.round => {
                let Some(m) = &mut self.mirror else { return };
                for text in ops {
                    let parsed = text.split_once(' ').and_then(|(s, op)| Some((s.parse::<u64>().ok()?, Op::from_text(op)?)));
                    match parsed {
                        Some((s, op)) if s >= m.target && !restarts(op) => m.queue.push_back(Entry { step: s, op }),
                        _ => return self.fail(format!("the opponent sent a malformed move: {text:?}")),
                    }
                }
                m.target = m.target.max(step);
            }
            Message::Attack { round, lines, seen } if round == self.round => {
                self.attacks.received += lines;
                let cancelled = match self.rules.passthrough {
                    Passthrough::Full => 0,
                    Passthrough::Zero => self.attacks.cancel(lines, seen),
                };
                if let Some(g) = &mut self.game {
                    g.receive_garbage((lines - cancelled).min(100));
                }
            }
            Message::Rematch { round } => {
                self.peer_rematch = round;
                self.maybe_start();
            }
            Message::Bye => self.closed = Some("the opponent left the match".into()),
            Message::Start { .. } | Message::Play { .. } | Message::Frame { .. } | Message::Attack { .. } => {}
        }
    }

    fn fail(&mut self, reason: String) {
        self.send(&Message::Bye);
        self.closed = Some(reason);
    }

    fn send(&mut self, msg: &Message) {
        self.outbox.push(msg.to_json());
    }

    fn maybe_start(&mut self) {
        let over = matches!(self.phase(), Phase::RoundOver(_));
        if self.host && over && (self.want_rematch || self.peer_rematch == self.round) {
            self.start_round();
        }
    }

    fn start_round(&mut self) {
        let round = self.round + 1;
        let seed = splitmix(self.seed.wrapping_add(round as u64));
        self.send(&Message::Start { round, seed, rules: self.rules.clone() });
        match self.rules.config(self.handling) {
            Ok(config) => self.begin(round, Game::new(config, seed)),
            Err(e) => self.fail(e),
        }
    }

    fn begin(&mut self, round: u32, game: Game) {
        self.round = round;
        self.game = Some(game);
        self.mirror = None;
        self.sent_ops = 0;
        self.sent_step = 0;
        self.want_rematch = false;
        self.scored = (false, false);
        self.attacks = Ledger::default();
        self.send(&Message::Play { round, handling: self.handling });
    }

    fn flush(&mut self) {
        let Some(g) = &mut self.game else { return };
        let lines = g.take_outgoing();
        let interval = (FRAME_INTERVAL_MS / g.config().step_ms).max(1.0) as u64;
        let log = g.log();
        let fresh = log.len() > self.sent_ops;
        let mut out = Vec::new();
        if lines > 0 {
            out.push(Message::Attack { round: self.round, lines, seen: self.attacks.received });
            self.attacks.sent += lines;
        }
        if fresh || g.steps() >= self.sent_step + interval {
            let ops = log[self.sent_ops..].iter().map(|e| format!("{} {}", e.step, e.op.to_text())).collect();
            out.push(Message::Frame { round: self.round, step: g.steps(), ops });
            self.sent_ops = log.len();
            self.sent_step = g.steps();
        }
        for m in out {
            self.send(&m);
        }
    }

    fn tally(&mut self) {
        let mine = self.game.as_ref().map(|g| g.state());
        let theirs = self.opponent().map(|g| g.state());
        if mine == Some(GameState::Finished) && !self.scored.0 {
            self.scored.0 = true;
            self.score.0 += 1;
        }
        if theirs == Some(GameState::Finished) && !self.scored.1 {
            self.scored.1 = true;
            self.score.1 += 1;
        }
    }
}

fn restarts(op: Op) -> bool {
    matches!(op, Op::Input(ActionEvent { action: GameAction::Restart, .. }))
}

fn clean_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(MAX_NAME_CHARS).collect::<String>().trim().to_string()
}

fn splitmix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use riceltris_core::WIDTH;
    use riceltris_core::board::cell;
    use riceltris_core::piece::ActivePiece;
    use riceltris_core::rng::Rng;

    fn pump(a: &mut Match, b: &mut Match) {
        for m in a.take_outgoing() {
            b.receive(&m);
        }
        for m in b.take_outgoing() {
            a.receive(&m);
        }
    }

    fn connected() -> (Match, Match) {
        let cfg = Config { das_ms: 90.0, ..Config::default() };
        let mut host = Match::host("Alice", &cfg, 42, Passthrough::Full);
        let joiner_cfg = Config { das_ms: 133.0, arr_ms: 7.0, sdf: 20.0, ..Config::default() };
        let mut join = Match::join("Bob\n", &joiner_cfg);
        pump(&mut host, &mut join);
        pump(&mut host, &mut join);
        (host, join)
    }

    fn random_inputs(m: &mut Match, r: &mut Rng) {
        for _ in 0..r.below(2) {
            let action = GameAction::from_u8(r.below(9) as u8).unwrap();
            m.push_input(ActionEvent { action, pressed: r.below(2) == 0, source_id: r.below(2) as u8 });
        }
    }

    fn greedy_place(m: &mut Match) {
        let Some(g) = m.game.as_mut() else { return };
        if g.state() != GameState::Playing {
            return;
        }
        let mut kinds = vec![g.active().kind];
        kinds.extend(g.held_piece().or_else(|| g.preview(1).first().copied()));
        let mut best: Option<(f64, ActivePiece)> = None;
        for kind in kinds {
            for rot in 0..4 {
                for x in -2..WIDTH as i32 + 2 {
                    let start = ActivePiece { kind, rot, x, ..ActivePiece::spawn(kind) };
                    if !start.fits(g.board()) {
                        continue;
                    }
                    let target = start.dropped(g.board());
                    let mut trial = g.clone();
                    if !trial.place_piece(target, false) {
                        continue;
                    }
                    let score = evaluate(&trial, g.stats().attack);
                    if best.is_none_or(|(b, _)| score > b) {
                        best = Some((score, target));
                    }
                }
            }
        }
        if let Some((_, target)) = best {
            g.place_piece(target, false);
        }
    }

    fn evaluate(g: &Game, attack_before: u32) -> f64 {
        let cells = g.board_bytes();
        let filled = |x: usize, y: usize| cells[y * WIDTH + x] & !(cell::GHOST_FLAG | cell::ACTIVE_FLAG) != 0
            && cells[y * WIDTH + x] & (cell::GHOST_FLAG | cell::ACTIVE_FLAG) == 0;
        let rows = cells.len() / WIDTH;
        let (mut holes, mut heights) = (0, [0usize; WIDTH]);
        for (x, h) in heights.iter_mut().enumerate() {
            let top = (0..rows).find(|&y| filled(x, y)).unwrap_or(rows);
            *h = rows - top;
            holes += (top..rows).filter(|&y| !filled(x, y)).count();
        }
        let bump: usize = heights.windows(2).map(|w| w[0].abs_diff(w[1])).sum();
        let well = heights[WIDTH - 1];
        (g.stats().attack - attack_before) as f64 * 40.0
            - holes as f64 * 9.0
            - bump as f64 * 1.5
            - heights[..WIDTH - 1].iter().sum::<usize>() as f64 * 0.3
            - well as f64 * 4.0
            - if g.state() == GameState::TopOut { 1e6 } else { 0.0 }
    }

    fn assert_mirrors(a: &Match, b: &Match) {
        let (ga, mb) = (a.game().unwrap(), b.opponent().unwrap());
        assert_eq!(ga.steps(), mb.steps());
        assert_eq!(ga.board_bytes(), mb.board_bytes());
        assert_eq!(ga.state(), mb.state());
        assert_eq!(ga.stats().pieces, mb.stats().pieces);
        assert_eq!(ga.stats().attack, mb.stats().attack);
        assert_eq!(ga.pending_garbage(), mb.pending_garbage());
        assert_eq!(ga.held_piece(), mb.held_piece());
    }

    fn play(host: &mut Match, join: &mut Match, seed: u64) -> (u32, u32) {
        let mut r = Rng::new(seed);
        let (mut sent_h, mut sent_j) = (0, 0);
        for frame in 0..200_000 {
            let lag = r.below(5) == 0;
            if frame % 12 == 0 {
                greedy_place(host);
            }
            if frame % 9 == 0 {
                greedy_place(join);
            }
            random_inputs(host, &mut r);
            random_inputs(join, &mut r);
            host.update(0.016 + r.below(4) as f64 / 1000.0);
            join.update(0.016);
            let (to_j, to_h) = (host.take_outgoing(), join.take_outgoing());
            sent_h += to_j.iter().filter(|m| m.contains("\"attack\"")).count() as u32;
            sent_j += to_h.iter().filter(|m| m.contains("\"attack\"")).count() as u32;
            if !lag || frame % 3 == 0 {
                to_j.iter().for_each(|m| join.receive(m));
                to_h.iter().for_each(|m| host.receive(m));
            } else {
                host.outbox.splice(0..0, to_j);
                join.outbox.splice(0..0, to_h);
            }
            if matches!(host.phase(), Phase::RoundOver(_)) && matches!(join.phase(), Phase::RoundOver(_)) {
                break;
            }
        }
        for _ in 0..3 {
            host.update(0.0);
            join.update(0.0);
            pump(host, join);
        }
        (sent_h, sent_j)
    }

    #[test]
    fn mirrors_follow_real_games_through_a_round() {
        let (mut host, mut join) = connected();
        assert_eq!(host.peer_name(), Some("Bob"));
        assert_eq!(join.peer_name(), Some("Alice"));
        assert_eq!(host.phase(), Phase::Playing);
        assert_eq!(join.phase(), Phase::Playing);
        assert_eq!(join.game().unwrap().config().das_ms, 133.0);
        assert_eq!(host.opponent().unwrap().config().das_ms, 133.0);
        assert_eq!(join.opponent().unwrap().config().das_ms, 90.0);
        let (attacks_h, attacks_j) = play(&mut host, &mut join, 7);
        assert!(attacks_h > 0 && attacks_j > 0, "attacks sent: {attacks_h} / {attacks_j}");
        let got_garbage = |m: &Match| m.game().unwrap().log().iter().any(|e| matches!(e.op, Op::Garbage(n) if n > 0));
        assert!(got_garbage(&host) && got_garbage(&join));
        assert_mirrors(&host, &join);
        assert_mirrors(&join, &host);
        let (hp, jp) = (host.phase(), join.phase());
        assert!(matches!(hp, Phase::RoundOver(_)), "{hp:?}");
        let outcomes = (hp, jp);
        assert!(
            matches!(
                outcomes,
                (Phase::RoundOver(Outcome::Won), Phase::RoundOver(Outcome::Lost))
                    | (Phase::RoundOver(Outcome::Lost), Phase::RoundOver(Outcome::Won))
                    | (Phase::RoundOver(Outcome::Draw), Phase::RoundOver(Outcome::Draw))
            ),
            "{outcomes:?}"
        );
        assert_eq!(host.score(), (join.score().1, join.score().0));
    }

    #[test]
    fn rematch_starts_a_fresh_round_on_both_sides() {
        let (mut host, mut join) = connected();
        play(&mut host, &mut join, 11);
        let first_seed = host.game().unwrap().seed();
        join.request_rematch();
        assert_eq!(join.rematch_requested(), (true, false));
        pump(&mut host, &mut join);
        host.update(0.0);
        pump(&mut host, &mut join);
        pump(&mut host, &mut join);
        assert_eq!((host.round(), join.round()), (2, 2));
        assert_eq!(host.phase(), Phase::Playing);
        assert_eq!(join.phase(), Phase::Playing);
        assert_ne!(host.game().unwrap().seed(), first_seed);
        assert_eq!(host.game().unwrap().seed(), join.game().unwrap().seed());
        play(&mut host, &mut join, 12);
        assert_mirrors(&host, &join);
        assert_mirrors(&join, &host);
    }

    fn connected_with(passthrough: Passthrough) -> (Match, Match) {
        let mut host = Match::host("A", &Config::default(), 3, passthrough);
        let mut join = Match::join("B", &Config::default());
        pump(&mut host, &mut join);
        pump(&mut host, &mut join);
        assert_eq!(join.passthrough(), passthrough);
        (host, join)
    }

    fn attack(m: &mut Match, lines: u32) -> String {
        let msg = Message::Attack { round: m.round, lines, seen: m.attacks.received }.to_json();
        m.attacks.sent += lines;
        msg
    }

    fn incoming(m: &Match) -> u32 {
        m.game().unwrap().log().iter().map(|e| if let Op::Garbage(n) = e.op { n } else { 0 }).sum()
    }

    #[test]
    fn simultaneous_attacks_follow_the_passthrough_setting() {
        for (mode, to_host, to_join) in [(Passthrough::Full, 3, 5), (Passthrough::Zero, 0, 2)] {
            let (mut host, mut join) = connected_with(mode);
            let from_host = attack(&mut host, 5);
            let from_join = attack(&mut join, 3);
            host.receive(&from_join);
            join.receive(&from_host);
            assert_eq!((incoming(&host), incoming(&join)), (to_host, to_join), "{mode:?}");
            let later = attack(&mut join, 4);
            host.receive(&later);
            assert_eq!(incoming(&host), to_host + 4, "{mode:?}: a seen attack is never cancelled");
        }
    }

    #[test]
    fn zero_passthrough_agrees_under_random_latency() {
        for seed in 0..200 {
            let (mut a, mut b) = connected_with(Passthrough::Zero);
            let mut r = Rng::new(seed);
            let (mut to_a, mut to_b): (VecDeque<String>, VecDeque<String>) = (VecDeque::new(), VecDeque::new());
            for _ in 0..60 {
                match r.below(6) {
                    0 => to_b.push_back(attack(&mut a, 1 + r.below(4))),
                    1 => to_a.push_back(attack(&mut b, 1 + r.below(4))),
                    2 => to_a.pop_front().into_iter().for_each(|m| a.receive(&m)),
                    3 => to_b.pop_front().into_iter().for_each(|m| b.receive(&m)),
                    _ => {}
                }
            }
            to_a.drain(..).for_each(|m| a.receive(&m));
            to_b.drain(..).for_each(|m| b.receive(&m));
            assert_eq!(a.attacks.cancelled, b.attacks.cancelled, "seed {seed}");
            assert_eq!(incoming(&b), a.attacks.sent - b.attacks.cancelled, "seed {seed}");
            assert_eq!(incoming(&a), b.attacks.sent - a.attacks.cancelled, "seed {seed}");
        }
    }

    #[test]
    fn mismatched_versions_are_rejected() {
        let mut host = Match::host("A", &Config::default(), 1, Passthrough::Full);
        host.take_outgoing();
        let hello = Message::Hello { protocol: PROTOCOL_VERSION + 1, game: GAME_VERSION.into(), name: "B".into() };
        host.receive(&hello.to_json());
        let Phase::Closed(reason) = host.phase() else { panic!("{:?}", host.phase()) };
        assert!(reason.contains(&format!("v{}", PROTOCOL_VERSION + 1)), "{reason}");
        assert!(host.game().is_none());
        assert_eq!(host.take_outgoing(), vec![Message::Bye.to_json()]);

        let mut join = Match::join("B", &Config::default());
        join.receive(&Message::Hello { protocol: PROTOCOL_VERSION, game: "0.0.0".into(), name: "A".into() }.to_json());
        assert!(matches!(join.phase(), Phase::Closed(r) if r.contains("0.0.0")));
    }

    #[test]
    fn restart_and_garbage_messages_cannot_break_sync() {
        let (mut host, mut join) = connected();
        host.push_input(ActionEvent { action: GameAction::Restart, pressed: true, source_id: 0 });
        assert!(host.game().unwrap().log().is_empty());
        join.receive("{\"type\":\"frame\",\"round\":1,\"step\":5,\"ops\":[\"1 nonsense\"]}");
        assert!(matches!(join.phase(), Phase::Closed(_)));
        host.receive("not json");
        assert!(matches!(host.phase(), Phase::Closed(r) if r.contains("unreadable")));
    }

    #[test]
    fn leaving_and_disconnects_close_the_match() {
        let (mut host, mut join) = connected();
        join.leave();
        pump(&mut host, &mut join);
        assert_eq!(host.phase(), Phase::Closed("the opponent left the match".into()));
        let (mut host, _) = connected();
        host.disconnected("connection lost");
        assert_eq!(host.phase(), Phase::Closed("connection lost".into()));
        let (mut host, mut join) = connected();
        for _ in 0..700 {
            host.update(0.016);
            join.update(0.016);
            for m in host.take_outgoing() {
                join.receive(&m);
            }
        }
        assert_eq!(join.phase(), Phase::Playing);
        assert_eq!(host.phase(), Phase::Closed("the opponent stopped responding".into()));
    }
}

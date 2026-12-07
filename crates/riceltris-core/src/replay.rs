use crate::game::{Config, Game, GameMode, GameState, GarbageStyle};
use crate::maps;
use crate::input::{ActionEvent, GameAction};
use crate::piece::{ActivePiece, PieceKind};
use crate::rng::Randomizer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Input(ActionEvent),
    ResumeHold { action: GameAction, source_id: u8, held_ms: f64 },
    ReleaseAll,
    Garbage(u32),
    DeclareWin,
    Place { piece: ActivePiece, spun: bool },
    Paint { x: u8, y: u8, value: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub step: u64,
    pub op: Op,
}

impl Op {
    pub fn to_text(&self) -> String {
        op_text(self)
    }

    pub fn from_text(text: &str) -> Option<Op> {
        let mut w = text.split_whitespace();
        let op = parse_op(&mut w)?;
        w.next().is_none().then_some(op)
    }

    pub fn apply(self, g: &mut Game) {
        match self {
            Op::Input(ev) => g.push_input(ev),
            Op::ResumeHold { action, source_id, held_ms } => g.resume_hold(action, source_id, held_ms),
            Op::ReleaseAll => g.release_all(),
            Op::Garbage(n) => g.receive_garbage(n),
            Op::DeclareWin => g.declare_win(),
            Op::Place { piece, spun } => {
                g.place_piece(piece, spun);
            }
            Op::Paint { x, y, value } => {
                g.paint(x, y, value);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    pub seed: u64,
    pub config: Config,
    pub player: Vec<Entry>,
    pub player_steps: u64,
    pub opponent: Option<(Vec<Entry>, u64)>,
    pub meta: Vec<(String, String)>,
}

const MAGIC: &str = "riceltris-replay 1";
const MAX_STEPS_PER_ADVANCE: u32 = 200_000;

enum Section {
    Header,
    Player,
    Opponent,
}

pub fn fmt_time(ms: f64) -> String {
    let ms = ms.max(0.0) as u64;
    format!("{}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

pub fn result_text(game: &Game) -> String {
    let s = game.stats();
    let base = match (game.config().mode, game.state()) {
        (GameMode::Versus, GameState::Finished) => "won".to_string(),
        (GameMode::Versus, _) => "lost".to_string(),
        (GameMode::Zen, _) => format!("{} lines", s.lines),
        (GameMode::Blitz { .. }, _) => format!("{} points", s.score),
        (_, GameState::Finished) => fmt_time(s.elapsed_ms),
        (_, _) => "topped out".to_string(),
    };
    format!("{base} · {} pieces · {:.2} PPS", s.pieces, s.pps())
}

impl Replay {
    pub fn record(game: &Game, opponent: Option<&Game>) -> Self {
        Self {
            seed: game.seed(),
            config: game.config().clone(),
            player: game.log().to_vec(),
            player_steps: game.steps(),
            opponent: opponent.map(|o| (o.log().to_vec(), o.steps())),
            meta: Vec::new(),
        }
    }

    pub fn meta(&self, key: &str) -> Option<&str> {
        self.meta.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn set_meta(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into().replace(['\n', '\r'], " ");
        match self.meta.iter_mut().find(|(k, _)| k == key) {
            Some(e) => e.1 = value,
            None => self.meta.push((key.into(), value)),
        }
    }

    pub fn duration_ms(&self) -> f64 {
        let steps = self.opponent.as_ref().map_or(self.player_steps, |o| o.1.max(self.player_steps));
        steps as f64 * self.config.step_ms
    }

    pub fn to_text(&self) -> String {
        let c = &self.config;
        let mut s = String::new();
        let mut line = |l: String| {
            s.push_str(&l);
            s.push('\n');
        };
        line(MAGIC.into());
        line(format!("seed {}", self.seed));
        line(format!(
            "mode {}",
            match c.mode {
                GameMode::Zen => "zen".into(),
                GameMode::Sprint { lines } => format!("sprint {lines}"),
                GameMode::Cheese { rows } => format!("cheese {rows}"),
                GameMode::Versus => "versus".into(),
                GameMode::Blitz { secs } => format!("blitz {secs}"),
            }
        ));
        line(format!("randomizer {}", c.randomizer.id()));
        if c.attack_percent != 100 {
            line(format!("attack_percent {}", c.attack_percent));
        }
        if c.garbage != GarbageStyle::Clean {
            line(format!("garbage {}", c.garbage.id()));
        }
        if !c.map.is_empty() {
            line(format!("map {}", maps::text(&c.map)));
        }
        for (k, v) in [
            ("gravity_ms", c.gravity_ms),
            ("das_ms", c.das_ms),
            ("arr_ms", c.arr_ms),
            ("sdf", c.sdf),
            ("lock_delay_ms", c.lock_delay_ms),
            ("lock_reset_limit", c.lock_reset_limit as f64),
            ("countdown_steps", c.countdown_steps as f64),
            ("countdown_step_ms", c.countdown_step_ms),
            ("step_ms", c.step_ms),
        ] {
            line(format!("{k} {v}"));
        }
        for (k, v) in &self.meta {
            line(format!("meta {k} {v}"));
        }
        let mut track = |name: &str, entries: &[Entry], steps: u64| {
            s.push_str(&format!("{name} {steps}\n"));
            for e in entries {
                s.push_str(&format!("{} {}\n", e.step, op_text(&e.op)));
            }
        };
        track("player", &self.player, self.player_steps);
        if let Some((o, steps)) = &self.opponent {
            track("opponent", o, *steps);
        }
        s.push_str("end\n");
        s
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate();
        match lines.next() {
            Some((_, l)) if l == MAGIC => {}
            _ => return Err("not a riceltris replay".into()),
        }
        let mut r = Replay {
            seed: 1,
            config: Config::default(),
            player: Vec::new(),
            player_steps: 0,
            opponent: None,
            meta: Vec::new(),
        };
        let mut section = Section::Header;
        let mut ended = false;
        for (n, l) in lines {
            let err = |m: &str| format!("line {}: {m}: {l}", n + 1);
            let mut w = l.split_whitespace();
            let head = w.next().unwrap_or_default();
            let num = |v: Option<&str>| v.and_then(|v| v.parse::<f64>().ok()).ok_or_else(|| err("bad number"));
            match head {
                "end" => {
                    ended = true;
                    break;
                }
                "player" => {
                    section = Section::Player;
                    r.player_steps = num(w.next())? as u64;
                }
                "opponent" => {
                    section = Section::Opponent;
                    r.opponent = Some((Vec::new(), num(w.next())? as u64));
                }
                _ if !matches!(section, Section::Header) => {
                    let step = head.parse::<u64>().map_err(|_| err("bad step"))?;
                    let op = parse_op(&mut w).ok_or_else(|| err("bad entry"))?;
                    let track = match (&section, &mut r.opponent) {
                        (Section::Opponent, Some((ops, _))) => ops,
                        _ => &mut r.player,
                    };
                    track.push(Entry { step, op });
                }
                "seed" => r.seed = w.next().and_then(|v| v.parse().ok()).ok_or_else(|| err("bad seed"))?,
                "mode" => {
                    let kind = w.next().unwrap_or_default();
                    let arg = w.next().and_then(|v| v.parse::<u32>().ok());
                    r.config.mode = match (kind, arg) {
                        ("zen", _) => GameMode::Zen,
                        ("versus", _) => GameMode::Versus,
                        ("sprint", Some(lines)) => GameMode::Sprint { lines },
                        ("cheese", Some(rows)) => GameMode::Cheese { rows },
                        ("blitz", Some(secs)) => GameMode::Blitz { secs },
                        _ => return Err(err("unknown mode")),
                    };
                }
                "randomizer" => {
                    r.config.randomizer =
                        w.next().and_then(Randomizer::from_id).ok_or_else(|| err("unknown randomizer"))?
                }
                "meta" => {
                    let rest = l["meta".len()..].trim_start();
                    let (k, v) = rest.split_once(' ').unwrap_or((rest, ""));
                    r.meta.push((k.to_string(), v.to_string()));
                }
                "gravity_ms" => r.config.gravity_ms = num(w.next())?,
                "das_ms" => r.config.das_ms = num(w.next())?,
                "arr_ms" => r.config.arr_ms = num(w.next())?,
                "sdf" => r.config.sdf = num(w.next())?,
                "lock_delay_ms" => r.config.lock_delay_ms = num(w.next())?,
                "lock_reset_limit" => r.config.lock_reset_limit = num(w.next())? as u32,
                "countdown_steps" => r.config.countdown_steps = num(w.next())? as u32,
                "countdown_step_ms" => r.config.countdown_step_ms = num(w.next())?,
                "step_ms" => r.config.step_ms = num(w.next())?,
                "attack_percent" => r.config.attack_percent = num(w.next())? as u32,
                "garbage" => {
                    r.config.garbage =
                        w.next().and_then(GarbageStyle::from_id).ok_or_else(|| err("unknown garbage style"))?
                }
                "map" => r.config.map = maps::parse(w.next().unwrap_or_default()).map_err(|e| err(&e))?,
                _ => {}
            }
        }
        if !ended {
            return Err("replay is truncated".into());
        }
        if r.config.step_ms.is_nan() || r.config.step_ms <= 0.0 {
            return Err("bad step_ms".into());
        }
        Ok(r)
    }
}

fn op_text(op: &Op) -> String {
    match *op {
        Op::Input(e) => format!("i {} {} {}", e.action as u8, e.pressed as u8, e.source_id),
        Op::ResumeHold { action, source_id, held_ms } => format!("h {} {source_id} {held_ms}", action as u8),
        Op::ReleaseAll => "r".into(),
        Op::Garbage(n) => format!("g {n}"),
        Op::DeclareWin => "w".into(),
        Op::Place { piece, spun } => {
            format!("p {} {} {} {} {}", piece.kind as u8, piece.rot, piece.x, piece.y, spun as u8)
        }
        Op::Paint { x, y, value } => format!("d {x} {y} {value}"),
    }
}

fn parse_op<'a>(w: &mut impl Iterator<Item = &'a str>) -> Option<Op> {
    let tag = w.next()?;
    let mut n = || w.next()?.parse::<f64>().ok();
    let action = |v: f64| GameAction::from_u8(v as u8);
    Some(match tag {
        "i" => {
            let (a, p, src) = (n()?, n()?, n()?);
            Op::Input(ActionEvent { action: action(a)?, pressed: p != 0.0, source_id: src as u8 })
        }
        "h" => {
            let (a, src, ms) = (n()?, n()?, n()?);
            Op::ResumeHold { action: action(a)?, source_id: src as u8, held_ms: ms }
        }
        "r" => Op::ReleaseAll,
        "g" => Op::Garbage(n()? as u32),
        "w" => Op::DeclareWin,
        "p" => {
            let (k, rot, x, y, spun) = (n()?, n()?, n()?, n()?, n()?);
            let piece = ActivePiece { kind: PieceKind::from_u8(k as u8)?, rot: rot as u8, x: x as i32, y: y as i32 };
            Op::Place { piece, spun: spun != 0.0 }
        }
        "d" => {
            let (x, y, v) = (n()?, n()?, n()?);
            Op::Paint { x: x as u8, y: y as u8, value: v as u8 }
        }
        _ => return None,
    })
}

pub struct Playback {
    pub replay: Replay,
    pub game: Game,
    pub opponent: Option<Game>,
    next: usize,
    next_opp: usize,
    acc_ms: f64,
    pub speed: f64,
    pub paused: bool,
}

impl Playback {
    pub fn new(replay: Replay) -> Self {
        let game = Game::new(replay.config.clone(), replay.seed);
        let opponent = replay.opponent.as_ref().map(|_| Game::new(replay.config.clone(), replay.seed));
        Self { replay, game, opponent, next: 0, next_opp: 0, acc_ms: 0.0, speed: 1.0, paused: false }
    }

    pub fn position_ms(&self) -> f64 {
        self.game.steps().max(self.opponent.as_ref().map_or(0, |o| o.steps())) as f64 * self.replay.config.step_ms
    }

    pub fn finished(&self) -> bool {
        self.position_ms() >= self.replay.duration_ms()
    }

    pub fn advance(&mut self, dt_secs: f64) {
        if self.paused {
            return;
        }
        self.acc_ms += dt_secs * 1000.0 * self.speed;
        let step = self.replay.config.step_ms;
        let mut steps = 0;
        while self.acc_ms >= step && !self.finished() && steps < MAX_STEPS_PER_ADVANCE {
            self.acc_ms -= step;
            self.step();
            steps += 1;
        }
        if self.finished() {
            self.acc_ms = 0.0;
            self.flush_final();
        }
    }

    fn step(&mut self) {
        let end = self.replay.player_steps;
        if self.game.steps() < end {
            run_ops(&mut self.game, &self.replay.player, &mut self.next);
            self.game.step_once();
        }
        if let (Some(opp), Some((ops, end))) = (&mut self.opponent, &self.replay.opponent)
            && opp.steps() < *end
        {
            run_ops(opp, ops, &mut self.next_opp);
            opp.step_once();
        }
    }

    fn flush_final(&mut self) {
        run_ops(&mut self.game, &self.replay.player, &mut self.next);
        if let (Some(opp), Some((ops, _))) = (&mut self.opponent, &self.replay.opponent) {
            run_ops(opp, ops, &mut self.next_opp);
        }
    }

    pub fn seek(&mut self, ms: f64) {
        let target = ms.clamp(0.0, self.replay.duration_ms());
        if target < self.position_ms() {
            let (speed, paused) = (self.speed, self.paused);
            *self = Playback::new(self.replay.clone());
            self.speed = speed;
            self.paused = paused;
        }
        let step = self.replay.config.step_ms;
        while self.position_ms() + step / 2.0 < target && !self.finished() {
            self.step();
        }
        if self.finished() {
            self.flush_final();
        }
        self.acc_ms = 0.0;
        self.game.drain_events().for_each(drop);
        if let Some(o) = &mut self.opponent {
            o.drain_events().for_each(drop);
        }
    }
}

fn run_ops(g: &mut Game, ops: &[Entry], next: &mut usize) {
    while let Some(e) = ops.get(*next) {
        if e.step > g.steps() {
            break;
        }
        e.op.apply(g);
        *next += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn random_session(cfg: Config, seed: u64, frames: usize) -> Game {
        let mut g = Game::new(cfg, seed);
        let mut r = Rng::new(seed ^ 77);
        for _ in 0..frames {
            g.tick(0.001 + r.below(40) as f64 / 1000.0 + 0.0003);
            for _ in 0..r.below(3) {
                let action = GameAction::from_u8(r.below(8) as u8).unwrap();
                g.push_input(ActionEvent { action, pressed: r.below(2) == 0, source_id: r.below(3) as u8 });
            }
            if r.below(600) == 0 {
                g.receive_garbage(1 + r.below(2));
            }
            if r.below(200) == 0 {
                g.release_all();
            }
            if r.below(150) == 0 {
                g.resume_hold(GameAction::MoveLeft, 9, r.below(300) as f64);
            }
        }
        g
    }

    fn same(a: &Game, b: &Game) {
        assert_eq!(a.board_bytes(), b.board_bytes());
        assert_eq!(a.state(), b.state());
        assert_eq!(a.stats().pieces, b.stats().pieces);
        assert_eq!(a.stats().lines, b.stats().lines);
        assert_eq!(a.stats().attack, b.stats().attack);
        assert_eq!(a.stats().inputs, b.stats().inputs);
        assert_eq!(a.stats().elapsed_ms, b.stats().elapsed_ms);
        assert_eq!(a.held_piece(), b.held_piece());
        assert_eq!(a.steps(), b.steps());
    }

    #[test]
    fn replays_reproduce_random_sessions() {
        let modes = [GameMode::Zen, GameMode::SPRINT_40, GameMode::Cheese { rows: 100 }, GameMode::Versus, GameMode::BLITZ_2MIN];
        for (i, mode) in modes.into_iter().enumerate() {
            for randomizer in Randomizer::ALL {
                let cfg = Config { mode, randomizer, das_ms: 80.0 + i as f64, arr_ms: (i % 2) as f64 * 10.0, sdf: if i == 2 { 20.0 } else { f64::INFINITY }, ..Config::default() };
                let live = random_session(cfg, 1000 + i as u64, 3000);
                assert!(live.stats().pieces > 5, "session too short to mean anything: {}", live.stats().pieces);
                let rep = Replay::from_text(&Replay::record(&live, None).to_text()).unwrap();
                let mut pb = Playback::new(rep);
                pb.speed = 7.3;
                while !pb.finished() {
                    pb.advance(0.0123);
                }
                same(&live, &pb.game);
            }
        }
    }

    #[test]
    fn versus_replay_includes_the_opponent() {
        let cfg = Config { mode: GameMode::Versus, ..Config::default() };
        let mut you = Game::new(cfg.clone(), 5);
        let mut bot = Game::new(cfg, 5);
        let mut r = Rng::new(3);
        for _ in 0..4000 {
            you.tick(0.004);
            bot.tick(0.004);
            if r.below(4) == 0 {
                let action = GameAction::from_u8(r.below(8) as u8).unwrap();
                you.push_input(ActionEvent { action, pressed: r.below(2) == 0, source_id: 0 });
            }
            if r.below(30) == 0 && bot.state() == GameState::Playing {
                let mut p = *bot.active();
                while p.shifted(0, 1).fits(bot.board()) {
                    p = p.shifted(0, 1);
                }
                bot.place_piece(p, false);
            }
            let (a, b) = (you.take_outgoing(), bot.take_outgoing());
            bot.receive_garbage(a);
            you.receive_garbage(b);
        }
        let rep = Replay::from_text(&Replay::record(&you, Some(&bot)).to_text()).unwrap();
        let mut pb = Playback::new(rep);
        pb.advance(1e6);
        same(&you, &pb.game);
        same(&bot, pb.opponent.as_ref().unwrap());
    }

    #[test]
    fn seeking_back_and_forth_lands_on_the_same_state() {
        let live = random_session(Config { mode: GameMode::Zen, ..Config::default() }, 9, 2000);
        let rep = Replay::record(&live, None);
        let mut pb = Playback::new(rep.clone());
        pb.seek(rep.duration_ms() / 2.0);
        let mid = pb.game.board_bytes();
        pb.seek(rep.duration_ms());
        same(&live, &pb.game);
        pb.seek(rep.duration_ms() / 2.0);
        assert_eq!(pb.game.board_bytes(), mid);
    }

    #[test]
    fn text_round_trip_and_errors() {
        let live = random_session(Config::default(), 4, 500);
        let mut rep = Replay::record(&live, None);
        rep.set_meta("result", "0:41.250 sprint");
        let text = rep.to_text();
        let back = Replay::from_text(&text).unwrap();
        assert_eq!(back, rep);
        assert_eq!(back.meta("result"), Some("0:41.250 sprint"));
        assert!(Replay::from_text("hello").is_err());
        assert!(Replay::from_text(&text[..text.len() - 5]).is_err(), "truncated");
    }
}

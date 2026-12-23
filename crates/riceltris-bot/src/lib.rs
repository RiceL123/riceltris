use std::convert::Infallible;
use std::sync::Arc;
use std::sync::mpsc;

use cold_clear_2::data::{Board as CcBoard, Piece, Placement, Rotation, Spin};
use cold_clear_2::tbp::{BotMessage, FrontendMessage, Randomizer, Start};
use enumset::EnumSet;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use riceltris_core::board::{TOTAL_HEIGHT, cell};
use riceltris_core::piece::ActivePiece;
use riceltris_core::{Game, GameEvent, GameState, PieceKind, WIDTH};

pub use cold_clear_2::{BotConfig, MAX_NODES_PER_MOVE};

const PREVIEW_PIECES: usize = 5;
const BAG_SIZE: usize = PieceKind::ALL.len();
const MIN_PPS: f64 = 0.1;
const MAX_BANKED_PLACEMENTS: f64 = 2.0;

fn flip_row(y: usize) -> usize {
    TOTAL_HEIGHT - 1 - y
}

fn to_cc(k: PieceKind) -> Piece {
    match k {
        PieceKind::I => Piece::I,
        PieceKind::J => Piece::J,
        PieceKind::L => Piece::L,
        PieceKind::O => Piece::O,
        PieceKind::S => Piece::S,
        PieceKind::T => Piece::T,
        PieceKind::Z => Piece::Z,
    }
}

fn from_cc(p: Piece) -> PieceKind {
    match p {
        Piece::I => PieceKind::I,
        Piece::J => PieceKind::J,
        Piece::L => PieceKind::L,
        Piece::O => PieceKind::O,
        Piece::S => PieceKind::S,
        Piece::T => PieceKind::T,
        Piece::Z => PieceKind::Z,
    }
}

pub fn placement_to_piece(p: &Placement) -> ActivePiece {
    let kind = from_cc(p.location.piece);
    let rot = match p.location.rotation {
        Rotation::North => 0,
        Rotation::East => 1,
        Rotation::South => 2,
        Rotation::West => 3,
    };
    let target: Vec<(i32, i32)> =
        p.location.cells().iter().map(|&(x, y)| (x as i32, flip_row(y as usize) as i32)).collect();
    let rel = kind.cells(rot);
    let (tx, ty) = (target.iter().map(|c| c.0).min().unwrap(), target.iter().map(|c| c.1).min().unwrap());
    let (rx, ry) = (rel.iter().map(|c| c.0).min().unwrap(), rel.iter().map(|c| c.1).min().unwrap());
    ActivePiece { kind, rot, x: tx - rx, y: ty - ry }
}

fn board_to_cc(game: &Game) -> CcBoard {
    let mut cols = [0u64; WIDTH];
    for y in 0..TOTAL_HEIGHT {
        for (col, &c) in cols.iter_mut().zip(game.board().row(y)) {
            if c != cell::EMPTY {
                *col |= 1 << flip_row(y);
            }
        }
    }
    CcBoard { cols }
}

pub struct ColdClear {
    tx: UnboundedSender<FrontendMessage>,
    rx: mpsc::Receiver<BotMessage>,
}

impl ColdClear {
    pub fn spawn(config: BotConfig) -> Self {
        let (tx, incoming) = unbounded();
        let (out_tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("cold-clear".into())
            .spawn(move || {
                let outgoing = futures::sink::unfold(out_tx, |out_tx, msg: BotMessage| async move {
                    let _ = out_tx.send(msg);
                    Ok::<_, Infallible>(out_tx)
                });
                futures::pin_mut!(outgoing);
                let config = Arc::new(config);
                futures::executor::block_on(cold_clear_2::run(incoming, outgoing, config));
            })
            .expect("spawn cold-clear thread");
        let cc = Self { tx, rx };
        cc.send(FrontendMessage::Rules);
        cc
    }

    fn send(&self, msg: FrontendMessage) {
        let _ = self.tx.unbounded_send(msg);
    }

    fn try_recv(&self) -> Option<BotMessage> {
        self.rx.try_recv().ok()
    }
}

impl Drop for ColdClear {
    fn drop(&mut self) {
        self.send(FrontendMessage::Quit);
    }
}

struct Reply {
    moves: Vec<Placement>,
    nodes: u64,
}

enum Backend {
    Thread(ColdClear),
    External { outbox: Vec<String>, inbox: std::collections::VecDeque<Reply> },
}

pub const CONFIG_MESSAGE: &str = "riceltris_config";

struct Engine {
    backend: Backend,
    outstanding: u32,
    discard: u32,
}

impl Engine {
    fn thread(config: BotConfig) -> Self {
        // There are no threads in a browser. Saying so here keeps the whole search out of the website's download.
        if cfg!(target_family = "wasm") {
            return Self::external(&config);
        }
        Self { backend: Backend::Thread(ColdClear::spawn(config)), outstanding: 0, discard: 0 }
    }

    fn external(config: &BotConfig) -> Self {
        let mut e = Self {
            backend: Backend::External { outbox: Vec::new(), inbox: Default::default() },
            outstanding: 0,
            discard: 0,
        };
        e.send_config(config);
        e.send(FrontendMessage::Rules);
        e
    }

    fn send_config(&mut self, config: &BotConfig) {
        if let Backend::External { outbox, .. } = &mut self.backend {
            let msg = serde_json::json!({ "type": CONFIG_MESSAGE, "config": config });
            outbox.push(msg.to_string());
        }
    }

    fn send(&mut self, msg: FrontendMessage) {
        if matches!(msg, FrontendMessage::Suggest) {
            self.outstanding += 1;
        }
        match &mut self.backend {
            Backend::Thread(cc) => cc.send(msg),
            Backend::External { outbox, .. } => {
                outbox.push(serde_json::to_string(&msg).expect("TBP messages serialize"));
            }
        }
    }

    fn recv(&mut self) -> Option<Reply> {
        loop {
            let reply = match &mut self.backend {
                Backend::Thread(cc) => loop {
                    if let BotMessage::Suggestion { moves, move_info } = cc.try_recv()? {
                        break Reply { moves, nodes: move_info.nodes };
                    }
                },
                Backend::External { inbox, .. } => inbox.pop_front()?,
            };
            self.outstanding = self.outstanding.saturating_sub(1);
            if self.discard > 0 {
                self.discard -= 1;
                continue;
            }
            return Some(reply);
        }
    }

    fn invalidate(&mut self) {
        self.discard = self.outstanding;
    }

    fn forget_outstanding(&mut self) {
        self.outstanding = 0;
        self.discard = 0;
        if let Backend::External { inbox, .. } = &mut self.backend {
            inbox.clear();
        }
    }
}

pub struct BotPlayer {
    pub game: Game,
    pub pps: f64,
    pub turn_based: bool,
    pub think_ms: f64,
    turns: u32,
    engine: Engine,
    seq: Vec<PieceKind>,
    synced: bool,
    waiting: bool,
    waiting_for: f64,
    timer: f64,
    pub last_nodes: u64,
    pub resyncs: u32,
    search_age: f64,
}

const MIN_FRESH_SEARCH_SECS: f64 = 0.06;
const MIN_FRESH_NODES: u64 = 20_000;

const REPLY_TIMEOUT_SECS: f64 = 3.0;

impl BotPlayer {
    pub fn new(game: Game, pps: f64, config: BotConfig) -> Self {
        Self::with_engine(game, pps, Engine::thread(config))
    }

    pub fn new_external(game: Game, pps: f64, config: BotConfig) -> Self {
        Self::with_engine(game, pps, Engine::external(&config))
    }

    fn with_engine(game: Game, pps: f64, engine: Engine) -> Self {
        let mut bot = Self {
            game,
            pps,
            turn_based: false,
            think_ms: 0.0,
            turns: 0,
            engine,
            seq: Vec::new(),
            synced: false,
            waiting: false,
            waiting_for: 0.0,
            timer: 0.0,
            last_nodes: 0,
            resyncs: 0,
            search_age: 0.0,
        };
        bot.reset_sequence();
        bot
    }

    pub fn reset(&mut self, game: Game) {
        self.game = game;
        self.reset_sequence();
        self.synced = false;
        self.waiting = false;
        self.timer = 0.0;
        self.turns = 0;
        self.engine.invalidate();
        self.engine.send(FrontendMessage::Stop);
    }

    fn reset_sequence(&mut self) {
        let preview = self.game.preview(PREVIEW_PIECES).iter().copied();
        self.seq = std::iter::once(self.game.active().kind).chain(preview).collect();
    }

    fn reveal(&mut self) -> Vec<PieceKind> {
        let draws = self.game.bag_draws() as usize;
        let preview = self.game.preview(PREVIEW_PIECES);
        let end = draws + preview.len();
        let mut new = Vec::new();
        while self.seq.len() < end {
            let k = preview[self.seq.len() - draws];
            self.seq.push(k);
            new.push(k);
        }
        new
    }

    fn resync(&mut self) {
        self.reveal();
        let draws = self.game.bag_draws() as usize;
        let end = draws + self.game.preview(PREVIEW_PIECES).len();
        let bag_start = end / BAG_SIZE * BAG_SIZE;
        let mut bag_state: EnumSet<Piece> = EnumSet::all();
        for &k in &self.seq[bag_start.min(self.seq.len())..end.min(self.seq.len())] {
            bag_state.remove(to_cc(k));
        }
        if bag_state.is_empty() {
            bag_state = EnumSet::all();
        }
        let s = self.game.stats();
        let start = Start {
            board: board_to_cc(&self.game),
            queue: std::iter::once(self.game.active().kind)
                .chain(self.game.preview(PREVIEW_PIECES).iter().copied())
                .map(to_cc)
                .collect(),
            hold: self.game.held_piece().map(to_cc),
            combo: (s.combo + 1).max(0) as u32,
            back_to_back: s.b2b >= 0,
            randomizer: if self.game.config().randomizer == riceltris_core::Randomizer::SevenBag {
                Randomizer::SevenBag { bag_state }
            } else {
                Randomizer::Unknown
            },
        };
        self.engine.invalidate();
        self.engine.send(FrontendMessage::Stop);
        self.engine.send(FrontendMessage::Start(start));
        self.resyncs += 1;
        self.search_age = 0.0;
        self.synced = true;
        self.waiting = false;
    }

    pub fn update(&mut self, dt: f64) -> Vec<GameEvent> {
        if self.game.is_held_in_place() != self.turn_based {
            self.game.hold_in_place(self.turn_based);
        }
        self.game.tick(dt);
        let mut events: Vec<GameEvent> = self.game.drain_events().collect();
        if self.game.state() != GameState::Playing {
            return events;
        }
        if !self.synced {
            self.resync();
        }
        self.search_age += dt;
        self.waiting_for += dt;
        let interval = 1.0 / self.pps.max(MIN_PPS);
        if self.turn_based {
            if self.turns == 0 {
                self.timer = 0.0;
                return events;
            }
            self.timer += dt;
            if self.timer * 1000.0 < self.think_ms {
                return events;
            }
        } else {
            self.timer = (self.timer + dt).min(MAX_BANKED_PLACEMENTS * interval);
            if self.timer < interval {
                return events;
            }
        }
        if !self.waiting {
            self.engine.send(FrontendMessage::Suggest);
            self.waiting = true;
            self.waiting_for = 0.0;
        }
        let reply = self.engine.recv();
        if reply.is_none() && self.waiting_for > REPLY_TIMEOUT_SECS {
            self.engine.forget_outstanding();
            self.synced = false;
            self.waiting = false;
            return events;
        }
        if let Some(Reply { moves, nodes }) = reply {
            self.waiting = false;
            let fresh = self.search_age < MIN_FRESH_SEARCH_SECS && nodes < MIN_FRESH_NODES;
            let Some(mv) = moves.first().copied().filter(|_| !fresh) else {
                return events;
            };
            self.last_nodes = nodes;
            let target = placement_to_piece(&mv);
            if !self.game.place_piece(target, mv.spin != Spin::None) {
                self.synced = false;
                return events;
            }
            if self.turn_based {
                self.turns -= 1;
                self.timer = 0.0;
            } else {
                self.timer -= interval;
            }
            self.engine.send(FrontendMessage::Play { mv });
            self.search_age = 0.0;
            for k in self.reveal() {
                self.engine.send(FrontendMessage::NewPiece { piece: to_cc(k) });
            }
            let placed: Vec<GameEvent> = self.game.drain_events().collect();
            if placed.iter().any(|e| matches!(e, GameEvent::GarbageReceived { .. })) {
                self.synced = false;
            }
            events.extend(placed);
        }
        events
    }

    pub fn set_config(&mut self, config: BotConfig) {
        match self.engine.backend {
            Backend::Thread(_) => self.engine = Engine::thread(config),
            Backend::External { .. } => self.engine.send_config(&config),
        }
        self.synced = false;
        self.waiting = false;
    }

    pub fn engine_restarted(&mut self, config: &BotConfig) {
        if let Backend::External { outbox, .. } = &mut self.engine.backend {
            outbox.clear();
        }
        self.engine.forget_outstanding();
        self.engine.send_config(config);
        self.engine.send(FrontendMessage::Rules);
        self.synced = false;
        self.waiting = false;
    }

    /// Drops the search, which can hold gigabytes, while the game is left for something else. The bot starts a new one
    /// from where it stands at the next `update`.
    pub fn rest(&mut self) {
        self.engine.invalidate();
        self.engine.send(FrontendMessage::Stop);
        self.synced = false;
        self.waiting = false;
    }

    pub fn take_messages(&mut self) -> Vec<String> {
        match &mut self.engine.backend {
            Backend::External { outbox, .. } => std::mem::take(outbox),
            Backend::Thread(_) => Vec::new(),
        }
    }

    pub fn deliver(&mut self, json: &str) {
        #[derive(serde::Deserialize)]
        struct MoveInfo {
            nodes: u64,
        }
        #[derive(serde::Deserialize)]
        struct Suggestion {
            moves: Vec<Placement>,
            move_info: MoveInfo,
        }
        let Backend::External { inbox, .. } = &mut self.engine.backend else { return };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return };
        if value.get("type").and_then(|t| t.as_str()) != Some("suggestion") {
            return;
        }
        if let Ok(s) = serde_json::from_value::<Suggestion>(value) {
            inbox.push_back(Reply { moves: s.moves, nodes: s.move_info.nodes });
        }
    }

    pub fn grant_turn(&mut self) {
        self.turns += 1;
    }

    pub fn board_changed(&mut self) {
        self.synced = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use riceltris_core::{Config, GameMode};

    #[test]
    fn placement_conversion_matches_cells() {
        let mv = Placement {
            location: cold_clear_2::data::PieceLocation { piece: Piece::T, rotation: Rotation::North, x: 4, y: 0 },
            spin: Spin::None,
        };
        let p = placement_to_piece(&mv);
        let mut cells: Vec<_> = p.cells().collect();
        cells.sort();
        let b = TOTAL_HEIGHT as i32 - 1;
        assert_eq!(cells, vec![(3, b), (4, b - 1), (4, b), (5, b)]);
    }

    #[test]
    fn turn_based_waits_for_turns() {
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let mut bot = BotPlayer::new(Game::new(cfg, 42), 1.0, BotConfig::default());
        bot.turn_based = true;
        for _ in 0..50 {
            bot.update(0.01);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(bot.game.stats().pieces, 0, "no turns granted yet");
        for _ in 0..3 {
            bot.grant_turn();
        }
        let t0 = std::time::Instant::now();
        while bot.game.stats().pieces < 3 && t0.elapsed().as_secs() < 10 {
            bot.update(0.01);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for _ in 0..50 {
            bot.update(0.01);
        }
        assert_eq!(bot.game.stats().pieces, 3, "exactly one piece per turn");
    }

    #[test]
    fn turn_based_bot_has_no_gravity_while_waiting() {
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let mut bot = BotPlayer::new(Game::new(cfg, 42), 1.0, BotConfig::default());
        bot.turn_based = true;
        bot.update(0.01);
        let y0 = bot.game.active().y;
        for _ in 0..6_000 {
            bot.update(0.01);
        }
        assert_eq!(bot.game.active().y, y0, "piece stayed put through a minute of waiting");
        assert_eq!(bot.game.stats().pieces, 0);
        assert_eq!(bot.game.state(), GameState::Playing);
    }

    #[test]
    fn node_limited_bot_still_plays() {
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let config = BotConfig { node_limit: 500, ..BotConfig::default() };
        let mut bot = BotPlayer::new(Game::new(cfg, 7), 20.0, config);
        let t0 = std::time::Instant::now();
        while bot.game.stats().pieces < 10 && t0.elapsed().as_secs() < 10 {
            bot.update(0.01);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(bot.game.stats().pieces >= 10);
        bot.set_config(BotConfig::default());
        let before = bot.game.stats().pieces;
        while bot.game.stats().pieces < before + 5 && t0.elapsed().as_secs() < 15 {
            bot.update(0.01);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(bot.game.stats().pieces >= before + 5);
    }

    #[test]
    fn a_bot_with_no_moves_left_stops_searching() {
        use cold_clear_2::InlineBot;
        // Blocks up to the spawn rows: wherever the bot looks, the game is over.
        let lost: Vec<Vec<Option<&str>>> = (0..40).map(|y| (0..10).map(|x| (y < 24 && (x + y) % 9 != 0).then_some("G")).collect()).collect();
        let open = vec![vec![None::<&str>; 10]; 40];
        let start = |board| serde_json::from_value(serde_json::json!({
            "type": "start", "board": board, "queue": ["T", "I", "O", "S", "Z", "L"], "hold": null, "combo": 0, "back_to_back": false,
            "randomizer": { "type": "seven_bag", "bag_state": ["J"] },
        })).unwrap();
        let mut bot = InlineBot::new(BotConfig { node_limit: 20_000, ..BotConfig::default() });
        let rests = |bot: &mut InlineBot| (0..2_000).any(|_| !bot.work(std::time::Duration::from_millis(1)));
        bot.handle(start(lost));
        assert!(rests(&mut bot), "still searching a lost game");
        bot.handle(start(open));
        assert!(bot.work(std::time::Duration::ZERO), "a new game sets it going again");
        assert!(rests(&mut bot));
    }

    #[test]
    fn a_rested_bot_drops_its_search_and_plays_on() {
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let mut bot = BotPlayer::new_external(Game::new(cfg, 5), 20.0, BotConfig::default());
        let sent = |bot: &mut BotPlayer| -> Vec<String> {
            let kind = |m: String| serde_json::from_str::<serde_json::Value>(&m).unwrap()["type"].as_str().unwrap().to_string();
            bot.take_messages().into_iter().map(kind).collect()
        };
        bot.update(0.01);
        sent(&mut bot);
        bot.rest();
        assert_eq!(sent(&mut bot), ["stop"]);
        bot.update(0.01);
        assert_eq!(sent(&mut bot), ["stop", "start"]);
    }

    #[test]
    fn external_engine_round_trip() {
        use cold_clear_2::InlineBot;
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let mut bot = BotPlayer::new_external(Game::new(cfg, 5), 20.0, BotConfig::default());
        let mut worker = InlineBot::new(BotConfig::default());
        let t0 = std::time::Instant::now();
        let mut garbage_sent = false;
        while bot.game.stats().pieces < 25 && t0.elapsed().as_secs() < 20 {
            for msg in bot.take_messages() {
                let v: serde_json::Value = serde_json::from_str(&msg).unwrap();
                if v["type"] == CONFIG_MESSAGE {
                    worker.set_config(serde_json::from_value(v["config"].clone()).unwrap());
                    continue;
                }
                let fm: FrontendMessage = serde_json::from_str(&msg).unwrap();
                for reply in worker.handle(fm) {
                    bot.deliver(&serde_json::to_string(&reply).unwrap());
                }
            }
            worker.work(std::time::Duration::from_millis(5));
            bot.update(0.01);
            if bot.game.stats().pieces == 10 && !garbage_sent {
                bot.game.receive_garbage(3);
                garbage_sent = true;
            }
        }
        assert!(bot.game.stats().pieces >= 25, "only {} pieces", bot.game.stats().pieces);
        assert_eq!(bot.game.state(), GameState::Playing);
    }

    #[test]
    fn external_engine_recovers_from_lost_worker() {
        use cold_clear_2::InlineBot;
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let mut bot = BotPlayer::new_external(Game::new(cfg, 3), 20.0, BotConfig::default());
        let mut worker = InlineBot::new(BotConfig::default());
        let t0 = std::time::Instant::now();
        let mut killed = false;
        while bot.game.stats().pieces < 15 && t0.elapsed().as_secs() < 20 {
            let msgs = bot.take_messages();
            if bot.game.stats().pieces == 5 && !killed {
                killed = true;
                worker = InlineBot::new(BotConfig::default());
                bot.engine_restarted(&BotConfig::default());
                continue;
            }
            for msg in msgs {
                let v: serde_json::Value = serde_json::from_str(&msg).unwrap();
                if v["type"] == CONFIG_MESSAGE {
                    continue;
                }
                for reply in worker.handle(serde_json::from_str(&msg).unwrap()) {
                    bot.deliver(&serde_json::to_string(&reply).unwrap());
                }
            }
            worker.work(std::time::Duration::from_millis(5));
            bot.update(0.01);
        }
        assert!(killed);
        assert!(bot.game.stats().pieces >= 15, "only {} pieces", bot.game.stats().pieces);
    }

    #[test]
    fn lost_reply_times_out() {
        use cold_clear_2::InlineBot;
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let mut bot = BotPlayer::new_external(Game::new(cfg, 4), 20.0, BotConfig::default());
        let mut worker = InlineBot::new(BotConfig::default());
        let t0 = std::time::Instant::now();
        let mut dropped = false;
        while bot.game.stats().pieces < 8 && t0.elapsed().as_secs() < 20 {
            let msgs = bot.take_messages();
            let lose = !dropped && bot.game.stats().pieces == 3 && msgs.iter().any(|m| m.contains("suggest"));
            for msg in msgs {
                if msg.contains(CONFIG_MESSAGE) || (lose && msg.contains("suggest")) {
                    continue;
                }
                for reply in worker.handle(serde_json::from_str(&msg).unwrap()) {
                    bot.deliver(&serde_json::to_string(&reply).unwrap());
                }
            }
            dropped |= lose;
            worker.work(std::time::Duration::from_millis(5));
            bot.update(0.01);
        }
        assert!(dropped);
        assert!(bot.game.stats().pieces >= 8, "only {} pieces", bot.game.stats().pieces);
    }

    #[test]
    fn suggest_before_start_is_answered() {
        let mut worker = cold_clear_2::InlineBot::new(BotConfig::default());
        let replies = worker.handle(FrontendMessage::Suggest);
        assert!(matches!(replies.as_slice(), [BotMessage::Suggestion { moves, .. }] if moves.is_empty()));
    }

    #[test]
    fn plays_with_other_randomizers() {
        for r in [riceltris_core::Randomizer::FourteenBag, riceltris_core::Randomizer::Random] {
            let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, randomizer: r, ..Config::default() };
            let mut bot = BotPlayer::new(Game::new(cfg, 11), 20.0, BotConfig::default());
            let t0 = std::time::Instant::now();
            while bot.game.stats().pieces < 20 && t0.elapsed().as_secs() < 15 {
                bot.update(0.01);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(bot.game.stats().pieces >= 20, "{r:?}: only {} pieces", bot.game.stats().pieces);
            assert_eq!(bot.resyncs, 1, "{r:?}: diverged from the real queue");
        }
    }

    #[test]
    fn cold_clear_plays_pieces() {
        let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
        let mut bot = BotPlayer::new(Game::new(cfg, 42), 20.0, BotConfig::default());
        let t0 = std::time::Instant::now();
        while bot.game.stats().pieces < 30 && t0.elapsed().as_secs() < 20 {
            bot.update(0.01);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(bot.game.stats().pieces >= 30, "only {} pieces", bot.game.stats().pieces);
        assert_eq!(bot.game.state(), GameState::Playing);
    }
}

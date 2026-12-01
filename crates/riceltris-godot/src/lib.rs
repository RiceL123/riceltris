//! Thin GDExtension bridge. Deliberately coarse-grained: one call per frame for
//! each of tick / board / events / stats, so FFI cost doesn't scale with cells.
//!
//! Versus Cold Clear also runs here. Natively the bot searches on a thread; on
//! the web it runs in a Web Worker: GDScript relays `bot_take_messages()` to
//! the worker and the worker's replies to `bot_deliver()`.

use godot::prelude::*;
use riceltris_bot::{BotConfig, BotPlayer};
use riceltris_core::replay::{Playback, Replay};
use riceltris_core::{
    ActionEvent, Config, Game, GameAction, GameEvent, GameMode, GameState, PieceKind, SoundEvent, Spin,
};

struct RiceltrisExtension;

#[gdextension]
unsafe impl ExtensionLibrary for RiceltrisExtension {}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct RiceltrisGame {
    game: Game,
    /// Player events, collected after every tick / input (see `collect`).
    events: Vec<GameEvent>,
    bot: Option<BotPlayer>,
    bot_events: Vec<GameEvent>,
    bot_turn_based: bool,
    bot_pps: f64,
    bot_think_ms: f64,
    bot_config: BotConfig,
    /// Watching a replay: the live game and bot are parked in `saved`.
    replay: Option<ReplayState>,
    base: Base<RefCounted>,
}

struct ReplayState {
    pb: Playback,
    saved: (Game, Option<BotPlayer>),
}

#[godot_api]
impl IRefCounted for RiceltrisGame {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            game: Game::new(Config::default(), 1),
            events: Vec::new(),
            bot: None,
            bot_events: Vec::new(),
            bot_turn_based: true,
            bot_pps: 1.5,
            bot_think_ms: 0.0,
            bot_config: BotConfig::default(),
            replay: None,
            base,
        }
    }
}

fn mode_from(mode: i32, goal: i32) -> GameMode {
    let goal = goal.max(1) as u32;
    match mode {
        1 => GameMode::Sprint { lines: goal },
        2 => GameMode::Cheese { rows: goal },
        3 => GameMode::Versus,
        _ => GameMode::Zen,
    }
}

fn state_name(s: GameState) -> &'static str {
    match s {
        GameState::Countdown => "countdown",
        GameState::Playing => "playing",
        GameState::Finished => "finished",
        GameState::TopOut => "top_out",
    }
}

fn history_array(h: &[riceltris_core::Sample]) -> PackedFloat32Array {
    let flat: Vec<f32> = h.iter().flat_map(|s| [s.t_ms as f32, s.pps as f32, s.apm as f32]).collect();
    PackedFloat32Array::from(flat.as_slice())
}

fn event_dict(ev: &GameEvent) -> VarDictionary {
    let mut d = vdict! { "type" => ev.kind_name() };
    match ev {
        GameEvent::Sound(s) => {
            d.set("sound", s.name());
            match s {
                SoundEvent::LineClear(n) => d.set("lines", *n as i64),
                SoundEvent::Combo(n) => d.set("combo", *n as i64),
                _ => {}
            }
        }
        GameEvent::PieceSpawned { kind } | GameEvent::PieceLocked { kind } => d.set("kind", *kind as i64),
        GameEvent::LinesCleared { rows } => d.set("rows", &PackedByteArray::from(rows.as_slice())),
        GameEvent::Clear(c) => {
            d.set("title", c.title().as_str());
            d.set("piece", c.piece as i64);
            d.set("lines", c.lines as i64);
            d.set(
                "spin",
                match c.spin {
                    Spin::None => "none",
                    Spin::Mini => "mini",
                    Spin::Full => "full",
                },
            );
            d.set("b2b", c.b2b as i64);
            d.set("b2b_bonus", c.b2b_bonus);
            d.set("combo", c.combo as i64);
            d.set("attack", c.attack as i64);
            d.set("all_clear", c.all_clear);
        }
        GameEvent::FinesseFault { extra } => d.set("extra", *extra as i64),
        GameEvent::Countdown(n) => d.set("count", *n as i64),
        GameEvent::GarbageReceived { lines } => d.set("lines", *lines as i64),
        GameEvent::Started | GameEvent::Restarted | GameEvent::Finished | GameEvent::TopOut => {}
    }
    // Sound to play for this event (see `sound_pcm`).
    if let Some(cue) = riceltris_core::sfx::cue(ev) {
        d.set("cue", cue.name);
        d.set("variant", cue.variant as i64);
    }
    d
}

impl RiceltrisGame {
    /// Moves player events into the buffer GDScript drains, granting the bot
    /// a turn per locked piece and restarting it on rematch.
    fn collect(&mut self) {
        let events: Vec<GameEvent> = self.game.drain_events().collect();
        for ev in &events {
            match ev {
                GameEvent::PieceLocked { .. } => {
                    if let Some(bot) = &mut self.bot {
                        bot.grant_turn();
                    }
                }
                GameEvent::Restarted => self.sync_bot(),
                _ => {}
            }
        }
        self.events.extend(events);
    }

    fn sync_bot(&mut self) {
        self.bot_events.clear();
        if self.game.config().mode != GameMode::Versus {
            self.bot = None;
            return;
        }
        let game = Game::new(self.game.config().clone(), self.game.seed());
        match &mut self.bot {
            Some(bot) => bot.reset(game),
            None => {
                let config = self.bot_config.clone();
                self.bot = Some(if cfg!(target_os = "emscripten") {
                    BotPlayer::new_external(game, self.bot_pps, config)
                } else {
                    BotPlayer::new(game, self.bot_pps, config)
                });
            }
        }
    }

    fn step_versus(&mut self, dt: f64) {
        let Some(bot) = &mut self.bot else { return };
        bot.turn_based = self.bot_turn_based;
        bot.pps = self.bot_pps;
        bot.think_ms = self.bot_think_ms;
        if !matches!(self.game.state(), GameState::Playing | GameState::Countdown) {
            return;
        }
        self.bot_events.extend(bot.update(dt));
        let to_bot = self.game.take_outgoing();
        if to_bot > 0 {
            bot.game.receive_garbage(to_bot);
        }
        let to_you = bot.game.take_outgoing();
        if to_you > 0 {
            self.game.receive_garbage(to_you);
        }
        if bot.game.state() == GameState::TopOut {
            self.game.declare_win();
        }
        self.collect();
    }

    /// The second board: the replay's opponent, or the live bot's game.
    fn opp(&self) -> Option<&Game> {
        match &self.replay {
            Some(r) => r.pb.opponent.as_ref(),
            None => self.bot.as_ref().map(|b| &b.game),
        }
    }

    /// Shows the playback state (copies its games out, moving their events).
    fn sync_replay(&mut self) {
        let Some(r) = &mut self.replay else { return };
        self.game = r.pb.game.clone();
        r.pb.game.drain_events().for_each(drop);
        if let Some(o) = &mut r.pb.opponent {
            self.bot_events.extend(o.drain_events());
        }
        self.collect();
    }

    fn apply_bot_config(&mut self) {
        let config = self.bot_config.clone();
        if let Some(bot) = &mut self.bot {
            bot.set_config(config);
        }
    }
}

#[godot_api]
impl RiceltrisGame {
    #[constant]
    const BOARD_WIDTH: i32 = riceltris_core::WIDTH as i32;
    /// Rows returned by get_board_bytes (visible field + SHOWN_ABOVE).
    #[constant]
    const BOARD_HEIGHT: i32 = riceltris_core::EXPORT_HEIGHT as i32;
    #[constant]
    const SHOWN_ABOVE: i32 = riceltris_core::SHOWN_ABOVE as i32;
    #[constant]
    const MODE_ZEN: i32 = 0;
    #[constant]
    const MODE_SPRINT: i32 = 1;
    #[constant]
    const MODE_CHEESE: i32 = 2;
    #[constant]
    const MODE_VERSUS: i32 = 3;

    /// New game. `mode`: MODE_* constant; `goal`: lines (sprint) or garbage rows (cheese).
    /// Handling set via set_handling carries over.
    #[func]
    fn reset(&mut self, seed: i64, mode: i32, goal: i32) {
        self.stop_replay();
        let mut config = self.game.config().clone();
        config.mode = mode_from(mode, goal);
        self.game = Game::new(config, seed as u64);
        self.events.clear();
        self.collect();
        self.sync_bot();
    }

    /// DAS / ARR in milliseconds; `sdf` <= 0 or >= 10000 means instant soft drop.
    #[func]
    fn set_handling(&mut self, das_ms: f64, arr_ms: f64, sdf: f64) {
        let c = self.game.config_mut();
        c.das_ms = das_ms.max(0.0);
        c.arr_ms = arr_ms.max(0.0);
        c.sdf = if sdf <= 0.0 || sdf >= 10_000.0 { f64::INFINITY } else { sdf.max(1.0) };
    }

    /// Advance by `dt` seconds (pass `_process` delta straight through).
    #[func]
    fn tick(&mut self, dt: f64) {
        if let Some(r) = &mut self.replay {
            r.pb.advance(dt);
            self.sync_replay();
            return;
        }
        self.game.tick(dt);
        self.collect();
        self.step_versus(dt);
    }

    /// `action` is the `GameAction` discriminant (0 = MoveLeft ... 8 = Restart).
    #[func]
    fn push_input(&mut self, action: i32, pressed: bool, source_id: i32) {
        if self.replay.is_some() {
            return;
        }
        let Some(action) = u8::try_from(action).ok().and_then(GameAction::from_u8) else {
            godot_warn!("riceltris: unknown action {action}");
            return;
        };
        self.game.push_input(ActionEvent { action, pressed, source_id: source_id.clamp(0, 255) as u8 });
        self.collect();
    }

    /// Drop every held input (call when a pause menu opens).
    #[func]
    fn release_all(&mut self) {
        self.game.release_all();
    }

    /// BOARD_WIDTH * BOARD_HEIGHT bytes, top row first; the top SHOWN_ABOVE rows are above the field.
    /// 0 empty, 1..7 piece kind (I J L O S T Z), 8 garbage; bit 0x40 = ghost, bit 0x80 = active piece.
    #[func]
    fn get_board_bytes(&self) -> PackedByteArray {
        PackedByteArray::from(self.game.board_bytes().as_slice())
    }

    /// Spawn-orientation cells of a piece kind as flat [x0, y0, x1, y1, ...], top-left aligned.
    #[func]
    fn piece_cells(kind: i32) -> PackedInt32Array {
        let Some(k) = u8::try_from(kind).ok().and_then(PieceKind::from_u8) else { return PackedInt32Array::new() };
        let cells = k.cells(0);
        let min_y = cells.iter().map(|c| c.1).min().unwrap_or(0);
        let flat: Vec<i32> = cells.iter().flat_map(|&(x, y)| [x, y - min_y]).collect();
        PackedInt32Array::from(flat.as_slice())
    }

    /// Each entry: {"type": String, ...}. See GameEvent for the variants.
    #[func]
    fn pop_events(&mut self) -> VarArray {
        let mut out = VarArray::new();
        for ev in self.events.drain(..) {
            out.push(&event_dict(&ev).to_variant());
        }
        out
    }

    #[func]
    fn get_stats(&self) -> VarDictionary {
        let g = &self.game;
        let s = g.stats();
        let preview: Vec<u8> = g.preview(5).iter().map(|&k| k as u8).collect();
        let (done, goal) = g.progress().map_or((s.lines as i64, 0), |(d, t)| (d as i64, t as i64));
        vdict! {
            "state" => state_name(g.state()),
            "countdown" => g.countdown().map_or(0, |n| n as i64),
            "mode_name" => g.config().mode.name().as_str(),
            "versus" => self.opp().is_some(),
            "progress" => done,
            "goal" => goal,
            "time_ms" => s.elapsed_ms,
            "pieces" => s.pieces as i64,
            "lines" => s.lines as i64,
            "attack" => s.attack as i64,
            "pps" => s.pps(),
            "apm" => s.apm(),
            "kpp" => s.kpp(),
            "kps" => s.kps(),
            "finesse" => s.finesse_faults as i64,
            "combo" => s.combo as i64,
            "b2b" => s.b2b as i64,
            "pending" => g.pending_garbage() as i64,
            "hold" => g.held_piece().map_or(0, |k| k as i64),
            "hold_used" => g.hold_used(),
            "next" => &PackedByteArray::from(preview.as_slice()),
        }
    }

    /// Live graph data: rolling PPS / APM over the game as flat
    /// [t_ms, pps, apm, t_ms, pps, apm, ...].
    #[func]
    fn get_history(&self) -> PackedFloat32Array {
        history_array(self.game.history())
    }

    /// Cold Clear's graph data (empty outside versus).
    #[func]
    fn get_bot_history(&self) -> PackedFloat32Array {
        self.opp().map_or_else(PackedFloat32Array::new, |g| history_array(g.history()))
    }

    // ---------------------------------------------------------------- Cold Clear

    /// A sound cue as mono 16-bit little-endian PCM at `SFX_RATE` Hz (for an
    /// AudioStreamWAV). Names come from the "cue" key of events.
    #[func]
    fn sound_pcm(name: GString, variant: i32) -> PackedByteArray {
        let samples = riceltris_core::sfx::render(&name.to_string(), variant.max(0) as u32);
        PackedByteArray::from(riceltris_core::sfx::to_s16le(&samples, 1.0).as_slice())
    }

    /// Which cue a sound-pack file (name without extension) replaces:
    /// [cue, variant] with variant "" = every variant; [] if not a known name.
    #[func]
    fn sound_file_cue(stem: GString) -> PackedStringArray {
        let mut out = PackedStringArray::new();
        if let Some((cue, variant)) = riceltris_core::sfx::cue_for_file(&stem.to_string()) {
            out.push(cue);
            out.push(variant.map(|v| v.to_string()).unwrap_or_default().as_str());
        }
        out
    }

    /// Tile rectangles of an image skin (Jstris 9:1 or TETR.IO legacy 12.4:1),
    /// indexed by board byte: 0 ghost, 1..7 pieces, 8 garbage; a zero-size
    /// rect where the skin has none. `format` / `order` "" = detect / default.
    /// Empty if the layout can't be determined.
    #[func]
    fn skin_rects(width: i32, height: i32, format: GString, order: GString) -> Array<Rect2i> {
        use riceltris_core::skin::{SkinFormat, parse_order, tile_rects};
        let mut out = Array::new();
        let (w, h) = (width.max(0) as u32, height.max(0) as u32);
        let format = SkinFormat::from_name(&format.to_string()).or_else(|| SkinFormat::detect(w, h));
        let Some(format) = format else { return out };
        let order = parse_order(&order.to_string()).unwrap_or_else(|| format.default_order());
        for r in tile_rects(format, &order, w, h) {
            let (x, y, s) = r.unwrap_or((0, 0, 0));
            out.push(Rect2i::new(Vector2i::new(x as i32, y as i32), Vector2i::new(s as i32, s as i32)));
        }
        out
    }

    #[func]
    fn about() -> VarDictionary {
        use riceltris_core::about::{self, Credit};
        let entry = |c: &Credit| {
            vdict! { "name" => c.name, "role" => c.role, "author" => c.author, "license" => c.license, "url" => c.url }
                .to_variant()
        };
        let mut libs = VarArray::new();
        for c in about::LIBRARIES {
            libs.push(&entry(c));
        }
        let langs: PackedStringArray = about::LANGUAGES.iter().map(|s| GString::from(*s)).collect();
        vdict! {
            "name" => about::NAME,
            "version" => about::VERSION,
            "license" => about::LICENSE,
            "repository" => about::REPOSITORY,
            "languages" => &langs,
            "bot" => &entry(&about::BOT),
            "libraries" => &libs,
        }
    }

    #[constant]
    const SFX_RATE: i32 = riceltris_core::sfx::SAMPLE_RATE as i32;

    /// True on the web: the bot runs in a Web Worker that GDScript must relay to.
    #[func]
    fn bot_external() -> bool {
        cfg!(target_os = "emscripten")
    }

    /// TBP JSON messages to post to the Cold Clear worker (web only).
    #[func]
    fn bot_take_messages(&mut self) -> PackedStringArray {
        let mut out = PackedStringArray::new();
        if let Some(bot) = &mut self.bot {
            for m in bot.take_messages() {
                out.push(m.as_str());
            }
        }
        out
    }

    /// A TBP JSON message received from the Cold Clear worker.
    #[func]
    fn bot_deliver(&mut self, json: GString) {
        if let Some(bot) = &mut self.bot {
            bot.deliver(&json.to_string());
        }
    }

    /// GDScript replaced a crashed Cold Clear worker with a fresh one (web only).
    #[func]
    fn bot_engine_restarted(&mut self) {
        let config = self.bot_config.clone();
        if let Some(bot) = &mut self.bot {
            bot.engine_restarted(&config);
        }
    }

    #[func]
    fn get_bot_board_bytes(&self) -> PackedByteArray {
        self.opp().map_or_else(PackedByteArray::new, |g| PackedByteArray::from(g.board_bytes().as_slice()))
    }

    #[func]
    fn get_bot_stats(&self) -> VarDictionary {
        let Some(g) = self.opp() else { return VarDictionary::new() };
        let bot = self.bot.as_ref().filter(|_| self.replay.is_none());
        let s = g.stats();
        let preview: Vec<u8> = g.preview(5).iter().map(|&k| k as u8).collect();
        vdict! {
            "state" => state_name(g.state()),
            "hold" => g.held_piece().map_or(0, |k| k as i64),
            "hold_used" => g.hold_used(),
            "next" => &PackedByteArray::from(preview.as_slice()),
            "apm" => s.apm(),
            "pps" => s.pps(),
            "attack" => s.attack as i64,
            "lines" => s.lines as i64,
            "pieces" => s.pieces as i64,
            "b2b" => s.b2b as i64,
            "combo" => s.combo as i64,
            "pending" => g.pending_garbage() as i64,
            "nodes" => bot.map_or(0, |b| b.last_nodes as i64),
            "turn_based" => bot.is_some_and(|b| b.turn_based),
            "bot_pps" => bot.map_or(0.0, |b| b.pps),
            "replay" => self.replay.is_some(),
        }
    }

    #[func]
    fn pop_bot_events(&mut self) -> VarArray {
        let mut out = VarArray::new();
        for ev in self.bot_events.drain(..) {
            out.push(&event_dict(&ev).to_variant());
        }
        out
    }

    // ---------------------------------------------------------------- replays

    /// The round so far as replay text (save it when a round ends).
    #[func]
    fn replay_text(&self, unix_time: i64) -> GString {
        let opp = self.bot.as_ref().map(|b| &b.game);
        let mut rep = Replay::record(&self.game, opp);
        rep.set_meta("date", unix_time.to_string());
        rep.set_meta("result", riceltris_core::replay::result_text(&self.game));
        rep.set_meta("app", concat!("riceltris-godot ", env!("CARGO_PKG_VERSION")));
        rep.to_text().as_str().into()
    }

    /// {"mode", "result", "date", "duration_ms"} for a replay's text, or {"error"}.
    #[func]
    fn replay_summary(text: GString) -> VarDictionary {
        match Replay::from_text(&text.to_string()) {
            Ok(r) => vdict! {
                "mode" => r.config.mode.name().as_str(),
                "result" => r.meta("result").unwrap_or(""),
                "date" => r.meta("date").and_then(|d| d.parse::<i64>().ok()).unwrap_or(0),
                "duration_ms" => r.duration_ms(),
            },
            Err(e) => vdict! { "error" => e.as_str() },
        }
    }

    /// Starts watching a replay; returns "" or an error message.
    #[func]
    fn start_replay(&mut self, text: GString) -> GString {
        let rep = match Replay::from_text(&text.to_string()) {
            Ok(r) => r,
            Err(e) => return e.as_str().into(),
        };
        self.stop_replay();
        let pb = Playback::new(rep);
        let game = std::mem::replace(&mut self.game, pb.game.clone());
        let bot = self.bot.take();
        self.events.clear();
        self.bot_events.clear();
        self.replay = Some(ReplayState { pb, saved: (game, bot) });
        GString::new()
    }

    /// Back to the live game.
    #[func]
    fn stop_replay(&mut self) {
        if let Some(r) = self.replay.take() {
            (self.game, self.bot) = r.saved;
            self.events.clear();
            self.bot_events.clear();
        }
    }

    #[func]
    fn in_replay(&self) -> bool {
        self.replay.is_some()
    }

    /// {"position_ms", "duration_ms", "speed", "paused", "finished"}; empty when not replaying.
    #[func]
    fn replay_info(&self) -> VarDictionary {
        let Some(r) = &self.replay else { return VarDictionary::new() };
        vdict! {
            "position_ms" => r.pb.position_ms().min(r.pb.replay.duration_ms()),
            "duration_ms" => r.pb.replay.duration_ms(),
            "speed" => r.pb.speed,
            "paused" => r.pb.paused,
            "finished" => r.pb.finished(),
        }
    }

    /// "pause" (toggles; restarts at the end), "back" / "forward" (5 s),
    /// "faster" / "slower", "restart".
    #[func]
    fn replay_control(&mut self, cmd: GString) {
        let Some(r) = &mut self.replay else { return };
        let pb = &mut r.pb;
        match cmd.to_string().as_str() {
            "pause" if pb.finished() => {
                pb.seek(0.0);
                pb.paused = false;
            }
            "pause" => pb.paused = !pb.paused,
            "back" => pb.seek(pb.position_ms() - 5000.0),
            "forward" => pb.seek(pb.position_ms() + 5000.0),
            "faster" => pb.speed = (pb.speed * 2.0).min(16.0),
            "slower" => pb.speed = (pb.speed / 2.0).max(0.25),
            "restart" => pb.seek(0.0),
            _ => return,
        }
        self.sync_replay();
        self.events.clear(); // seeking replays every sound
    }

    /// Piece randomizer for the next `reset`: 0 = 7-bag, 1 = 14-bag, 2 = random.
    #[func]
    fn set_randomizer(&mut self, kind: i32) {
        let all = riceltris_core::Randomizer::ALL;
        self.game.config_mut().randomizer = all[kind.clamp(0, all.len() as i32 - 1) as usize];
    }

    /// Turn-based (one bot piece per yours) or real-time at `pps`.
    #[func]
    fn set_bot_speed(&mut self, turn_based: bool, pps: f64) {
        self.bot_turn_based = turn_based;
        self.bot_pps = pps.clamp(0.2, 10.0);
    }

    /// Turn-based: pause this long after your piece before the bot moves.
    #[func]
    fn set_bot_think(&mut self, ms: f64) {
        self.bot_think_ms = ms.clamp(0.0, 5000.0);
    }

    /// Engine settings: node_limit, exploration, holes, height, well_depth,
    /// quad, tspin_double, combo, back_to_back, all_clear.
    #[func]
    fn set_bot_param(&mut self, name: GString, value: f64) {
        let c = &mut self.bot_config;
        let w = &mut c.freestyle_weights;
        let v = value as f32;
        match name.to_string().as_str() {
            "node_limit" => c.node_limit = value.max(0.0) as u64,
            "exploration" => c.freestyle_exploitation = value.max(0.0),
            "holes" => w.holes = v,
            "height" => w.height = v,
            "well_depth" => w.tetris_well_depth = v,
            "quad" => w.normal_clears[4] = v,
            "tspin_double" => w.spin_clears[2] = v,
            "combo" => w.combo_attack = v,
            "back_to_back" => w.back_to_back_clear = v,
            "all_clear" => w.perfect_clear = v,
            other => {
                godot_warn!("riceltris: unknown bot param {other}");
                return;
            }
        }
        self.apply_bot_config();
    }

    /// Current engine settings (same keys as set_bot_param).
    #[func]
    fn get_bot_params(&self) -> VarDictionary {
        let c = &self.bot_config;
        let w = &c.freestyle_weights;
        vdict! {
            "node_limit" => c.node_limit as f64,
            "exploration" => c.freestyle_exploitation,
            "holes" => w.holes as f64,
            "height" => w.height as f64,
            "well_depth" => w.tetris_well_depth as f64,
            "quad" => w.normal_clears[4] as f64,
            "tspin_double" => w.spin_clears[2] as f64,
            "combo" => w.combo_attack as f64,
            "back_to_back" => w.back_to_back_clear as f64,
            "all_clear" => w.perfect_clear as f64,
        }
    }

    #[func]
    fn reset_bot_params(&mut self) {
        self.bot_config = BotConfig::default();
        self.apply_bot_config();
    }
}

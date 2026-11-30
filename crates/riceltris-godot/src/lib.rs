//! Thin GDExtension bridge. Deliberately coarse-grained: one call per frame for
//! each of tick / board / events / stats, so FFI cost doesn't scale with cells.
//!
//! Versus Cold Clear also runs here. Natively the bot searches on a thread; on
//! the web it runs in a Web Worker: GDScript relays `bot_take_messages()` to
//! the worker and the worker's replies to `bot_deliver()`.

use godot::prelude::*;
use riceltris_bot::{BotConfig, BotPlayer};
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
    base: Base<RefCounted>,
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
        self.game.tick(dt);
        self.collect();
        self.step_versus(dt);
    }

    /// `action` is the `GameAction` discriminant (0 = MoveLeft ... 8 = Restart).
    #[func]
    fn push_input(&mut self, action: i32, pressed: bool, source_id: i32) {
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
            "versus" => self.bot.is_some(),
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
        self.bot.as_ref().map_or_else(PackedFloat32Array::new, |b| history_array(b.game.history()))
    }

    // ---------------------------------------------------------------- Cold Clear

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

    #[func]
    fn get_bot_board_bytes(&self) -> PackedByteArray {
        self.bot.as_ref().map_or_else(PackedByteArray::new, |b| PackedByteArray::from(b.game.board_bytes().as_slice()))
    }

    #[func]
    fn get_bot_stats(&self) -> VarDictionary {
        let Some(bot) = &self.bot else { return VarDictionary::new() };
        let s = bot.game.stats();
        vdict! {
            "state" => state_name(bot.game.state()),
            "apm" => s.apm(),
            "pps" => s.pps(),
            "attack" => s.attack as i64,
            "lines" => s.lines as i64,
            "pieces" => s.pieces as i64,
            "b2b" => s.b2b as i64,
            "combo" => s.combo as i64,
            "pending" => bot.game.pending_garbage() as i64,
            "nodes" => bot.last_nodes as i64,
            "turn_based" => bot.turn_based,
            "bot_pps" => bot.pps,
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

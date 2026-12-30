use godot::classes::RenderingServer;
use godot::prelude::*;
use riceltris_bot::{BotConfig, BotPlayer};
use riceltris_core::fx::{self, Fx};
use riceltris_core::replay::{Playback, Replay};
use riceltris_core::{
    ActionEvent, Config, Game, GameAction, GameEvent, GameMode, GameState, GarbageStyle, MAX_PREVIEWS, PieceKind,
    Randomizer, SoundEvent, Spin, maps,
};
use riceltris_net::code;
use riceltris_net::protocol::{
    ATTACK_PERCENT_STEPS, GRAVITY_STEPS, Match, Outcome, Passthrough, Phase, RoomSettings, gravity_about, gravity_name,
};

const INSTANT_SDF: f64 = 10_000.0;
const INPUT_LIT_MS: f64 = 120.0;

struct RiceltrisExtension;

#[gdextension]
unsafe impl ExtensionLibrary for RiceltrisExtension {}

#[derive(GodotClass)]
#[class(base = RefCounted)]
pub struct RiceltrisGame {
    game: Game,
    events: Vec<GameEvent>,
    bot: Option<BotPlayer>,
    bot_events: Vec<GameEvent>,
    bot_turn_based: bool,
    bot_pps: f64,
    bot_think_ms: f64,
    bot_config: BotConfig,
    bot_solo: bool,
    replay: Option<ReplayState>,
    practice: Option<ReplayState>,
    net: Option<Net>,
    room_settings: Option<RoomSettings>,
    #[cfg(not(target_os = "emscripten"))]
    hosting: Option<(riceltris_net::native::Host, String, Passthrough)>,
    fx: Vec<FxBoard>,
    base: Base<RefCounted>,
}

/// One board's effects pool and the multimesh buffer it is uploaded through.
struct FxBoard {
    fx: Fx,
    buffer: PackedFloat32Array,
}

enum Link {
    Relay,
    #[cfg(not(target_os = "emscripten"))]
    Native(riceltris_net::native::Conn),
}

struct Net {
    m: Match,
    link: Link,
}

impl Net {
    fn pump(&mut self) {
        #[cfg(not(target_os = "emscripten"))]
        if let Link::Native(conn) = &self.link {
            riceltris_net::native::pump(conn, &mut self.m);
        }
    }

    fn started(&self) -> bool {
        self.m.game().is_some()
    }
}

fn passthrough_from(v: i32) -> Passthrough {
    if v == RiceltrisGame::PASSTHROUGH_ZERO { Passthrough::Zero } else { Passthrough::Full }
}

fn now_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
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
            bot_solo: false,
            replay: None,
            practice: None,
            net: None,
            room_settings: None,
            #[cfg(not(target_os = "emscripten"))]
            hosting: None,
            fx: Vec::new(),
            base,
        }
    }
}

fn mode_from(mode: i32, goal: i32) -> GameMode {
    let goal = goal.max(1) as u32;
    match mode {
        RiceltrisGame::MODE_SPRINT => GameMode::Sprint { lines: goal },
        RiceltrisGame::MODE_CHEESE => GameMode::Cheese { rows: goal },
        RiceltrisGame::MODE_VERSUS => GameMode::Versus,
        RiceltrisGame::MODE_BLITZ => GameMode::Blitz { secs: goal },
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

/// Converts events to dictionaries. A clear also carries `row`, the board row its callout sits just above: the
/// top cleared row, or the locked piece's top row when nothing cleared; and `col`, the mean column of the
/// locked piece's cells, so the callout can sit on the other side of the board.
fn events_array(events: impl Iterator<Item = GameEvent>) -> VarArray {
    let mut out = VarArray::new();
    let mut row = None;
    let mut col = None;
    for ev in events {
        let mut d = event_dict(&ev);
        match &ev {
            GameEvent::Impact(i) => {
                row = if i.cleared.is_empty() {
                    i.cells.iter().map(|c| c.1).min()
                } else {
                    i.cleared.iter().map(|r| r.0).min()
                };
                col = (!i.cells.is_empty())
                    .then(|| i.cells.iter().map(|c| c.0 as f32).sum::<f32>() / i.cells.len() as f32);
            }
            GameEvent::Clear(_) => {
                if let Some(r) = row.take() {
                    d.set("row", r as i64);
                }
                if let Some(c) = col.take() {
                    d.set("col", c);
                }
            }
            _ => {}
        }
        out.push(&d.to_variant());
    }
    out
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
            d.set("bombs", c.bombs as i64);
        }
        GameEvent::FinesseFault { extra } => d.set("extra", *extra as i64),
        GameEvent::Countdown(n) => d.set("count", *n as i64),
        GameEvent::GarbageReceived { lines } => d.set("lines", *lines as i64),
        GameEvent::Started | GameEvent::Restarted | GameEvent::Finished | GameEvent::TopOut | GameEvent::Impact(_) => {}
    }
    if let Some(cue) = riceltris_core::sfx::cue(ev) {
        d.set("cue", cue.name);
        d.set("variant", cue.variant as i64);
    }
    d
}

impl RiceltrisGame {
    fn fx_board(&self, board: i32) -> Option<&FxBoard> {
        usize::try_from(board).ok().and_then(|i| self.fx.get(i))
    }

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
        if self.bot_solo {
            bot.game.take_outgoing();
            if bot.game.state() == GameState::TopOut {
                let game = Game::new(bot.game.config().clone(), bot.game.seed().wrapping_add(1));
                bot.reset(game);
            }
            return;
        }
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

    fn me(&self) -> &Game {
        self.net.as_ref().and_then(|n| n.m.game()).unwrap_or(&self.game)
    }

    fn online(&self) -> Option<&Net> {
        self.net.as_ref().filter(|n| n.started())
    }

    fn step_net(&mut self, dt: f64) {
        let Some(net) = &mut self.net else { return };
        net.pump();
        net.m.update(dt);
        net.pump();
        self.events.extend(net.m.drain_events());
        self.bot_events.extend(net.m.drain_opponent_events());
    }

    fn begin_net(&mut self, mut m: Match, link: Link) {
        if m.is_host()
            && let Some(s) = self.room_settings.clone()
            && let Err(e) = m.set_settings(s)
        {
            godot_warn!("room rules: {e}");
        }
        self.stop_replay();
        self.events.clear();
        self.bot_events.clear();
        self.net = Some(Net { m, link });
    }

    fn net_config(&self) -> Config {
        Config { mode: GameMode::Versus, ..self.game.config().clone() }
    }

    fn opp(&self) -> Option<&Game> {
        if let Some(net) = self.online() {
            return net.m.opponent();
        }
        match &self.replay {
            Some(r) => r.pb.opponent.as_ref(),
            None => self.bot.as_ref().map(|b| &b.game),
        }
    }

    fn sync_replay(&mut self) {
        let Some(r) = &mut self.replay else { return };
        self.game = r.pb.game.clone();
        r.pb.game.drain_events().for_each(drop);
        if let Some(o) = &mut r.pb.opponent {
            self.bot_events.extend(o.drain_events());
        }
        self.collect();
    }

    fn pending_rules(&self) -> RoomSettings {
        self.room_settings.clone().unwrap_or_else(|| RoomSettings {
            randomizer: self.game.config().randomizer.id().into(),
            ..RoomSettings::default()
        })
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
    #[constant]
    const MODE_BLITZ: i32 = 4;
    #[constant]
    const CELL_BOMB: i32 = riceltris_core::board::cell::BOMB as i32;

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

    #[func]
    fn set_handling(&mut self, das_ms: f64, arr_ms: f64, sdf: f64) {
        let c = self.game.config_mut();
        c.das_ms = das_ms.max(0.0);
        c.arr_ms = arr_ms.max(0.0);
        c.sdf = if sdf <= 0.0 || sdf >= INSTANT_SDF { f64::INFINITY } else { sdf.max(1.0) };
        if let Some(net) = &mut self.net {
            net.m.set_handling(self.game.config());
        }
    }

    #[func]
    fn tick(&mut self, dt: f64) {
        if self.net.is_some() {
            self.step_net(dt);
            return;
        }
        if let Some(r) = &mut self.replay {
            r.pb.advance(dt);
            self.sync_replay();
            return;
        }
        if !self.bot_solo {
            self.game.tick(dt);
            self.collect();
        }
        self.step_versus(dt);
    }

    #[func]
    fn push_input(&mut self, action: i32, pressed: bool, source_id: i32) {
        if self.replay.is_some() {
            return;
        }
        let Some(action) = u8::try_from(action).ok().and_then(GameAction::from_u8) else {
            godot_warn!("riceltris: unknown action {action}");
            return;
        };
        if let Some(net) = self.net.as_mut().filter(|n| n.started()) {
            match action {
                GameAction::Restart if pressed => net.m.request_rematch(),
                GameAction::Restart => {}
                _ => net.m.push_input(ActionEvent { action, pressed, source_id: source_id.clamp(0, 255) as u8 }),
            }
            return;
        }
        self.game.push_input(ActionEvent { action, pressed, source_id: source_id.clamp(0, 255) as u8 });
        self.collect();
    }

    #[func]
    fn release_all(&mut self) {
        match self.net.as_mut().filter(|n| n.started()) {
            Some(net) => net.m.release_all(),
            None => self.game.release_all(),
        }
    }

    /// BOARD_WIDTH * BOARD_HEIGHT bytes, top row first: 0 empty, 1..=7 piece kind (I J L O S T Z), 8 garbage,
    /// with bit 0x40 set on ghost cells and 0x80 on the active piece.
    #[func]
    fn get_board_bytes(&self) -> PackedByteArray {
        PackedByteArray::from(self.me().board_bytes().as_slice())
    }

    #[func]
    fn piece_cells(kind: i32) -> PackedInt32Array {
        let Some(k) = u8::try_from(kind).ok().and_then(PieceKind::from_u8) else { return PackedInt32Array::new() };
        let cells = k.cells(0);
        let min_y = cells.iter().map(|c| c.1).min().unwrap_or(0);
        let flat: Vec<i32> = cells.iter().flat_map(|&(x, y)| [x, y - min_y]).collect();
        PackedInt32Array::from(flat.as_slice())
    }

    /// Creates the effects pools for the player (board 0) and the opponent (board 1), `capacity` quads each.
    #[func]
    fn fx_init(&mut self, capacity: i32) {
        let capacity = usize::try_from(capacity).unwrap_or(0);
        self.fx = (0..2u64)
            .map(|k| {
                let fx = Fx::new(capacity, 0x5eed_f00d ^ k);
                let mut buffer = PackedFloat32Array::new();
                buffer.resize(fx.capacity() * fx::STRIDE);
                FxBoard { fx, buffer }
            })
            .collect();
    }

    #[func]
    fn fx_capacity(&self) -> i32 {
        self.fx.first().map_or(0, |b| b.fx.capacity() as i32)
    }

    /// Spawns effects for the events queued since the last pop; call once per frame before popping them.
    #[func]
    fn fx_react(&mut self, now_ms: f64) {
        if let [me, them] = self.fx.as_mut_slice() {
            me.fx.react(&self.events, now_ms);
            them.fx.react(&self.bot_events, now_ms);
        }
    }

    /// Colours as 0xRRGGBBAA indexed by board cell code (1..=7 pieces, 8 garbage).
    #[func]
    fn fx_set_palette(&mut self, colors: PackedInt64Array) {
        let colors: Vec<u32> = colors.as_slice().iter().map(|&c| c as u32).collect();
        for b in &mut self.fx {
            b.fx.set_palette(&colors);
        }
    }

    #[func]
    fn fx_set_flags(&mut self, shake: bool, effects: bool, reduced: bool) {
        for b in &mut self.fx {
            b.fx.shake_on = shake;
            b.fx.effects_on = effects;
            b.fx.reduced = reduced;
        }
    }

    /// The board's shake offset in cells.
    #[func]
    fn fx_shake(&self, board: i32, now_ms: f64) -> Vector2 {
        self.fx_board(board).map_or(Vector2::ZERO, |b| {
            let (x, y) = b.fx.shake_offset(now_ms);
            Vector2::new(x, y)
        })
    }

    #[func]
    fn fx_clock(&self, board: i32, now_ms: f64) -> f32 {
        self.fx_board(board).map_or(0.0, |b| b.fx.clock(now_ms))
    }

    /// Whether quads are still on screen; shaking alone does not count.
    #[func]
    fn fx_alive(&self, board: i32, now_ms: f64) -> bool {
        self.fx_board(board).is_some_and(|b| b.fx.alive(now_ms))
    }

    #[func]
    fn fx_shaking(&self, board: i32, now_ms: f64) -> bool {
        self.fx_board(board).is_some_and(|b| b.fx.shaking(now_ms))
    }

    #[func]
    fn fx_busy(&self, board: i32, now_ms: f64) -> bool {
        self.fx_board(board).is_some_and(|b| b.fx.busy(now_ms))
    }

    /// Sends `lines` of attack in `board`'s pool from `from` to `to`, both in that board's cells (a target on
    /// the other board is given relative to this one), trailing `rgba` (0xRRGGBBAA). Returns the landing time
    /// in the caller's clock, or `now_ms` when effects are off.
    #[func]
    fn fx_launch(&mut self, board: i32, from: Vector2, to: Vector2, lines: i32, rgba: i64, now_ms: f64) -> f64 {
        let Some(b) = usize::try_from(board).ok().and_then(|i| self.fx.get_mut(i)) else { return now_ms };
        b.fx.launch((from.x, from.y), (to.x, to.y), u32::try_from(lines).unwrap_or(0), rgba as u32, now_ms)
    }

    #[func]
    fn fx_clear(&mut self) {
        for b in &mut self.fx {
            b.fx.clear();
        }
    }

    /// Copies the quads written since the last upload into `multimesh` (2D transforms, colours and custom
    /// data, so 16 floats an instance). Each instance carries x0 y0 vx vy in its first transform row,
    /// ay t0 life fade in the second, r g b a as its colour and w0 h0 dw dh as its custom data. Returns
    /// whether anything was uploaded. Only the pool's live span is drawn.
    #[func]
    fn fx_upload(&mut self, board: i32, multimesh: Rid) -> bool {
        let Some(b) = usize::try_from(board).ok().and_then(|i| self.fx.get_mut(i)) else { return false };
        let Some((first, end)) = b.fx.take_dirty() else { return false };
        let cap = b.fx.capacity();
        let data = b.fx.data();
        let out = b.buffer.as_mut_slice();
        let mut copy = |i: usize| {
            let src = &data[i * fx::STRIDE..(i + 1) * fx::STRIDE];
            let dst = &mut out[i * fx::STRIDE..(i + 1) * fx::STRIDE];
            dst[..8].copy_from_slice(&src[..8]);
            dst[8..12].copy_from_slice(&src[fx::RGBA..fx::RGBA + 4]);
            dst[12..16].copy_from_slice(&src[fx::W0..fx::W0 + 4]);
        };
        if end > first {
            (first..end).for_each(&mut copy);
        } else {
            (first..cap).chain(0..end).for_each(&mut copy);
        }
        let mut rs = RenderingServer::singleton();
        rs.multimesh_set_buffer(multimesh, &b.buffer);
        rs.multimesh_set_visible_instances(multimesh, b.fx.span() as i32);
        true
    }

    #[func]
    fn pop_events(&mut self) -> VarArray {
        events_array(self.events.drain(..))
    }

    #[func]
    fn get_stats(&self) -> VarDictionary {
        let g = self.me();
        let s = g.stats();
        let preview: Vec<u8> = g.preview(MAX_PREVIEWS as usize).iter().map(|&k| k as u8).collect();
        let (done, goal) = g.progress().map_or((s.lines as i64, 0), |(d, t)| (d as i64, t as i64));
        let mut inputs = PackedStringArray::new();
        for a in GameAction::ALL.iter().filter(|&&a| g.input_lit(a, INPUT_LIT_MS)) {
            inputs.push(a.id());
        }
        vdict! {
            "state" => state_name(g.state()),
            "sprint" => matches!(g.config().mode, GameMode::Sprint { .. }),
            "danger" => g.placing_tops_out(),
            "paint" => self.replay.is_none() && self.online().is_none() && g.can_paint(),
            "inputs" => &inputs,
            "countdown" => g.countdown().map_or(0, |n| n as i64),
            "countdown_left_ms" => g.countdown_ms(),
            "countdown_total_ms" => g.config().countdown_steps as f64 * g.config().countdown_step_ms,
            "mode_name" => g.config().mode.name().as_str(),
            "blitz" => matches!(g.config().mode, GameMode::Blitz { .. }),
            "cheese" => matches!(g.config().mode, GameMode::Cheese { .. }),
            "score" => s.score as i64,
            "level" => s.level() as i64,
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
            "can_hold" => g.config().hold,
            "next" => &PackedByteArray::from(preview.as_slice()),
        }
    }

    /// Zen only: sets the cell at board_bytes column x, row y to 0 (empty), 1-7 (piece colours) or 8 (garbage).
    #[func]
    fn paint(&mut self, x: i32, y: i32, value: i32) -> bool {
        let (Ok(x), Ok(y), Ok(value)) = (u8::try_from(x), u8::try_from(y), u8::try_from(value)) else { return false };
        self.replay.is_none() && self.online().is_none() && self.game.paint(x, y, value)
    }

    #[func]
    fn get_history(&self) -> PackedFloat32Array {
        history_array(self.me().history())
    }

    #[func]
    fn get_bot_history(&self) -> PackedFloat32Array {
        self.opp().map_or_else(PackedFloat32Array::new, |g| history_array(g.history()))
    }

    #[func]
    fn sound_pcm(voice: GString, name: GString, variant: i32) -> PackedByteArray {
        use riceltris_core::sfx::{Voice, render_voice, to_s16le};
        let voice = Voice::from_name(&voice.to_string()).unwrap_or_default();
        let samples = render_voice(voice, &name.to_string(), variant.max(0) as u32);
        PackedByteArray::from(to_s16le(&samples, 1.0).as_slice())
    }

    /// The code to share the settings with, from them as JSON (see riceltris_net::settings_code).
    #[func]
    fn settings_code(settings: GString) -> GString {
        GString::from(&riceltris_net::settings_code::code_of(&settings.to_string()))
    }

    /// What a settings code holds, as JSON: {settings, skipped, about} or {error}.
    #[func]
    fn read_settings_code(text: GString) -> GString {
        GString::from(&riceltris_net::settings_code::read_code(&text.to_string()))
    }

    #[func]
    fn sound_voices() -> PackedStringArray {
        riceltris_core::sfx::Voice::ALL.iter().map(|v| GString::from(v.name())).collect()
    }

    #[func]
    fn builtin_skins() -> VarArray {
        let mut out = VarArray::new();
        for skin in riceltris_core::skin::BUILTIN {
            let colors: PackedColorArray = skin
                .colors
                .iter()
                .map(|&rgb| Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255))
                .collect();
            out.push(&vdict! { "name" => skin.name, "style" => skin.style.name(), "colors" => &colors }.to_variant());
        }
        out
    }

    #[func]
    fn sound_file_cue(stem: GString) -> PackedStringArray {
        let mut out = PackedStringArray::new();
        if let Some((cue, variant)) = riceltris_core::sfx::cue_for_file(&stem.to_string()) {
            out.push(cue);
            out.push(variant.map(|v| v.to_string()).unwrap_or_default().as_str());
        }
        out
    }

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
    fn scoring() -> VarDictionary {
        let mut rows = VarArray::new();
        for (name, lines) in riceltris_core::attack_table() {
            let row: VarArray = varray![name.as_str(), lines as i64];
            rows.push(&row.to_variant());
        }
        let combo: PackedInt32Array = riceltris_core::COMBO_BONUS.iter().map(|&v| v as i32).collect();
        vdict! {
            "rows" => &rows,
            "combo" => &combo,
            "b2b" => riceltris_core::B2B_BONUS as i64,
            "all_clear" => riceltris_core::ALL_CLEAR_BONUS as i64,
        }
    }

    #[func]
    fn about() -> VarDictionary {
        use riceltris_core::about::{self, Credit};
        // The engine's version is the running engine's: "4.7.1", or "4.8.beta2" before a release.
        let info = godot::classes::Engine::singleton().get_version_info();
        let part = |k: &str| info.get(k).map(|v| v.to_string()).unwrap_or_default();
        let status = part("status");
        let engine = match (part("patch").as_str(), status.as_str()) {
            ("0", "stable") => format!("{}.{}", part("major"), part("minor")),
            (patch, "stable") => format!("{}.{}.{patch}", part("major"), part("minor")),
            ("0", _) => format!("{}.{}.{status}", part("major"), part("minor")),
            (patch, _) => format!("{}.{}.{patch}.{status}", part("major"), part("minor")),
        };
        let entry = |c: &Credit| {
            let version = if c.name == about::GODOT_ENGINE { engine.as_str() } else { c.version };
            vdict! { "name" => c.name, "role" => c.role, "author" => c.author, "license" => c.license, "url" => c.url, "version" => version }
                .to_variant()
        };
        let client = if cfg!(target_os = "emscripten") { about::DESKTOP_WEB } else { about::DESKTOP };
        let mut libs = VarArray::new();
        for c in about::libraries(client) {
            libs.push(&entry(c));
        }
        // The rest of the project, which this client does not use, with where it is used.
        let mut others = VarArray::new();
        for c in about::others(client) {
            let mut d = entry(c).to::<VarDictionary>();
            d.set("kicker", c.used_in());
            others.push(&d.to_variant());
        }
        let langs: PackedStringArray = about::LANGUAGES.iter().map(|s| GString::from(*s)).collect();
        vdict! {
            "name" => about::NAME,
            "version" => about::VERSION,
            "author" => about::AUTHOR,
            "license" => about::LICENSE,
            "repository" => about::REPOSITORY,
            "languages" => &langs,
            "bot" => &entry(&about::BOT),
            "libraries" => &libs,
            "others" => &others,
        }
    }

    #[constant]
    const SFX_RATE: i32 = riceltris_core::sfx::SAMPLE_RATE as i32;

    #[func]
    fn bot_external() -> bool {
        cfg!(target_os = "emscripten")
    }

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

    #[func]
    fn bot_deliver(&mut self, json: GString) {
        if let Some(bot) = &mut self.bot {
            bot.deliver(&json.to_string());
        }
    }

    #[func]
    fn bot_engine_restarted(&mut self) {
        let config = self.bot_config.clone();
        // A replay puts the bot aside along with its game, and gives it back when it is left.
        let aside = [&mut self.replay, &mut self.practice].into_iter().flatten().filter_map(|r| r.saved.1.as_mut());
        for bot in self.bot.iter_mut().chain(aside) {
            bot.engine_restarted(&config);
        }
    }

    /// Gives back the memory of the bot's search while its game is left for the menu or a replay.
    #[func]
    fn rest_bot(&mut self) {
        if let Some(bot) = &mut self.bot {
            bot.rest();
        }
    }

    #[func]
    fn get_bot_board_bytes(&self) -> PackedByteArray {
        self.opp().map_or_else(PackedByteArray::new, |g| PackedByteArray::from(g.board_bytes().as_slice()))
    }

    #[func]
    fn get_bot_stats(&self) -> VarDictionary {
        let Some(g) = self.opp() else { return VarDictionary::new() };
        let bot = self.bot.as_ref().filter(|_| self.replay.is_none() && self.online().is_none());
        let s = g.stats();
        let preview: Vec<u8> = g.preview(MAX_PREVIEWS as usize).iter().map(|&k| k as u8).collect();
        vdict! {
            "state" => state_name(g.state()),
            "danger" => g.state() == GameState::Playing && g.placing_tops_out(),
            "hold" => g.held_piece().map_or(0, |k| k as i64),
            "hold_used" => g.hold_used(),
            "can_hold" => g.config().hold,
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
            "online" => self.online().is_some(),
            "name" => self.online().and_then(|n| n.m.peer_name()).unwrap_or("Cold Clear"),
        }
    }

    #[func]
    fn pop_bot_events(&mut self) -> VarArray {
        events_array(self.bot_events.drain(..))
    }

    #[func]
    fn replay_text(&self, unix_time: i64) -> GString {
        let opp = match self.online() {
            Some(net) => net.m.opponent(),
            None => self.bot.as_ref().map(|b| &b.game),
        };
        let mut rep = Replay::record(self.me(), opp);
        rep.set_meta("date", unix_time.to_string());
        rep.set_meta("result", riceltris_core::replay::result_text(self.me()));
        rep.set_meta("app", concat!("riceltris-godot ", env!("CARGO_PKG_VERSION")));
        rep.to_text().as_str().into()
    }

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

    #[func]
    fn start_replay(&mut self, text: GString) -> GString {
        let rep = match Replay::from_text(&text.to_string()) {
            Ok(r) => r,
            Err(e) => return e.as_str().into(),
        };
        self.stop_replay();
        let pb = Playback::new(rep);
        let game = std::mem::replace(&mut self.game, pb.game.clone());
        self.rest_bot();
        let bot = self.bot.take();
        self.events.clear();
        self.bot_events.clear();
        self.replay = Some(ReplayState { pb, saved: (game, bot) });
        GString::new()
    }

    #[func]
    fn practice(&mut self) -> bool {
        let Some(mut r) = self.replay.take() else { return false };
        r.pb.paused = true;
        let mut game = r.pb.game.sandbox();
        let mine = r.saved.0.config();
        let c = game.config_mut();
        (c.das_ms, c.arr_ms, c.sdf) = (mine.das_ms, mine.arr_ms, mine.sdf);
        self.game = game;
        self.events.clear();
        self.bot_events.clear();
        self.practice = Some(r);
        self.collect();
        true
    }

    #[func]
    fn back_to_replay(&mut self) -> bool {
        let Some(r) = self.practice.take() else { return false };
        self.replay = Some(r);
        self.sync_replay();
        self.events.clear();
        true
    }

    #[func]
    fn in_practice(&self) -> bool {
        self.practice.is_some()
    }

    #[func]
    fn stop_replay(&mut self) {
        if let Some(r) = self.practice.take() {
            self.replay = Some(r);
        }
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
        self.events.clear();
    }

    #[func]
    fn set_randomizer(&mut self, kind: i32) {
        let all = riceltris_core::Randomizer::ALL;
        self.game.config_mut().randomizer = all[kind.clamp(0, all.len() as i32 - 1) as usize];
    }

    /// Cold Clear plays alone: no garbage exchange, and it starts over when it tops out.
    #[func]
    fn set_bot_solo(&mut self, on: bool) {
        self.bot_solo = on;
    }

    #[func]
    fn set_countdown(&mut self, on: bool) {
        let c = self.game.config_mut();
        c.countdown_steps = if on { Config::default().countdown_steps } else { 0 };
    }

    #[func]
    fn set_bot_speed(&mut self, turn_based: bool, pps: f64) {
        self.bot_turn_based = turn_based;
        self.bot_pps = pps.clamp(0.2, 10.0);
    }

    #[func]
    fn set_bot_think(&mut self, ms: f64) {
        self.bot_think_ms = ms.clamp(0.0, 5000.0);
    }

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

    #[func]
    fn get_bot_params(&self) -> VarDictionary {
        bot_params_dict(&self.bot_config)
    }

    /// The bot's params as reset_bot_params leaves them, keyed as get_bot_params.
    #[func]
    fn default_bot_params() -> VarDictionary {
        bot_params_dict(&BotConfig::default())
    }

    #[constant]
    const PASSTHROUGH_FULL: i32 = 0;
    #[constant]
    const PASSTHROUGH_ZERO: i32 = 1;

    /// True on desktop builds, where net_host / net_join open the connection themselves: the host shows one room
    /// code and the first player to paste it (or to type the host's IP:port) is connected, with no reply code.
    /// On the web it is false: the page's RTCPeerConnection (web/rtc.js) carries the data and GDScript relays it
    /// with net_relay_start / net_deliver / net_take_outgoing, converting codes with net_code_to_sdp / net_sdp_to_code.
    #[func]
    fn net_native() -> bool {
        cfg!(not(target_os = "emscripten"))
    }

    #[func]
    fn net_host(&mut self, name: GString, passthrough: i32, port: i32, public_ip: GString) -> VarDictionary {
        #[cfg(not(target_os = "emscripten"))]
        {
            self.net_leave();
            let ip = public_ip.to_string();
            let public_ip = match ip.trim() {
                "" => None,
                text => match text.parse() {
                    Ok(addr) => Some(addr),
                    Err(_) => return vdict! { "error" => format!("{text} is not an IP address").as_str() },
                },
            };
            let port = u16::try_from(port).unwrap_or(0);
            match riceltris_net::native::Host::with_options(riceltris_net::native::HostOptions { port, public_ip }) {
                Ok(h) => {
                    let code = h.code().to_string();
                    let addresses: Vec<String> = h.addresses().iter().map(|a| a.to_string()).collect();
                    self.hosting = Some((h, name.to_string(), passthrough_from(passthrough)));
                    vdict! { "code" => code.as_str(), "addresses" => addresses.join("  ").as_str() }
                }
                Err(e) => vdict! { "error" => e.to_string().as_str() },
            }
        }
        #[cfg(target_os = "emscripten")]
        {
            let _ = (name, passthrough, port, public_ip);
            vdict! { "error" => "use the browser connection (net_relay_start) on the web" }
        }
    }

    /// Desktop host: starts the match once a player has joined with the room code; true when that happened.
    #[func]
    fn net_poll_host(&mut self) -> bool {
        #[cfg(not(target_os = "emscripten"))]
        if let Some(conn) = self.hosting.as_mut().and_then(|(h, _, _)| h.poll_joined())
            && let Some((_, name, passthrough)) = self.hosting.take()
        {
            let m = Match::host(&name, &self.net_config(), now_seed(), passthrough);
            self.begin_net(m, Link::Native(conn));
            return true;
        }
        false
    }

    #[func]
    fn net_join(&mut self, name: GString, offer_code: GString) -> VarDictionary {
        #[cfg(not(target_os = "emscripten"))]
        {
            self.net_leave();
            match riceltris_net::native::join(&offer_code.to_string()) {
                Ok((conn, answer)) => {
                    let m = Match::join(&name.to_string(), &self.net_config());
                    self.begin_net(m, Link::Native(conn));
                    vdict! { "code" => answer.as_deref().unwrap_or(""), "lite" => answer.is_none() }
                }
                Err(e) => vdict! { "error" => e.to_string().as_str() },
            }
        }
        #[cfg(target_os = "emscripten")]
        {
            let _ = (name, offer_code);
            vdict! { "error" => "use the browser connection (net_relay_start) on the web" }
        }
    }

    #[func]
    fn net_code_add_address(code: GString, ip: GString) -> VarDictionary {
        let ip = ip.to_string();
        let Ok(addr) = ip.trim().parse() else {
            return vdict! { "error" => format!("{} is not an IP address", ip.trim()).as_str() };
        };
        match riceltris_net::code::add_address(&code.to_string(), addr) {
            Ok(c) => vdict! { "code" => c.as_str() },
            Err(e) => vdict! { "error" => e.to_string().as_str() },
        }
    }

    #[func]
    fn net_code_to_sdp(code: GString) -> VarDictionary {
        match code::Description::from_code(&code.to_string()) {
            Ok(d) => vdict! { "sdp" => d.to_sdp().as_str(), "offer" => d.is_offer(), "lite" => d.lite },
            Err(e) => vdict! { "error" => e.to_string().as_str() },
        }
    }

    #[func]
    fn net_sdp_to_code(sdp: GString) -> VarDictionary {
        match code::sdp_code(&sdp.to_string()) {
            Ok(c) => vdict! { "code" => c.as_str() },
            Err(e) => vdict! { "error" => e.to_string().as_str() },
        }
    }

    #[func]
    fn net_relay_start(&mut self, name: GString, host: bool, passthrough: i32) {
        self.net_leave();
        let config = self.net_config();
        let m = if host {
            Match::host(&name.to_string(), &config, now_seed(), passthrough_from(passthrough))
        } else {
            Match::join(&name.to_string(), &config)
        };
        self.begin_net(m, Link::Relay);
    }

    #[func]
    fn net_deliver(&mut self, message: GString) {
        if let Some(net) = &mut self.net {
            net.m.receive(&message.to_string());
        }
    }

    #[func]
    fn net_take_outgoing(&mut self) -> PackedStringArray {
        let mut out = PackedStringArray::new();
        if let Some(net) = self.net.as_mut().filter(|n| matches!(n.link, Link::Relay)) {
            for m in net.m.take_outgoing() {
                out.push(m.as_str());
            }
        }
        out
    }

    #[func]
    fn net_disconnected(&mut self, reason: GString) {
        if let Some(net) = &mut self.net {
            net.m.disconnected(&reason.to_string());
        }
    }

    #[func]
    fn net_rematch(&mut self) {
        if let Some(net) = &mut self.net {
            net.m.request_rematch();
        }
    }

    #[func]
    fn net_leave(&mut self) {
        #[cfg(not(target_os = "emscripten"))]
        {
            self.hosting = None;
        }
        if let Some(mut net) = self.net.take() {
            net.m.leave();
            net.pump();
            self.events.clear();
            self.bot_events.clear();
        }
    }

    /// {"active", "phase": "connecting" | "waiting" | "playing" | "round_over" | "closed", "outcome": "won" | "lost" |
    /// "draw" | "", "reason", "host", "name", "peer_name", "round", "score_you", "score_them", "rematch_you",
    /// "rematch_them", "passthrough": PASSTHROUGH_*}
    #[func]
    fn net_status(&self) -> VarDictionary {
        let Some(net) = &self.net else { return vdict! { "active" => false } };
        let m = &net.m;
        let (phase, outcome, reason) = match m.phase() {
            Phase::Closed(r) => ("closed", "", r),
            Phase::RoundOver(o) => (
                "round_over",
                match o {
                    Outcome::Won => "won",
                    Outcome::Lost => "lost",
                    Outcome::Draw => "draw",
                },
                String::new(),
            ),
            Phase::Playing => ("playing", "", String::new()),
            Phase::Waiting if m.peer_name().is_none() => ("connecting", "", String::new()),
            Phase::Waiting => ("waiting", "", String::new()),
        };
        let (score_you, score_them) = m.score();
        let (rematch_you, rematch_them) = m.rematch_requested();
        vdict! {
            "active" => true,
            "phase" => phase,
            "outcome" => outcome,
            "reason" => reason.as_str(),
            "host" => m.is_host(),
            "name" => m.name(),
            "peer_name" => m.peer_name().unwrap_or(""),
            "round" => m.round() as i64,
            "score_you" => score_you as i64,
            "score_them" => score_them as i64,
            "rematch_you" => rematch_you,
            "rematch_them" => rematch_them,
            "passthrough" => match m.passthrough() {
                Passthrough::Full => Self::PASSTHROUGH_FULL,
                Passthrough::Zero => Self::PASSTHROUGH_ZERO,
            },
        }
    }

    /// {"bags": [{id, name}], "garbage": [{id, name, about}], "damage": [percent],
    /// "gravity": [{ms, name, about}], "previews": [count], "maps": [{name, text}]}
    #[func]
    fn net_room_options() -> VarDictionary {
        let bags: VarArray =
            Randomizer::ALL.iter().map(|r| vdict! { "id" => r.id(), "name" => r.name() }.to_variant()).collect();
        let garbage: VarArray = GarbageStyle::ALL
            .iter()
            .map(|g| vdict! { "id" => g.id(), "name" => g.name(), "about" => g.about() }.to_variant())
            .collect();
        let damage: VarArray = ATTACK_PERCENT_STEPS.iter().map(|&p| (p as i64).to_variant()).collect();
        let presets: VarArray = maps::PRESETS
            .iter()
            .map(|(name, rows)| {
                let text = maps::text(&maps::parse(rows).unwrap_or_default());
                vdict! { "name" => *name, "text" => text.as_str() }.to_variant()
            })
            .collect();
        let gravity: VarArray = GRAVITY_STEPS
            .iter()
            .map(|&ms| vdict! { "ms" => ms as i64, "name" => gravity_name(ms).as_str(), "about" => gravity_about(ms) }.to_variant())
            .collect();
        let previews: VarArray = (0..=MAX_PREVIEWS as i64).map(|n| n.to_variant()).collect();
        vdict! {
            "bags" => &bags,
            "garbage" => &garbage,
            "damage" => &damage,
            "gravity" => &gravity,
            "previews" => &previews,
            "maps" => &presets,
        }
    }

    /// The room's rules: the live room's when connected, otherwise the rules the
    /// next hosted room starts with.
    /// {"randomizer", "attack_percent", "garbage", "map", "gravity_ms", "previews", "hold", "map_name", "gravity_name",
    /// "gravity_about", "summary", "editable", "live"}
    #[func]
    fn net_rules(&self) -> VarDictionary {
        let (s, editable, live) = match &self.net {
            Some(net) => (net.m.settings().clone(), net.m.is_host(), net.started()),
            None => (self.pending_rules(), true, false),
        };
        vdict! {
            "randomizer" => s.randomizer.as_str(),
            "attack_percent" => s.attack_percent as i64,
            "garbage" => s.garbage.as_str(),
            "map" => s.map.as_str(),
            "gravity_ms" => s.gravity_ms as i64,
            "previews" => s.previews as i64,
            "hold" => s.hold,
            "gravity_name" => gravity_name(s.gravity_ms).as_str(),
            "gravity_about" => gravity_about(s.gravity_ms),
            "map_name" => s.map_name().as_str(),
            "summary" => s.summary().as_str(),
            "editable" => editable,
            "live" => live,
        }
    }

    /// Changes the rules named in `change`, with the keys of net_rules(), and keeps the rest; a connected room only
    /// takes them from the host, from the next round. Returns an error or "".
    #[func]
    fn net_set_rules(&mut self, change: VarDictionary) -> GString {
        let mut s = self.net.as_ref().map_or_else(|| self.pending_rules(), |net| net.m.settings().clone());
        let text = |key: &str, old: String| change.get(key).and_then(|v| v.try_to::<GString>().ok()).map_or(old, |v| v.to_string());
        let number = |key: &str, old: u32| change.get(key).and_then(|v| v.try_to::<i64>().ok()).map_or(old, |v| v.clamp(0, u32::MAX as i64) as u32);
        s.randomizer = text("randomizer", s.randomizer);
        s.garbage = text("garbage", s.garbage);
        s.map = text("map", s.map);
        s.attack_percent = number("attack_percent", s.attack_percent);
        s.gravity_ms = number("gravity_ms", s.gravity_ms);
        s.previews = number("previews", s.previews);
        s.hold = change.get("hold").and_then(|v| v.try_to::<bool>().ok()).unwrap_or(s.hold);
        let result = match &mut self.net {
            Some(net) => net.m.set_settings(s.clone()).map(|()| net.m.settings().clone()),
            None => s.validated(),
        };
        match result {
            Ok(s) => {
                self.room_settings = Some(s);
                GString::new()
            }
            Err(e) => e.as_str().into(),
        }
    }

    #[func]
    fn reset_bot_params(&mut self) {
        self.bot_config = BotConfig::default();
        self.apply_bot_config();
    }
}

/// The bot's params in `c`, keyed as set_bot_param takes them.
fn bot_params_dict(c: &BotConfig) -> VarDictionary {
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

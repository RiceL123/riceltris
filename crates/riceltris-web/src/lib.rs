use riceltris_bot::{BotConfig, BotPlayer};
use riceltris_core::replay::{Playback, Replay, result_text};
use riceltris_core::sfx::{self, Voice};
use riceltris_core::skin::{BUILTIN, SkinFormat, parse_order, tile_rects};
use riceltris_core::{
    ActionEvent, Config, Game, GameAction, GameEvent, GameMode, GameState, MAX_PREVIEWS, Randomizer, SoundEvent,
    Spin, about,
};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

mod fx;
mod room;

use fx::WebFx;


fn mode_from(mode: u8, goal: u32) -> GameMode {
    let goal = goal.max(1);
    match mode {
        1 => GameMode::Sprint { lines: goal },
        2 => GameMode::Cheese { rows: goal },
        3 => GameMode::Versus,
        4 => GameMode::Blitz { secs: goal },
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

fn event_json(ev: &GameEvent) -> Value {
    let mut d = json!({ "type": ev.kind_name() });
    match ev {
        GameEvent::Sound(s) => {
            d["sound"] = json!(s.name());
            match s {
                SoundEvent::LineClear(n) => d["lines"] = json!(n),
                SoundEvent::Combo(n) => d["combo"] = json!(n),
                _ => {}
            }
        }
        GameEvent::PieceSpawned { kind } | GameEvent::PieceLocked { kind } => d["kind"] = json!(*kind as u8),
        GameEvent::LinesCleared { rows } => d["rows"] = json!(rows),
        GameEvent::Clear(c) => {
            d["title"] = json!(c.title());
            d["piece"] = json!(c.piece as u8);
            d["lines"] = json!(c.lines);
            d["spin"] = json!(match c.spin {
                Spin::None => "none",
                Spin::Mini => "mini",
                Spin::Full => "full",
            });
            d["b2b"] = json!(c.b2b);
            d["bombs"] = json!(c.bombs);
            d["b2b_bonus"] = json!(c.b2b_bonus);
            d["combo"] = json!(c.combo);
            d["attack"] = json!(c.attack);
            d["all_clear"] = json!(c.all_clear);
        }
        GameEvent::FinesseFault { extra } => d["extra"] = json!(extra),
        GameEvent::Countdown(n) => d["count"] = json!(n),
        GameEvent::GarbageReceived { lines } => d["lines"] = json!(lines),
        GameEvent::Started | GameEvent::Restarted | GameEvent::Finished | GameEvent::TopOut => {}
        GameEvent::Impact(i) => {
            if !i.cells.is_empty() {
                d["row"] = json!(i.cells.iter().map(|c| c.1 as f64).sum::<f64>() / i.cells.len() as f64);
                d["top"] = json!(i.cells.iter().map(|c| c.1).min());
                d["col"] = json!(i.cells.iter().map(|c| c.0 as f64).sum::<f64>() / i.cells.len().max(1) as f64);
            }
        }
    }
    if let Some(cue) = sfx::cue(ev) {
        d["cue"] = json!(cue.name);
        d["variant"] = json!(cue.variant);
    }
    d
}

const INPUT_LIT_MS: f64 = 120.0;

fn stats_json(g: &Game) -> Value {
    let s = g.stats();
    let (done, goal) = g.progress().unwrap_or((s.lines, 0));
    json!({
        "state": state_name(g.state()),
        "countdown": g.countdown().unwrap_or(0),
        "mode": g.config().mode.name(),
        "cheese": matches!(g.config().mode, GameMode::Cheese { .. }),
        "blitz": matches!(g.config().mode, GameMode::Blitz { .. }),
        "sprint": matches!(g.config().mode, GameMode::Sprint { .. }),
        "paint": g.can_paint(),
        "danger": g.placing_tops_out(),
        "inputs": GameAction::ALL.iter().filter(|&&a| g.input_lit(a, INPUT_LIT_MS)).map(|a| a.id()).collect::<Vec<_>>(),
        "score": s.score,
        "level": s.level(),
        "progress": done,
        "goal": goal,
        "time_ms": s.elapsed_ms,
        "pieces": s.pieces,
        "lines": s.lines,
        "attack": s.attack,
        "pps": s.pps(),
        "apm": s.apm(),
        "kpp": s.kpp(),
        "finesse": s.finesse_faults,
        "combo": s.combo,
        "b2b": s.b2b,
        "pending": g.pending_garbage(),
        "hold": g.held_piece().map_or(0, |k| k as u8),
        "hold_used": g.hold_used(),
        "can_hold": g.config().hold,
        "next": g.preview(MAX_PREVIEWS as usize).iter().map(|&k| k as u8).collect::<Vec<_>>(),
    })
}

fn history(g: &Game) -> Vec<f32> {
    g.history().iter().flat_map(|s| [s.t_ms as f32, s.pps as f32, s.apm as f32]).collect()
}

struct ReplayState {
    pb: Playback,
    saved: (Game, Option<BotPlayer>),
}

#[wasm_bindgen]
pub struct Session {
    game: Game,
    events: Vec<GameEvent>,
    bot: Option<BotPlayer>,
    bot_events: Vec<GameEvent>,
    bot_turn_based: bool,
    bot_pps: f64,
    bot_think_ms: f64,
    bot_config: BotConfig,
    replay: Option<ReplayState>,
    practice: Option<ReplayState>,
    bot_solo: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Session {
        Session {
            game: Game::new(Config::default(), 1),
            events: Vec::new(),
            bot: None,
            bot_events: Vec::new(),
            bot_turn_based: true,
            bot_pps: 1.5,
            bot_think_ms: 0.0,
            bot_config: BotConfig::default(),
            replay: None,
            practice: None,
            bot_solo: false,
        }
    }

    pub fn reset(&mut self, seed: f64, mode: u8, goal: u32, randomizer: u8) {
        self.stop_replay();
        let mut config = self.game.config().clone();
        config.mode = mode_from(mode, goal);
        config.randomizer = Randomizer::ALL[(randomizer as usize).min(Randomizer::ALL.len() - 1)];
        self.game = Game::new(config, seed as u64);
        self.events.clear();
        self.collect();
        self.sync_bot();
    }

    pub fn set_handling(&mut self, das_ms: f64, arr_ms: f64, sdf: f64, instant_sdf: f64) {
        let c = self.game.config_mut();
        c.das_ms = das_ms.max(0.0);
        c.arr_ms = arr_ms.max(0.0);
        c.sdf = if sdf >= instant_sdf { f64::INFINITY } else { sdf.max(1.0) };
    }

    pub fn set_countdown(&mut self, on: bool) {
        let c = self.game.config_mut();
        c.countdown_steps = if on { Config::default().countdown_steps } else { 0 };
    }

    pub fn set_bot_solo(&mut self, on: bool) {
        self.bot_solo = on;
    }

    pub fn set_bot(&mut self, turn_based: bool, pps: f64, think_ms: f64) {
        self.bot_turn_based = turn_based;
        self.bot_pps = pps;
        self.bot_think_ms = think_ms;
    }

    pub fn tick(&mut self, dt: f64) {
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

    pub fn push_input(&mut self, action: u8, pressed: bool, source: u8) {
        if self.replay.is_some() {
            return;
        }
        if let Some(action) = GameAction::from_u8(action) {
            self.game.push_input(ActionEvent { action, pressed, source_id: source });
            self.collect();
        }
    }

    pub fn paint(&mut self, x: u8, y: u8, value: u8) -> bool {
        self.replay.is_none() && self.game.paint(x, y, value)
    }

    pub fn release_all(&mut self) {
        self.game.release_all();
    }

    pub fn board(&self) -> Vec<u8> {
        self.game.board_bytes()
    }

    pub fn stats(&self) -> String {
        stats_json(&self.game).to_string()
    }

    pub fn events(&mut self) -> String {
        Value::Array(self.events.drain(..).map(|e| event_json(&e)).collect()).to_string()
    }

    /// Drains this frame's events as JSON, spawning their effects into `fx` first.
    pub fn events_fx(&mut self, fx: &mut WebFx, now: f64) -> String {
        fx.react(&self.events, now);
        self.events()
    }

    pub fn history(&self) -> Vec<f32> {
        history(&self.game)
    }

    pub fn versus(&self) -> bool {
        self.opponent().is_some()
    }

    pub fn bot_board(&self) -> Vec<u8> {
        self.opponent().map(|g| g.board_bytes()).unwrap_or_default()
    }

    pub fn bot_stats(&self) -> String {
        let Some(g) = self.opponent() else { return "{}".into() };
        let mut v = stats_json(g);
        let bot = self.bot.as_ref().filter(|_| self.replay.is_none());
        v["nodes"] = json!(bot.map_or(0, |b| b.last_nodes));
        v["turn_based"] = json!(bot.is_some_and(|b| b.turn_based));
        v["bot_pps"] = json!(bot.map_or(0.0, |b| b.pps));
        v["replay"] = json!(self.replay.is_some());
        v.to_string()
    }

    pub fn bot_events_fx(&mut self, fx: &mut WebFx, now: f64) -> String {
        fx.react(&self.bot_events, now);
        self.bot_events()
    }

    pub fn bot_events(&mut self) -> String {
        Value::Array(self.bot_events.drain(..).map(|e| event_json(&e)).collect()).to_string()
    }

    pub fn bot_history(&self) -> Vec<f32> {
        self.opponent().map(history).unwrap_or_default()
    }

    pub fn bot_take_messages(&mut self) -> String {
        let msgs = self.bot.as_mut().map(|b| b.take_messages()).unwrap_or_default();
        Value::Array(msgs.into_iter().map(Value::String).collect()).to_string()
    }

    pub fn bot_deliver(&mut self, json: &str) {
        if let Some(bot) = &mut self.bot {
            bot.deliver(json);
        }
    }

    pub fn bot_engine_restarted(&mut self) {
        let config = self.bot_config.clone();
        // A replay puts the bot aside along with its game, and gives it back when it is left.
        let aside = [&mut self.replay, &mut self.practice].into_iter().flatten().filter_map(|r| r.saved.1.as_mut());
        for bot in self.bot.iter_mut().chain(aside) {
            bot.engine_restarted(&config);
        }
    }

    pub fn bot_params(&self) -> String {
        let c = &self.bot_config;
        let w = &c.freestyle_weights;
        json!({
            "node_limit": c.node_limit,
            "exploration": c.freestyle_exploitation,
            "holes": w.holes,
            "height": w.height,
            "well_depth": w.tetris_well_depth,
            "quad": w.normal_clears[4],
            "tspin_double": w.spin_clears[2],
            "combo": w.combo_attack,
            "back_to_back": w.back_to_back_clear,
            "all_clear": w.perfect_clear,
        })
        .to_string()
    }

    pub fn set_bot_param(&mut self, name: &str, value: f64) -> bool {
        let c = &mut self.bot_config;
        let w = &mut c.freestyle_weights;
        let v = value as f32;
        match name {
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
            _ => return false,
        }
        self.apply_bot_config();
        true
    }

    pub fn reset_bot_params(&mut self) {
        self.bot_config = BotConfig::default();
        self.apply_bot_config();
    }

    pub fn replay_text(&self, unix_time: f64) -> String {
        let opp = self.bot.as_ref().map(|b| &b.game);
        let mut rep = Replay::record(&self.game, opp);
        rep.set_meta("date", (unix_time as u64).to_string());
        rep.set_meta("result", result_text(&self.game));
        rep.set_meta("app", concat!("riceltris-web ", env!("CARGO_PKG_VERSION")));
        rep.to_text()
    }

    pub fn start_replay(&mut self, text: &str) -> String {
        let rep = match Replay::from_text(text) {
            Ok(r) => r,
            Err(e) => return e,
        };
        self.stop_replay();
        let pb = Playback::new(rep);
        let game = std::mem::replace(&mut self.game, pb.game.clone());
        let bot = self.bot.take();
        self.events.clear();
        self.bot_events.clear();
        self.replay = Some(ReplayState { pb, saved: (game, bot) });
        String::new()
    }

    pub fn practice(&mut self) -> bool {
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

    pub fn back_to_replay(&mut self) -> bool {
        let Some(r) = self.practice.take() else { return false };
        self.replay = Some(r);
        self.sync_replay();
        self.events.clear();
        true
    }

    pub fn in_practice(&self) -> bool {
        self.practice.is_some()
    }

    pub fn stop_replay(&mut self) {
        if let Some(r) = self.practice.take() {
            self.replay = Some(r);
        }
        if let Some(r) = self.replay.take() {
            (self.game, self.bot) = r.saved;
            self.events.clear();
            self.bot_events.clear();
        }
    }

    pub fn in_replay(&self) -> bool {
        self.replay.is_some()
    }

    pub fn replay_info(&self) -> String {
        let Some(r) = &self.replay else { return "{}".into() };
        json!({
            "position_ms": r.pb.position_ms().min(r.pb.replay.duration_ms()),
            "duration_ms": r.pb.replay.duration_ms(),
            "speed": r.pb.speed,
            "paused": r.pb.paused,
            "finished": r.pb.finished(),
        })
        .to_string()
    }

    pub fn replay_control(&mut self, cmd: &str) {
        let Some(r) = &mut self.replay else { return };
        let pb = &mut r.pb;
        match cmd {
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
}

impl Session {
    fn collect(&mut self) {
        let events: Vec<GameEvent> = self.game.drain_events().collect();
        for ev in &events {
            match ev {
                GameEvent::PieceLocked { .. } => {
                    if let Some(bot) = &mut self.bot {
                        bot.grant_turn();
                    }
                }
                GameEvent::Restarted if self.replay.is_none() => self.sync_bot(),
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
            None => self.bot = Some(BotPlayer::new_external(game, self.bot_pps, self.bot_config.clone())),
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

    fn opponent(&self) -> Option<&Game> {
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

    fn apply_bot_config(&mut self) {
        let config = self.bot_config.clone();
        if let Some(bot) = &mut self.bot {
            bot.set_config(config);
        }
    }
}

#[wasm_bindgen]
pub fn replay_summary(text: &str) -> String {
    match Replay::from_text(text) {
        Ok(r) => json!({
            "mode": r.config.mode.name(),
            "result": r.meta("result").unwrap_or(""),
            "date": r.meta("date").and_then(|d| d.parse::<u64>().ok()).unwrap_or(0),
            "duration_ms": r.duration_ms(),
        }),
        Err(e) => json!({ "error": e }),
    }
    .to_string()
}

#[wasm_bindgen]
pub fn sound_pcm(voice: &str, name: &str, variant: u32) -> Vec<f32> {
    sfx::render_voice(Voice::from_name(voice).unwrap_or_default(), name, variant)
}

#[wasm_bindgen]
pub fn sample_rate() -> u32 {
    sfx::SAMPLE_RATE
}

#[wasm_bindgen]
pub fn sound_voices() -> String {
    json!(Voice::ALL.iter().map(|v| v.name()).collect::<Vec<_>>()).to_string()
}

#[wasm_bindgen]
pub fn sound_file_cue(stem: &str) -> String {
    match sfx::cue_for_file(stem) {
        Some((cue, variant)) => json!({ "cue": cue, "variant": variant }),
        None => Value::Null,
    }
    .to_string()
}

#[wasm_bindgen]
pub fn builtin_skins() -> String {
    Value::Array(
        BUILTIN
            .iter()
            .map(|s| {
                json!({
                    "name": s.name,
                    "style": s.style.name(),
                    "colors": s.colors.iter().map(|c| format!("#{c:06x}")).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
    .to_string()
}

#[wasm_bindgen]
pub fn skin_rects(width: u32, height: u32, format: &str, order: &str) -> String {
    let Some(format) = SkinFormat::from_name(format).or_else(|| SkinFormat::detect(width, height)) else {
        return "null".into();
    };
    let order = parse_order(order).unwrap_or_else(|| format.default_order());
    json!(tile_rects(format, &order, width, height).iter().map(|r| r.map(|(x, y, s)| [x, y, s])).collect::<Vec<_>>())
        .to_string()
}

#[wasm_bindgen]
pub fn piece_cells(kind: u8) -> Vec<i32> {
    riceltris_core::PieceKind::from_u8(kind)
        .map(|k| k.cells(0).iter().flat_map(|&(x, y)| [x, y]).collect())
        .unwrap_or_default()
}

#[wasm_bindgen]
pub fn scoring() -> String {
    json!({
        "rows": riceltris_core::attack_table(),
        "combo": riceltris_core::COMBO_BONUS,
        "b2b": riceltris_core::B2B_BONUS,
        "all_clear": riceltris_core::ALL_CLEAR_BONUS,
    })
    .to_string()
}

#[wasm_bindgen]
pub fn about_info() -> String {
    let credit = |c: &about::Credit| {
        json!({ "name": c.name, "role": c.role, "author": c.author, "license": c.license, "url": c.url, "version": c.version })
    };
    json!({
        "name": about::NAME,
        "version": about::VERSION,
        "author": about::AUTHOR,
        "license": about::LICENSE,
        "repository": about::REPOSITORY,
        "languages": about::LANGUAGES,
        "bot": credit(&about::BOT),
        "libraries": about::libraries(about::WEB).map(credit).collect::<Vec<_>>(),
        "others": about::others(about::WEB)
            .map(|c| {
                let mut v = credit(c);
                v["kicker"] = c.used_in().into();
                v
            })
            .collect::<Vec<_>>(),
    })
    .to_string()
}

/// The code to share the settings with, from them as JSON.
#[wasm_bindgen]
pub fn settings_code(settings: &str) -> String {
    riceltris_net::settings_code::code_of(settings)
}

/// What a settings code holds, as JSON: {settings, skipped, about} or {error}.
#[wasm_bindgen]
pub fn read_settings_code(text: &str) -> String {
    riceltris_net::settings_code::read_code(text)
}

#[wasm_bindgen]
pub fn board_width() -> u32 {
    riceltris_core::WIDTH as u32
}

#[wasm_bindgen]
pub fn board_height() -> u32 {
    riceltris_core::EXPORT_HEIGHT as u32
}

#[wasm_bindgen]
pub fn shown_above() -> u32 {
    riceltris_core::SHOWN_ABOVE as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(s: &mut Session) -> Vec<String> {
        let msgs: Vec<String> = serde_json::from_str(&s.bot_take_messages()).unwrap();
        msgs.iter().map(|m| serde_json::from_str::<Value>(m).unwrap()["type"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn a_bot_put_aside_for_a_replay_survives_a_new_engine() {
        let mut s = Session::new();
        s.set_countdown(false);
        s.reset(7.0, 3, 0, 0);
        s.tick(0.01);
        assert!(sent(&mut s).contains(&"start".to_string()));
        let replay = s.replay_text(0.0);
        assert_eq!(s.start_replay(&replay), "");
        s.bot_engine_restarted();
        s.stop_replay();
        s.tick(0.01);
        assert_eq!(sent(&mut s), ["riceltris_config", "rules", "stop", "start"], "the new engine is told about the game");
    }
}

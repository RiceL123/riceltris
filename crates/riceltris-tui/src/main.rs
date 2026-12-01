//! Terminal frontend. All rules live in riceltris-core; this file maps keyboard
//! and gamepad input to `GameAction`s, runs the pause/settings menu, and draws.

mod audio;
mod gamepad;
mod repeat;
mod replays;
mod settings;
mod skins;
mod ui;
mod update;

use std::collections::HashMap;
use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags, ModifierKeyCode,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::execute;
use crossterm::terminal::supports_keyboard_enhancement;
use riceltris_bot::BotPlayer;
use riceltris_core::{ActionEvent, ClearInfo, Game, GameAction, GameEvent, GameMode, GameState};

use gamepad::{Gamepads, PadEvent};
use repeat::{Out, RepeatEmu};
use settings::{CC_FIELDS, CcField, ColdClearSettings, Settings};

const DRAW_EVERY: Duration = Duration::from_micros(8_333);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Resume,
    /// Index into `settings::MODES`.
    Mode(usize),
    Randomizer,
    Das,
    Arr,
    Sdf,
    Volume,
    SoundPack,
    Skin,
    BotPps,
    Cc(CcField),
    ResetCc,
    Bind(GameAction),
    ResetBindings,
    Replays,
    Update,
    Quit,
}

pub fn menu_items() -> Vec<Item> {
    let mut v = vec![Item::Resume];
    v.extend((0..settings::MODES.len()).map(Item::Mode));
    v.push(Item::Randomizer);
    v.extend([Item::Das, Item::Arr, Item::Sdf, Item::Volume, Item::SoundPack, Item::Skin, Item::BotPps]);
    v.extend(CC_FIELDS.map(Item::Cc));
    v.push(Item::ResetCc);
    v.extend(GameAction::ALL.map(Item::Bind));
    v.extend([Item::ResetBindings, Item::Replays, Item::Update, Item::Quit]);
    v
}

/// Watching a replay: the live game and bot are parked until it ends.
pub struct ReplayView {
    pub pb: riceltris_core::replay::Playback,
    saved: Option<(Game, Option<BotPlayer>)>,
    /// Time not yet simulated: playback runs (and copies its game out) per frame.
    pending: f64,
}

/// The replay browser (Menu → Replays).
pub struct ReplayList {
    pub entries: Vec<replays::Entry>,
    pub sel: usize,
}

pub struct Menu {
    pub sel: usize,
    /// Waiting for a key/button to bind to this action.
    pub capture: Option<GameAction>,
}

pub struct App {
    pub settings: Settings,
    pub notice: Option<String>,
    pub game: Game,
    /// Terminal reports key releases (kitty keyboard protocol).
    pub releases: bool,
    pub menu: Option<Menu>,
    pub callout: Option<(ClearInfo, Instant)>,
    pub finesse_flash: Option<Instant>,
    /// When the last countdown hit GO (for the "GO!" flash).
    pub go_at: Option<Instant>,
    /// Recent line clears: (exported row indices, when) for the white flash.
    pub flashes: Vec<(Vec<u8>, Instant)>,
    /// Versus opponent (Cold Clear) and its line-clear flashes.
    pub bot: Option<BotPlayer>,
    pub bot_flashes: Vec<(Vec<u8>, Instant)>,
    pub bot_callout: Option<(ClearInfo, Instant)>,
    pub pads: Gamepads,
    /// Hold emulation when the terminal reports no key releases.
    pub emu: RepeatEmu,
    pub updater: update::Updater,
    pub audio: audio::Audio,
    pub replay: Option<ReplayView>,
    pub replay_list: Option<ReplayList>,
    sources: HashMap<String, u8>,
    quit: bool,
    /// Quit, then re-run the freshly installed executable.
    restart: bool,
}

/// The entry after (or before) `cur` in `names`, wrapping.
fn cycle(names: &[String], cur: &str, dir: i32) -> String {
    let i = names.iter().position(|n| n == cur).unwrap_or(0) as i32;
    names[(i + dir).rem_euclid(names.len() as i32) as usize].clone()
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
}

/// Stable string for a key, as stored in settings. `None` = not bindable.
fn key_name(code: KeyCode) -> Option<String> {
    Some(match code {
        KeyCode::Char(' ') => "Space".into(),
        KeyCode::Char(c) => c.to_lowercase().collect(),
        KeyCode::Left => "Left".into(),
        KeyCode::Right => "Right".into(),
        KeyCode::Up => "Up".into(),
        KeyCode::Down => "Down".into(),
        KeyCode::Enter => "Enter".into(),
        KeyCode::Tab | KeyCode::BackTab => "Tab".into(),
        KeyCode::Backspace => "Backspace".into(),
        KeyCode::Delete => "Delete".into(),
        KeyCode::Insert => "Insert".into(),
        KeyCode::Home => "Home".into(),
        KeyCode::End => "End".into(),
        KeyCode::PageUp => "PageUp".into(),
        KeyCode::PageDown => "PageDown".into(),
        KeyCode::F(n) => format!("F{n}"),
        KeyCode::Modifier(m) => match m {
            ModifierKeyCode::LeftShift => "LShift",
            ModifierKeyCode::RightShift => "RShift",
            ModifierKeyCode::LeftControl => "LCtrl",
            ModifierKeyCode::RightControl => "RCtrl",
            ModifierKeyCode::LeftAlt => "LAlt",
            ModifierKeyCode::RightAlt => "RAlt",
            ModifierKeyCode::LeftSuper => "LSuper",
            ModifierKeyCode::RightSuper => "RSuper",
            _ => return None,
        }
        .into(),
        _ => return None,
    })
}

impl App {
    fn new(releases: bool) -> Self {
        let (settings, notice) = Settings::load();
        let game = Game::new(settings.config(), seed());
        let mut audio = audio::Audio::new(settings.volume as f32 / 100.0);
        let mut notice = notice;
        if let Err(e) = audio.load_pack(&settings.sound_pack) {
            notice = Some(format!("sound pack: {e}"));
        }
        match skins::load(&settings.skin) {
            Ok(p) => ui::set_palette(p),
            Err(e) => notice = Some(format!("skin: {e}")),
        }
        let mut app = Self {
            audio,
            replay: None,
            replay_list: None,
            settings,
            notice,
            game,
            releases,
            menu: None,
            callout: None,
            finesse_flash: None,
            go_at: None,
            flashes: Vec::new(),
            bot: None,
            bot_flashes: Vec::new(),
            bot_callout: None,
            pads: Gamepads::new(),
            emu: RepeatEmu::new(),
            updater: update::Updater::new(),
            sources: HashMap::new(),
            quit: false,
            restart: false,
        };
        app.sync_bot();
        app
    }

    /// The second board: the replay's opponent, or the live Cold Clear.
    pub fn opponent(&self) -> Option<&Game> {
        match &self.replay {
            Some(r) => r.pb.opponent.as_ref(),
            None => self.bot.as_ref().map(|b| &b.game),
        }
    }

    fn start_replay(&mut self, rep: riceltris_core::replay::Replay) {
        self.stop_replay();
        let pb = riceltris_core::replay::Playback::new(rep);
        let game = std::mem::replace(&mut self.game, pb.game.clone());
        let bot = self.bot.take();
        self.replay = Some(ReplayView { pb, saved: Some((game, bot)), pending: 0.0 });
        self.callout = None;
        self.bot_callout = None;
        self.flashes.clear();
        self.bot_flashes.clear();
        self.menu = None;
        self.replay_list = None;
    }

    fn stop_replay(&mut self) {
        if let Some(mut r) = self.replay.take() {
            if let Some((game, bot)) = r.saved.take() {
                self.game = game;
                self.bot = bot;
            }
            self.callout = None;
            self.bot_callout = None;
        }
    }

    /// Advances the replay; its games' events feed the usual effects.
    fn step_replay(&mut self, dt: f64) {
        let Some(r) = &mut self.replay else { return };
        r.pending += dt;
        if r.pending < DRAW_EVERY.as_secs_f64() {
            return;
        }
        r.pb.advance(std::mem::take(&mut r.pending));
        self.game = r.pb.game.clone();
        let now = Instant::now();
        if let Some(opp) = &mut r.pb.opponent {
            for ev in opp.drain_events() {
                match ev {
                    GameEvent::LinesCleared { rows } => self.bot_flashes.push((rows, now)),
                    GameEvent::Clear(info) => self.bot_callout = Some((info, now)),
                    _ => {}
                }
            }
        }
        r.pb.game.drain_events().for_each(drop); // the clone above carries them
        self.bot_flashes.retain(|(_, t)| now - *t < ui::FLASH_TIME);
    }

    fn replay_key(&mut self, code: KeyCode) {
        let Some(r) = &mut self.replay else { return };
        let pb = &mut r.pb;
        match code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.stop_replay();
                self.open_replays();
                return;
            }
            KeyCode::Char(' ') | KeyCode::Enter => {
                if pb.finished() {
                    pb.seek(0.0);
                    pb.paused = false;
                } else {
                    pb.paused = !pb.paused;
                }
            }
            KeyCode::Left => pb.seek(pb.position_ms() - 5000.0),
            KeyCode::Right => pb.seek(pb.position_ms() + 5000.0),
            KeyCode::Home => pb.seek(0.0),
            KeyCode::Up => pb.speed = (pb.speed * 2.0).min(16.0),
            KeyCode::Down => pb.speed = (pb.speed / 2.0).max(0.25),
            _ => return,
        }
        self.game = r.pb.game.clone();
        self.flashes.clear();
        self.bot_flashes.clear();
    }

    fn open_replays(&mut self) {
        self.replay_list = Some(ReplayList { entries: replays::list(), sel: 0 });
    }

    fn replay_list_key(&mut self, code: KeyCode) {
        let Some(list) = &mut self.replay_list else { return };
        let n = list.entries.len();
        match code {
            KeyCode::Up if n > 0 => list.sel = (list.sel + n - 1) % n,
            KeyCode::Down if n > 0 => list.sel = (list.sel + 1) % n,
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some(e) = list.entries.get(list.sel) {
                    match replays::load(&e.path) {
                        Ok(rep) => self.start_replay(rep),
                        Err(err) => self.notice = Some(err),
                    }
                }
            }
            KeyCode::Backspace | KeyCode::Delete => {
                if list.sel < n {
                    let _ = std::fs::remove_file(&list.entries[list.sel].path);
                    list.entries.remove(list.sel);
                    list.sel = list.sel.min(list.entries.len().saturating_sub(1));
                }
            }
            KeyCode::Esc => {
                self.replay_list = None;
                if self.menu.is_none() {
                    self.open_menu();
                }
            }
            _ => {}
        }
    }

    fn save_replay(&mut self) {
        let opp = self.bot.as_ref().map(|b| &b.game);
        if let Err(e) = replays::save(&self.game, opp) {
            self.notice = Some(e);
        }
    }

    fn source(&mut self, name: String) -> u8 {
        let n = self.sources.len();
        *self.sources.entry(name).or_insert((n % 256) as u8)
    }

    fn send(&mut self, source: String, action: GameAction, pressed: bool) {
        let source_id = self.source(source);
        self.game.push_input(ActionEvent { action, pressed, source_id });
    }

    /// Key press in a terminal without key-up events: tap now, maybe hold later.
    fn emulated_press(&mut self, name: &str, action: GameAction) {
        let source = format!("k:{name}");
        match self.emu.press(name, Instant::now()) {
            Some(out) => self.emulated(source, action, out),
            None => {}
        }
    }

    fn emulated(&mut self, source: String, action: GameAction, out: Out) {
        let source_id = self.source(source);
        match out {
            Out::Tap => {
                self.game.push_input(ActionEvent { action, pressed: true, source_id });
                self.game.push_input(ActionEvent { action, pressed: false, source_id });
            }
            Out::Hold(held) => self.game.resume_hold(action, source_id, held.as_secs_f64() * 1000.0),
            Out::Release => self.game.push_input(ActionEvent { action, pressed: false, source_id }),
        }
    }

    fn expire_emulated(&mut self) {
        if self.releases {
            return;
        }
        let mut out = Vec::new();
        self.emu.expire(Instant::now(), &mut out);
        for (name, o) in out {
            if self.menu.is_none() {
                if let Some(action) = self.settings.key_action(&name) {
                    self.emulated(format!("k:{name}"), action, o);
                }
            }
        }
    }

    fn save(&mut self) {
        self.notice = self.settings.save().err().map(|e| format!("could not save settings: {e}"));
    }

    fn new_game(&mut self) {
        self.game = Game::new(self.settings.config(), seed());
        self.callout = None;
        self.sync_bot();
    }

    /// Start (or stop) the versus opponent to match the current game.
    fn sync_bot(&mut self) {
        if self.game.config().mode != GameMode::Versus {
            self.bot = None;
            return;
        }
        // Same seed = same piece order for both players.
        let game = Game::new(self.game.config().clone(), self.game.seed());
        match &mut self.bot {
            Some(bot) => bot.reset(game),
            None => {
                self.bot = Some(BotPlayer::new(game, self.settings.bot_pps, self.settings.cold_clear.config.clone()))
            }
        }
        self.bot_flashes.clear();
        self.bot_callout = None;
    }

    /// Runs the opponent and trades garbage. Call once per frame while unpaused.
    fn step_versus(&mut self, dt: f64) {
        let (turn_based, pps) = (self.settings.bot_turn_based, self.settings.bot_pps);
        let Some(bot) = &mut self.bot else { return };
        bot.turn_based = turn_based;
        bot.pps = pps;
        bot.think_ms = self.settings.cold_clear.think_ms;
        if !matches!(self.game.state(), GameState::Playing | GameState::Countdown) {
            return;
        }
        let now = Instant::now();
        for ev in bot.update(dt) {
            match ev {
                GameEvent::LinesCleared { rows } => self.bot_flashes.push((rows, now)),
                GameEvent::Clear(info) => self.bot_callout = Some((info, now)),
                _ => {}
            }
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
        self.bot_flashes.retain(|(_, t)| now - *t < ui::FLASH_TIME);
    }

    fn open_menu(&mut self) {
        self.game.release_all();
        self.emu.clear();
        self.menu = Some(Menu { sel: 0, capture: None });
    }

    fn close_menu(&mut self) {
        self.menu = None;
    }

    fn selected(&self) -> Option<Item> {
        self.menu.as_ref().map(|m| menu_items()[m.sel])
    }

    fn nav(&mut self, dir: i32) {
        if let Some(m) = &mut self.menu {
            let n = menu_items().len() as i32;
            m.sel = (m.sel as i32 + dir).rem_euclid(n) as usize;
        }
    }

    fn adjust(&mut self, dir: i32, fine: bool) {
        let d = dir as f64;
        let selected = self.selected();
        let st = &mut self.settings;
        match selected {
            Some(Item::Das) => st.das_ms = (st.das_ms + d * if fine { 1.0 } else { 5.0 }).clamp(0.0, 500.0),
            Some(Item::Arr) => st.arr_ms = (st.arr_ms + d).clamp(0.0, 100.0),
            Some(Item::Cc(field)) => {
                if field.adjust(&mut st.cold_clear, dir, fine) {
                    let config = st.cold_clear.config.clone();
                    if let Some(bot) = &mut self.bot {
                        bot.set_config(config);
                    }
                }
                self.save();
                return;
            }
            Some(Item::BotPps) => {
                // Ladder: Turn-based | 0.2 … 10 PPS (real-time).
                if st.bot_turn_based {
                    if dir > 0 {
                        st.bot_turn_based = false;
                        st.bot_pps = 0.2;
                    }
                } else {
                    let next = st.bot_pps + d * if fine { 0.1 } else { 0.5 };
                    if next < 0.2 - 1e-9 {
                        st.bot_turn_based = true;
                    } else {
                        st.bot_pps = ((next * 10.0).round() / 10.0).clamp(0.2, 10.0);
                    }
                }
                self.save();
                return;
            }
            Some(Item::Sdf) => st.sdf = settings::step_sdf(st.sdf, dir),
            Some(Item::Volume) => {
                st.volume = (st.volume + d * if fine { 1.0 } else { 10.0 }).clamp(0.0, 100.0);
                self.audio.set_volume(st.volume as f32 / 100.0);
                self.audio.new_frame();
                self.audio.play(riceltris_core::sfx::Cue { name: "rotate", variant: 0 }); // preview
                self.save();
                return;
            }
            Some(Item::SoundPack) => {
                let mut names = vec![String::new()];
                names.extend(audio::list_packs());
                st.sound_pack = cycle(&names, &st.sound_pack, dir);
                self.notice = self.audio.load_pack(&st.sound_pack).err().map(|e| format!("sound pack: {e}"));
                self.audio.new_frame();
                self.audio.play(riceltris_core::sfx::Cue { name: "hard_drop", variant: 0 });
                self.save();
                return;
            }
            Some(Item::Skin) => {
                let mut names = vec![String::new()];
                names.extend(skins::list());
                st.skin = cycle(&names, &st.skin, dir);
                match skins::load(&st.skin) {
                    Ok(p) => {
                        ui::set_palette(p);
                        self.notice = None;
                    }
                    Err(e) => self.notice = Some(format!("skin: {e}")),
                }
                self.save();
                return;
            }
            Some(Item::Randomizer) => {
                st.cycle_randomizer(dir);
                self.save();
                self.new_game(); // the piece sequence is fixed at game start
                return;
            }
            _ => return,
        }
        self.settings.apply_handling(self.game.config_mut());
        self.save();
    }

    fn activate(&mut self) {
        match self.selected() {
            Some(Item::Resume) => self.close_menu(),
            Some(Item::Randomizer) => self.adjust(1, false),
            Some(Item::Mode(i)) => {
                self.settings.mode = settings::MODES[i].0.into();
                self.save();
                self.new_game();
                self.close_menu();
            }
            Some(Item::Bind(a)) => {
                if let Some(m) = &mut self.menu {
                    m.capture = Some(a);
                }
            }
            Some(Item::ResetCc) => {
                self.settings.cold_clear = ColdClearSettings::default();
                let config = self.settings.cold_clear.config.clone();
                if let Some(bot) = &mut self.bot {
                    bot.set_config(config);
                }
                self.save();
            }
            Some(Item::ResetBindings) => {
                self.settings.reset_bindings();
                self.save();
            }
            Some(Item::Replays) => self.open_replays(),
            Some(Item::Update) => match self.updater.status {
                update::Status::Available(_) => self.updater.install(),
                update::Status::Installed(_) => {
                    self.restart = true;
                    self.quit = true;
                }
                _ => self.updater.check(),
            },
            Some(Item::Quit) => self.quit = true,
            _ => {}
        }
    }

    fn clear_selected(&mut self) {
        if let Some(Item::Bind(a)) = self.selected() {
            self.settings.clear_bindings(a);
            self.save();
        }
    }

    fn on_key(&mut self, ev: KeyEvent) {
        if ev.kind == KeyEventKind::Press && ev.code == KeyCode::Char('c') && ev.modifiers.contains(KeyModifiers::CONTROL)
        {
            self.quit = true;
            return;
        }
        let down = matches!(ev.kind, KeyEventKind::Press | KeyEventKind::Repeat);
        if self.replay_list.is_some() {
            if down {
                self.replay_list_key(ev.code);
            }
            return;
        }
        if self.replay.is_some() && self.menu.is_none() {
            if down {
                self.replay_key(ev.code);
            }
            return;
        }
        if let Some(menu) = &mut self.menu {
            if let Some(action) = menu.capture {
                if ev.kind != KeyEventKind::Press {
                    return;
                }
                menu.capture = None;
                if ev.code != KeyCode::Esc {
                    if let Some(name) = key_name(ev.code) {
                        self.settings.bind_key(action, &name);
                        self.save();
                    }
                }
                return;
            }
            if !down {
                return;
            }
            let fine = ev.modifiers.contains(KeyModifiers::SHIFT);
            match ev.code {
                KeyCode::Up => self.nav(-1),
                KeyCode::Down => self.nav(1),
                KeyCode::Left => self.adjust(-1, fine),
                KeyCode::Right => self.adjust(1, fine),
                KeyCode::Enter | KeyCode::Char(' ') => self.activate(),
                KeyCode::Backspace | KeyCode::Delete => self.clear_selected(),
                KeyCode::Esc => self.close_menu(),
                _ => {}
            }
            return;
        }
        if ev.code == KeyCode::Esc {
            if ev.kind == KeyEventKind::Press {
                self.open_menu();
            }
            return;
        }
        let Some(name) = key_name(ev.code) else { return };
        let Some(action) = self.settings.key_action(&name) else { return };
        if !self.releases {
            if ev.kind == KeyEventKind::Press {
                self.emulated_press(&name, action);
            }
            return;
        }
        match ev.kind {
            KeyEventKind::Press => self.send(format!("k:{name}"), action, true),
            KeyEventKind::Release => self.send(format!("k:{name}"), action, false),
            KeyEventKind::Repeat => {} // the core does its own DAS/ARR
        }
    }

    fn on_pad(&mut self, ev: PadEvent) {
        if let Some(menu) = &mut self.menu {
            if let Some(action) = menu.capture {
                if ev.pressed {
                    menu.capture = None;
                    if ev.button != "Start" {
                        self.settings.bind_pad(action, ev.button);
                        self.save();
                    }
                }
                return;
            }
            if !ev.pressed {
                return;
            }
            match ev.button {
                "DpadUp" | "LStickUp" => self.nav(-1),
                "DpadDown" | "LStickDown" => self.nav(1),
                "DpadLeft" | "LStickLeft" => self.adjust(-1, false),
                "DpadRight" | "LStickRight" => self.adjust(1, false),
                "A" => self.activate(),
                "X" => self.clear_selected(),
                "B" | "Start" => self.close_menu(),
                _ => {}
            }
            return;
        }
        if ev.button == "Start" {
            if ev.pressed {
                self.open_menu();
            }
            return;
        }
        let Some(action) = self.settings.pad_action(ev.button) else { return };
        let source = format!("p{}:{}", ev.pad, ev.button);
        let source_id = self.source(source);
        // Gamepads always report releases, so no tap emulation here.
        self.game.push_input(ActionEvent { action, pressed: ev.pressed, source_id });
    }

    fn drain_events(&mut self) {
        let now = Instant::now();
        self.flashes.retain(|(_, t)| now - *t < ui::FLASH_TIME);
        let mut restarted = false;
        let events: Vec<GameEvent> = self.game.drain_events().collect();
        self.audio.new_frame();
        for ev in &events {
            if let Some(cue) = riceltris_core::sfx::cue(ev) {
                self.audio.play(cue);
            }
        }
        for ev in events {
            match ev {
                GameEvent::Clear(info) => self.callout = Some((info, now)),
                GameEvent::FinesseFault { .. } => self.finesse_flash = Some(now),
                GameEvent::LinesCleared { rows } => self.flashes.push((rows, now)),
                GameEvent::PieceLocked { .. } => {
                    if let Some(bot) = &mut self.bot {
                        bot.grant_turn(); // turn-based: one bot piece per yours
                    }
                }
                GameEvent::Restarted => restarted = true,
                GameEvent::Finished | GameEvent::TopOut if self.replay.is_none() => self.save_replay(),
                GameEvent::Started => {
                    self.go_at = Some(now);
                    self.callout = None;
                    self.finesse_flash = None;
                }
                _ => {}
            }
        }
        if restarted {
            self.callout = None;
            self.sync_bot();
        }
    }
}

thread_local! {
    static START_REPLAY: std::cell::RefCell<Option<riceltris_core::replay::Replay>> = const { std::cell::RefCell::new(None) };
}

fn main() -> io::Result<()> {
    update::exe_path(); // remember it before an update replaces the file
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--version" | "-V") => {
            println!("riceltris {}", update::VERSION);
            return Ok(());
        }
        Some("--replay") => {
            let Some(path) = std::env::args().nth(2) else {
                eprintln!("usage: riceltris --replay FILE.rrp");
                std::process::exit(2);
            };
            match replays::load(std::path::Path::new(&path)) {
                Ok(rep) => START_REPLAY.with(|r| *r.borrow_mut() = Some(rep)),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        Some("--update") => {
            if let Err(e) = update::cli_update() {
                eprintln!("update failed: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        Some(arg) => {
            if !matches!(arg, "--help" | "-h") {
                eprintln!("unknown argument: {arg}\n");
            }
            println!("riceltris {}\n\nUsage: riceltris [--replay FILE | --update | --version]\n", update::VERSION);
            println!("  (no args)   play; Esc opens the menu (it also has Update)");
            println!("  --replay F  watch a saved replay (.rrp)");
            println!("  --update    download and install the latest release");
            println!("  --version   print the version");
            return Ok(());
        }
    }
    let mut terminal = ratatui::init();
    // Unix terminals report key-ups only with the kitty keyboard protocol; the
    // Windows console API always reports them (crossterm says "unsupported" there).
    let enhanced = supports_keyboard_enhancement().unwrap_or(false);
    let releases = enhanced || cfg!(windows);
    if enhanced {
        execute!(
            io::stdout(),
            PushKeyboardEnhancementFlags(
                KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                    | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                    | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
            )
        )?;
    }
    let mut app = App::new(releases);
    if let Some(rep) = START_REPLAY.with(|r| r.borrow_mut().take()) {
        app.start_replay(rep);
    }
    let result = run(&mut terminal, &mut app);
    if enhanced {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
    ratatui::restore();
    if result.is_ok() && app.restart {
        // Only returns if the new executable could not be started.
        return Err(update::restart());
    }
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut last_tick = Instant::now();
    let mut last_draw: Option<Instant> = None;
    let mut pad_events = Vec::new();
    while !app.quit {
        // 1 ms input polling keeps keyboard and gamepad latency low.
        if event::poll(Duration::from_millis(1))? {
            loop {
                if let Event::Key(k) = event::read()? {
                    app.on_key(k);
                }
                if app.quit || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        app.expire_emulated();
        app.updater.poll();
        app.pads.poll(&mut pad_events);
        for ev in pad_events.drain(..) {
            app.on_pad(ev);
        }
        let now = Instant::now();
        let dt = (now - last_tick).as_secs_f64();
        if app.replay.is_some() {
            if app.menu.is_none() && app.replay_list.is_none() {
                app.step_replay(dt);
            }
        } else if app.menu.is_none() && app.replay_list.is_none() {
            app.game.tick(dt);
            app.step_versus(dt);
        }
        last_tick = now;
        app.drain_events();
        if last_draw.is_none_or(|t| now - t >= DRAW_EVERY) {
            terminal.draw(|f| ui::draw(f, app))?;
            last_draw = Some(now);
        }
    }
    Ok(())
}

mod audio;
mod gamepad;
mod online;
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
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event, KeyCode, KeyEvent,
    KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    KeyboardEnhancementFlags, ModifierKeyCode, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::execute;
use crossterm::terminal::supports_keyboard_enhancement;
use riceltris_bot::BotPlayer;
use riceltris_core::{ActionEvent, ClearInfo, Game, GameAction, GameEvent, GameMode, GameState};

use gamepad::{Gamepads, PadEvent};
use repeat::{Out, RepeatEmu};
use settings::{CC_FIELDS, CcField, ColdClearSettings, Settings};

/// Between pictures while a key is at work.
const DRAW_EVERY: Duration = Duration::from_micros(8_333);
/// Between pictures of a game left to itself: its clock and a piece on its way down.
const DRAW_LIVE: Duration = Duration::from_micros(16_667);
/// Between pictures when nothing moves by itself, as in the menu: often enough for the news of an update.
const DRAW_STILL: Duration = Duration::from_millis(100);
/// How long after a key it is still taken to be at work, held or followed by another.
const KEYS_FOR: Duration = Duration::from_millis(300);
const POLL: Duration = Duration::from_millis(1);
/// Often enough to tell a key let go by its repeats running out, which takes 60 ms at least.
const POLL_REPEATS: Duration = Duration::from_millis(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Resume,
    Mode(usize),
    Multiplayer,
    Randomizer,
    Das,
    Arr,
    Sdf,
    Volume,
    SoundPack,
    Skin,
    InputDisplay,
    VersusIntro,
    BotPps,
    Cc(CcField),
    ResetCc,
    Bind(GameAction),
    ResetBindings,
    Replays,
    Scoring,
    About,
    Update,
    Quit,
}

pub fn menu_items() -> Vec<Item> {
    let mut v = vec![Item::Resume];
    v.extend((0..settings::MODES.len()).map(Item::Mode));
    v.push(Item::Multiplayer);
    v.push(Item::Randomizer);
    v.extend([Item::Das, Item::Arr, Item::Sdf, Item::Volume, Item::SoundPack, Item::Skin, Item::InputDisplay, Item::VersusIntro, Item::BotPps]);
    v.extend(CC_FIELDS.map(Item::Cc));
    v.push(Item::ResetCc);
    v.extend(GameAction::ALL.map(Item::Bind));
    v.extend([Item::ResetBindings, Item::Replays, Item::Scoring, Item::About, Item::Update, Item::Quit]);
    v
}

pub struct ReplayView {
    pub pb: riceltris_core::replay::Playback,
    saved: Option<(Game, Option<BotPlayer>)>,
    pending: f64,
}

pub struct ReplayList {
    pub entries: Vec<replays::Entry>,
    pub sel: usize,
}

pub struct Menu {
    pub sel: usize,
    pub capture: Option<GameAction>,
}

pub struct App {
    pub settings: Settings,
    pub notice: Option<String>,
    pub last_replay: Option<std::path::PathBuf>,
    was_danger: bool,
    pub board_origin: std::cell::Cell<Option<(u16, u16, usize)>>,
    pub brush: u8,
    painting: Option<u8>,
    mouse_on: bool,
    pub game: Game,
    pub releases: bool,
    pub menu: Option<Menu>,
    pub callout: Option<(ClearInfo, Instant)>,
    pub finesse_flash: Option<Instant>,
    pub go_at: Option<Instant>,
    pub flashes: Vec<(Vec<u8>, Instant)>,
    pub bot: Option<BotPlayer>,
    pub bot_flashes: Vec<(Vec<u8>, Instant)>,
    pub bot_callout: Option<(ClearInfo, Instant)>,
    pub pads: Gamepads,
    pub emu: RepeatEmu,
    pub updater: update::Updater,
    pub audio: audio::Audio,
    pub replay: Option<ReplayView>,
    pub practice: Option<ReplayView>,
    pub replay_list: Option<ReplayList>,
    pub about: Option<u16>,
    pub about_max: std::cell::Cell<u16>,
    pub scoring: bool,
    pub inputs: HashMap<GameAction, (bool, Instant)>,
    pub lobby: Option<online::Lobby>,
    pub online: Option<online::Online>,
    sources: HashMap<String, u8>,
    quit: bool,
    restart: bool,
}

fn cycle(names: &[String], cur: &str, dir: i32) -> String {
    let i = names.iter().position(|n| n == cur).unwrap_or(0) as i32;
    names[(i + dir).rem_euclid(names.len() as i32) as usize].clone()
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
}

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
            practice: None,
            last_replay: None,
            was_danger: false,
            board_origin: std::cell::Cell::new(None),
            brush: riceltris_core::board::cell::GARBAGE,
            painting: None,
            mouse_on: false,
            replay_list: None,
            about: None,
            about_max: std::cell::Cell::new(u16::MAX),
            scoring: false,
            inputs: HashMap::new(),
            lobby: None,
            online: None,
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

    pub fn opponent(&self) -> Option<&Game> {
        if let Some(o) = &self.online {
            return o.duel_opponent().and_then(|p| o.room.board(p));
        }
        match &self.replay {
            Some(r) => r.pb.opponent.as_ref(),
            None => self.bot.as_ref().map(|b| &b.game),
        }
    }

    pub fn game(&self) -> &Game {
        self.online.as_ref().and_then(|o| o.focus().and_then(|p| o.room.board(p))).unwrap_or(&self.game)
    }

    pub fn playing_online(&self) -> bool {
        self.online.as_ref().is_some_and(|o| o.focus().is_some())
    }

    fn push(&mut self, ev: ActionEvent) {
        self.inputs.insert(ev.action, (ev.pressed, Instant::now()));
        match &mut self.online {
            Some(o) => o.room.push_input(ev),
            None => self.game.push_input(ev),
        }
    }

    fn resume_hold(&mut self, action: GameAction, source_id: u8, held_ms: f64) {
        self.inputs.insert(action, (true, Instant::now()));
        match &mut self.online {
            Some(o) => o.room.resume_hold(action, source_id, held_ms),
            None => self.game.resume_hold(action, source_id, held_ms),
        }
    }

    fn release_all(&mut self) {
        self.inputs.clear();
        match &mut self.online {
            Some(o) => o.room.release_all(),
            None => self.game.release_all(),
        }
    }

    fn open_lobby(&mut self) {
        self.menu = None;
        self.lobby = Some(online::Lobby::new());
    }

    fn leave_online(&mut self) {
        if let Some(mut o) = self.online.take() {
            o.leave();
        }
        self.lobby = None;
        self.bot_flashes.clear();
        self.bot_callout = None;
        self.callout = None;
    }

    fn step_online(&mut self, dt: f64) {
        let Some(o) = &mut self.online else { return };
        o.step(dt);
        let opp = o.duel_opponent();
        self.bot_flashes = opp.and_then(|p| o.flashes.get(&p).cloned()).unwrap_or_default();
        if let Some(c) = opp.and_then(|p| o.callouts.remove(&p)) {
            self.bot_callout = Some(c);
        }
    }

    fn lobby_key(&mut self, ev: KeyEvent) {
        let name = self.player_name();
        let Some(lobby) = &mut self.lobby else { return };
        if !matches!(ev.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
            return;
        }
        let ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
        match ev.code {
            KeyCode::Esc => {
                if !lobby.back() {
                    self.lobby = None;
                    self.open_menu();
                }
            }
            KeyCode::Up | KeyCode::Down => {
                if let online::Stage::Choose(sel) = &mut lobby.stage {
                    let d = if ev.code == KeyCode::Up { online::CHOICES - 1 } else { 1 };
                    *sel = (*sel + d) % online::CHOICES;
                }
            }
            KeyCode::Backspace if lobby.editing_field().is_some() => {
                if lobby.editing_field() == Some(online::PORT_ROW) {
                    self.settings.host_port /= 10;
                } else {
                    self.settings.public_ip.pop();
                }
                self.save();
            }
            KeyCode::Char(c) if lobby.editing_field() == Some(online::PORT_ROW) && c.is_ascii_digit() => {
                let port = self.settings.host_port as u32 * 10 + c.to_digit(10).unwrap_or(0);
                self.settings.host_port = u16::try_from(port).unwrap_or(self.settings.host_port);
                self.save();
            }
            KeyCode::Char(c) if lobby.editing_field() == Some(online::PUBLIC_ROW) && (c.is_ascii_hexdigit() || c == '.' || c == ':') => {
                self.settings.public_ip.push(c);
                self.save();
            }
            KeyCode::Left | KeyCode::Right if matches!(lobby.stage, online::Stage::Choose(_)) => {
                use riceltris_net::protocol::Passthrough;
                self.settings.passthrough = match self.settings.passthrough {
                    Passthrough::Full => Passthrough::Zero,
                    Passthrough::Zero => Passthrough::Full,
                };
                self.save();
            }
            KeyCode::Enter => {
                let config = self.settings.config();
                let opened = match lobby.stage {
                    online::Stage::Choose(_) => {
                        lobby.choose(&name, &config, seed(), self.settings.passthrough, self.settings.host_options())
                    }
                    online::Stage::Join => lobby.submit(&name, &config),
                };
                if let Some(o) = opened {
                    self.enter_room(o);
                }
            }
            KeyCode::Backspace if ctrl => lobby.input.clear(),
            KeyCode::Backspace => {
                lobby.input.pop();
            }
            KeyCode::Char('u') if ctrl => lobby.input.clear(),
            KeyCode::Char(c) if !ctrl => lobby.type_text(&c.to_string()),
            _ => {}
        }
    }

    fn enter_room(&mut self, o: online::Online) {
        self.release_all();
        self.emu.clear();
        self.lobby = None;
        self.menu = None;
        self.online = Some(o);
        self.flashes.clear();
        self.bot_flashes.clear();
        self.callout = None;
        self.bot_callout = None;
    }

    fn online_wants(&self, ev: &KeyEvent) -> bool {
        let Some(o) = &self.online else { return false };
        if o.chatting {
            return true;
        }
        let down = matches!(ev.kind, KeyEventKind::Press | KeyEventKind::Repeat);
        if o.panel() {
            return down && ev.code != KeyCode::Esc;
        }
        down && ev.code == KeyCode::Enter
    }

    fn online_key(&mut self, ev: KeyEvent) {
        let Some(o) = &mut self.online else { return };
        if !matches!(ev.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
            return;
        }
        let ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
        if o.chatting {
            match ev.code {
                KeyCode::Esc => o.cancel_typing(),
                KeyCode::Enter => o.submit(),
                KeyCode::Tab => o.copy(),
                KeyCode::Backspace if ctrl => o.input.clear(),
                KeyCode::Char('u') if ctrl => o.input.clear(),
                KeyCode::Backspace => {
                    o.input.pop();
                }
                KeyCode::Char(c) if !ctrl => o.type_text(&c.to_string()),
                _ => {}
            }
            return;
        }
        if o.room.closed().is_some() {
            if ev.code == KeyCode::Enter {
                self.leave_online();
            }
            return;
        }
        if !o.panel() {
            if ev.code == KeyCode::Enter {
                o.begin_chat();
                self.inputs.clear();
                self.emu.clear();
            }
            return;
        }
        match ev.code {
            KeyCode::Up => o.nav(-1),
            KeyCode::Down => o.nav(1),
            KeyCode::Left => o.adjust(-1),
            KeyCode::Right => o.adjust(1),
            KeyCode::Enter => o.activate(),
            KeyCode::Delete | KeyCode::Backspace => o.kick_selected(),
            KeyCode::Tab => o.copy(),
            KeyCode::Char('t' | '/') => o.begin_chat(),
            _ => {}
        }
    }

    fn player_name(&self) -> String {
        if self.settings.name.trim().is_empty() { online::player_name() } else { self.settings.name.clone() }
    }

    fn start_replay(&mut self, rep: riceltris_core::replay::Replay) {
        self.stop_replay();
        let pb = riceltris_core::replay::Playback::new(rep);
        let game = std::mem::replace(&mut self.game, pb.game.clone());
        self.rest_bot();
        let bot = self.bot.take();
        self.replay = Some(ReplayView { pb, saved: Some((game, bot)), pending: 0.0 });
        self.callout = None;
        self.bot_callout = None;
        self.flashes.clear();
        self.bot_flashes.clear();
        self.menu = None;
        self.replay_list = None;
    }

    fn practice(&mut self) {
        let Some(mut r) = self.replay.take() else { return };
        r.pb.paused = true;
        let mut game = r.pb.game.sandbox();
        if let Some((mine, _)) = &r.saved {
            let (src, c) = (mine.config(), game.config_mut());
            (c.das_ms, c.arr_ms, c.sdf) = (src.das_ms, src.arr_ms, src.sdf);
        }
        self.game = game;
        self.practice = Some(r);
        self.callout = None;
        self.bot_callout = None;
        self.flashes.clear();
        self.bot_flashes.clear();
        self.inputs.clear();
    }

    fn back_to_replay(&mut self) {
        let Some(r) = self.practice.take() else { return };
        self.game = r.pb.game.clone();
        self.replay = Some(r);
        self.callout = None;
        self.flashes.clear();
        self.inputs.clear();
    }

    fn stop_replay(&mut self) {
        if let Some(r) = self.practice.take() {
            self.replay = Some(r);
        }
        if let Some(mut r) = self.replay.take() {
            if let Some((game, bot)) = r.saved.take() {
                self.game = game;
                self.bot = bot;
            }
            self.callout = None;
            self.bot_callout = None;
        }
    }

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
        r.pb.game.drain_events().for_each(drop);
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
            KeyCode::Char('z') => {
                self.practice();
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
                    let path = &list.entries[list.sel].path;
                    match std::fs::remove_file(path) {
                        Ok(()) => {
                            list.entries.remove(list.sel);
                            list.sel = list.sel.min(list.entries.len().saturating_sub(1));
                        }
                        Err(e) => self.notice = Some(format!("could not delete {}: {e}", path.display())),
                    }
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
        let result = match self.online.as_ref().filter(|o| o.game().is_some()) {
            Some(o) => replays::save(self.game(), o.duel_opponent().and_then(|p| o.room.board(p))),
            None => replays::save(&self.game, self.bot.as_ref().map(|b| &b.game)),
        };
        match result {
            Ok(path) => self.last_replay = self.online.is_none().then_some(path),
            Err(e) => self.notice = Some(e),
        }
    }

    pub fn can_paint(&self) -> bool {
        self.online.is_none() && self.replay.is_none() && self.menu.is_none() && self.replay_list.is_none() && self.game.can_paint()
    }

    fn on_mouse(&mut self, ev: MouseEvent) {
        if !self.can_paint() {
            self.painting = None;
            return;
        }
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => self.painting = Some(self.brush),
            MouseEventKind::Down(MouseButton::Right) => self.painting = Some(riceltris_core::board::cell::EMPTY),
            MouseEventKind::Drag(_) => {}
            _ => {
                self.painting = None;
                return;
            }
        }
        let (Some(value), Some((x0, y0, size))) = (self.painting, self.board_origin.get()) else { return };
        let (Some(dx), Some(dy)) = (ev.column.checked_sub(x0), ev.row.checked_sub(y0)) else { return };
        let (x, y) = (dx as usize / size, dy as usize * 2 / size);
        if x < riceltris_core::WIDTH && y < riceltris_core::EXPORT_HEIGHT {
            self.game.paint(x as u8, y as u8, value);
        }
    }

    fn sync_mouse(&mut self) -> io::Result<()> {
        let want = self.can_paint();
        if want != self.mouse_on {
            self.mouse_on = want;
            if want {
                execute!(io::stdout(), EnableMouseCapture)?;
            } else {
                execute!(io::stdout(), DisableMouseCapture)?;
            }
        }
        Ok(())
    }

    fn warn_danger(&mut self) {
        let danger = self.replay.is_none() && self.game().placing_tops_out();
        if danger && !self.was_danger {
            self.audio.play(riceltris_core::sfx::Cue { name: "danger", variant: 0 });
        }
        self.was_danger = danger;
    }

    pub fn can_watch_last(&self) -> bool {
        self.last_replay.is_some()
            && self.online.is_none()
            && self.replay.is_none()
            && matches!(self.game.state(), GameState::Finished | GameState::TopOut)
    }

    fn watch_last(&mut self) {
        let Some(path) = self.last_replay.clone() else { return };
        match replays::load(&path) {
            Ok(rep) => self.start_replay(rep),
            Err(e) => self.notice = Some(e),
        }
    }

    fn source(&mut self, name: String) -> u8 {
        let n = self.sources.len();
        *self.sources.entry(name).or_insert((n % 256) as u8)
    }

    fn send(&mut self, source: String, action: GameAction, pressed: bool) {
        let source_id = self.source(source);
        self.push(ActionEvent { action, pressed, source_id });
    }

    fn emulated_press(&mut self, name: &str, action: GameAction) {
        let source = format!("k:{name}");
        if let Some(out) = self.emu.press(name, Instant::now()) {
            self.emulated(source, action, out);
        }
    }

    fn emulated(&mut self, source: String, action: GameAction, out: Out) {
        let source_id = self.source(source);
        match out {
            Out::Tap => {
                self.push(ActionEvent { action, pressed: true, source_id });
                self.push(ActionEvent { action, pressed: false, source_id });
            }
            Out::Hold(held) => self.resume_hold(action, source_id, held.as_secs_f64() * 1000.0),
            Out::Release => self.push(ActionEvent { action, pressed: false, source_id }),
        }
    }

    fn expire_emulated(&mut self) {
        if self.releases {
            return;
        }
        let mut out = Vec::new();
        self.emu.expire(Instant::now(), &mut out);
        for (name, o) in out {
            if self.menu.is_none()
                && self.online.as_ref().is_none_or(|o| !o.chatting)
                && let Some(action) = self.settings.key_action(&name)
            {
                self.emulated(format!("k:{name}"), action, o);
            }
        }
    }

    fn save(&mut self) {
        self.notice = self.settings.save().err().map(|e| format!("could not save settings: {e}"));
    }

    fn new_game(&mut self) {
        self.stop_replay();
        self.leave_online();
        self.game = Game::new(self.settings.config(), seed());
        self.callout = None;
        self.sync_bot();
    }

    fn sync_bot(&mut self) {
        if self.game.config().mode != GameMode::Versus {
            self.bot = None;
            return;
        }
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

    /// Runs what is being played or watched up to now.
    fn step(&mut self, last: &mut Instant) {
        let now = Instant::now();
        let dt = (now - std::mem::replace(last, now)).as_secs_f64();
        if self.online.is_some() {
            self.step_online(dt);
        } else if self.menu.is_none() && self.replay_list.is_none() {
            if self.replay.is_some() {
                self.step_replay(dt);
            } else {
                self.game.tick(dt);
                self.step_versus(dt);
            }
        }
    }

    /// Whether nothing on screen moves until something is pressed.
    fn still(&self) -> bool {
        if self.online.is_some() {
            return false;
        }
        if self.menu.is_some() || self.replay_list.is_some() || self.lobby.is_some() {
            return true;
        }
        let over = matches!(self.game.state(), GameState::Finished | GameState::TopOut);
        self.replay.is_none() && over && self.flashes.is_empty() && self.bot_flashes.is_empty()
    }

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

    /// Gives back the memory of the bot's search while its game is left for the menu or a replay.
    fn rest_bot(&mut self) {
        if let Some(bot) = &mut self.bot {
            bot.rest();
        }
    }

    fn open_menu(&mut self) {
        self.rest_bot();
        self.release_all();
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
            Some(Item::Das) => {
                st.das_ms = (st.das_ms + d * if fine { 1.0 } else { 5.0 }).clamp(0.0, settings::MAX_DAS_MS)
            }
            Some(Item::Arr) => st.arr_ms = (st.arr_ms + d).clamp(0.0, settings::MAX_ARR_MS),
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
                if st.bot_turn_based {
                    if dir > 0 {
                        st.bot_turn_based = false;
                        st.bot_pps = settings::MIN_BOT_PPS;
                    }
                } else {
                    let next = st.bot_pps + d * if fine { 0.1 } else { 0.5 };
                    if next < settings::MIN_BOT_PPS - 1e-9 {
                        st.bot_turn_based = true;
                    } else {
                        st.bot_pps = ((next * 10.0).round() / 10.0).clamp(settings::MIN_BOT_PPS, settings::MAX_BOT_PPS);
                    }
                }
                self.save();
                return;
            }
            Some(Item::Sdf) => st.sdf = settings::step_sdf(st.sdf, dir),
            Some(Item::InputDisplay) => st.input_display = !st.input_display,
            Some(Item::VersusIntro) => st.versus_intro = !st.versus_intro,
            Some(Item::Volume) => {
                st.volume = (st.volume + d * if fine { 1.0 } else { 10.0 }).clamp(0.0, 100.0);
                self.audio.set_volume(st.volume as f32 / 100.0);
                self.audio.new_frame();
                self.audio.play(riceltris_core::sfx::Cue { name: "rotate", variant: 0 });
                self.save();
                return;
            }
            Some(Item::SoundPack) => {
                let mut names = vec![String::new()];
                names.extend(
                    riceltris_core::sfx::Voice::ALL.iter().skip(1).map(|v| format!("{}{}", audio::VOICE_PREFIX, v.name())),
                );
                names.extend(audio::list_packs());
                st.sound_pack = cycle(&names, &st.sound_pack, dir);
                self.notice = self.audio.load_pack(&st.sound_pack).err().map(|e| format!("sound pack: {e}"));
                self.audio.new_frame();
                self.audio.play(riceltris_core::sfx::Cue { name: "line_clear", variant: 4 });
                self.save();
                return;
            }
            Some(Item::Skin) => {
                st.skin = cycle(&skins::choices(), &st.skin, dir);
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
                self.new_game();
                return;
            }
            _ => return,
        }
        self.settings.apply_handling(self.game.config_mut());
        let config = self.settings.config();
        if let Some(o) = &mut self.online {
            o.room.set_handling(&config);
        }
        self.save();
    }

    fn activate(&mut self) {
        match self.selected() {
            Some(Item::Resume) => self.close_menu(),
            Some(Item::Multiplayer) => {
                if self.online.is_some() {
                    self.leave_online();
                    self.close_menu();
                } else {
                    self.open_lobby();
                }
            }
            Some(Item::Randomizer | Item::InputDisplay | Item::VersusIntro) => self.adjust(1, false),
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
            Some(Item::About) => self.about = Some(0),
            Some(Item::Scoring) => self.scoring = true,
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
        if self.lobby.is_some() {
            self.lobby_key(ev);
            return;
        }
        if self.scoring {
            if down && matches!(ev.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                self.scoring = false;
            }
            return;
        }
        if let Some(scroll) = &mut self.about {
            if down {
                let max = self.about_max.get();
                match ev.code {
                    KeyCode::Up => *scroll = scroll.saturating_sub(1),
                    KeyCode::Down => *scroll = scroll.saturating_add(1).min(max),
                    KeyCode::PageUp => *scroll = scroll.saturating_sub(10),
                    KeyCode::PageDown => *scroll = scroll.saturating_add(10).min(max),
                    KeyCode::Home => *scroll = 0,
                    KeyCode::End => *scroll = max,
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.about = None,
                    _ => {}
                }
            }
            return;
        }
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
                if ev.code != KeyCode::Esc
                    && let Some(name) = key_name(ev.code)
                {
                    self.settings.bind_key(action, &name);
                    self.save();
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
        if self.online_wants(&ev) {
            self.online_key(ev);
            return;
        }
        if ev.code == KeyCode::Esc {
            if ev.kind == KeyEventKind::Press {
                if self.practice.is_some() {
                    self.back_to_replay();
                } else {
                    self.open_menu();
                }
            }
            return;
        }
        let Some(name) = key_name(ev.code) else { return };
        let action = self.settings.key_action(&name);
        if let (None, KeyEventKind::Press, KeyCode::Char(c @ '0'..='8')) = (action, ev.kind, ev.code)
            && self.can_paint()
        {
            self.brush = c as u8 - b'0';
            return;
        }
        if action.is_none() && ev.kind == KeyEventKind::Press && matches!(ev.code, KeyCode::Char('w' | 'W')) && self.can_watch_last() {
            self.watch_last();
            return;
        }
        let Some(action) = action else { return };
        if !self.releases {
            if ev.kind == KeyEventKind::Press {
                self.emulated_press(&name, action);
            }
            return;
        }
        match ev.kind {
            KeyEventKind::Press => self.send(format!("k:{name}"), action, true),
            KeyEventKind::Release => self.send(format!("k:{name}"), action, false),
            KeyEventKind::Repeat => {}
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
        self.push(ActionEvent { action, pressed: ev.pressed, source_id });
    }

    fn on_paste(&mut self, text: &str) {
        if let Some(lobby) = &mut self.lobby {
            lobby.type_text(text);
        } else if let Some(o) = &mut self.online {
            o.type_text(text);
        }
    }

    fn drain_events(&mut self) {
        let now = Instant::now();
        self.flashes.retain(|(_, t)| now - *t < ui::FLASH_TIME);
        let mut restarted = false;
        let events: Vec<GameEvent> = match self.online.as_mut() {
            Some(o) => o.room.drain_game_events(),
            None => self.game.drain_events().collect(),
        };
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
                        bot.grant_turn();
                    }
                }
                GameEvent::Restarted => restarted = true,
                GameEvent::Finished | GameEvent::TopOut if self.replay.is_none() && self.practice.is_none() => self.save_replay(),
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
    update::record_startup_exe();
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
    execute!(io::stdout(), EnableBracketedPaste)?;
    let mut app = App::new(releases);
    if let Some(rep) = START_REPLAY.with(|r| r.borrow_mut().take()) {
        app.start_replay(rep);
    }
    let result = run(&mut terminal, &mut app);
    app.leave_online();
    let _ = execute!(io::stdout(), DisableBracketedPaste, DisableMouseCapture);
    let popped = if enhanced { execute!(io::stdout(), PopKeyboardEnhancementFlags) } else { Ok(()) };
    ratatui::restore();
    result?;
    popped?;
    if app.restart {
        let Err(e) = update::restart();
        return Err(e);
    }
    Ok(())
}

/// How long to wait for a key before the next turn of the loop, with the next picture due after `due`. A key ends the
/// wait, so this only decides how soon everything else is seen to.
fn patience(app: &App, acted: bool, due: Duration) -> Duration {
    // What was just pressed is to show at once, and nothing tells of a pad's button or a room's news but asking.
    let most = if acted || app.online.is_some() || (app.pads.any() && !app.still()) {
        POLL
    } else if app.emu.busy() {
        POLL_REPEATS
    } else if app.pads.any() {
        DRAW_EVERY
    } else {
        due
    };
    due.clamp(POLL, most.max(POLL))
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut last_tick = Instant::now();
    let mut last_draw: Option<Instant> = None;
    let mut pad_events = Vec::new();
    // Something was pressed since the last picture.
    let mut acted = false;
    let mut last_act: Option<Instant> = None;
    while !app.quit {
        let every = if acted || (!app.still() && last_act.is_some_and(|t| t.elapsed() < KEYS_FOR)) {
            DRAW_EVERY
        } else if app.still() {
            DRAW_STILL
        } else {
            DRAW_LIVE
        };
        let due = last_draw.map_or(Duration::ZERO, |t| every.saturating_sub(t.elapsed()));
        let ready = event::poll(patience(app, acted, due))?;
        // The game catches up on the wait first, so that a key counts from when it was pressed and not from before it.
        app.step(&mut last_tick);
        if ready {
            acted = true;
            loop {
                match event::read()? {
                    Event::Key(k) => app.on_key(k),
                    Event::Paste(text) => app.on_paste(&text),
                    Event::Mouse(m) => app.on_mouse(m),
                    _ => {}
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
            acted = true;
            app.on_pad(ev);
        }
        app.drain_events();
        app.warn_danger();
        app.sync_mouse()?;
        if acted {
            last_act = Some(Instant::now());
        }
        let every = if acted { DRAW_EVERY } else { every };
        if last_draw.is_none_or(|t| t.elapsed() >= every) {
            terminal.draw(|f| ui::draw(f, app))?;
            last_draw = Some(Instant::now());
            acted = false;
        }
    }
    Ok(())
}

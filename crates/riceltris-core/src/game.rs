use crate::board::{BUFFER_HEIGHT, Board, EXPORT_HEIGHT, EXPORT_TOP, LEEWAY_ROWS, WIDTH, cell};
use crate::events::{ClearInfo, GameEvent, Impact, SoundEvent, Spin};
use crate::finesse;
use crate::input::{ActionEvent, Edge, GameAction, InputState};
use crate::piece::{ActivePiece, PieceKind, kicks};
use crate::replay::{Entry, Op};
use crate::rng::{Bag, Randomizer, Rng};
use crate::stats::{History, NO_CHAIN, Sample, Stats};

pub const FRAME_MS: f64 = 1000.0 / 60.0;
pub const CHEESE_VISIBLE_ROWS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Zen,
    Sprint { lines: u32 },
    Cheese { rows: u32 },
    Versus,
    Blitz { secs: u32 },
}

impl GameMode {
    pub const SPRINT_40: GameMode = GameMode::Sprint { lines: 40 };
    pub const BLITZ_2MIN: GameMode = GameMode::Blitz { secs: 120 };

    pub fn name(self) -> String {
        match self {
            GameMode::Zen => "Zen".into(),
            GameMode::Sprint { lines } => format!("{lines}L Sprint"),
            GameMode::Cheese { rows } => format!("Cheese Race {rows}"),
            GameMode::Versus => "Versus Cold Clear".into(),
            GameMode::Blitz { secs } if secs % 60 == 0 => format!("Blitz {}:00", secs / 60),
            GameMode::Blitz { secs } => format!("Blitz {secs}s"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub mode: GameMode,
    pub gravity_ms: f64,
    pub das_ms: f64,
    pub arr_ms: f64,
    pub sdf: f64,
    pub lock_delay_ms: f64,
    pub lock_reset_limit: u32,
    pub countdown_steps: u32,
    pub countdown_step_ms: f64,
    pub step_ms: f64,
    pub randomizer: Randomizer,
    pub attack_percent: u32,
    pub garbage: GarbageStyle,
    pub map: Vec<[u8; WIDTH]>,
    pub hold: bool,
    pub previews: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GarbageStyle {
    #[default]
    Clean,
    Messy,
    Bombs,
}

impl GarbageStyle {
    pub const ALL: [GarbageStyle; 3] = [GarbageStyle::Clean, GarbageStyle::Messy, GarbageStyle::Bombs];

    pub fn id(self) -> &'static str {
        match self {
            GarbageStyle::Clean => "clean",
            GarbageStyle::Messy => "messy",
            GarbageStyle::Bombs => "bombs",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            GarbageStyle::Clean => "Clean",
            GarbageStyle::Messy => "Messy",
            GarbageStyle::Bombs => "Bombs",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            GarbageStyle::Clean => "each attack's rows share one gap",
            GarbageStyle::Messy => "every garbage row has its own gap",
            GarbageStyle::Bombs => "gaps hold bombs: clear a bomb row to send 1 extra line",
        }
    }
}

pub const MIN_ATTACK_PERCENT: u32 = 0;
pub const MAX_ATTACK_PERCENT: u32 = 400;
pub const MAX_PREVIEWS: u32 = 5;
/// A piece falls all the way as soon as it appears.
pub const INSTANT_GRAVITY_MS: f64 = 0.0;
/// Pieces only fall when the player drops them.
pub const NO_GRAVITY_MS: f64 = 1e9;

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: GameMode::SPRINT_40,
            gravity_ms: 1000.0,
            das_ms: 100.0,
            arr_ms: 0.0,
            sdf: f64::INFINITY,
            lock_delay_ms: 500.0,
            lock_reset_limit: 15,
            countdown_steps: 3,
            countdown_step_ms: 700.0,
            step_ms: 1.0,
            randomizer: Randomizer::SevenBag,
            attack_percent: 100,
            garbage: GarbageStyle::Clean,
            map: Vec::new(),
            hold: true,
            previews: MAX_PREVIEWS,
        }
    }
}

pub const COMBO_BONUS: [u32; 12] = [0, 0, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4];
pub const B2B_BONUS: u32 = 1;
pub const ALL_CLEAR_BONUS: u32 = 10;

pub fn base_attack(spin: Spin, lines: u32) -> u32 {
    match (spin, lines) {
        (_, 0) => 0,
        (Spin::Full, n) => 2 * n,
        (Spin::Mini, n) => n - 1,
        (Spin::None, 4..) => 4,
        (Spin::None, n) => n - 1,
    }
}

pub fn combo_bonus(combo: u32) -> u32 {
    COMBO_BONUS[(combo as usize).min(COMBO_BONUS.len() - 1)]
}

pub fn attack_table() -> Vec<(String, u32)> {
    let mut rows = Vec::new();
    for (name, n) in [("Single", 1), ("Double", 2), ("Triple", 3), ("Quad", 4)] {
        rows.push((name.to_string(), base_attack(Spin::None, n)));
    }
    for (name, n) in [("Single", 1), ("Double", 2), ("Triple", 3)] {
        rows.push((format!("T-Spin {name}"), base_attack(Spin::Full, n)));
    }
    for (name, n) in [("Single", 1), ("Double", 2)] {
        rows.push((format!("T-Spin Mini {name}"), base_attack(Spin::Mini, n)));
    }
    for (name, n) in [("Single", 1), ("Double", 2), ("Triple", 3)] {
        rows.push((format!("Other spin {name}"), base_attack(Spin::Mini, n)));
    }
    rows
}

/// Takes whole steps out of a backlog of time, at most `limit` of them.
pub(crate) fn take_steps(backlog_ms: &mut f64, step_ms: f64, limit: u64) -> u64 {
    if step_ms == 1.0 {
        let n = (*backlog_ms as u64).min(limit);
        *backlog_ms -= n as f64;
        return n;
    }
    let mut n = 0;
    while *backlog_ms >= step_ms && n < limit {
        *backlog_ms -= step_ms;
        n += 1;
    }
    n
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Countdown,
    Playing,
    Finished,
    TopOut,
}

const MAX_BACKLOG_MS: f64 = 250.0;
const GARBAGE_SEED_SALT: u64 = 0x9E37_79B9_7F4A_7C15;
const RESTART_SEED_MULTIPLIER: u64 = 6364136223846793005;
const RESTART_SEED_INCREMENT: u64 = 1442695040888963407;
const T_SPIN_FULL_KICK: usize = 4;

#[derive(Clone, Debug)]
pub struct Game {
    config: Config,
    seed: u64,
    board: Board,
    bag: Bag,
    garbage_rng: Rng,
    active: ActivePiece,
    hold: Option<PieceKind>,
    hold_used: bool,
    state: GameState,
    stats: Stats,
    history: History,
    events: Vec<GameEvent>,

    input: InputState,
    pressed_at_ms: [f64; GameAction::COUNT],
    shift_dir: i32,
    das_held_ms: f64,
    arr_acc_ms: f64,
    gravity_acc_ms: f64,
    held_in_place: bool,
    lock_ms: f64,
    lock_resets: u32,
    lowest_y: i32,
    accumulator_ms: f64,
    countdown_ms: f64,

    last_rotation_kick: Option<usize>,
    piece_inputs: u32,
    soft_dropped: bool,
    garbage_spawned: u32,
    last_hole: Option<usize>,
    pending_garbage: Vec<u32>,
    outgoing: u32,
    steps: u64,
    log: Vec<Entry>,
    recording: bool,
}

impl Game {
    pub fn new(config: Config, seed: u64) -> Self {
        let mut bag = Bag::with_randomizer(seed, config.randomizer);
        let first = bag.draw();
        let mut game = Self {
            config,
            seed,
            board: Board::default(),
            bag,
            garbage_rng: Rng::new(seed ^ GARBAGE_SEED_SALT),
            active: ActivePiece::spawn(first),
            hold: None,
            hold_used: false,
            state: GameState::Countdown,
            stats: Stats::new(),
            history: History::default(),
            events: Vec::new(),
            input: InputState::default(),
            shift_dir: 0,
            pressed_at_ms: [f64::NEG_INFINITY; GameAction::COUNT],
            das_held_ms: 0.0,
            arr_acc_ms: 0.0,
            gravity_acc_ms: 0.0,
            held_in_place: false,
            lock_ms: 0.0,
            lock_resets: 0,
            lowest_y: 0,
            accumulator_ms: 0.0,
            countdown_ms: 0.0,
            last_rotation_kick: None,
            piece_inputs: 0,
            soft_dropped: false,
            garbage_spawned: 0,
            last_hole: None,
            pending_garbage: Vec::new(),
            outgoing: 0,
            steps: 0,
            log: Vec::new(),
            recording: true,
        };
        let map = game.config.map.clone();
        game.board.load_bottom(&map);
        game.refill_cheese();
        game.spawn(first);
        let steps = game.config.countdown_steps;
        if steps > 0 && game.config.countdown_step_ms > 0.0 {
            game.countdown_ms = steps as f64 * game.config.countdown_step_ms;
            game.events.push(GameEvent::Countdown(steps));
        } else {
            game.state = GameState::Playing;
            game.events.push(GameEvent::Started);
        }
        game
    }

    pub fn sandbox(&self) -> Game {
        let mut g = self.clone();
        g.config.mode = GameMode::Zen;
        g.config.countdown_steps = 0;
        g.state = GameState::Playing;
        g.stats = Stats::new();
        g.history = History::default();
        g.release_all();
        g.events.clear();
        g.log.clear();
        g.recording = true;
        g.steps = 0;
        g.accumulator_ms = 0.0;
        g.pending_garbage.clear();
        g.outgoing = 0;
        g.pressed_at_ms = [f64::NEG_INFINITY; GameAction::COUNT];
        let kind = g.active.kind;
        g.active = ActivePiece::spawn(kind);
        let cells: Vec<_> = g.active.cells().collect();
        for (x, y) in cells {
            g.board.set(x, y, cell::EMPTY);
        }
        g.spawn(kind);
        g.events.push(GameEvent::Started);
        g
    }

    pub fn restart(&mut self) {
        let seed = self.seed.wrapping_mul(RESTART_SEED_MULTIPLIER).wrapping_add(RESTART_SEED_INCREMENT);
        let recording = self.recording;
        *self = Game::new(self.config.clone(), seed);
        self.recording = recording;
        self.events.push(GameEvent::Restarted);
    }

    fn record(&mut self, op: Op) {
        if self.recording {
            self.log.push(Entry { step: self.steps, op });
        }
    }

    /// For a game that is itself a replay, whose moves are on record already.
    pub(crate) fn stop_recording(&mut self) {
        self.recording = false;
    }

    pub fn log(&self) -> &[Entry] {
        &self.log
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    pub fn step_once(&mut self) {
        self.steps += 1;
        self.step(self.config.step_ms);
    }

    pub fn push_input(&mut self, ev: ActionEvent) {
        self.record(Op::Input(ev));
        let Some(edge) = self.input.apply(ev) else { return };
        if edge == Edge::Pressed {
            self.pressed_at_ms[ev.action as usize] = self.stats.elapsed_ms;
        }
        if ev.action == GameAction::Restart {
            if edge == Edge::Pressed {
                self.restart();
            }
            return;
        }
        match self.state {
            GameState::Countdown => {
                match (ev.action, edge) {
                    (GameAction::MoveLeft, Edge::Pressed) => self.charge_shift(-1),
                    (GameAction::MoveRight, Edge::Pressed) => self.charge_shift(1),
                    (GameAction::MoveLeft, Edge::Released) => self.end_shift(-1),
                    (GameAction::MoveRight, Edge::Released) => self.end_shift(1),
                    _ => {}
                }
                return;
            }
            GameState::Playing => {}
            _ => return,
        }
        if edge == Edge::Pressed {
            self.stats.inputs += 1;
        }
        match (ev.action, edge) {
            (GameAction::MoveLeft, Edge::Pressed) => self.start_shift(-1),
            (GameAction::MoveRight, Edge::Pressed) => self.start_shift(1),
            (GameAction::MoveLeft, Edge::Released) => self.end_shift(-1),
            (GameAction::MoveRight, Edge::Released) => self.end_shift(1),
            (GameAction::SoftDrop, Edge::Pressed) => {
                self.soft_dropped = true;
                self.events.push(GameEvent::Sound(SoundEvent::SoftDrop));
                if self.config.sdf.is_infinite() {
                    while self.fall() {}
                }
            }
            (GameAction::HardDrop, Edge::Pressed) => self.hard_drop(),
            (GameAction::RotateCw, Edge::Pressed) => self.rotate(1),
            (GameAction::RotateCcw, Edge::Pressed) => self.rotate(3),
            (GameAction::Rotate180, Edge::Pressed) => self.rotate(2),
            (GameAction::Hold, Edge::Pressed) => self.hold_piece(),
            _ => {}
        }
    }

    pub fn resume_hold(&mut self, action: GameAction, source_id: u8, held_ms: f64) {
        self.record(Op::ResumeHold { action, source_id, held_ms });
        let ev = ActionEvent { action, pressed: true, source_id };
        if self.input.apply(ev) != Some(Edge::Pressed) {
            return;
        }
        if !matches!(self.state, GameState::Playing | GameState::Countdown) {
            return;
        }
        let dir = match action {
            GameAction::MoveLeft => -1,
            GameAction::MoveRight => 1,
            _ => return,
        };
        self.shift_dir = dir;
        self.das_held_ms = held_ms;
        self.arr_acc_ms = 0.0;
    }

    fn charge_shift(&mut self, dir: i32) {
        self.shift_dir = dir;
        self.das_held_ms = 0.0;
        self.arr_acc_ms = 0.0;
    }

    fn start_shift(&mut self, dir: i32) {
        self.piece_inputs += 1;
        self.shift_dir = dir;
        self.das_held_ms = 0.0;
        self.arr_acc_ms = 0.0;
        if self.shift(dir) {
            self.events.push(GameEvent::Sound(SoundEvent::Move));
        }
    }

    fn end_shift(&mut self, dir: i32) {
        if self.shift_dir != dir {
            return;
        }
        let other = if dir < 0 { GameAction::MoveRight } else { GameAction::MoveLeft };
        self.shift_dir = if self.input.is_held(other) { -dir } else { 0 };
        self.das_held_ms = 0.0;
        self.arr_acc_ms = 0.0;
    }

    pub fn tick(&mut self, dt_secs: f64) {
        self.accumulator_ms = (self.accumulator_ms + dt_secs * 1000.0).min(MAX_BACKLOG_MS);
        let steps = take_steps(&mut self.accumulator_ms, self.config.step_ms, u64::MAX);
        self.advance_steps(steps);
    }

    /// The same as `n` calls of `step_once`, but quick through the time when nothing moves.
    pub(crate) fn advance_steps(&mut self, mut n: u64) {
        while n > 0 {
            let idle = self.skip_idle(n);
            n -= idle;
            if n > 0 {
                self.step_once();
                n -= 1;
            }
        }
    }

    /// Jumps over up to `limit` steps that would only move clocks on, and returns how many. Stops
    /// short of any step in which a clock runs out.
    fn skip_idle(&mut self, limit: u64) -> u64 {
        if matches!(self.state, GameState::Finished | GameState::TopOut) {
            self.steps += limit;
            return limit;
        }
        // Whole milliseconds add up to the same in one go as one by one; fractions might round differently.
        if self.config.step_ms != 1.0 {
            return 0;
        }
        let before = |clock: f64, end: f64| if clock.fract() == 0.0 { ((end - clock).ceil() - 1.0).max(0.0) as u64 } else { 0 };
        let shifting = self.shift_dir != 0;
        if self.state == GameState::Countdown {
            let next_number = (self.countdown().unwrap_or(1) - 1) as f64 * self.config.countdown_step_ms;
            let mut idle = before(-self.countdown_ms, -next_number).saturating_sub(1).min(limit);
            if shifting {
                idle = idle.min(before(self.das_held_ms, f64::INFINITY));
                self.das_held_ms += idle as f64;
            }
            self.countdown_ms -= idle as f64;
            self.steps += idle;
            return idle;
        }

        let mut idle = limit.min(before(self.stats.elapsed_ms, self.history.next_ms()));
        if let GameMode::Blitz { secs } = self.config.mode {
            idle = idle.min(before(self.stats.elapsed_ms, secs as f64 * 1000.0));
        }
        if shifting {
            idle = idle.min(before(self.das_held_ms, self.config.das_ms));
        }
        let falling = !self.held_in_place;
        if falling && self.input.is_held(GameAction::SoftDrop) {
            return 0;
        }
        if idle == 0 {
            return 0;
        }
        if falling {
            idle = idle.min(before(self.gravity_acc_ms, self.gravity_ms()));
            let grounded = self.grounded();
            if grounded {
                idle = idle.min(before(self.lock_ms, self.config.lock_delay_ms));
            }
            if idle == 0 {
                return 0;
            }
            self.gravity_acc_ms += idle as f64;
            self.lock_ms = if grounded { self.lock_ms + idle as f64 } else { 0.0 };
        }
        if shifting {
            self.das_held_ms += idle as f64;
        }
        self.stats.elapsed_ms += idle as f64;
        self.steps += idle;
        idle
    }

    fn step(&mut self, dt: f64) {
        if self.state == GameState::Countdown {
            self.step_countdown(dt);
            return;
        }
        if self.state != GameState::Playing {
            return;
        }
        self.stats.elapsed_ms += dt;
        if let GameMode::Blitz { secs } = self.config.mode
            && self.stats.elapsed_ms >= secs as f64 * 1000.0
        {
            self.stats.elapsed_ms = secs as f64 * 1000.0;
            self.state = GameState::Finished;
            self.events.push(GameEvent::Finished);
            self.events.push(GameEvent::Sound(SoundEvent::Win));
            return;
        }
        self.history.record(&self.stats);
        self.step_auto_shift(dt);
        if self.held_in_place {
            return;
        }
        self.step_gravity(dt);
        if self.state == GameState::Playing {
            self.step_lock(dt);
        }
    }

    fn step_countdown(&mut self, dt: f64) {
        if self.shift_dir != 0 {
            self.das_held_ms += dt;
        }
        let before = self.countdown();
        self.countdown_ms -= dt;
        if self.countdown_ms <= 0.0 {
            self.countdown_ms = 0.0;
            self.state = GameState::Playing;
            self.events.push(GameEvent::Started);
        } else if let Some(n) = self.countdown().filter(|&n| Some(n) != before) {
            self.events.push(GameEvent::Countdown(n));
        }
    }

    /// How long is left of the countdown, in ms; 0 once it is over.
    pub fn countdown_ms(&self) -> f64 {
        if self.state == GameState::Countdown { self.countdown_ms } else { 0.0 }
    }

    pub fn countdown(&self) -> Option<u32> {
        (self.state == GameState::Countdown)
            .then(|| (self.countdown_ms / self.config.countdown_step_ms).ceil().max(1.0) as u32)
    }

    fn step_auto_shift(&mut self, dt: f64) {
        let dir = self.shift_dir;
        if dir == 0 {
            return;
        }
        let was_charged = self.das_held_ms >= self.config.das_ms;
        self.das_held_ms += dt;
        if self.das_held_ms < self.config.das_ms {
            return;
        }
        let mut moved = false;
        if self.config.arr_ms <= 0.0 {
            while self.shift(dir) {
                moved = true;
            }
        } else {
            if was_charged {
                self.arr_acc_ms += dt;
            } else {
                moved |= self.shift(dir);
                self.arr_acc_ms = self.das_held_ms - self.config.das_ms;
            }
            while self.arr_acc_ms >= self.config.arr_ms {
                self.arr_acc_ms -= self.config.arr_ms;
                moved |= self.shift(dir);
            }
        }
        if moved {
            self.events.push(GameEvent::Sound(SoundEvent::Move));
        }
    }

    fn step_gravity(&mut self, dt: f64) {
        let soft = self.input.is_held(GameAction::SoftDrop);
        if soft && self.config.sdf.is_infinite() {
            while self.fall() {
                self.stats.score += SOFT_DROP_POINTS;
            }
            return;
        }
        let factor = if soft { self.config.sdf.max(1.0) } else { 1.0 };
        let gravity = self.gravity_ms();
        self.gravity_acc_ms += dt * factor;
        while self.gravity_acc_ms >= gravity {
            self.gravity_acc_ms -= gravity;
            if !self.fall() {
                self.gravity_acc_ms = 0.0;
                break;
            }
            if soft {
                self.stats.score += SOFT_DROP_POINTS;
            }
        }
    }

    fn gravity_ms(&self) -> f64 {
        if !matches!(self.config.mode, GameMode::Blitz { .. }) {
            return self.config.gravity_ms;
        }
        let l = self.stats.level().min(MAX_LEVEL) as f64 - 1.0;
        (self.config.gravity_ms * (0.8 - l * 0.007).powf(l)).max(1.0)
    }

    fn step_lock(&mut self, dt: f64) {
        if !self.grounded() {
            self.lock_ms = 0.0;
            return;
        }
        self.lock_ms += dt;
        if self.lock_ms >= self.config.lock_delay_ms {
            self.lock_piece(None);
        }
    }

    fn grounded(&self) -> bool {
        !self.active.shifted(0, 1).fits(&self.board)
    }

    fn after_move(&mut self) {
        if self.active.y > self.lowest_y {
            self.lowest_y = self.active.y;
            self.lock_resets = 0;
        }
        if self.lock_ms > 0.0 && self.lock_resets < self.config.lock_reset_limit {
            self.lock_ms = 0.0;
            self.lock_resets += 1;
        }
    }

    fn shift(&mut self, dx: i32) -> bool {
        let moved = self.active.shifted(dx, 0);
        if !moved.fits(&self.board) {
            return false;
        }
        self.active = moved;
        self.last_rotation_kick = None;
        self.after_move();
        true
    }

    fn fall(&mut self) -> bool {
        let moved = self.active.shifted(0, 1);
        if !moved.fits(&self.board) {
            return false;
        }
        self.active = moved;
        self.last_rotation_kick = None;
        self.after_move();
        true
    }

    fn rotate(&mut self, delta: u8) {
        self.piece_inputs += 1;
        let from = self.active.rot;
        let to = (from + delta) % 4;
        for (i, &(dx, dy)) in kicks(self.active.kind, from, to).iter().enumerate() {
            let candidate = ActivePiece { rot: to, x: self.active.x + dx, y: self.active.y + dy, ..self.active };
            if candidate.fits(&self.board) {
                self.active = candidate;
                self.last_rotation_kick = Some(i);
                self.after_move();
                let sound = if self.detect_spin() != Spin::None { SoundEvent::RotateSpin } else { SoundEvent::Rotate };
                self.events.push(GameEvent::Sound(sound));
                return;
            }
        }
    }

    fn hard_drop(&mut self) {
        let dropped = self.active.dropped(&self.board);
        let fell = (dropped.y - self.active.y).max(0);
        self.stats.score += HARD_DROP_POINTS * fell as u64;
        if fell != 0 {
            self.last_rotation_kick = None;
        }
        self.active = dropped;
        self.events.push(GameEvent::Sound(SoundEvent::HardDrop));
        self.lock_piece(Some(fell));
    }

    fn hold_piece(&mut self) {
        if self.hold_used || !self.config.hold {
            return;
        }
        let current = self.active.kind;
        let next = self.hold.replace(current).unwrap_or_else(|| self.bag.draw());
        self.hold_used = true;
        self.events.push(GameEvent::Sound(SoundEvent::Hold));
        self.spawn(next);
    }

    fn detect_spin(&self) -> Spin {
        let Some(kick) = self.last_rotation_kick else { return Spin::None };
        let p = &self.active;
        if p.kind == PieceKind::T {
            let (x, y) = (p.x, p.y);
            let corners = [(x, y), (x + 2, y), (x + 2, y + 2), (x, y + 2)].map(|(cx, cy)| !self.board.is_free(cx, cy));
            if corners.iter().filter(|&&c| c).count() < 3 {
                return Spin::None;
            }
            let front = [(0, 1), (1, 2), (2, 3), (3, 0)][p.rot as usize % 4];
            if (corners[front.0] && corners[front.1]) || kick == T_SPIN_FULL_KICK { Spin::Full } else { Spin::Mini }
        } else {
            let immobile = [(-1, 0), (1, 0), (0, -1)].iter().all(|&(dx, dy)| !p.shifted(dx, dy).fits(&self.board));
            if immobile && p.kind != PieceKind::O { Spin::Mini } else { Spin::None }
        }
    }

    /// Locks the active piece; `dropped` is how many rows a hard drop brought it down, if one did.
    fn lock_piece(&mut self, dropped: Option<i32>) {
        let piece = self.active;
        let spin = self.detect_spin();
        self.board.place(&piece);
        self.stats.pieces += 1;
        self.events.push(GameEvent::PieceLocked { kind: piece.kind });
        self.events.push(GameEvent::Sound(SoundEvent::Lock));

        if !self.soft_dropped
            && spin == Spin::None
            && let Some(best) = finesse::min_inputs(&piece)
            && self.piece_inputs > best
        {
            let extra = self.piece_inputs - best;
            self.stats.finesse_faults += extra;
            self.events.push(GameEvent::FinesseFault { extra });
        }

        let locked_out = piece.cells().all(|(_, y)| y < (BUFFER_HEIGHT - LEEWAY_ROWS) as i32);

        let full = self.board.full_rows();
        let shown = |y: i32| y.checked_sub(EXPORT_TOP as i32).filter(|&v| v >= 0).map(|v| v as u8);
        self.events.push(GameEvent::Impact(Impact {
            kind: piece.kind,
            cells: piece.cells().filter_map(|(x, y)| Some((x as u8, shown(y)?))).collect(),
            dropped: dropped.map(|rows| rows.clamp(0, u8::MAX as i32) as u8),
            cleared: full.iter().filter_map(|&y| Some((shown(y as i32)?, *self.board.row(y)))).collect(),
        }));
        let garbage_rows = full.iter().filter(|&&y| self.board.row(y).contains(&cell::GARBAGE)).count() as u32;
        let bombs = full.iter().filter(|&&y| self.board.bomb(y).is_some()).count() as u32;
        let cleared = self.board.clear_full_rows();
        let n = cleared.len() as u32;
        let attack = self.score_clear(piece.kind, n, spin, bombs);
        self.exchange_garbage(n, attack);
        self.stats.garbage_cleared += garbage_rows;
        if n > 0 {
            let rows = cleared.iter().filter_map(|&y| y.checked_sub(EXPORT_TOP).map(|v| v as u8)).collect();
            self.events.push(GameEvent::LinesCleared { rows });
        }

        if self.goal_reached() {
            self.state = GameState::Finished;
            self.events.push(GameEvent::Finished);
            self.events.push(GameEvent::Sound(SoundEvent::Win));
            return;
        }
        if locked_out && n == 0 {
            self.top_out();
            return;
        }
        self.refill_cheese();
        self.hold_used = false;
        let next = self.bag.draw();
        self.spawn(next);
    }

    fn exchange_garbage(&mut self, lines: u32, mut attack: u32) {
        if lines > 0 {
            while attack > 0 && !self.pending_garbage.is_empty() {
                let cancel = attack.min(self.pending_garbage[0]);
                attack -= cancel;
                self.pending_garbage[0] -= cancel;
                if self.pending_garbage[0] == 0 {
                    self.pending_garbage.remove(0);
                }
            }
            self.outgoing += attack;
            return;
        }
        let chunks = std::mem::take(&mut self.pending_garbage);
        let total: u32 = chunks.iter().sum();
        for chunk in chunks {
            let mut hole = self.garbage_rng.below(WIDTH as u32) as usize;
            for _ in 0..chunk {
                match self.config.garbage {
                    GarbageStyle::Clean => self.board.push_garbage_row(hole),
                    GarbageStyle::Bombs => self.board.push_bomb_row(hole),
                    GarbageStyle::Messy => {
                        self.board.push_garbage_row(hole);
                        hole = (hole + 1 + self.garbage_rng.below(WIDTH as u32 - 1) as usize) % WIDTH;
                    }
                }
            }
        }
        if total > 0 {
            self.events.push(GameEvent::GarbageReceived { lines: total });
        }
    }

    fn score_clear(&mut self, piece: PieceKind, n: u32, spin: Spin, bombs: u32) -> u32 {
        let percent = self.config.attack_percent.min(MAX_ATTACK_PERCENT);
        let level = self.stats.level() as u64;
        let s = &mut self.stats;
        s.lines += n;
        if n == 0 {
            s.combo = NO_CHAIN;
            s.score += clear_points(piece, spin, 0) * level;
            if spin != Spin::None {
                s.spins += 1;
                self.events.push(GameEvent::Sound(SoundEvent::Spin));
                self.events.push(GameEvent::Clear(ClearInfo {
                    piece,
                    lines: 0,
                    spin,
                    b2b: s.b2b,
                    b2b_bonus: false,
                    combo: NO_CHAIN,
                    attack: 0,
                    all_clear: false,
                    bombs: 0,
                }));
            }
            return 0;
        }
        s.combo += 1;
        s.max_combo = s.max_combo.max(s.combo as u32);
        let difficult = n >= 4 || spin != Spin::None;
        let b2b_bonus = if difficult {
            s.b2b += 1;
            s.max_b2b = s.max_b2b.max(s.b2b.max(0) as u32);
            s.b2b >= 1
        } else {
            s.b2b = NO_CHAIN;
            false
        };
        let all_clear = self.board.is_empty();
        let points = clear_points(piece, spin, n) * level;
        s.score += if b2b_bonus { points * 3 / 2 } else { points }
            + COMBO_POINTS * s.combo.max(0) as u64 * level
            + if all_clear { ALL_CLEAR_POINTS * level } else { 0 };
        let raw = base_attack(spin, n)
            + if b2b_bonus { B2B_BONUS } else { 0 }
            + combo_bonus(s.combo as u32)
            + if all_clear { ALL_CLEAR_BONUS } else { 0 }
            + bombs;
        let attack = (raw * percent + 50) / 100;
        s.attack += attack;
        if n >= 4 {
            s.quads += 1;
        }
        if spin != Spin::None {
            s.spins += 1;
        }
        if all_clear {
            s.all_clears += 1;
        }

        self.events.push(GameEvent::Sound(SoundEvent::LineClear(n as u8)));
        if spin != Spin::None {
            self.events.push(GameEvent::Sound(SoundEvent::Spin));
        }
        if b2b_bonus {
            self.events.push(GameEvent::Sound(SoundEvent::BackToBack));
        }
        if s.combo >= 1 {
            self.events.push(GameEvent::Sound(SoundEvent::Combo(s.combo as u32)));
        }
        if all_clear {
            self.events.push(GameEvent::Sound(SoundEvent::AllClear));
        }
        self.events.push(GameEvent::Clear(ClearInfo {
            piece,
            lines: n as u8,
            spin,
            b2b: s.b2b,
            b2b_bonus,
            combo: s.combo,
            attack,
            all_clear,
            bombs,
        }));
        attack
    }

    fn goal_reached(&self) -> bool {
        match self.config.mode {
            GameMode::Zen | GameMode::Versus | GameMode::Blitz { .. } => false,
            GameMode::Sprint { lines } => self.stats.lines >= lines,
            GameMode::Cheese { rows } => self.stats.garbage_cleared >= rows,
        }
    }

    fn refill_cheese(&mut self) {
        let GameMode::Cheese { rows } = self.config.mode else { return };
        while self.garbage_spawned < rows
            && self.garbage_spawned - self.stats.garbage_cleared.min(self.garbage_spawned) < CHEESE_VISIBLE_ROWS
        {
            let mut hole = self.garbage_rng.below(WIDTH as u32) as usize;
            if Some(hole) == self.last_hole {
                hole = (hole + 1 + self.garbage_rng.below(WIDTH as u32 - 1) as usize) % WIDTH;
            }
            self.last_hole = Some(hole);
            self.board.push_garbage_row(hole);
            self.garbage_spawned += 1;
        }
    }

    fn spawn(&mut self, kind: PieceKind) {
        self.active = ActivePiece::spawn(kind);
        self.gravity_acc_ms = 0.0;
        self.lock_ms = 0.0;
        self.lock_resets = 0;
        self.lowest_y = self.active.y;
        self.last_rotation_kick = None;
        self.piece_inputs = 0;
        self.soft_dropped = false;
        if !self.active.fits(&self.board) {
            self.top_out();
            return;
        }
        self.events.push(GameEvent::PieceSpawned { kind });
    }

    fn top_out(&mut self) {
        self.state = GameState::TopOut;
        self.events.push(GameEvent::TopOut);
        self.events.push(GameEvent::Sound(SoundEvent::TopOut));
    }

    pub fn board_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(WIDTH * EXPORT_HEIGHT);
        for y in EXPORT_TOP..EXPORT_TOP + EXPORT_HEIGHT {
            let start = out.len();
            out.extend_from_slice(self.board.row(y));
            if let Some(x) = self.board.live_bomb(y) {
                out[start + x] = cell::BOMB;
            }
        }
        let mut stamp = |piece: &ActivePiece, flag: u8| {
            for (x, y) in piece.cells() {
                let vy = y - EXPORT_TOP as i32;
                if (0..EXPORT_HEIGHT as i32).contains(&vy) && (0..WIDTH as i32).contains(&x) {
                    out[vy as usize * WIDTH + x as usize] = piece.kind as u8 | flag;
                }
            }
        };
        if matches!(self.state, GameState::Playing | GameState::Countdown) {
            stamp(&self.active.dropped(&self.board), cell::GHOST_FLAG);
            stamp(&self.active, cell::ACTIVE_FLAG);
        }
        out
    }

    pub fn drain_events(&mut self) -> std::vec::Drain<'_, GameEvent> {
        self.events.drain(..)
    }

    pub fn state(&self) -> GameState {
        self.state
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    pub fn history(&self) -> &[Sample] {
        self.history.samples()
    }

    pub fn held_piece(&self) -> Option<PieceKind> {
        self.hold
    }

    pub fn hold_used(&self) -> bool {
        self.hold_used
    }

    /// The next pieces the rules let the player see, at most `n`.
    pub fn preview(&self, n: usize) -> &[PieceKind] {
        let q = self.bag.preview();
        &q[..n.min(self.config.previews as usize).min(q.len())]
    }

    pub fn progress(&self) -> Option<(u32, u32)> {
        match self.config.mode {
            GameMode::Zen | GameMode::Versus => None,
            GameMode::Blitz { secs } => Some(((self.stats.elapsed_ms / 1000.0) as u32, secs)),
            GameMode::Sprint { lines } => Some((self.stats.lines.min(lines), lines)),
            GameMode::Cheese { rows } => Some((self.stats.garbage_cleared.min(rows), rows)),
        }
    }

    pub fn input_lit(&self, action: GameAction, window_ms: f64) -> bool {
        self.input.is_held(action) || self.stats.elapsed_ms - self.pressed_at_ms[action as usize] < window_ms
    }

    pub fn placing_tops_out(&self) -> bool {
        if self.state != GameState::Playing {
            return false;
        }
        let mut board = self.board.clone();
        let piece = self.active.dropped(&board);
        board.place(&piece);
        let cleared = board.clear_full_rows().len();
        if cleared == 0 {
            if piece.cells().all(|(_, y)| y < (BUFFER_HEIGHT - LEEWAY_ROWS) as i32) {
                return true;
            }
            for _ in 0..self.pending_garbage() {
                if board.row(0).iter().any(|&c| c != cell::EMPTY) {
                    return true;
                }
                board.push_garbage_row(0);
            }
        }
        self.bag.preview().first().is_some_and(|&next| !ActivePiece::spawn(next).fits(&board))
    }

    pub fn active(&self) -> &ActivePiece {
        &self.active
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Stops gravity and lock delay, so the active piece only moves or locks when told to.
    pub fn hold_in_place(&mut self, on: bool) {
        self.held_in_place = on;
        self.gravity_acc_ms = 0.0;
        self.lock_ms = 0.0;
    }

    pub fn is_held_in_place(&self) -> bool {
        self.held_in_place
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    pub fn receive_garbage(&mut self, lines: u32) {
        self.record(Op::Garbage(lines));
        if lines > 0 && matches!(self.state, GameState::Playing | GameState::Countdown) {
            self.pending_garbage.push(lines);
        }
    }

    pub fn pending_garbage(&self) -> u32 {
        self.pending_garbage.iter().sum()
    }

    pub fn take_outgoing(&mut self) -> u32 {
        std::mem::take(&mut self.outgoing)
    }

    pub fn declare_win(&mut self) {
        self.record(Op::DeclareWin);
        if self.state == GameState::Playing {
            self.state = GameState::Finished;
            self.events.push(GameEvent::Finished);
            self.events.push(GameEvent::Sound(SoundEvent::Win));
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn bag_draws(&self) -> u64 {
        self.bag.draws()
    }

    pub fn place_piece(&mut self, target: ActivePiece, spun: bool) -> bool {
        self.record(Op::Place { piece: target, spun });
        if self.state != GameState::Playing {
            return false;
        }
        if self.active.kind != target.kind {
            let wrong = self.hold.is_some_and(|h| h != target.kind) && self.bag.preview()[0] != target.kind;
            if self.hold_used || !self.config.hold || wrong {
                return false;
            }
            self.hold_piece();
            if self.active.kind != target.kind || self.state != GameState::Playing {
                return false;
            }
        }
        if !target.fits(&self.board) || target.shifted(0, 1).fits(&self.board) {
            return false;
        }
        // Where the piece was is where it comes down from, as if it were hard-dropped there.
        let fell = (target.y - self.active.y).max(0);
        self.active = target;
        self.last_rotation_kick = spun.then_some(0);
        self.stats.inputs += 1;
        self.events.push(GameEvent::Sound(SoundEvent::HardDrop));
        self.lock_piece(Some(fell));
        true
    }

    pub fn can_paint(&self) -> bool {
        self.config.mode == GameMode::Zen && matches!(self.state, GameState::Playing | GameState::Countdown)
    }

    pub fn paint(&mut self, x: u8, y: u8, value: u8) -> bool {
        let (bx, by) = (x as i32, EXPORT_TOP as i32 + y as i32);
        if !self.can_paint()
            || (x as usize) >= WIDTH
            || (y as usize) >= EXPORT_HEIGHT
            || value > cell::GARBAGE
            || self.board.get(bx, by) == Some(value)
            || self.active.cells().any(|c| c == (bx, by))
        {
            return false;
        }
        self.record(Op::Paint { x, y, value });
        self.board.set(bx, by, value);
        self.board.clear_bomb(by as usize);
        true
    }

    pub fn release_all(&mut self) {
        self.record(Op::ReleaseAll);
        self.input.clear();
        self.shift_dir = 0;
        self.das_held_ms = 0.0;
        self.arr_acc_ms = 0.0;
    }
}

pub const SOFT_DROP_POINTS: u64 = 1;
pub const HARD_DROP_POINTS: u64 = 2;
pub const COMBO_POINTS: u64 = 50;
pub const ALL_CLEAR_POINTS: u64 = 3500;
pub const LINES_PER_LEVEL: u32 = 10;
pub const MAX_LEVEL: u32 = 20;

pub fn clear_points(piece: PieceKind, spin: Spin, lines: u32) -> u64 {
    let spin = if piece != PieceKind::T && spin != Spin::None { Spin::Mini } else { spin };
    match (spin, lines) {
        (Spin::None, 0) => 0,
        (Spin::None, 1) => 100,
        (Spin::None, 2) => 300,
        (Spin::None, 3) => 500,
        (Spin::None, _) => 800,
        (Spin::Mini, 0) => 100,
        (Spin::Mini, 1) => 200,
        (Spin::Mini, _) => 400,
        (Spin::Full, 0) => 400,
        (Spin::Full, 1) => 800,
        (Spin::Full, 2) => 1200,
        (Spin::Full, _) => 1600,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::TOTAL_HEIGHT;

    fn press(g: &mut Game, action: GameAction) {
        g.push_input(ActionEvent { action, pressed: true, source_id: 0 });
        g.push_input(ActionEvent { action, pressed: false, source_id: 0 });
    }

    fn zen() -> Config {
        Config { mode: GameMode::Zen, countdown_steps: 0, ..Config::default() }
    }

    fn clears(g: &mut Game) -> Vec<ClearInfo> {
        g.drain_events().filter_map(|e| if let GameEvent::Clear(c) = e { Some(c) } else { None }).collect()
    }

    fn set_rows(g: &mut Game, rows: &[&str]) {
        let bottom = TOTAL_HEIGHT - rows.len();
        for (i, r) in rows.iter().enumerate() {
            for (x, ch) in r.chars().enumerate() {
                g.board.set(x as i32, (bottom + i) as i32, if ch == '#' { cell::GARBAGE } else { cell::EMPTY });
            }
        }
    }

    #[test]
    fn sandbox_keeps_board_and_queue_as_zen() {
        let mut g = Game::new(Config { countdown_steps: 0, ..Config::default() }, 11);
        press(&mut g, GameAction::HardDrop);
        press(&mut g, GameAction::Hold);
        let s = g.sandbox();
        assert_eq!(s.config().mode, GameMode::Zen);
        assert_eq!(s.state(), GameState::Playing);
        assert_eq!(s.board_bytes(), g.board_bytes());
        assert_eq!(s.preview(5), g.preview(5));
        assert_eq!(s.held_piece(), g.held_piece());
        assert!(s.log().is_empty());
        assert!(s.can_paint());
    }

    #[test]
    fn sandbox_of_a_topped_out_game_can_still_play() {
        let mut g = Game::new(Config { countdown_steps: 0, ..Config::default() }, 3);
        for _ in 0..40 {
            press(&mut g, GameAction::HardDrop);
        }
        assert_eq!(g.state(), GameState::TopOut);
        let mut s = g.sandbox();
        assert_eq!(s.state(), GameState::Playing);
        assert!(s.active().fits(s.board()));
        press(&mut s, GameAction::MoveLeft);
        assert_eq!(s.state(), GameState::Playing);
    }

    #[test]
    fn countdown_counts_3_2_1_then_starts() {
        let mut g = Game::new(Config { mode: GameMode::Zen, ..Config::default() }, 7);
        let mut seen = vec![];
        for _ in 0..250 {
            g.tick(0.01);
            for e in g.drain_events() {
                match e {
                    GameEvent::Countdown(n) => seen.push(n),
                    GameEvent::Started => seen.push(0),
                    _ => {}
                }
            }
        }
        assert_eq!(seen, vec![3, 2, 1, 0]);
        assert_eq!(g.state(), GameState::Playing);
        let t = g.stats().elapsed_ms;
        assert!((395.0..=405.0).contains(&t), "timer starts at GO, got {t}");
    }

    #[test]
    fn inputs_before_go_only_charge_das() {
        let mut g = Game::new(Config { mode: GameMode::Zen, ..Config::default() }, 7);
        let x0 = g.active().x;
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.stats().pieces, 0);
        g.push_input(ActionEvent { action: GameAction::MoveLeft, pressed: true, source_id: 0 });
        assert_eq!(g.active().x, x0, "no movement before GO");
        for _ in 0..215 {
            g.tick(0.01);
        }
        assert_eq!(g.state(), GameState::Playing);
        assert!(!g.active().shifted(-1, 0).fits(g.board()), "pre-charged DAS fires at GO");
    }

    #[test]
    fn resumed_hold_with_charged_das_slides_to_wall() {
        let mut g = Game::new(zen(), 7);
        press(&mut g, GameAction::MoveLeft);
        g.resume_hold(GameAction::MoveLeft, 0, 600.0);
        g.tick(0.005);
        assert!(!g.active().shifted(-1, 0).fits(g.board()));
        g.push_input(ActionEvent { action: GameAction::MoveLeft, pressed: false, source_id: 0 });
        assert_eq!(g.shift_dir, 0);
    }

    #[test]
    fn hard_drop_locks_and_spawns_next() {
        let mut g = Game::new(zen(), 7);
        let next = g.preview(1)[0];
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.stats().pieces, 1);
        assert_eq!(g.active().kind, next);
    }

    #[test]
    fn a_hard_drop_says_how_far_the_piece_fell() {
        let mut g = Game::new(zen(), 7);
        let from = g.active().y;
        let to = g.active().dropped(&g.board).y;
        g.drain_events();
        press(&mut g, GameAction::HardDrop);
        let impact = g.drain_events().find_map(|e| if let GameEvent::Impact(i) = e { Some(i) } else { None }).unwrap();
        assert!(to > from);
        assert_eq!(impact.dropped, Some((to - from) as u8));
        press(&mut g, GameAction::HardDrop);
        let again = g.drain_events().find_map(|e| if let GameEvent::Impact(i) = e { Some(i) } else { None }).unwrap();
        assert!(again.dropped.is_some());
    }

    #[test]
    fn gravity_moves_piece_down_one_row_per_second() {
        let mut g = Game::new(zen(), 7);
        press(&mut g, GameAction::Hold);
        let y0 = g.active().y;
        for _ in 0..101 {
            g.tick(0.01);
        }
        assert_eq!(g.active().y, y0 + 1);
    }

    #[test]
    fn instant_gravity_drops_a_piece_as_it_appears_and_no_gravity_never_does() {
        for step_ms in [1.0, 0.5] {
            let mut g = Game::new(Config { gravity_ms: INSTANT_GRAVITY_MS, step_ms, ..zen() }, 7);
            g.tick(0.002);
            assert!(g.grounded());
            assert_eq!(g.stats().pieces, 0);
            g.tick(0.2);
            g.tick(0.2);
            g.tick(0.2);
            assert_eq!(g.stats().pieces, 1, "it still locks after the usual delay");
        }
        let mut g = Game::new(Config { gravity_ms: NO_GRAVITY_MS, ..zen() }, 7);
        let y = g.active().y;
        for _ in 0..600 {
            g.tick(0.2);
        }
        assert_eq!((g.active().y, g.stats().pieces), (y, 0));
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.stats().pieces, 1);
    }

    #[test]
    fn hold_can_be_turned_off() {
        let mut g = Game::new(Config { hold: false, ..zen() }, 7);
        let (kind, next) = (g.active().kind, g.preview(1)[0]);
        press(&mut g, GameAction::Hold);
        assert_eq!((g.active().kind, g.held_piece(), g.hold_used()), (kind, None, false));
        let swap = ActivePiece::spawn(next).dropped(g.board());
        assert!(!g.place_piece(swap, false), "a placement can't hold either");
        assert_eq!(g.active().kind, kind);
    }

    #[test]
    fn previews_show_only_what_the_rules_allow() {
        let (all, few, none) = (Game::new(zen(), 7), Game::new(Config { previews: 2, ..zen() }, 7), Game::new(Config { previews: 0, ..zen() }, 7));
        assert_eq!(all.preview(9).len(), MAX_PREVIEWS as usize);
        assert_eq!(few.preview(5), all.preview(2));
        assert!(none.preview(5).is_empty());
        assert!(!none.placing_tops_out());
        let mut g = none;
        let next = all.preview(1)[0];
        assert!(g.place_piece(ActivePiece::spawn(next).dropped(g.board()), false), "holding works without previews");
    }

    #[test]
    fn das_with_zero_arr_reaches_the_wall() {
        let cfg = Config { arr_ms: 0.0, ..zen() };
        let mut g = Game::new(cfg, 7);
        g.push_input(ActionEvent { action: GameAction::MoveRight, pressed: true, source_id: 0 });
        for _ in 0..30 {
            g.tick(1.0 / 120.0);
        }
        assert!(!g.active().shifted(1, 0).fits(g.board()));
    }

    #[test]
    fn quad_is_reported_and_scores_four() {
        let mut g = Game::new(zen(), 7);
        g.spawn(PieceKind::I);
        set_rows(&mut g, &["#########.", "#########.", "#########.", "#########."]);
        press(&mut g, GameAction::RotateCw);
        g.push_input(ActionEvent { action: GameAction::MoveRight, pressed: true, source_id: 0 });
        g.config.arr_ms = 0.0;
        g.tick(0.3);
        press(&mut g, GameAction::HardDrop);
        let c = clears(&mut g);
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].title(), "QUAD");
        assert_eq!(c[0].attack, 4 + 10);
        assert!(c[0].all_clear);
    }

    #[test]
    fn blitz_ends_on_the_clock_and_keeps_the_score() {
        let mut g = Game::new(Config { mode: GameMode::Blitz { secs: 2 }, countdown_steps: 0, ..Config::default() }, 7);
        press(&mut g, GameAction::HardDrop);
        let after_drop = g.stats().score;
        assert!(after_drop >= 2 * 18, "hard drop scored {after_drop}");
        for _ in 0..19 {
            g.tick(0.1);
        }
        assert_eq!(g.state(), GameState::Playing);
        for _ in 0..3 {
            g.tick(0.1);
        }
        assert_eq!(g.state(), GameState::Finished);
        assert_eq!(g.stats().elapsed_ms, 2000.0);
        assert_eq!(g.progress(), Some((2, 2)));
    }

    #[test]
    fn blitz_gravity_speeds_up_with_level() {
        let mut g = Game::new(Config { mode: GameMode::BLITZ_2MIN, ..Config::default() }, 7);
        let slow = g.gravity_ms();
        g.stats.lines = 50;
        let level6 = g.gravity_ms();
        assert!(level6 < slow / 3.0, "{slow} -> {level6}");
        g.stats.lines = 150;
        assert!(g.gravity_ms() < level6 / 10.0, "{level6} -> {}", g.gravity_ms());
        g.config.mode = GameMode::Zen;
        assert_eq!(g.gravity_ms(), g.config.gravity_ms);
    }

    #[test]
    fn line_clear_points_scale_with_level_and_b2b() {
        let mut g = Game::new(zen(), 7);
        set_rows(&mut g, &["#########.", "#########.", "#########.", "#########."]);
        g.spawn(PieceKind::I);
        g.active = ActivePiece { kind: PieceKind::I, rot: 1, x: 7, y: TOTAL_HEIGHT as i32 - 4 };
        g.stats.score = 0;
        g.lock_piece(None);
        assert_eq!(g.stats().score, 800 + ALL_CLEAR_POINTS);
        assert_eq!(clear_points(PieceKind::T, Spin::Full, 2), 1200);
        assert_eq!(clear_points(PieceKind::S, Spin::Full, 2), 400);
    }

    #[test]
    fn bomb_rows_detonate_for_an_extra_line() {
        let mut g = Game::new(Config { garbage: GarbageStyle::Bombs, ..zen() }, 7);
        g.pending_garbage.push(1);
        g.exchange_garbage(0, 0);
        let bottom = TOTAL_HEIGHT - 1;
        let hole = g.board.live_bomb(bottom).expect("bomb in the gap");
        assert!(g.board_bytes().contains(&cell::BOMB));
        g.spawn(PieceKind::I);
        g.active = ActivePiece { kind: PieceKind::I, rot: 1, x: hole as i32 - 2, y: TOTAL_HEIGHT as i32 - 4 };
        assert!(g.active.fits(&g.board), "I piece fits the gap at {hole}");
        g.lock_piece(None);
        let c = clears(&mut g);
        assert_eq!(c.last().map(|c| (c.lines, c.bombs, c.attack)), Some((1, 1, 1)), "{c:?}");
        assert_eq!(g.board.bomb(bottom), None);
    }

    #[test]
    fn messy_garbage_moves_the_gap_every_row() {
        let mut g = Game::new(Config { garbage: GarbageStyle::Messy, ..zen() }, 7);
        g.pending_garbage.push(6);
        g.exchange_garbage(0, 0);
        let gaps: Vec<usize> = (TOTAL_HEIGHT - 6..TOTAL_HEIGHT).map(|y| g.board.row(y).iter().position(|&c| c == cell::EMPTY).unwrap()).collect();
        assert!(gaps.windows(2).all(|w| w[0] != w[1]), "{gaps:?}");
    }

    #[test]
    fn attack_percent_scales_what_is_sent() {
        for (percent, sent) in [(100, 4), (50, 2), (150, 6), (0, 0)] {
            let mut g = Game::new(Config { attack_percent: percent, ..zen() }, 7);
            set_rows(&mut g, &["#########.", "#########.", "#########.", "#########.", "########.."]);
            g.spawn(PieceKind::I);
            g.active = ActivePiece { kind: PieceKind::I, rot: 1, x: 7, y: TOTAL_HEIGHT as i32 - 5 };
            g.lock_piece(None);
            assert_eq!(clears(&mut g).last().unwrap().attack, sent, "{percent}%");
        }
    }

    #[test]
    fn maps_load_at_the_bottom() {
        let map = crate::maps::parse(crate::maps::preset("Pyramid").unwrap()).unwrap();
        let g = Game::new(Config { map: map.clone(), ..zen() }, 7);
        for (i, row) in map.iter().enumerate() {
            assert_eq!(g.board.row(TOTAL_HEIGHT - map.len() + i), row);
        }
    }

    #[test]
    fn t_spin_double_is_detected() {
        let mut g = Game::new(zen(), 7);
        set_rows(&mut g, &["##........", "#...######", "##.#######"]);
        g.spawn(PieceKind::T);
        g.active = ActivePiece { kind: PieceKind::T, rot: 3, x: 1, y: TOTAL_HEIGHT as i32 - 3 };
        assert!(g.active.fits(&g.board));
        g.last_rotation_kick = None;
        g.rotate(3);
        assert_eq!(g.active.rot, 2);
        press(&mut g, GameAction::HardDrop);
        let c = clears(&mut g);
        assert_eq!(c.last().map(|c| c.title()), Some("T-SPIN DOUBLE".into()), "{c:?}");
        assert_eq!(c.last().unwrap().attack, 4);
    }

    #[test]
    fn i_piece_clears_a_prepared_line_in_exported_coords() {
        let mut g = Game::new(zen(), 7);
        g.spawn(PieceKind::I);
        set_rows(&mut g, &["###....###"]);
        g.drain_events().for_each(drop);
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.stats().lines, 1);
        let evs: Vec<_> = g.drain_events().collect();
        assert!(evs.contains(&GameEvent::LinesCleared { rows: vec![EXPORT_HEIGHT as u8 - 1] }));
        assert!(clears(&mut g).is_empty());
    }

    #[test]
    fn sprint_finishes_at_goal() {
        let mut g = Game::new(Config { mode: GameMode::Sprint { lines: 1 }, countdown_steps: 0, ..Config::default() }, 7);
        g.spawn(PieceKind::I);
        set_rows(&mut g, &["###....###"]);
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.state(), GameState::Finished);
    }

    #[test]
    fn cheese_keeps_ten_rows_and_finishes() {
        let g = Game::new(Config { mode: GameMode::Cheese { rows: 18 }, ..Config::default() }, 7);
        let garbage_rows =
            (0..TOTAL_HEIGHT).filter(|&y| g.board().row(y).contains(&cell::GARBAGE)).count();
        assert_eq!(garbage_rows, 10);
        for y in TOTAL_HEIGHT - 10..TOTAL_HEIGHT {
            assert_eq!(g.board().row(y).iter().filter(|&&c| c == cell::EMPTY).count(), 1);
        }
    }

    #[test]
    fn attack_cancels_pending_garbage_then_rest_rises() {
        let mut g = Game::new(zen(), 7);
        g.receive_garbage(3);
        assert_eq!(g.pending_garbage(), 3);
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.pending_garbage(), 0);
        let garbage = (0..TOTAL_HEIGHT).filter(|&y| g.board().row(y).contains(&cell::GARBAGE)).count();
        assert_eq!(garbage, 3);
        let mut g = Game::new(zen(), 7);
        g.receive_garbage(2);
        g.spawn(PieceKind::I);
        set_rows(&mut g, &["#########.", "#########.", "#########.", "#########.", "####.#####"]);
        press(&mut g, GameAction::RotateCw);
        g.config.arr_ms = 0.0;
        g.push_input(ActionEvent { action: GameAction::MoveRight, pressed: true, source_id: 0 });
        g.tick(0.3);
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.stats().lines, 4);
        assert_eq!(g.pending_garbage(), 0);
        assert_eq!(g.take_outgoing(), 2);
    }

    #[test]
    fn bot_placement_locks_at_target() {
        let mut g = Game::new(zen(), 7);
        let kind = g.active().kind;
        let target = ActivePiece { kind, rot: 0, x: 0, y: 0 }.dropped(g.board());
        let target = ActivePiece { y: target.y, ..ActivePiece { kind, rot: 0, x: 0, y: 0 } }.dropped(g.board());
        assert!(g.place_piece(target, false));
        assert_eq!(g.stats().pieces, 1);
        assert!(!g.place_piece(ActivePiece { kind: g.active().kind, rot: 0, x: 3, y: 5 }, false), "floating");
    }

    #[test]
    fn needless_inputs_count_as_finesse_faults() {
        let mut g = Game::new(zen(), 7);
        g.spawn(PieceKind::O);
        press(&mut g, GameAction::MoveLeft);
        press(&mut g, GameAction::MoveRight);
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.stats().finesse_faults, 2);
    }

    #[test]
    fn pieces_may_lock_in_the_leeway_rows() {
        let mut g = Game::new(zen(), 7);
        for y in BUFFER_HEIGHT..TOTAL_HEIGHT {
            for x in 0..9 {
                g.board.set(x, y as i32, cell::GARBAGE);
            }
        }
        g.spawn(PieceKind::O);
        g.active.x = 0;
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.state(), GameState::Playing, "locking in the leeway is allowed");
        let leeway_filled = (BUFFER_HEIGHT - LEEWAY_ROWS..BUFFER_HEIGHT).all(|y| g.board().row(y)[0] != cell::EMPTY);
        assert!(leeway_filled);
        g.spawn(PieceKind::O);
        g.active.x = 0;
        g.active.y -= 2;
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.state(), GameState::TopOut);
    }

    #[test]
    fn stacking_to_the_top_ends_the_game() {
        let mut g = Game::new(zen(), 7);
        for _ in 0..200 {
            if g.state() == GameState::TopOut {
                break;
            }
            press(&mut g, GameAction::HardDrop);
        }
        assert_eq!(g.state(), GameState::TopOut);
    }

    #[test]
    fn attack_table_matches_scoring() {
        let t: std::collections::HashMap<String, u32> = attack_table().into_iter().collect();
        assert_eq!(t["Single"], 0);
        assert_eq!(t["Quad"], 4);
        assert_eq!(t["T-Spin Double"], 4);
        assert_eq!(t["T-Spin Triple"], 6);
        assert_eq!(t["T-Spin Mini Double"], 1);
        assert_eq!(combo_bonus(5), 2);
        assert_eq!(combo_bonus(40), 4);
    }

    #[test]
    fn warns_when_placing_would_top_out() {
        let mut g = Game::new(zen(), 3);
        g.tick(0.01);
        assert!(!g.placing_tops_out());
        for y in BUFFER_HEIGHT..TOTAL_HEIGHT {
            for x in 0..WIDTH {
                if x != y % WIDTH {
                    g.board.set(x as i32, y as i32, cell::GARBAGE);
                }
            }
        }
        assert!(g.placing_tops_out());
    }

    #[test]
    fn input_lit_stays_on_briefly_after_a_tap() {
        let mut g = Game::new(zen(), 3);
        g.tick(0.01);
        press(&mut g, GameAction::Hold);
        assert!(g.input_lit(GameAction::Hold, 100.0));
        g.tick(0.2);
        assert!(!g.input_lit(GameAction::Hold, 100.0));
    }

    #[test]
    fn zen_paints_cells_and_replays_them() {
        let mut g = Game::new(zen(), 9);
        g.tick(0.01);
        assert!(g.paint(0, 21, cell::GARBAGE));
        assert!(g.paint(1, 21, 3));
        assert!(!g.paint(1, 21, 3));
        assert!(g.paint(1, 21, cell::EMPTY));
        assert!(!g.paint(WIDTH as u8, 21, 1));
        let bytes = g.board_bytes();
        assert_eq!(bytes[21 * WIDTH], cell::GARBAGE);
        assert_eq!(bytes[21 * WIDTH + 1], cell::EMPTY);
        let rep = crate::replay::Replay::from_text(&crate::replay::Replay::record(&g, None).to_text()).unwrap();
        let mut pb = crate::replay::Playback::new(rep);
        pb.seek(1e9);
        assert_eq!(pb.game.board_bytes()[21 * WIDTH], cell::GARBAGE);
    }

    #[test]
    fn painting_is_zen_only() {
        let mut g = Game::new(Config { countdown_steps: 0, ..Config::default() }, 9);
        g.tick(0.01);
        assert!(!g.paint(0, 21, cell::GARBAGE));
    }

    #[test]
    fn held_in_place_piece_never_falls_or_locks() {
        let mut g = Game::new(zen(), 3);
        g.hold_in_place(true);
        let start = g.active().clone();
        for _ in 0..6_000 {
            g.tick(0.01);
        }
        assert_eq!(g.active().y, start.y);
        assert_eq!(g.stats().pieces, 0);
        assert_eq!(g.state(), GameState::Playing);
        g.hold_in_place(false);
        for _ in 0..150 {
            g.tick(0.01);
        }
        assert!(g.active().y > start.y);
    }

}
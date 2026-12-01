use crate::board::{BUFFER_HEIGHT, Board, EXPORT_HEIGHT, EXPORT_TOP, LEEWAY_ROWS, WIDTH, cell};
use crate::events::{ClearInfo, GameEvent, SoundEvent, Spin};
use crate::finesse;
use crate::input::{ActionEvent, Edge, GameAction, InputState};
use crate::piece::{ActivePiece, PieceKind, kicks};
use crate::replay::{Entry, Op};
use crate::rng::{Bag, Randomizer, Rng};
use crate::stats::{History, Sample, Stats};

pub const FRAME_MS: f64 = 1000.0 / 60.0;
/// Garbage rows kept on the board during a cheese race.
pub const CHEESE_VISIBLE_ROWS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    /// No goal, play until top out.
    Zen,
    /// Clear `lines` lines as fast as possible.
    Sprint { lines: u32 },
    /// Dig through `rows` garbage rows (at most 10 on the board at a time).
    Cheese { rows: u32 },
    /// Against an opponent: attacks become garbage on the other board.
    Versus,
}

impl GameMode {
    pub const SPRINT_40: GameMode = GameMode::Sprint { lines: 40 };

    pub fn name(self) -> String {
        match self {
            GameMode::Zen => "Zen".into(),
            GameMode::Sprint { lines } => format!("{lines}L Sprint"),
            GameMode::Cheese { rows } => format!("Cheese Race {rows}"),
            GameMode::Versus => "Versus Cold Clear".into(),
        }
    }
}

/// Rules and handling. Time values are milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub mode: GameMode,
    /// Time for gravity to move the piece one row.
    pub gravity_ms: f64,
    /// Delayed Auto Shift: hold time before auto-repeat starts.
    pub das_ms: f64,
    /// Auto Repeat Rate: time per auto-shifted column. 0 = instant to the wall.
    pub arr_ms: f64,
    /// Soft Drop Factor: gravity multiplier while soft dropping. `f64::INFINITY` = instant.
    pub sdf: f64,
    pub lock_delay_ms: f64,
    /// Moves/rotations on the ground that may restart the lock timer before the
    /// piece must reach a new lowest row.
    pub lock_reset_limit: u32,
    /// Countdown before the round starts: `countdown_steps` counts ("3, 2, 1")
    /// of `countdown_step_ms` each. 0 steps = start immediately.
    pub countdown_steps: u32,
    pub countdown_step_ms: f64,
    /// Fixed simulation step.
    pub step_ms: f64,
    pub randomizer: Randomizer,
}

impl Default for Config {
    /// Fast competitive handling: DAS 100 ms, ARR 0 (instant), instant soft drop.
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    /// "3, 2, 1" before the round; the timer hasn't started. Holding left/right
    /// pre-charges DAS; other inputs are ignored.
    Countdown,
    Playing,
    /// Goal reached (sprint / cheese).
    Finished,
    TopOut,
}

/// Longest backlog `tick` will simulate after a stall (e.g. a backgrounded browser tab).
const MAX_BACKLOG_MS: f64 = 250.0;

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
    /// -1 left, +1 right, 0 none. The most recently pressed direction wins.
    shift_dir: i32,
    das_held_ms: f64,
    arr_acc_ms: f64,
    gravity_acc_ms: f64,
    lock_ms: f64,
    lock_resets: u32,
    lowest_y: i32,
    accumulator_ms: f64,
    countdown_ms: f64,

    /// Kick index of the last successful action if it was a rotation.
    last_rotation: Option<usize>,
    piece_inputs: u32,
    soft_dropped: bool,
    garbage_spawned: u32,
    last_hole: Option<usize>,
    /// Incoming garbage not yet on the board, one entry per attack.
    pending_garbage: Vec<u32>,
    /// Attack left over after cancelling, waiting for the frontend to send it.
    outgoing: u32,
    /// Fixed simulation steps run so far.
    steps: u64,
    /// Every outside call that changed the game, for replays.
    log: Vec<Entry>,
}

impl Game {
    pub fn new(config: Config, seed: u64) -> Self {
        let mut bag = Bag::with_randomizer(seed, config.randomizer);
        let first = bag.next();
        let mut game = Self {
            config,
            seed,
            board: Board::default(),
            bag,
            garbage_rng: Rng::new(seed ^ 0x9E37_79B9_7F4A_7C15),
            active: ActivePiece::spawn(first),
            hold: None,
            hold_used: false,
            state: GameState::Countdown,
            stats: Stats::new(),
            history: History::default(),
            events: Vec::new(),
            input: InputState::default(),
            shift_dir: 0,
            das_held_ms: 0.0,
            arr_acc_ms: 0.0,
            gravity_acc_ms: 0.0,
            lock_ms: 0.0,
            lock_resets: 0,
            lowest_y: 0,
            accumulator_ms: 0.0,
            countdown_ms: 0.0,
            last_rotation: None,
            piece_inputs: 0,
            soft_dropped: false,
            garbage_spawned: 0,
            last_hole: None,
            pending_garbage: Vec::new(),
            outgoing: 0,
            steps: 0,
            log: Vec::new(),
        };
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

    /// Starts a fresh round (same config) with a new, deterministically derived seed.
    pub fn restart(&mut self) {
        let seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *self = Game::new(self.config.clone(), seed);
        self.events.push(GameEvent::Restarted);
    }

    // ---------------------------------------------------------------- input

    fn record(&mut self, op: Op) {
        self.log.push(Entry { step: self.steps, op });
    }

    /// Outside calls so far this round (see `replay`).
    pub fn log(&self) -> &[Entry] {
        &self.log
    }

    /// Fixed simulation steps run so far this round.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Runs exactly one fixed step (replay playback).
    pub fn step_once(&mut self) {
        self.steps += 1;
        self.step(self.config.step_ms);
    }

    pub fn push_input(&mut self, ev: ActionEvent) {
        self.record(Op::Input(ev));
        let Some(edge) = self.input.apply(ev) else { return };
        if ev.action == GameAction::Restart {
            if edge == Edge::Pressed {
                self.restart();
            }
            return;
        }
        match self.state {
            GameState::Countdown => {
                // Only DAS pre-charging is allowed before GO.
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

    /// For frontends that can't see key-ups (terminals without the kitty keyboard
    /// protocol) and only learn a key is *held* once OS auto-repeat starts: marks
    /// `action` as held by `source_id` since `held_ms` ago without repeating its
    /// press effect (the tap already happened). Moves get that much DAS charge.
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
            _ => return, // soft drop just needs to be held; others don't repeat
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

    // ---------------------------------------------------------------- time

    /// Advances the simulation by wall-clock `dt` seconds using fixed steps.
    pub fn tick(&mut self, dt_secs: f64) {
        self.accumulator_ms = (self.accumulator_ms + dt_secs * 1000.0).min(MAX_BACKLOG_MS);
        while self.accumulator_ms >= self.config.step_ms {
            self.accumulator_ms -= self.config.step_ms;
            self.steps += 1;
            self.step(self.config.step_ms);
        }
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
        self.history.record(&self.stats);
        self.step_auto_shift(dt);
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

    /// The number currently shown during the countdown (3, 2, 1), if counting.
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
            while self.fall() {}
            return;
        }
        let factor = if soft { self.config.sdf.max(1.0) } else { 1.0 };
        self.gravity_acc_ms += dt * factor;
        while self.gravity_acc_ms >= self.config.gravity_ms {
            self.gravity_acc_ms -= self.config.gravity_ms;
            if !self.fall() {
                self.gravity_acc_ms = 0.0;
                break;
            }
        }
    }

    fn step_lock(&mut self, dt: f64) {
        if !self.grounded() {
            self.lock_ms = 0.0;
            return;
        }
        self.lock_ms += dt;
        if self.lock_ms >= self.config.lock_delay_ms {
            self.lock_piece();
        }
    }

    // ---------------------------------------------------------------- movement

    fn grounded(&self) -> bool {
        !self.active.shifted(0, 1).fits(&self.board)
    }

    /// Called after any successful move/rotation.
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
        self.last_rotation = None;
        self.after_move();
        true
    }

    fn fall(&mut self) -> bool {
        let moved = self.active.shifted(0, 1);
        if !moved.fits(&self.board) {
            return false;
        }
        self.active = moved;
        self.last_rotation = None;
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
                self.last_rotation = Some(i);
                self.after_move();
                let sound = if self.detect_spin() != Spin::None { SoundEvent::RotateSpin } else { SoundEvent::Rotate };
                self.events.push(GameEvent::Sound(sound));
                return;
            }
        }
    }

    fn hard_drop(&mut self) {
        let dropped = self.active.dropped(&self.board);
        if dropped.y != self.active.y {
            self.last_rotation = None;
        }
        self.active = dropped;
        self.events.push(GameEvent::Sound(SoundEvent::HardDrop));
        self.lock_piece();
    }

    fn hold_piece(&mut self) {
        if self.hold_used {
            return;
        }
        let current = self.active.kind;
        let next = self.hold.replace(current).unwrap_or_else(|| self.bag.next());
        self.hold_used = true;
        self.events.push(GameEvent::Sound(SoundEvent::Hold));
        self.spawn(next);
    }

    /// T: 3-corner rule (mini unless both front corners are filled or the last
    /// kick was used). Others: all-spin immobility check, always scored as mini.
    fn detect_spin(&self) -> Spin {
        let Some(kick) = self.last_rotation else { return Spin::None };
        let p = &self.active;
        if p.kind == PieceKind::T {
            let (x, y) = (p.x, p.y);
            let corners = [(x, y), (x + 2, y), (x + 2, y + 2), (x, y + 2)].map(|(cx, cy)| !self.board.is_free(cx, cy));
            if corners.iter().filter(|&&c| c).count() < 3 {
                return Spin::None;
            }
            let front = [(0, 1), (1, 2), (2, 3), (3, 0)][p.rot as usize % 4];
            if (corners[front.0] && corners[front.1]) || kick == 4 { Spin::Full } else { Spin::Mini }
        } else {
            let immobile = [(-1, 0), (1, 0), (0, -1)].iter().all(|&(dx, dy)| !p.shifted(dx, dy).fits(&self.board));
            if immobile && p.kind != PieceKind::O { Spin::Mini } else { Spin::None }
        }
    }

    fn lock_piece(&mut self) {
        let piece = self.active;
        let spin = self.detect_spin();
        self.board.place(&piece);
        self.stats.pieces += 1;
        self.events.push(GameEvent::PieceLocked { kind: piece.kind });
        self.events.push(GameEvent::Sound(SoundEvent::Lock));

        if !self.soft_dropped && spin == Spin::None {
            if let Some(best) = finesse::min_inputs(&piece) {
                if self.piece_inputs > best {
                    let extra = self.piece_inputs - best;
                    self.stats.finesse_faults += extra;
                    self.events.push(GameEvent::FinesseFault { extra });
                }
            }
        }

        // Lock out: the whole piece came to rest above the field *and* the leeway rows.
        let locked_out = piece.cells().all(|(_, y)| y < (BUFFER_HEIGHT - LEEWAY_ROWS) as i32);

        let full = self.board.full_rows();
        let garbage_rows = full.iter().filter(|&&y| self.board.row(y).contains(&cell::GARBAGE)).count() as u32;
        let cleared = self.board.clear_full_rows();
        let n = cleared.len() as u32;
        let attack = self.score_clear(piece.kind, n, spin);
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
        let next = self.bag.next();
        self.spawn(next);
    }

    /// Line clears cancel incoming garbage first; leftovers are sent. A piece
    /// that clears nothing lets all pending garbage rise.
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
            let hole = self.garbage_rng.below(WIDTH as u32) as usize;
            for _ in 0..chunk {
                self.board.push_garbage_row(hole);
            }
        }
        if total > 0 {
            self.events.push(GameEvent::GarbageReceived { lines: total });
        }
    }

    fn score_clear(&mut self, piece: PieceKind, n: u32, spin: Spin) -> u32 {
        let s = &mut self.stats;
        s.lines += n;
        if n == 0 {
            s.combo = -1;
            if spin != Spin::None {
                s.spins += 1;
                self.events.push(GameEvent::Sound(SoundEvent::Spin));
                self.events.push(GameEvent::Clear(ClearInfo {
                    piece,
                    lines: 0,
                    spin,
                    b2b: s.b2b,
                    b2b_bonus: false,
                    combo: -1,
                    attack: 0,
                    all_clear: false,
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
            s.b2b = -1;
            false
        };
        let all_clear = self.board.is_empty();
        let base = match (spin, n) {
            (Spin::Full, n) => 2 * n,
            (Spin::Mini, n) => n - 1,
            (Spin::None, 4..) => 4,
            (Spin::None, n) => n - 1,
        };
        const COMBO_BONUS: [u32; 12] = [0, 0, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4];
        let combo_bonus = COMBO_BONUS[(s.combo as usize).min(COMBO_BONUS.len() - 1)];
        let attack = base + b2b_bonus as u32 + combo_bonus + if all_clear { 10 } else { 0 };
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
        }));
        attack
    }

    fn goal_reached(&self) -> bool {
        match self.config.mode {
            GameMode::Zen | GameMode::Versus => false,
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
        self.last_rotation = None;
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

    // ---------------------------------------------------------------- output

    /// `WIDTH * EXPORT_HEIGHT` bytes, top row first: the visible field plus
    /// `SHOWN_ABOVE` rows above it, with the ghost and active piece composited
    /// in (see `board::cell` for the encoding).
    pub fn board_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(WIDTH * EXPORT_HEIGHT);
        for y in EXPORT_TOP..EXPORT_TOP + EXPORT_HEIGHT {
            out.extend_from_slice(self.board.row(y));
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

    /// Rolling PPS / APM over the game, for live graphs.
    pub fn history(&self) -> &[Sample] {
        self.history.samples()
    }

    pub fn held_piece(&self) -> Option<PieceKind> {
        self.hold
    }

    /// True once hold has been used for the current piece.
    pub fn hold_used(&self) -> bool {
        self.hold_used
    }

    /// Next `n` pieces (n is capped at 7).
    pub fn preview(&self, n: usize) -> &[PieceKind] {
        let q = self.bag.preview();
        &q[..n.min(q.len())]
    }

    /// (done, target) for goal modes.
    pub fn progress(&self) -> Option<(u32, u32)> {
        match self.config.mode {
            GameMode::Zen | GameMode::Versus => None,
            GameMode::Sprint { lines } => Some((self.stats.lines.min(lines), lines)),
            GameMode::Cheese { rows } => Some((self.stats.garbage_cleared.min(rows), rows)),
        }
    }

    pub fn active(&self) -> &ActivePiece {
        &self.active
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Change handling (DAS/ARR/SDF etc.) mid-game. Mode changes apply on restart.
    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    // ---------------------------------------------------------------- versus / bots

    /// Queue `lines` of incoming garbage (one attack). It rises when this player
    /// next locks a piece without clearing.
    pub fn receive_garbage(&mut self, lines: u32) {
        self.record(Op::Garbage(lines));
        if lines > 0 && matches!(self.state, GameState::Playing | GameState::Countdown) {
            self.pending_garbage.push(lines);
        }
    }

    pub fn pending_garbage(&self) -> u32 {
        self.pending_garbage.iter().sum()
    }

    /// Attack to deliver to the opponent since the last call.
    pub fn take_outgoing(&mut self) -> u32 {
        std::mem::take(&mut self.outgoing)
    }

    /// Ends the round as a win (the opponent topped out).
    pub fn declare_win(&mut self) {
        self.record(Op::DeclareWin);
        if self.state == GameState::Playing {
            self.state = GameState::Finished;
            self.events.push(GameEvent::Finished);
            self.events.push(GameEvent::Sound(SoundEvent::Win));
        }
    }

    /// Seed of this round (opponents use the same one for a fair piece order).
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Pieces taken from the bag so far; with `preview`, lets a bot learn
    /// exactly which pieces were newly revealed.
    pub fn bag_draws(&self) -> u64 {
        self.bag.draws()
    }

    /// Bot API: put the current (holding first if needed) piece straight at
    /// its final, resting position and lock it. `spun` marks the last move as
    /// a rotation for spin detection. Returns false if the placement is invalid.
    pub fn place_piece(&mut self, target: ActivePiece, spun: bool) -> bool {
        self.record(Op::Place { piece: target, spun });
        if self.state != GameState::Playing {
            return false;
        }
        if self.active.kind != target.kind {
            if self.hold_used || self.hold.is_some_and(|h| h != target.kind) && self.preview(1)[0] != target.kind {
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
        self.active = target;
        self.last_rotation = spun.then_some(0);
        self.stats.inputs += 1;
        self.events.push(GameEvent::Sound(SoundEvent::HardDrop));
        self.lock_piece();
        true
    }

    /// Release every held input (e.g. when a pause menu opens).
    pub fn release_all(&mut self) {
        self.record(Op::ReleaseAll);
        self.input.clear();
        self.shift_dir = 0;
        self.das_held_ms = 0.0;
        self.arr_acc_ms = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{TOTAL_HEIGHT, VISIBLE_HEIGHT};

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

    /// Builds the board from text rows (bottom-aligned), '#' = garbage.
    fn set_rows(g: &mut Game, rows: &[&str]) {
        let bottom = TOTAL_HEIGHT - rows.len();
        for (i, r) in rows.iter().enumerate() {
            for (x, ch) in r.chars().enumerate() {
                g.board.set(x as i32, (bottom + i) as i32, if ch == '#' { cell::GARBAGE } else { cell::EMPTY });
            }
        }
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
        press(&mut g, GameAction::MoveLeft); // the tap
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
    fn gravity_moves_piece_down_one_row_per_second() {
        let mut g = Game::new(zen(), 7);
        press(&mut g, GameAction::Hold); // start the game
        let y0 = g.active().y;
        for _ in 0..101 {
            g.tick(0.01);
        }
        assert_eq!(g.active().y, y0 + 1);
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
        assert_eq!(c[0].attack, 4 + 10); // also an all clear
        assert!(c[0].all_clear);
    }

    #[test]
    fn t_spin_double_is_detected() {
        // Classic TSD slot; the T is rotated in from above.
        let mut g = Game::new(zen(), 7);
        set_rows(&mut g, &["##........", "#...######", "##.#######"]);
        g.spawn(PieceKind::T);
        // T pointing left inside the slot, then CCW to point down (no kick needed).
        g.active = ActivePiece { kind: PieceKind::T, rot: 3, x: 1, y: TOTAL_HEIGHT as i32 - 3 };
        assert!(g.active.fits(&g.board));
        g.last_rotation = None;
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
        g.spawn(PieceKind::I); // occupies columns 3..=6
        set_rows(&mut g, &["###....###"]);
        g.drain_events().for_each(drop);
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.stats().lines, 1);
        let evs: Vec<_> = g.drain_events().collect();
        assert!(evs.contains(&GameEvent::LinesCleared { rows: vec![EXPORT_HEIGHT as u8 - 1] }));
        assert!(clears(&mut g).is_empty()); // already drained
        let _ = VISIBLE_HEIGHT;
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
        // A non-clearing piece lets it rise.
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.pending_garbage(), 0);
        let garbage = (0..TOTAL_HEIGHT).filter(|&y| g.board().row(y).contains(&cell::GARBAGE)).count();
        assert_eq!(garbage, 3);
        // Quad (4 attack) against 2 pending: cancels 2, sends 2.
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
        // Fill the whole visible field except one column, so the next piece
        // can only rest in the leeway rows above it.
        for y in BUFFER_HEIGHT..TOTAL_HEIGHT {
            for x in 0..9 {
                g.board.set(x, y as i32, cell::GARBAGE);
            }
        }
        g.spawn(PieceKind::O);
        g.active.x = 0; // off to the side, so it won't block the next spawn
        press(&mut g, GameAction::HardDrop);
        assert_eq!(g.state(), GameState::Playing, "locking in the leeway is allowed");
        let leeway_filled = (BUFFER_HEIGHT - LEEWAY_ROWS..BUFFER_HEIGHT).all(|y| g.board().row(y)[0] != cell::EMPTY);
        assert!(leeway_filled);
        // Another O on top of it locks entirely above the leeway: lock out.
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
}

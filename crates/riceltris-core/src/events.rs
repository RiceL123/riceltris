use crate::PieceKind;

/// Discrete audio cues. Frontends map these to their own sound assets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEvent {
    Move,
    Rotate,
    /// A rotation that would score as a spin if the piece locked now.
    RotateSpin,
    SoftDrop,
    HardDrop,
    Hold,
    Lock,
    LineClear(u8),
    Spin,
    Combo(u32),
    BackToBack,
    AllClear,
    TopOut,
    Win,
}

impl SoundEvent {
    pub fn name(&self) -> &'static str {
        match self {
            SoundEvent::Move => "move",
            SoundEvent::Rotate => "rotate",
            SoundEvent::RotateSpin => "rotate_spin",
            SoundEvent::SoftDrop => "soft_drop",
            SoundEvent::HardDrop => "hard_drop",
            SoundEvent::Hold => "hold",
            SoundEvent::Lock => "lock",
            SoundEvent::LineClear(_) => "line_clear",
            SoundEvent::Spin => "spin",
            SoundEvent::Combo(_) => "combo",
            SoundEvent::BackToBack => "back_to_back",
            SoundEvent::AllClear => "all_clear",
            SoundEvent::TopOut => "top_out",
            SoundEvent::Win => "win",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    None,
    Mini,
    Full,
}

/// Everything notable about one piece locking (emitted for line clears and
/// zero-line spins).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearInfo {
    pub piece: PieceKind,
    pub lines: u8,
    pub spin: Spin,
    /// Back-to-back chain length *after* this clear (0 = first difficult clear).
    pub b2b: i32,
    /// True when this clear was boosted by back-to-back.
    pub b2b_bonus: bool,
    /// Combo count after this clear (0 = first clear of a chain).
    pub combo: i32,
    pub attack: u32,
    pub all_clear: bool,
}

impl ClearInfo {
    /// Main callout text, e.g. "QUAD", "T-SPIN DOUBLE", "J-SPIN MINI SINGLE".
    pub fn title(&self) -> String {
        let lines = match self.lines {
            0 => "",
            1 => "SINGLE",
            2 => "DOUBLE",
            3 => "TRIPLE",
            _ => "QUAD",
        };
        match self.spin {
            Spin::None => lines.to_string(),
            spin => {
                let mut t = format!("{}-SPIN", self.piece.letter());
                // Non-T spins always score as minis; only call T minis out explicitly.
                if spin == Spin::Mini && self.piece == PieceKind::T {
                    t.push_str(" MINI");
                }
                if !lines.is_empty() {
                    t.push(' ');
                    t.push_str(lines);
                }
                t
            }
        }
    }
}

/// Everything a frontend may want to react to. Drained with `Game::drain_events`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameEvent {
    Sound(SoundEvent),
    PieceSpawned { kind: PieceKind },
    PieceLocked { kind: PieceKind },
    /// Exported-row indices (see `Game::board_bytes`) that were cleared.
    LinesCleared { rows: Vec<u8> },
    Clear(ClearInfo),
    /// The piece just locked used `extra` more inputs than the optimum.
    FinesseFault { extra: u32 },
    /// Countdown number now showing (3, 2, 1).
    Countdown(u32),
    /// GO: the round (and timer) has started.
    Started,
    /// Garbage rose into the board.
    GarbageReceived { lines: u32 },
    /// `Game::restart` ran (frontends running an opponent restart it too).
    Restarted,
    Finished,
    TopOut,
}

impl GameEvent {
    pub fn kind_name(&self) -> &'static str {
        match self {
            GameEvent::Sound(_) => "sound",
            GameEvent::PieceSpawned { .. } => "piece_spawned",
            GameEvent::PieceLocked { .. } => "piece_locked",
            GameEvent::LinesCleared { .. } => "lines_cleared",
            GameEvent::Clear(_) => "clear",
            GameEvent::FinesseFault { .. } => "finesse_fault",
            GameEvent::Countdown(_) => "countdown",
            GameEvent::Started => "started",
            GameEvent::GarbageReceived { .. } => "garbage_received",
            GameEvent::Restarted => "restarted",
            GameEvent::Finished => "finished",
            GameEvent::TopOut => "top_out",
        }
    }
}

use crate::PieceKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundEvent {
    Move,
    Rotate,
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

/// Where a piece locked and what the rows it filled looked like, for visual effects.
/// Rows and cells use exported board coordinates; cells above the exported area are left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Impact {
    pub kind: PieceKind,
    pub cells: Vec<(u8, u8)>,
    /// How many rows it fell in the hard drop that locked it, or `None` when it locked where it was.
    pub dropped: Option<u8>,
    pub cleared: Vec<(u8, [u8; crate::board::WIDTH])>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearInfo {
    pub piece: PieceKind,
    pub lines: u8,
    pub spin: Spin,
    pub b2b: i32,
    pub b2b_bonus: bool,
    pub combo: i32,
    pub attack: u32,
    pub all_clear: bool,
    pub bombs: u32,
}

impl ClearInfo {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameEvent {
    Sound(SoundEvent),
    PieceSpawned { kind: PieceKind },
    PieceLocked { kind: PieceKind },
    LinesCleared { rows: Vec<u8> },
    Impact(Impact),
    Clear(ClearInfo),
    FinesseFault { extra: u32 },
    Countdown(u32),
    Started,
    GarbageReceived { lines: u32 },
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
            GameEvent::Impact(_) => "impact",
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

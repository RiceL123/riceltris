#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum GameAction {
    MoveLeft = 0,
    MoveRight = 1,
    SoftDrop = 2,
    HardDrop = 3,
    RotateCw = 4,
    RotateCcw = 5,
    Rotate180 = 6,
    Hold = 7,
    Restart = 8,
}

impl GameAction {
    pub const COUNT: usize = 9;
    pub const ALL: [GameAction; 9] = [
        GameAction::MoveLeft,
        GameAction::MoveRight,
        GameAction::SoftDrop,
        GameAction::HardDrop,
        GameAction::RotateCcw,
        GameAction::RotateCw,
        GameAction::Rotate180,
        GameAction::Hold,
        GameAction::Restart,
    ];

    pub fn id(self) -> &'static str {
        match self {
            GameAction::MoveLeft => "move_left",
            GameAction::MoveRight => "move_right",
            GameAction::SoftDrop => "soft_drop",
            GameAction::HardDrop => "hard_drop",
            GameAction::RotateCw => "rotate_cw",
            GameAction::RotateCcw => "rotate_ccw",
            GameAction::Rotate180 => "rotate_180",
            GameAction::Hold => "hold",
            GameAction::Restart => "restart",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            GameAction::MoveLeft => "Move left",
            GameAction::MoveRight => "Move right",
            GameAction::SoftDrop => "Soft drop",
            GameAction::HardDrop => "Hard drop",
            GameAction::RotateCw => "Rotate CW",
            GameAction::RotateCcw => "Rotate CCW",
            GameAction::Rotate180 => "Rotate 180",
            GameAction::Hold => "Hold",
            GameAction::Restart => "Retry",
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        use GameAction::*;
        [MoveLeft, MoveRight, SoftDrop, HardDrop, RotateCw, RotateCcw, Rotate180, Hold, Restart]
            .get(v as usize)
            .copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionEvent {
    pub action: GameAction,
    pub pressed: bool,
    pub source_id: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Pressed,
    Released,
}

#[derive(Clone, Debug, Default)]
pub struct InputState {
    held: [[u64; 4]; GameAction::COUNT],
}

impl InputState {
    pub fn apply(&mut self, ev: ActionEvent) -> Option<Edge> {
        let was_held = self.is_held(ev.action);
        let set = &mut self.held[ev.action as usize];
        let (word, bit) = ((ev.source_id / 64) as usize, 1u64 << (ev.source_id % 64));
        if ev.pressed {
            set[word] |= bit;
        } else {
            set[word] &= !bit;
        }
        match (was_held, self.is_held(ev.action)) {
            (false, true) => Some(Edge::Pressed),
            (true, false) => Some(Edge::Released),
            _ => None,
        }
    }

    pub fn is_held(&self, action: GameAction) -> bool {
        self.held[action as usize].iter().any(|&w| w != 0)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(action: GameAction, pressed: bool, source_id: u8) -> ActionEvent {
        ActionEvent { action, pressed, source_id }
    }

    #[test]
    fn two_sources_for_one_action_do_not_cancel() {
        let mut s = InputState::default();
        assert_eq!(s.apply(ev(GameAction::RotateCw, true, 1)), Some(Edge::Pressed));
        assert_eq!(s.apply(ev(GameAction::RotateCw, true, 200)), None);
        assert_eq!(s.apply(ev(GameAction::RotateCw, false, 1)), None);
        assert!(s.is_held(GameAction::RotateCw));
        assert_eq!(s.apply(ev(GameAction::RotateCw, false, 200)), Some(Edge::Released));
    }

    #[test]
    fn os_key_repeat_is_ignored() {
        let mut s = InputState::default();
        assert_eq!(s.apply(ev(GameAction::MoveLeft, true, 3)), Some(Edge::Pressed));
        assert_eq!(s.apply(ev(GameAction::MoveLeft, true, 3)), None);
    }
}

use crate::board::Board;

impl PieceKind {
    pub fn letter(self) -> char {
        match self {
            PieceKind::I => 'I',
            PieceKind::J => 'J',
            PieceKind::L => 'L',
            PieceKind::O => 'O',
            PieceKind::S => 'S',
            PieceKind::T => 'T',
            PieceKind::Z => 'Z',
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PieceKind {
    I = 1,
    J = 2,
    L = 3,
    O = 4,
    S = 5,
    T = 6,
    Z = 7,
}

impl PieceKind {
    pub const ALL: [PieceKind; 7] = [
        PieceKind::I,
        PieceKind::J,
        PieceKind::L,
        PieceKind::O,
        PieceKind::S,
        PieceKind::T,
        PieceKind::Z,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v.wrapping_sub(1) as usize).copied()
    }

    fn box_size(self) -> i32 {
        match self {
            PieceKind::I => 4,
            PieceKind::O => 2,
            _ => 3,
        }
    }

    fn spawn_cells(self) -> [(i32, i32); 4] {
        match self {
            PieceKind::I => [(0, 1), (1, 1), (2, 1), (3, 1)],
            PieceKind::J => [(0, 0), (0, 1), (1, 1), (2, 1)],
            PieceKind::L => [(2, 0), (0, 1), (1, 1), (2, 1)],
            PieceKind::O => [(0, 0), (1, 0), (0, 1), (1, 1)],
            PieceKind::S => [(1, 0), (2, 0), (0, 1), (1, 1)],
            PieceKind::T => [(1, 0), (0, 1), (1, 1), (2, 1)],
            PieceKind::Z => [(0, 0), (1, 0), (1, 1), (2, 1)],
        }
    }

    pub fn cells(self, rot: u8) -> [(i32, i32); 4] {
        let n = self.box_size();
        let mut cells = self.spawn_cells();
        for _ in 0..(rot % 4) {
            for c in &mut cells {
                *c = (n - 1 - c.1, c.0);
            }
        }
        cells
    }

    pub fn spawn_x(self) -> i32 {
        (crate::board::WIDTH as i32 - self.box_size()) / 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivePiece {
    pub kind: PieceKind,
    pub rot: u8,
    pub x: i32,
    pub y: i32,
}

impl ActivePiece {
    pub fn spawn(kind: PieceKind) -> Self {
        Self { kind, rot: 0, x: kind.spawn_x(), y: crate::board::SPAWN_Y }
    }

    pub fn cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.kind.cells(self.rot).into_iter().map(move |(cx, cy)| (self.x + cx, self.y + cy))
    }

    pub fn fits(&self, board: &Board) -> bool {
        self.cells().all(|(x, y)| board.is_free(x, y))
    }

    pub fn shifted(&self, dx: i32, dy: i32) -> Self {
        Self { x: self.x + dx, y: self.y + dy, ..*self }
    }

    pub fn dropped(&self, board: &Board) -> Self {
        let mut p = *self;
        while p.shifted(0, 1).fits(board) {
            p = p.shifted(0, 1);
        }
        p
    }
}

pub fn kicks(kind: PieceKind, from: u8, to: u8) -> &'static [(i32, i32)] {
    const NONE: &[(i32, i32)] = &[(0, 0)];
    const JLSTZ_0R: &[(i32, i32)] = &[(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)];
    const JLSTZ_R0: &[(i32, i32)] = &[(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)];
    const JLSTZ_2L: &[(i32, i32)] = &[(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)];
    const JLSTZ_L2: &[(i32, i32)] = &[(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)];
    const I_0R: &[(i32, i32)] = &[(0, 0), (-2, 0), (1, 0), (-2, 1), (1, -2)];
    const I_R0: &[(i32, i32)] = &[(0, 0), (2, 0), (-1, 0), (2, -1), (-1, 2)];
    const I_R2: &[(i32, i32)] = &[(0, 0), (-1, 0), (2, 0), (-1, -2), (2, 1)];
    const I_2R: &[(i32, i32)] = &[(0, 0), (1, 0), (-2, 0), (1, 2), (-2, -1)];
    const SRS_PLUS_180_02: &[(i32, i32)] = &[(0, 0), (0, -1), (1, -1), (-1, -1), (1, 0), (-1, 0)];
    const SRS_PLUS_180_20: &[(i32, i32)] = &[(0, 0), (0, 1), (-1, 1), (1, 1), (-1, 0), (1, 0)];
    const SRS_PLUS_180_RL: &[(i32, i32)] = &[(0, 0), (1, 0), (1, -2), (1, -1), (0, -2), (0, -1)];
    const SRS_PLUS_180_LR: &[(i32, i32)] = &[(0, 0), (-1, 0), (-1, -2), (-1, -1), (0, -2), (0, -1)];

    if kind == PieceKind::O {
        return NONE;
    }
    let (from, to) = (from % 4, to % 4);
    match (from, to) {
        (0, 2) => return SRS_PLUS_180_02,
        (2, 0) => return SRS_PLUS_180_20,
        (1, 3) => return SRS_PLUS_180_RL,
        (3, 1) => return SRS_PLUS_180_LR,
        _ => {}
    }
    if kind == PieceKind::I {
        match (from, to) {
            (0, 1) | (3, 2) => I_0R,
            (1, 0) | (2, 3) => I_R0,
            (1, 2) | (0, 3) => I_R2,
            (2, 1) | (3, 0) => I_2R,
            _ => NONE,
        }
    } else {
        match (from, to) {
            (0, 1) | (2, 1) => JLSTZ_0R,
            (1, 0) | (1, 2) => JLSTZ_R0,
            (2, 3) | (0, 3) => JLSTZ_2L,
            (3, 2) | (3, 0) => JLSTZ_L2,
            _ => NONE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_rotations_return_to_spawn() {
        for k in PieceKind::ALL {
            let mut a = k.cells(4);
            let mut b = k.cells(0);
            a.sort();
            b.sort();
            assert_eq!(a, b, "{k:?}");
        }
    }

    #[test]
    fn t_rotates_clockwise_to_point_right() {
        let mut c = PieceKind::T.cells(1);
        c.sort();
        assert_eq!(c, [(1, 0), (1, 1), (1, 2), (2, 1)]);
    }

    #[test]
    fn kick_tables_are_mirror_consistent() {
        for k in [PieceKind::T, PieceKind::I] {
            for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0), (0, 2)] {
                let f = kicks(k, a, b);
                let r = kicks(k, b, a);
                assert_eq!(f.len(), r.len());
                for (p, q) in f.iter().zip(r) {
                    assert_eq!((p.0, p.1), (-q.0, -q.1), "{k:?} {a}->{b}");
                }
            }
        }
    }

    #[test]
    fn o_does_not_wobble() {
        let mut a = PieceKind::O.cells(1);
        a.sort();
        assert_eq!(a, [(0, 0), (0, 1), (1, 0), (1, 1)]);
    }
}

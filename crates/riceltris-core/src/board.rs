use crate::piece::ActivePiece;

pub const WIDTH: usize = 10;
pub const VISIBLE_HEIGHT: usize = 20;
/// Hidden rows above the visible field (pieces can be pushed up by garbage).
pub const BUFFER_HEIGHT: usize = 20;
pub const TOTAL_HEIGHT: usize = VISIBLE_HEIGHT + BUFFER_HEIGHT;
/// Rows just above the visible field that you may lock pieces into without
/// topping out (jstris-style: 20 + 2 = 22 usable rows). Pieces also spawn in
/// these rows, so you top out when the spawn spot is blocked or a piece locks
/// entirely above them.
pub const LEEWAY_ROWS: usize = 2;
/// Bounding-box row where new pieces spawn: the two rows just above the field.
pub const SPAWN_Y: i32 = BUFFER_HEIGHT as i32 - 2;
/// Rows above the visible field sent to frontends (the leeway / spawn rows).
/// The framed field itself stays `VISIBLE_HEIGHT` tall: 22 rows shown in all.
pub const SHOWN_ABOVE: usize = LEEWAY_ROWS;
pub const EXPORT_TOP: usize = BUFFER_HEIGHT - SHOWN_ABOVE;
pub const EXPORT_HEIGHT: usize = VISIBLE_HEIGHT + SHOWN_ABOVE;

/// Byte encoding shared with every frontend (see `Game::board_bytes`).
pub mod cell {
    pub const EMPTY: u8 = 0;
    // 1..=7 are `PieceKind` values.
    pub const GARBAGE: u8 = 8;
    /// OR-ed onto a piece kind to mark the ghost (landing preview).
    pub const GHOST_FLAG: u8 = 0x40;
    /// OR-ed onto a piece kind to mark the active, falling piece.
    pub const ACTIVE_FLAG: u8 = 0x80;
}

#[derive(Clone, Debug)]
pub struct Board {
    rows: [[u8; WIDTH]; TOTAL_HEIGHT],
}

impl Default for Board {
    fn default() -> Self {
        Self { rows: [[cell::EMPTY; WIDTH]; TOTAL_HEIGHT] }
    }
}

impl Board {
    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        if x < 0 || y < 0 || x >= WIDTH as i32 || y >= TOTAL_HEIGHT as i32 {
            return None;
        }
        Some(self.rows[y as usize][x as usize])
    }

    pub fn is_free(&self, x: i32, y: i32) -> bool {
        self.get(x, y) == Some(cell::EMPTY)
    }

    pub fn set(&mut self, x: i32, y: i32, value: u8) {
        if self.get(x, y).is_some() {
            self.rows[y as usize][x as usize] = value;
        }
    }

    pub fn place(&mut self, piece: &ActivePiece) {
        for (x, y) in piece.cells() {
            self.set(x, y, piece.kind as u8);
        }
    }

    pub fn full_rows(&self) -> Vec<usize> {
        (0..TOTAL_HEIGHT).filter(|&y| self.rows[y].iter().all(|&c| c != cell::EMPTY)).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|r| r.iter().all(|&c| c == cell::EMPTY))
    }

    /// Pushes everything up one row and adds a garbage row with a hole at `hole`.
    pub fn push_garbage_row(&mut self, hole: usize) {
        self.rows.rotate_left(1);
        let mut row = [cell::GARBAGE; WIDTH];
        row[hole.min(WIDTH - 1)] = cell::EMPTY;
        self.rows[TOTAL_HEIGHT - 1] = row;
    }

    /// Removes full rows, shifts everything above down, and returns the cleared
    /// row indices (pre-clear, top to bottom).
    pub fn clear_full_rows(&mut self) -> Vec<usize> {
        let cleared: Vec<usize> = (0..TOTAL_HEIGHT)
            .filter(|&y| self.rows[y].iter().all(|&c| c != cell::EMPTY))
            .collect();
        if cleared.is_empty() {
            return cleared;
        }
        let mut write = TOTAL_HEIGHT;
        for read in (0..TOTAL_HEIGHT).rev() {
            if !cleared.contains(&read) {
                write -= 1;
                self.rows[write] = self.rows[read];
            }
        }
        for row in &mut self.rows[..write] {
            *row = [cell::EMPTY; WIDTH];
        }
        cleared
    }

    pub fn row(&self, y: usize) -> &[u8; WIDTH] {
        &self.rows[y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clears_full_rows_and_shifts_down() {
        let mut b = Board::default();
        let bottom = TOTAL_HEIGHT as i32 - 1;
        for x in 0..WIDTH as i32 {
            b.set(x, bottom, cell::GARBAGE);
        }
        b.set(0, bottom - 1, 3);
        assert_eq!(b.clear_full_rows(), vec![TOTAL_HEIGHT - 1]);
        assert_eq!(b.get(0, bottom), Some(3));
        assert_eq!(b.get(1, bottom), Some(cell::EMPTY));
    }

    #[test]
    fn walls_and_floor_are_solid() {
        let b = Board::default();
        assert!(!b.is_free(-1, 25));
        assert!(!b.is_free(WIDTH as i32, 25));
        assert!(!b.is_free(0, TOTAL_HEIGHT as i32));
        assert!(b.is_free(0, 0));
    }
}

use crate::piece::ActivePiece;

pub const WIDTH: usize = 10;
pub const VISIBLE_HEIGHT: usize = 20;
pub const BUFFER_HEIGHT: usize = 20;
pub const TOTAL_HEIGHT: usize = VISIBLE_HEIGHT + BUFFER_HEIGHT;
pub const LEEWAY_ROWS: usize = 2;
pub const SPAWN_Y: i32 = (BUFFER_HEIGHT - LEEWAY_ROWS) as i32;
pub const SHOWN_ABOVE: usize = LEEWAY_ROWS;
pub const EXPORT_TOP: usize = BUFFER_HEIGHT - SHOWN_ABOVE;
pub const EXPORT_HEIGHT: usize = VISIBLE_HEIGHT + SHOWN_ABOVE;

pub mod cell {
    pub const EMPTY: u8 = 0;
    pub const GARBAGE: u8 = 8;
    pub const BOMB: u8 = 0x20;
    pub const GHOST_FLAG: u8 = 0x40;
    pub const ACTIVE_FLAG: u8 = 0x80;
}

#[derive(Clone, Debug)]
pub struct Board {
    rows: [[u8; WIDTH]; TOTAL_HEIGHT],
    bombs: [Option<u8>; TOTAL_HEIGHT],
}

impl Default for Board {
    fn default() -> Self {
        Self { rows: [[cell::EMPTY; WIDTH]; TOTAL_HEIGHT], bombs: [None; TOTAL_HEIGHT] }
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

    pub fn clear_bomb(&mut self, y: usize) {
        if let Some(b) = self.bombs.get_mut(y) {
            *b = None;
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

    pub fn push_garbage_row(&mut self, hole: usize) {
        self.push_row(hole, false);
    }

    pub fn push_bomb_row(&mut self, hole: usize) {
        self.push_row(hole, true);
    }

    fn push_row(&mut self, hole: usize, bomb: bool) {
        let hole = hole.min(WIDTH - 1);
        self.rows.rotate_left(1);
        self.bombs.rotate_left(1);
        let mut row = [cell::GARBAGE; WIDTH];
        row[hole] = cell::EMPTY;
        self.rows[TOTAL_HEIGHT - 1] = row;
        self.bombs[TOTAL_HEIGHT - 1] = bomb.then_some(hole as u8);
    }

    pub fn load_bottom(&mut self, rows: &[[u8; WIDTH]]) {
        let start = TOTAL_HEIGHT - rows.len().min(TOTAL_HEIGHT);
        for (y, row) in rows.iter().take(TOTAL_HEIGHT).enumerate() {
            self.rows[start + y] = *row;
        }
    }

    pub fn bomb(&self, y: usize) -> Option<usize> {
        self.bombs.get(y).copied().flatten().map(usize::from)
    }

    pub fn live_bomb(&self, y: usize) -> Option<usize> {
        self.bomb(y).filter(|&x| self.rows[y][x] == cell::EMPTY)
    }

    pub fn clear_full_rows(&mut self) -> Vec<usize> {
        let cleared = self.full_rows();
        if cleared.is_empty() {
            return cleared;
        }
        let mut write = TOTAL_HEIGHT;
        for read in (0..TOTAL_HEIGHT).rev() {
            if !cleared.contains(&read) {
                write -= 1;
                self.rows[write] = self.rows[read];
                self.bombs[write] = self.bombs[read];
            }
        }
        for y in 0..write {
            self.rows[y] = [cell::EMPTY; WIDTH];
            self.bombs[y] = None;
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

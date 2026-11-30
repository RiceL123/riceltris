//! Minimum-input search for finesse fault detection.
//!
//! The optimum is searched on an empty board from the spawn position using taps,
//! DAS-to-wall and the three rotations (each costs one input). Placements are
//! compared by footprint, so equivalent S/Z/I orientations match.

use crate::board::WIDTH;
use crate::piece::{ActivePiece, PieceKind, kicks};
use std::collections::VecDeque;

fn footprint(kind: PieceKind, rot: u8, x: i32) -> [(i32, i32); 4] {
    let mut cells = kind.cells(rot).map(|(cx, cy)| (cx + x, cy));
    let min_y = cells.iter().map(|c| c.1).min().unwrap_or(0);
    for c in &mut cells {
        c.1 -= min_y;
    }
    cells.sort();
    cells
}

fn in_bounds(kind: PieceKind, rot: u8, x: i32) -> bool {
    kind.cells(rot).iter().all(|&(cx, _)| (0..WIDTH as i32).contains(&(cx + x)))
}

/// Fewest inputs that place `piece` (its final rotation and column), or `None`
/// if it isn't reachable by moving at the top and hard dropping.
pub fn min_inputs(piece: &ActivePiece) -> Option<u32> {
    let kind = piece.kind;
    let target = footprint(kind, piece.rot, piece.x);
    const OFF: i32 = 4;
    let idx = |rot: u8, x: i32| rot as usize * 20 + (x + OFF) as usize;
    let mut dist = [u32::MAX; 80];
    let mut queue = VecDeque::new();
    let start = (0u8, kind.spawn_x());
    dist[idx(start.0, start.1)] = 0;
    queue.push_back(start);

    while let Some((rot, x)) = queue.pop_front() {
        let d = dist[idx(rot, x)];
        if footprint(kind, rot, x) == target {
            return Some(d);
        }
        let mut next = Vec::with_capacity(7);
        for dx in [-1, 1] {
            if in_bounds(kind, rot, x + dx) {
                next.push((rot, x + dx));
            }
            let mut wall = x;
            while in_bounds(kind, rot, wall + dx) {
                wall += dx;
            }
            next.push((rot, wall));
        }
        for delta in [1u8, 3, 2] {
            let to = (rot + delta) % 4;
            if let Some(&(dx, _)) = kicks(kind, rot, to).iter().find(|&&(dx, _)| in_bounds(kind, to, x + dx)) {
                next.push((to, x + dx));
            }
        }
        for (r, nx) in next {
            let i = idx(r, nx);
            if dist[i] == u32::MAX {
                dist[i] = d + 1;
                queue.push_back((r, nx));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(kind: PieceKind, rot: u8, x: i32) -> ActivePiece {
        ActivePiece { kind, rot, x, y: 30 }
    }

    #[test]
    fn spawn_position_needs_no_inputs() {
        assert_eq!(min_inputs(&at(PieceKind::T, 0, 3)), Some(0));
    }

    #[test]
    fn walls_are_one_input() {
        assert_eq!(min_inputs(&at(PieceKind::T, 0, 0)), Some(1));
        assert_eq!(min_inputs(&at(PieceKind::O, 0, 8)), Some(1));
    }

    #[test]
    fn flat_180_is_one_input() {
        assert_eq!(min_inputs(&at(PieceKind::T, 2, 3)), Some(1));
    }

    #[test]
    fn s_vertical_orientations_are_equivalent() {
        // S rotated right at x and rotated left at x+1 occupy the same cells.
        let a = min_inputs(&at(PieceKind::S, 1, 3)).unwrap();
        let b = min_inputs(&at(PieceKind::S, 3, 4)).unwrap();
        assert_eq!(a, b);
    }
}

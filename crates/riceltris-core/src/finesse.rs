use crate::board::WIDTH;
use crate::piece::{ActivePiece, PieceKind, kicks};
use std::collections::VecDeque;
use std::sync::OnceLock;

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

/// Columns are stored this far in: a piece's box can hang over the left wall.
const OFF: i32 = 4;
const COLUMNS: usize = 20;
type Distances = [[Option<u8>; COLUMNS]; 4];

fn at(rot: u8, x: i32) -> (usize, usize) {
    (rot as usize, (x + OFF) as usize)
}

/// The fewest inputs that put a piece in this rotation and column, or one that fills the same cells.
pub fn min_inputs(piece: &ActivePiece) -> Option<u32> {
    static TABLE: [OnceLock<Distances>; PieceKind::ALL.len()] = [const { OnceLock::new() }; PieceKind::ALL.len()];
    let distances = TABLE[piece.kind as usize - 1].get_or_init(|| distances(piece.kind));
    let column = usize::try_from(piece.x + OFF).ok()?;
    distances.get(piece.rot as usize)?.get(column).copied()?.map(u32::from)
}

fn distances(kind: PieceKind) -> Distances {
    let reached = explore(kind);
    let mut out = reached;
    for rot in 0..4 {
        for x in -OFF..COLUMNS as i32 - OFF {
            let target = footprint(kind, rot, x);
            let (r, c) = at(rot, x);
            out[r][c] = (0..4)
                .flat_map(|rot| (-OFF..COLUMNS as i32 - OFF).map(move |x| (rot, x)))
                .filter(|&(rot, x)| footprint(kind, rot, x) == target)
                .filter_map(|(rot, x)| reached[at(rot, x).0][at(rot, x).1])
                .min();
        }
    }
    out
}

fn explore(kind: PieceKind) -> Distances {
    let mut dist: Distances = [[None; COLUMNS]; 4];
    let mut queue = VecDeque::from([(0u8, kind.spawn_x(), 0u8)]);
    while let Some((rot, x, d)) = queue.pop_front() {
        let seen = &mut dist[at(rot, x).0][at(rot, x).1];
        if seen.is_some() {
            continue;
        }
        *seen = Some(d);
        for dx in [-1, 1] {
            if in_bounds(kind, rot, x + dx) {
                queue.push_back((rot, x + dx, d + 1));
            }
            let mut wall = x;
            while in_bounds(kind, rot, wall + dx) {
                wall += dx;
            }
            queue.push_back((rot, wall, d + 1));
        }
        for delta in [1u8, 3, 2] {
            let to = (rot + delta) % 4;
            if let Some(&(dx, _)) = kicks(kind, rot, to).iter().find(|&&(dx, _)| in_bounds(kind, to, x + dx)) {
                queue.push_back((to, x + dx, d + 1));
            }
        }
    }
    dist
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
        let a = min_inputs(&at(PieceKind::S, 1, 3)).unwrap();
        let b = min_inputs(&at(PieceKind::S, 3, 4)).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn every_spot_on_the_board_is_reachable_and_the_rest_is_not() {
        for kind in PieceKind::ALL {
            for rot in 0..4 {
                for x in -6..20 {
                    let inputs = min_inputs(&at(kind, rot, x));
                    assert_eq!(inputs.is_some(), in_bounds(kind, rot, x), "{kind:?} {rot} {x}");
                    assert!(inputs.is_none_or(|n| n <= 4), "{kind:?} {rot} {x}: {inputs:?}");
                }
            }
        }
    }
}

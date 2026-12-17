use crate::data::*;

/// riceltris: finds the same placements and soft drop distances as upstream, but keeps positions as
/// bits (one `u64` of heights per rotation and column) instead of in hash maps, and expands them
/// cheapest first, so each is expanded once.
pub fn find_moves(board: &Board, piece: Piece) -> Vec<(Placement, u32)> {
    puffin::profile_function!();
    let mut locks = Vec::with_capacity(64);
    let maps = CollisionMaps::new(board, piece);

    let fast_mode = board.cols.iter().all(|&c| c.leading_zeros() > 64 - 16);
    let mut search;
    if fast_mode {
        // Everything above the stack is reachable without soft drops, so only the gaps under it need a search.
        let open = maps.gaps();
        let no_gaps = open.iter().flatten().all(|&c| c == 0);
        search = Search::new(open);
        for rotation in ROTATIONS {
            for x in 0..10 {
                let mut location = PieceLocation { piece, rotation, x, y: 19 };
                if maps.obstructed(location) {
                    continue;
                }
                let distance = maps.drop_distance(location);
                location.y -= distance;
                if !no_gaps {
                    search.push_neighbours(location, distance as u32, &maps, board);
                }
                if location.canonical_form() == location {
                    locks.push((Placement { location, spin: Spin::None }, 0));
                }
            }
        }
        if no_gaps {
            return locks;
        }
    } else {
        let mut spawned = PieceLocation { piece, rotation: Rotation::North, x: 4, y: 19 };
        if maps.obstructed(spawned) {
            spawned.y += 1;
            if maps.obstructed(spawned) {
                return vec![];
            }
        }
        search = Search::new([[!0; 10]; 4]);
        search.push(Placement { location: spawned, spin: Spin::None }, 0);
    }

    let mut locked = [[[0u64; 10]; 4]; 3];
    for soft_drops in 0..MAX_SOFT_DROPS {
        while let Some(mv) = search.pop(soft_drops, piece) {
            let drop_dist = maps.drop_distance(mv.location);
            let dropped = Placement {
                location: PieceLocation { y: mv.location.y - drop_dist, ..mv.location },
                spin: if drop_dist == 0 { mv.spin } else { Spin::None },
            };

            // Cheapest first, so the first way to a lock is the one with the fewest soft drops.
            let lock = Placement { location: dropped.location.canonical_form(), ..dropped };
            if insert(&mut locked, lock) {
                locks.push((lock, soft_drops));
            }
            if drop_dist != 0 {
                search.push(dropped, soft_drops + drop_dist as u32);
            }
            search.push_neighbours(mv.location, soft_drops, &maps, board);
        }
    }
    locks
}

const ROTATIONS: [Rotation; 4] = [Rotation::North, Rotation::East, Rotation::South, Rotation::West];
const SPINS: [Spin; 3] = [Spin::None, Spin::Mini, Spin::Full];
const MAX_SOFT_DROPS: u32 = 40;
const END: u32 = u32::MAX;

/// One bit per spin, rotation, column and height.
type Positions = [[[u64; 10]; 4]; 3];

/// Adds a position to a set. False if it was there already.
#[inline(always)]
fn insert(set: &mut Positions, mv: Placement) -> bool {
    let l = mv.location;
    let column = &mut set[mv.spin as usize][l.rotation as usize][l.x as usize];
    let new = *column & 1 << l.y == 0;
    *column |= 1 << l.y;
    new
}

/// Positions waiting to be expanded, in one list per number of soft drops.
struct Search {
    /// The positions worth visiting, per rotation and column.
    open: [[u64; 10]; 4],
    /// Expanded already, so reached with as few soft drops as possible.
    done: Positions,
    heads: [u32; MAX_SOFT_DROPS as usize],
    /// A waiting position and the index of the next one in its list.
    waiting: Vec<(u16, u32)>,
    /// Waiting with the number of soft drops in `queued_at`.
    queued: Positions,
    queued_at: u32,
}

impl Search {
    fn new(open: [[u64; 10]; 4]) -> Self {
        Search {
            open,
            done: [[[0; 10]; 4]; 3],
            heads: [END; MAX_SOFT_DROPS as usize],
            waiting: Vec::new(),
            queued: [[[0; 10]; 4]; 3],
            queued_at: 0,
        }
    }

    #[inline(always)]
    fn push(&mut self, mv: Placement, soft_drops: u32) {
        let l = mv.location;
        let (spin, rotation, x) = (mv.spin as usize, l.rotation as usize, l.x as usize);
        let bit = 1u64 << l.y;
        if soft_drops >= MAX_SOFT_DROPS || self.open[rotation][x] & !self.done[spin][rotation][x] & bit == 0 {
            return;
        }
        // Moves cost nothing, so most positions are found again from each of their neighbours.
        if soft_drops == self.queued_at && !insert(&mut self.queued, mv) {
            return;
        }
        let head = &mut self.heads[soft_drops as usize];
        self.waiting.push(((spin << 12 | rotation << 10 | x << 6) as u16 | l.y as u16, *head));
        *head = self.waiting.len() as u32 - 1;
    }

    /// Takes a position reached with `soft_drops`, which must not go down between calls.
    #[inline(always)]
    fn pop(&mut self, soft_drops: u32, piece: Piece) -> Option<Placement> {
        if self.queued_at != soft_drops {
            self.queued_at = soft_drops;
            self.queued = self.done;
        }
        loop {
            let head = self.heads[soft_drops as usize];
            if head == END {
                return None;
            }
            let (at, next) = self.waiting[head as usize];
            self.heads[soft_drops as usize] = next;
            let mv = Placement {
                location: PieceLocation {
                    piece,
                    rotation: match at >> 10 & 3 {
                        0 => Rotation::North,
                        1 => Rotation::West,
                        2 => Rotation::South,
                        _ => Rotation::East,
                    },
                    x: (at >> 6 & 15) as i8,
                    y: (at & 63) as i8,
                },
                spin: SPINS[(at >> 12) as usize],
            };
            if insert(&mut self.done, mv) {
                return Some(mv);
            }
        }
    }

    /// Queues what a piece can reach from `from` without dropping.
    #[inline(always)]
    fn push_neighbours(&mut self, from: PieceLocation, soft_drops: u32, maps: &CollisionMaps, board: &Board) {
        for dx in [-1, 1] {
            let location = PieceLocation { x: from.x + dx, ..from };
            if !maps.obstructed(location) {
                self.push(Placement { location, spin: Spin::None }, soft_drops);
            }
        }
        if from.piece == Piece::O {
            return;
        }
        for (rotation, kicks) in [
            (from.rotation.cw(), &CW_KICKS[from.piece as usize][from.rotation as usize]),
            (from.rotation.ccw(), &CCW_KICKS[from.piece as usize][from.rotation as usize]),
        ] {
            if let Some(mv) = rotate(PieceLocation { rotation, ..from }, maps, board, kicks) {
                self.push(mv, soft_drops);
            }
        }
    }
}

const CW_KICKS: [[[(i8, i8); 5]; 4]; 7] =
    piece_lut!(piece => rotation_lut!(rotation => kicks(piece, rotation, rotation.cw())));
const CCW_KICKS: [[[(i8, i8); 5]; 4]; 7] =
    piece_lut!(piece => rotation_lut!(rotation => kicks(piece, rotation, rotation.ccw())));

const fn offsets(piece: Piece, rotation: Rotation) -> [(i8, i8); 5] {
    match piece {
        Piece::O => match rotation {
            Rotation::North => [(0, 0); 5],
            Rotation::East => [(0, -1); 5],
            Rotation::South => [(-1, -1); 5],
            Rotation::West => [(-1, 0); 5],
        },
        Piece::I => match rotation {
            Rotation::North => [(0, 0), (-1, 0), (2, 0), (-1, 0), (2, 0)],
            Rotation::East => [(-1, 0), (0, 0), (0, 0), (0, 1), (0, -2)],
            Rotation::South => [(-1, 1), (1, 1), (-2, 1), (1, 0), (-2, 0)],
            Rotation::West => [(0, 1), (0, 1), (0, 1), (0, -1), (0, 2)],
        },
        _ => match rotation {
            Rotation::North => [(0, 0); 5],
            Rotation::East => [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
            Rotation::South => [(0, 0); 5],
            Rotation::West => [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
        },
    }
}

const fn kicks(piece: Piece, from: Rotation, to: Rotation) -> [(i8, i8); 5] {
    let mut kicks = [(0, 0); 5];
    let from = offsets(piece, from);
    let to = offsets(piece, to);
    let mut i = 0;
    while i < kicks.len() {
        kicks[i] = (from[i].0 - to[i].0, from[i].1 - to[i].1);
        i += 1;
    }
    kicks
}

#[inline(always)]
fn rotate(
    unkicked: PieceLocation,
    maps: &CollisionMaps,
    board: &Board,
    kicks: &[(i8, i8); 5],
) -> Option<Placement> {
    let (i, location) = kicks
        .iter()
        .map(|&(dx, dy)| PieceLocation { x: unkicked.x + dx, y: unkicked.y + dy, ..unkicked })
        .enumerate()
        .find(|&(_, target)| !maps.obstructed(target))?;

    let mut spin = Spin::None;
    if location.piece == Piece::T {
        let occupied = |(cx, cy): (i8, i8)| board.occupied((cx + location.x, cy + location.y)) as u32;
        let front = occupied(location.rotation.rotate_cell((-1, 1))) + occupied(location.rotation.rotate_cell((1, 1)));
        let back = occupied(location.rotation.rotate_cell((-1, -1))) + occupied(location.rotation.rotate_cell((1, -1)));
        if front + back >= 3 {
            spin = if front == 2 || i == 4 { Spin::Full } else { Spin::Mini };
        }
    }
    Some(Placement { location, spin })
}

/// Columns are stored this far in, so a piece kicked past a wall reads a solid column.
const MARGIN: i8 = 3;

/// The heights at which the piece overlaps something, per rotation and column.
struct CollisionMaps {
    boards: [[u64; 16]; 4],
}

impl CollisionMaps {
    #[inline(always)]
    fn new(board: &Board, piece: Piece) -> Self {
        const CELLS: [[[(i8, i8); 4]; 4]; 7] =
            piece_lut!(piece => rotation_lut!(rotation => rotation.rotate_cells(piece.cells())));
        let mut cols = [!0u64; 16];
        cols[MARGIN as usize..][..10].copy_from_slice(&board.cols);
        let mut boards = [[!0; 16]; 4];
        for (map, cells) in boards.iter_mut().zip(&CELLS[piece as usize]) {
            let map: &mut [u64; 10] = (&mut map[MARGIN as usize..][..10]).try_into().unwrap();
            *map = [0; 10];
            for &(dx, dy) in cells {
                let from: &[u64; 10] = cols[(MARGIN + dx) as usize..][..10].try_into().unwrap();
                if dy < 0 {
                    for (m, &c) in map.iter_mut().zip(from) {
                        *m |= !(!c << -dy);
                    }
                } else {
                    for (m, &c) in map.iter_mut().zip(from) {
                        *m |= c >> dy;
                    }
                }
            }
        }
        CollisionMaps { boards }
    }

    #[inline(always)]
    fn column(&self, piece: PieceLocation) -> u64 {
        self.boards[piece.rotation as usize][(piece.x + MARGIN) as usize & 15]
    }

    #[inline(always)]
    fn obstructed(&self, piece: PieceLocation) -> bool {
        piece.y < 0 || self.column(piece) & 1 << piece.y != 0
    }

    /// How far an unobstructed piece falls before it lands.
    #[inline(always)]
    fn drop_distance(&self, piece: PieceLocation) -> i8 {
        let below = self.column(piece) & ((1 << piece.y) - 1);
        piece.y - (64 - below.leading_zeros() as i8)
    }

    /// The unobstructed heights that have something above them in the piece's way.
    #[inline(always)]
    fn gaps(&self) -> [[u64; 10]; 4] {
        let mut out = [[0; 10]; 4];
        for (gaps, map) in out.iter_mut().zip(&self.boards) {
            for (gap, &c) in gaps.iter_mut().zip(&map[MARGIN as usize..]) {
                *gap = !c & (!0u64).checked_shr(c.leading_zeros()).unwrap_or(0);
            }
        }
        out
    }
}

//! riceltris: the same search graph as upstream, stored for one searching thread. Upstream shares
//! it between threads through thousands of locked hash maps per layer; here each layer keeps its
//! nodes, children and links in arrays that refer to each other by index, so following a move is
//! an array access and revealing a piece rebuilds nothing.

use std::collections::VecDeque;
use std::hash::{BuildHasher, Hasher};

use enumset::EnumSet;

use crate::data::{GameState, Piece, Placement, Rotation, Spin};

pub trait Evaluation:
    Ord + Copy + Default + std::ops::Add<Self::Reward, Output = Self> + 'static
{
    type Reward: Copy;
    type Weights;

    fn evaluate(weights: &Self::Weights, state: &GameState) -> Self;
    fn average(of: impl Iterator<Item = Option<Self>>) -> Self;
}

pub struct Dag<E: Evaluation> {
    root: GameState,
    root_node: u32,
    /// One layer per piece to place. The first holds the root, and there is always one past the known queue.
    layers: VecDeque<Layer<E>>,
    /// The nodes the last selection went through, one per layer, ending at the one to expand.
    path: Vec<u32>,
    updates: Vec<Update>,
    next_updates: Vec<Update>,
    rng: Rng,
}

pub struct ChildData<E: Evaluation> {
    pub resulting_state: GameState,
    /// The piece that came next, which is placed or swapped into reserve.
    pub next: Piece,
    pub mv: Placement,
    pub reward: E::Reward,
}

const NONE: u32 = u32::MAX;

struct Layer<E: Evaluation> {
    /// The piece placed from this layer, or `None` while it is a guess.
    piece: Option<Piece>,
    index: Index,
    nodes: Vec<Node<E>>,
    /// Parents of the nodes that have more than one.
    links: Vec<Link>,
    families: Vec<Family>,
    children: Vec<Child<E>>,
}

struct Node<E: Evaluation> {
    hash: u64,
    eval: E,
    parent: Parent,
    /// The last of the other parents, which form a ring in the order they were found.
    more_parents: u32,
    /// Index in `families` once expanded.
    family: u32,
    bag: EnumSet<Piece>,
}

/// A node in the layer before and the move that leads here from it.
#[derive(Clone, Copy)]
struct Parent {
    node: u32,
    mv: Move,
}

struct Link {
    parent: Parent,
    next: u32,
}

/// The children of one node, grouped by the piece placed and best first in each group.
struct Family {
    start: u32,
    groups: [u16; 8],
}

#[derive(Clone, Copy)]
struct Child<E: Evaluation> {
    mv: Move,
    node: u32,
    reward: E::Reward,
    cached_eval: E,
}

struct Update {
    parent: Parent,
    child: u32,
}

/// A placement and the next piece it was made with, packed into 20 bits.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Move(u32);

impl Move {
    fn new(next: Piece, mv: Placement) -> Self {
        let l = mv.location;
        Move(
            (next as u32) << 17
                | (l.piece as u32) << 14
                | (l.rotation as u32) << 12
                | (mv.spin as u32) << 10
                | (l.x as u32) << 6
                | l.y as u32,
        )
    }

    fn next(self) -> Piece {
        PIECES[(self.0 >> 17) as usize]
    }

    fn placement(self) -> Placement {
        Placement {
            location: crate::data::PieceLocation {
                piece: PIECES[(self.0 >> 14 & 7) as usize],
                rotation: [Rotation::North, Rotation::West, Rotation::South, Rotation::East]
                    [(self.0 >> 12 & 3) as usize],
                x: (self.0 >> 6 & 15) as i8,
                y: (self.0 & 63) as i8,
            },
            spin: [Spin::None, Spin::Mini, Spin::Full][(self.0 >> 10 & 3) as usize],
        }
    }
}

const PIECES: [Piece; 7] = [Piece::I, Piece::O, Piece::T, Piece::L, Piece::J, Piece::S, Piece::Z];

impl Family {
    fn group(&self, piece: Piece) -> std::ops::Range<usize> {
        let start = self.start as usize;
        start + self.groups[piece as usize] as usize..start + self.groups[piece as usize + 1] as usize
    }
}

impl<E: Evaluation> Dag<E> {
    pub fn new(root: GameState, queue: &[Piece]) -> Self {
        let mut layers: VecDeque<_> = queue.iter().map(|&piece| Layer::new(Some(piece))).collect();
        layers.push_back(Layer::new(None));
        let mut dag = Dag {
            root,
            root_node: 0,
            layers,
            path: Vec::new(),
            updates: Vec::new(),
            next_updates: Vec::new(),
            rng: Rng::new(),
        };
        dag.find_root();
        dag
    }

    fn find_root(&mut self) {
        let hash = hash(&self.root);
        let layer = &mut self.layers[0];
        self.root_node = layer.find(hash).unwrap_or_else(|| {
            layer.insert(hash, E::default(), Parent { node: NONE, mv: Move(0) }, self.root.bag)
        });
    }

    pub fn advance(&mut self, mv: Placement) {
        puffin::profile_function!();
        let top_layer = self.layers.pop_front().unwrap();
        self.root.advance(top_layer.piece.expect("cannot advance without next piece"), mv);
        if self.layers.is_empty() {
            self.layers.push_back(Layer::new(None));
        }
        self.find_root();
    }

    pub fn add_piece(&mut self, piece: Piece) {
        puffin::profile_function!();
        // TODO: backprop despeculated values
        match self.layers.iter_mut().find(|l| l.piece.is_none()) {
            Some(layer) => layer.piece = Some(piece),
            None => self.layers.push_back(Layer::new(Some(piece))),
        }
    }

    pub fn suggest(&self) -> Vec<Placement> {
        puffin::profile_function!();
        let layer = &self.layers[0];
        let Some(family) = layer.families.get(layer.nodes[self.root_node as usize].family as usize) else {
            return vec![];
        };
        let pieces = layer.piece.map_or(self.root.bag, EnumSet::only);
        let mut candidates: Vec<_> =
            pieces.iter().filter_map(|p| layer.children[family.group(p)].first()).collect();
        candidates.sort_by(|a, b| b.cached_eval.cmp(&a.cached_eval));
        candidates.into_iter().map(|c| c.mv.placement()).collect()
    }

    /// Walks from the root to a node nothing has been tried from yet. Returns its state and the piece
    /// placed from it, if that is known. The caller must then `expand` it.
    #[inline(always)]
    pub fn select(&mut self, speculate: bool, exploration: f64) -> Option<(GameState, Option<Piece>)> {
        let mut game_state = self.root;
        let mut node = self.root_node;
        self.path.clear();
        loop {
            let depth = self.path.len();
            if depth == self.layers.len() {
                self.layers.push_back(Layer::new(None));
            }
            let layer = &self.layers[depth];
            if layer.piece.is_none() && !speculate {
                return None;
            }
            self.path.push(node);
            let Some(family) = layer.families.get(layer.nodes[node as usize].family as usize) else {
                return Some((game_state, layer.piece));
            };

            let next = match layer.piece {
                Some(piece) => piece,
                None => {
                    let bag = game_state.bag;
                    bag.iter().nth(self.rng.below(bag.len())).unwrap()
                }
            };
            let children = &layer.children[family.group(next)];
            if children.is_empty() {
                return None;
            }
            let i = ((-self.rng.unit().ln() / exploration) % children.len() as f64) as usize;
            let child = &children[i];
            game_state.advance(next, child.mv.placement());
            node = child.node;
        }
    }

    /// Adds the children of the node `select` chose. They are sorted by the piece placed, in the order
    /// of `Piece`. Only states that have not been seen before are evaluated.
    #[inline(always)]
    pub fn expand(&mut self, children: &[ChildData<E>], weights: &E::Weights) {
        let depth = self.path.len() - 1;
        let node = self.path[depth];
        if depth + 1 == self.layers.len() {
            self.layers.push_back(Layer::new(None));
        }
        let (layer, next_layer) = {
            let (a, b) = self.layers.as_mut_slices();
            if depth + 1 < a.len() {
                let (a, b) = a.split_at_mut(depth + 1);
                (&mut a[depth], &mut b[0])
            } else if depth < a.len() {
                (&mut a[depth], &mut b[0])
            } else {
                let (a, b) = b[depth - a.len()..].split_at_mut(1);
                (&mut a[0], &mut b[0])
            }
        };

        // All of the hashes first, so the memory they lead to is fetched side by side.
        let mut hashes = [0; 64];
        let start = layer.children.len();
        let mut groups = [0u16; 8];
        layer.children.reserve(children.len());
        for batch in children.chunks(hashes.len()) {
            for (hash_, child) in hashes.iter_mut().zip(batch) {
                *hash_ = hash(&child.resulting_state);
                next_layer.index.prefetch(*hash_);
            }
            for (&hash, child) in hashes.iter().zip(batch) {
                let mv = Move::new(child.next, child.mv);
                let state = &child.resulting_state;
                let parent = Parent { node, mv };
                let (id, eval) = match next_layer.find(hash) {
                    Some(id) => {
                        next_layer.add_parent(id, parent);
                        (id, next_layer.nodes[id as usize].eval)
                    }
                    None => {
                        let eval = E::evaluate(weights, state);
                        (next_layer.insert(hash, eval, parent, state.bag), eval)
                    }
                };
                groups[child.next as usize + 1] += 1;
                layer.children.push(Child { mv, node: id, reward: child.reward, cached_eval: eval + child.reward });
            }
        }
        for i in 1..groups.len() {
            groups[i] += groups[i - 1];
        }
        let family = Family { start: start as u32, groups };
        for piece in PIECES {
            layer.children[family.group(piece)].sort_by(|a, b| b.cached_eval.cmp(&a.cached_eval));
        }
        layer.nodes[node as usize].family = layer.families.len() as u32;
        layer.families.push(family);
        layer.nodes[node as usize].eval = layer.best(node);

        self.updates.clear();
        layer.for_each_parent(node, |parent| self.updates.push(Update { parent, child: node }));
        for depth in (0..depth).rev() {
            if self.updates.is_empty() {
                break;
            }
            self.next_updates.clear();
            for update in &self.updates {
                let child_eval = self.layers[depth + 1].nodes[update.child as usize].eval;
                let layer = &mut self.layers[depth];
                if layer.update_child(update.parent, child_eval) {
                    let node = update.parent.node;
                    layer.for_each_parent(node, |parent| self.next_updates.push(Update { parent, child: node }));
                }
            }
            std::mem::swap(&mut self.updates, &mut self.next_updates);
        }
    }
}

impl<E: Evaluation> Layer<E> {
    fn new(piece: Option<Piece>) -> Self {
        Layer {
            piece,
            index: Index::new(),
            nodes: Vec::new(),
            links: Vec::new(),
            families: Vec::new(),
            children: Vec::new(),
        }
    }

    #[inline(always)]
    fn find(&self, hash: u64) -> Option<u32> {
        self.index.find(hash, &self.nodes)
    }

    #[inline(always)]
    fn insert(&mut self, hash: u64, eval: E, parent: Parent, bag: EnumSet<Piece>) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node { hash, eval, parent, more_parents: NONE, family: NONE, bag });
        self.index.insert(id, &self.nodes);
        id
    }

    #[inline(always)]
    fn add_parent(&mut self, node: u32, parent: Parent) {
        let node = &mut self.nodes[node as usize];
        if node.parent.node == NONE {
            node.parent = parent;
            return;
        }
        let new = self.links.len() as u32;
        let next = match self.links.get_mut(node.more_parents as usize) {
            Some(last) => std::mem::replace(&mut last.next, new),
            None => new,
        };
        self.links.push(Link { parent, next });
        node.more_parents = new;
    }

    #[inline(always)]
    fn for_each_parent(&self, node: u32, mut f: impl FnMut(Parent)) {
        let node = &self.nodes[node as usize];
        if node.parent.node == NONE {
            return;
        }
        f(node.parent);
        let Some(last) = self.links.get(node.more_parents as usize) else { return };
        let mut at = last.next;
        loop {
            let link = &self.links[at as usize];
            f(link.parent);
            if at == node.more_parents {
                return;
            }
            at = link.next;
        }
    }

    /// The value of an expanded node: its best child's, or the average over the pieces that could come next.
    #[inline(always)]
    fn best(&self, node: u32) -> E {
        let node = &self.nodes[node as usize];
        let family = &self.families[node.family as usize];
        let best_for = |p: Piece| self.children[family.group(p)].first().map(|c| c.cached_eval);
        match self.piece {
            Some(piece) => E::average(std::iter::once(best_for(piece))),
            None => E::average(node.bag.iter().map(best_for)),
        }
    }

    /// Gives a child its new value and moves it to its place in the order. True if that changed its parent's value.
    #[inline(always)]
    fn update_child(&mut self, parent: Parent, child_eval: E) -> bool {
        let piece = parent.mv.next();
        if self.piece.is_some_and(|known| known != piece) {
            return false;
        }
        let group = self.families[self.nodes[parent.node as usize].family as usize].group(piece);
        let list = &mut self.children[group];
        let mut index = list.iter().position(|c| c.mv == parent.mv).unwrap();

        let mut moving = list[index];
        moving.cached_eval = child_eval + moving.reward;
        while index > 0 && list[index - 1].cached_eval < moving.cached_eval {
            list[index] = list[index - 1];
            index -= 1;
        }
        while index + 1 < list.len() && list[index + 1].cached_eval > moving.cached_eval {
            list[index] = list[index + 1];
            index += 1;
        }
        list[index] = moving;
        if index != 0 {
            return false;
        }

        let eval = self.best(parent.node);
        let node = &mut self.nodes[parent.node as usize];
        let changed = node.eval != eval;
        node.eval = eval;
        changed
    }
}

/// Finds nodes by the hash of their state. Each slot holds the top half of a hash and a node's index plus one.
struct Index {
    slots: Vec<u64>,
}

impl Index {
    fn new() -> Self {
        Index { slots: vec![0; 64] }
    }

    #[inline(always)]
    fn prefetch(&self, hash: u64) {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
            // SAFETY: prefetching never faults, and the slot is in bounds.
            _mm_prefetch(self.slots.as_ptr().add(hash as usize & (self.slots.len() - 1)).cast(), _MM_HINT_T0);
        }
    }

    #[inline(always)]
    fn find<E: Evaluation>(&self, hash: u64, nodes: &[Node<E>]) -> Option<u32> {
        let mask = self.slots.len() - 1;
        let mut at = hash as usize & mask;
        loop {
            let slot = self.slots[at];
            if slot == 0 {
                return None;
            }
            let id = slot as u32 - 1;
            if slot >> 32 == hash >> 32 && nodes[id as usize].hash == hash {
                return Some(id);
            }
            at = (at + 1) & mask;
        }
    }

    /// Adds the last of `nodes`.
    #[inline(always)]
    fn insert<E: Evaluation>(&mut self, id: u32, nodes: &[Node<E>]) {
        if nodes.len() * 4 > self.slots.len() * 3 {
            self.slots = vec![0; self.slots.len() * 2];
            for (id, node) in nodes.iter().enumerate() {
                self.put(node.hash, id as u32);
            }
        } else {
            self.put(nodes[id as usize].hash, id);
        }
    }

    #[inline(always)]
    fn put(&mut self, hash: u64, id: u32) {
        let mask = self.slots.len() - 1;
        let mut at = hash as usize & mask;
        while self.slots[at] != 0 {
            at = (at + 1) & mask;
        }
        self.slots[at] = hash >> 32 << 32 | (id as u64 + 1);
    }
}

/// States are told apart by this alone, so it has to mix all 64 bits well.
#[inline(always)]
fn hash(state: &GameState) -> u64 {
    const K: [u64; 2] = [0x9E37_79B9_7F4A_7C15, 0xD6E8_FEB8_6659_FD93];
    let rest = state.bag.as_u64() << 24
        | (state.reserve as u64) << 16
        | (state.back_to_back as u64) << 8
        | state.combo as u64;
    let mut lanes = [rest ^ K[1], rest.wrapping_mul(K[0]) ^ K[0]];
    for pair in state.board.cols.chunks_exact(2) {
        for i in 0..2 {
            let mixed = (lanes[i] ^ pair[i]).wrapping_mul(K[i]);
            lanes[i] = mixed ^ mixed >> 32;
        }
    }
    let mut h = lanes[0] ^ lanes[1].rotate_left(29).wrapping_mul(K[0]);
    h = (h ^ h >> 32).wrapping_mul(K[1]);
    h = (h ^ h >> 29).wrapping_mul(K[0]);
    h ^ h >> 32
}

/// xorshift64*
struct Rng(u64);

impl Rng {
    fn new() -> Self {
        Rng(std::collections::hash_map::RandomState::new().build_hasher().finish() | 1)
    }

    #[inline(always)]
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Evenly spread over [0, 1).
    #[inline(always)]
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    #[inline(always)]
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) * n as u64 >> 32) as usize
    }
}

use std::ops::Add;

use enumset::EnumSet;
use ordered_float::OrderedFloat;
use serde::{Deserialize, Serialize};

use super::{BotOptions, Mode, ModeSwitch, Statistics};
use crate::dag::{ChildData, Dag, Evaluation};
use crate::data::*;
use crate::movegen::find_moves;

pub struct Freestyle {
    dag: Dag<Eval>,
    /// What the node being expanded leads to.
    children: Vec<ChildData<Eval>>,
}

impl Freestyle {
    pub fn new(_options: &BotOptions, root: GameState, queue: &[Piece]) -> Self {
        Freestyle {
            dag: Dag::new(root, queue),
            children: Vec::new(),
        }
    }
}

impl Mode for Freestyle {
    fn advance(&mut self, _options: &BotOptions, mv: Placement) -> Option<ModeSwitch> {
        puffin::profile_function!();
        self.dag.advance(mv);
        None
    }

    fn new_piece(&mut self, _options: &BotOptions, piece: Piece) {
        puffin::profile_function!();
        self.dag.add_piece(piece);
    }

    fn suggest(&self, _options: &BotOptions) -> Vec<Placement> {
        puffin::profile_function!();
        self.dag.suggest()
    }

    fn do_work(&mut self, options: &BotOptions) -> Statistics {
        puffin::profile_function!();
        // riceltris: counting bits takes one instruction on any recent CPU, but only where the compiler may assume it.
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("popcnt")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
        {
            // SAFETY: the CPU has all of them.
            return unsafe { self.search_with_bit_counts(options) };
        }
        self.search(options)
    }
}

impl Freestyle {
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "popcnt,lzcnt,bmi1,bmi2")]
    unsafe fn search_with_bit_counts(&mut self, options: &BotOptions) -> Statistics {
        self.search(options)
    }

    #[inline(always)]
    fn search(&mut self, options: &BotOptions) -> Statistics {
        let mut new_stats = Statistics { selections: 1, ..Default::default() };
        let Some((state, next)) = self.dag.select(options.speculate, options.config.freestyle_exploitation) else {
            return new_stats;
        };
        let weights = &options.config.freestyle_weights;

        let reserve_moves = find_moves(&state.board, state.reserve);
        self.children.clear();
        for next in next.map(EnumSet::only).unwrap_or(state.bag) {
            let next_moves = if next == state.reserve { Vec::new() } else { find_moves(&state.board, next) };
            for &(mv, sd_distance) in next_moves.iter().chain(&reserve_moves) {
                let mut resulting_state = state;
                let info = resulting_state.advance(next, mv);
                let reward = reward(weights, &info, sd_distance);
                self.children.push(ChildData { resulting_state, next, mv, reward });
            }
        }

        new_stats.nodes = self.children.len() as u64;
        new_stats.expansions = 1;
        self.dag.expand(&self.children, weights);
        new_stats
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Weights {
    pub cell_coveredness: f32,
    pub max_cell_covered_height: u32,
    pub holes: f32,
    pub row_transitions: f32,
    pub height: f32,
    pub height_upper_half: f32,
    pub height_upper_quarter: f32,
    pub tetris_well_depth: f32,
    pub tslot: [f32; 4],

    pub has_back_to_back: f32,
    pub wasted_t: f32,
    pub softdrop: f32,

    pub normal_clears: [f32; 5],
    pub mini_spin_clears: [f32; 3],
    pub spin_clears: [f32; 4],
    pub back_to_back_clear: f32,
    pub combo_attack: f32,
    pub perfect_clear: f32,
    pub perfect_clear_override: bool,
}

#[inline(always)]
fn reward(weights: &Weights, info: &PlacementInfo, softdrop: u32) -> Reward {
    let mut reward = 0.0;

    // line clear rewards
    if info.perfect_clear {
        reward += weights.perfect_clear;
    }
    if !info.perfect_clear || !weights.perfect_clear_override {
        if info.back_to_back {
            reward += weights.back_to_back_clear;
        }
        match info.placement.spin {
            Spin::None => reward += weights.normal_clears[info.lines_cleared as usize],
            Spin::Mini => reward += weights.mini_spin_clears[info.lines_cleared as usize],
            Spin::Full => reward += weights.spin_clears[info.lines_cleared as usize],
        }
        reward += weights.combo_attack * (info.combo.saturating_sub(1) / 2) as f32;
    }

    // checklist
    if info.placement.location.piece == Piece::T
        && (info.lines_cleared < 2 || !matches!(info.placement.spin, Spin::Full))
    {
        reward += weights.wasted_t;
    }
    reward += weights.softdrop * softdrop as f32;

    Reward { value: reward.into() }
}

#[inline(always)]
fn evaluate(weights: &Weights, state: &GameState) -> Eval {
    let mut eval = 0.0;
    let mut board = state.board;
    let mut heights = board.cols.map(height);

    if state.back_to_back {
        eval += weights.has_back_to_back;
    }

    // cutouts
    let cutout_count = state.bag.contains(Piece::T) as usize
        + (state.reserve == Piece::T) as usize
        + (state.bag.len() <= 3) as usize;
    for _ in 0..cutout_count {
        let Some(location) = well_known_tslot(&board, &heights) else { break };
        let mut filled = board;
        filled.place(location);
        let lines = filled.line_clears();
        eval += weights.tslot[lines.count_ones() as usize];
        if lines.count_ones() > 1 {
            filled.remove_lines(lines);
            board = filled;
            heights = board.cols.map(height);
        }
    }
    let cols = &board.cols;

    // holes
    let cells: u32 = cols.iter().map(|c| c.count_ones()).sum();
    let holes = heights.iter().sum::<u32>() - cells;
    eval += weights.holes * holes as f32;

    // cell coveredness
    let mut coveredness = 0;
    if holes != 0 {
        for (&c, &height) in cols.iter().zip(&heights) {
            let mut holes = !c & ((1 << height) - 1);
            while holes != 0 {
                let y = holes.trailing_zeros();
                coveredness += (height - y).min(weights.max_cell_covered_height);
                holes &= holes - 1;
            }
        }
    }
    eval += weights.cell_coveredness * coveredness as f32;

    // tetris well depth
    let (mut well, mut highest_point) = (0, heights[0]);
    for (i, &h) in heights.iter().enumerate().skip(1) {
        if h < heights[well] {
            well = i;
        }
        highest_point = highest_point.max(h);
    }
    let full_lines_except_well =
        cols.iter().enumerate().fold(!0, |a, (i, &c)| if i == well { a } else { a & c });
    let tetris_well_depth = (full_lines_except_well >> heights[well]).trailing_ones();
    eval += tetris_well_depth as f32 * weights.tetris_well_depth;

    // height
    eval += weights.height * highest_point as f32;
    if highest_point > 10 {
        eval += weights.height_upper_half * (highest_point - 10) as f32;
    }
    if highest_point > 15 {
        eval += weights.height_upper_quarter * (highest_point - 15) as f32;
    }

    // row transitions
    let mut row_transitions = (!cols[0]).count_ones() + (!cols[9]).count_ones();
    for cs in cols.windows(2) {
        row_transitions += (cs[0] ^ cs[1]).count_ones();
    }
    eval += row_transitions as f32 * weights.row_transitions;

    Eval { value: eval.into() }
}

#[inline(always)]
fn height(col: u64) -> u32 {
    64 - col.leading_zeros()
}

/// A T slot open from above: a dip between a column at the dip's rim and one with a one-cell overhang
/// above it. Looks for one with the overhang on the right first, then on the left.
#[inline(always)]
fn well_known_tslot(board: &Board, heights: &[u32; 10]) -> Option<PieceLocation> {
    for (rim, overhang) in [(0, 2), (2, 0)] {
        for x in 0..8 {
            let y = heights[x + rim];
            // Above the field counts as filled.
            let col = board.cols[x + overhang] | !0 << 40;
            if heights[x + 1] < y && col >> (y - 1) & 0b111 == 0b101 {
                return Some(PieceLocation {
                    piece: Piece::T,
                    rotation: Rotation::South,
                    x: x as i8 + 1,
                    y: y as i8,
                });
            }
        }
    }
    None
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Eval {
    value: OrderedFloat<f32>,
}

#[derive(Copy, Clone, Debug)]
struct Reward {
    value: OrderedFloat<f32>,
}

impl Evaluation for Eval {
    type Reward = Reward;
    type Weights = Weights;

    #[inline(always)]
    fn evaluate(weights: &Weights, state: &GameState) -> Self {
        evaluate(weights, state)
    }

    fn average(of: impl Iterator<Item = Option<Self>>) -> Self {
        let mut count = 0;
        let sum: f32 = of
            .map(|v| {
                count += 1;
                v.map(|e| e.value.0).unwrap_or(-1000.0)
            })
            .sum();
        Eval {
            value: (sum / count as f32).into(),
        }
    }
}

impl Add<Reward> for Eval {
    type Output = Self;

    fn add(self, rhs: Reward) -> Eval {
        Eval {
            value: self.value + rhs.value,
        }
    }
}

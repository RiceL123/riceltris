#![allow(warnings)] // vendored upstream code; keep it as close to upstream as possible
use std::convert::Infallible;
use std::sync::Arc;

pub use bot::BotConfig;
use bot::BotOptions;
use enumset::EnumSet;
use futures::prelude::*;
use tbp::Randomizer;

use crate::bot::Bot;
use crate::data::GameState;
use crate::sync::BotSyncronizer;
use crate::tbp::{BotMessage, FrontendMessage};

mod bot;
mod dag;
pub mod tbp;
#[macro_use]
pub mod data;
pub mod movegen;
mod sync;

/// riceltris: "unlimited" (`node_limit == 0`) still stops after this many nodes
/// per move. The search tree costs ~150 bytes per node and nothing else bounds
/// it while the bot waits (turn-based play, a paused game, a hidden browser tab
/// whose main loop is frozen): left alone it grew until a Web Worker hit the
/// 4 GB wasm limit and aborted, and the bot never moved again.
#[cfg(not(target_os = "emscripten"))]
pub const MAX_NODES_PER_MOVE: u64 = 3_000_000;
#[cfg(target_os = "emscripten")]
pub const MAX_NODES_PER_MOVE: u64 = 1_000_000;

/// riceltris: how many nodes are expanded between looks at the clock, or at the other threads.
pub(crate) const STEPS_PER_CHECK: usize = 16;

/// riceltris: the effective per-move node limit for a configured `node_limit`.
pub fn effective_node_limit(node_limit: u64) -> u64 {
    if node_limit == 0 { MAX_NODES_PER_MOVE } else { node_limit.min(MAX_NODES_PER_MOVE) }
}

pub async fn run(
    mut incoming: impl Stream<Item = FrontendMessage> + Unpin,
    mut outgoing: impl Sink<BotMessage, Error = Infallible> + Unpin,
    config: Arc<BotConfig>,
) {
    outgoing
        .send(BotMessage::Info {
            name: "Cold Clear 2",
            version: concat!(env!("CARGO_PKG_VERSION"), " ", env!("GIT_HASH")),
            author: "MinusKelvin",
            features: &[],
        })
        .await
        .unwrap();

    let bot = Arc::new(BotSyncronizer::new(config.node_limit));

    spawn_workers(&bot);

    let mut waiting_on_first_piece = None;

    while let Some(msg) = incoming.next().await {
        match msg {
            FrontendMessage::Start(start) => {
                if start.hold.is_none() && start.queue.is_empty() {
                    waiting_on_first_piece = Some(start);
                } else {
                    bot.start(create_bot(start, config.clone()));
                }
            }
            FrontendMessage::Stop => {
                bot.stop();
                waiting_on_first_piece = None;
            }
            FrontendMessage::Suggest => {
                // riceltris: always answer (empty when not started) so the
                // frontend can match replies to requests.
                let (moves, move_info) = bot.suggest().unwrap_or_else(|| {
                    (Vec::new(), tbp::MoveInfo { nodes: 0, nps: 0.0, extra: String::new() })
                });
                outgoing
                    .send(BotMessage::Suggestion { moves, move_info })
                    .await
                    .unwrap();
            }
            FrontendMessage::Play { mv } => {
                bot.advance(mv);
                puffin::GlobalProfiler::lock().new_frame();
            }
            FrontendMessage::NewPiece { piece } => {
                if let Some(mut start) = waiting_on_first_piece.take() {
                    if let Randomizer::SevenBag { bag_state } = &mut start.randomizer {
                        if bag_state.is_empty() {
                            *bag_state = EnumSet::all();
                        }
                        bag_state.remove(piece);
                    }
                    start.queue.push(piece);
                    bot.start(create_bot(start, config.clone()));
                } else {
                    bot.new_piece(piece);
                }
            }
            FrontendMessage::Rules => {
                outgoing.send(BotMessage::Ready).await.unwrap();
            }
            FrontendMessage::Quit => break,
            FrontendMessage::Unknown => {}
        }
    }
    bot.shutdown();
}

fn create_bot(mut start: tbp::Start, config: Arc<BotConfig>) -> Bot {
    let reserve = start.hold.unwrap_or_else(|| start.queue.remove(0));

    let speculate = matches!(start.randomizer, Randomizer::SevenBag { .. });
    let bag = match start.randomizer {
        Randomizer::Unknown => EnumSet::all(),
        Randomizer::SevenBag { mut bag_state } => {
            for &p in start.queue.iter().rev() {
                if bag_state == EnumSet::all() {
                    bag_state = EnumSet::empty();
                }
                bag_state.insert(p);
            }
            bag_state
        }
    };

    let state = GameState {
        reserve,
        back_to_back: start.back_to_back,
        combo: start.combo.try_into().unwrap_or(255),
        bag,
        board: start.board.into(),
    };

    Bot::new(BotOptions { speculate, config }, state, &start.queue)
}

fn spawn_workers(bot: &Arc<BotSyncronizer>) {
    for _ in 0..1 {
        let bot = bot.clone();
        std::thread::spawn(move || bot.work_loop());
    }
}

/// riceltris: a single-threaded driver for environments without threads
/// (e.g. a browser Web Worker). Same TBP semantics as `run`, but the caller
/// decides when to search by calling `work`.
pub struct InlineBot {
    config: Arc<BotConfig>,
    bot: Option<Bot>,
    waiting_on_first_piece: Option<tbp::Start>,
    nodes: u64,
    last_advance: std::time::Instant,
}

impl InlineBot {
    pub fn new(config: BotConfig) -> Self {
        InlineBot {
            config: Arc::new(config),
            bot: None,
            waiting_on_first_piece: None,
            nodes: 0,
            last_advance: std::time::Instant::now(),
        }
    }

    /// New settings take effect at the next `start`.
    pub fn set_config(&mut self, config: BotConfig) {
        self.config = Arc::new(config);
    }

    /// Handles one TBP message and returns any replies.
    pub fn handle(&mut self, msg: FrontendMessage) -> Vec<BotMessage> {
        match msg {
            FrontendMessage::Rules => return vec![BotMessage::Ready],
            FrontendMessage::Start(start) => {
                self.nodes = 0;
                self.last_advance = std::time::Instant::now();
                if start.hold.is_none() && start.queue.is_empty() {
                    self.waiting_on_first_piece = Some(start);
                    self.bot = None;
                } else {
                    self.bot = Some(create_bot(start, self.config.clone()));
                }
            }
            FrontendMessage::Stop => {
                self.bot = None;
                self.waiting_on_first_piece = None;
            }
            FrontendMessage::Suggest => {
                // Always answer (empty when not started) so the frontend can
                // match replies to requests.
                let moves = self.bot.as_ref().map(|bot| bot.suggest()).unwrap_or_default();
                let secs = self.last_advance.elapsed().as_secs_f64().max(1e-6);
                return vec![BotMessage::Suggestion {
                    moves,
                    move_info: tbp::MoveInfo { nodes: self.nodes, nps: self.nodes as f64 / secs, extra: String::new() },
                }];
            }
            FrontendMessage::Play { mv } => {
                if let Some(bot) = &mut self.bot {
                    bot.advance(mv);
                }
                self.nodes = 0;
                self.last_advance = std::time::Instant::now();
            }
            FrontendMessage::NewPiece { piece } => {
                if let Some(mut start) = self.waiting_on_first_piece.take() {
                    if let Randomizer::SevenBag { bag_state } = &mut start.randomizer {
                        if bag_state.is_empty() {
                            *bag_state = EnumSet::all();
                        }
                        bag_state.remove(piece);
                    }
                    start.queue.push(piece);
                    self.bot = Some(create_bot(start, self.config.clone()));
                } else if let Some(bot) = &mut self.bot {
                    bot.new_piece(piece);
                }
            }
            FrontendMessage::Quit | FrontendMessage::Unknown => {}
        }
        Vec::new()
    }

    /// Searches for up to `budget`. Returns false when idle (no game, nothing left to
    /// search, or the per-move node limit is reached), so the caller can back off.
    pub fn work(&mut self, budget: std::time::Duration) -> bool {
        let Some(bot) = &mut self.bot else { return false };
        let limit = effective_node_limit(self.config.node_limit);
        let t0 = std::time::Instant::now();
        while self.nodes < limit && !bot.is_stuck() {
            // Asking for the time is slow in a browser next to one step of the search.
            for _ in 0..STEPS_PER_CHECK {
                self.nodes += bot.do_work().nodes;
            }
            if t0.elapsed() >= budget {
                return true;
            }
        }
        false
    }
}

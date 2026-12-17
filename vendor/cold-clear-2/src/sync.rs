use std::time::Instant;

use parking_lot::{Condvar, Mutex, MutexGuard};

use crate::bot::{Bot, Statistics};
use crate::data::{Piece, Placement};
use crate::tbp::MoveInfo;

/// riceltris: one thread searches, so the bot and its numbers share one lock, which the search lets
/// go of every few nodes.
pub struct BotSyncronizer {
    state: Mutex<State>,
    blocker: Condvar,
}

impl BotSyncronizer {
    pub fn new(node_limit: u64) -> Self {
        BotSyncronizer {
            state: Mutex::new(State {
                bot: None,
                shutdown: false,
                stats: Default::default(),
                last_advance: Instant::now(),
                node_limit: crate::effective_node_limit(node_limit),
                start: Instant::now(),
                nodes_since_start: 0,
            }),
            blocker: Condvar::new(),
        }
    }

    pub fn start(&self, initial_state: Bot) {
        let old = {
            let mut state = self.state.lock();
            state.stats = Default::default();
            state.nodes_since_start = 0;
            state.start = Instant::now();
            self.blocker.notify_all();
            state.bot.replace(initial_state)
        };
        drop(old);
    }

    pub fn stop(&self) {
        let old = self.state.lock().bot.take();
        drop(old);
    }

    /// riceltris: let `work_loop` return so the worker thread exits.
    pub fn shutdown(&self) {
        self.stop();
        self.state.lock().shutdown = true;
        self.blocker.notify_all();
    }

    pub fn suggest(&self) -> Option<(Vec<Placement>, MoveInfo)> {
        let state = self.state.lock();
        state.bot.as_ref().map(|bot| {
            let suggestion = bot.suggest();
            let info = MoveInfo {
                nodes: state.stats.nodes,
                nps: state.stats.nodes as f64 / state.last_advance.elapsed().as_secs_f64(),
                extra: format!(
                    "{:.1}% of selections expanded, overall speed: {:.1} Mnps",
                    state.stats.expansions as f64 / state.stats.selections as f64 * 100.0,
                    state.nodes_since_start as f64 / state.start.elapsed().as_secs_f64() / 1_000_000.0
                )
            };
            (suggestion, info)
        })
    }

    pub fn advance(&self, mv: Placement) {
        let mut state = self.state.lock();
        state.stats = Default::default();
        state.last_advance = Instant::now();
        if let Some(bot) = &mut state.bot {
            bot.advance(mv);
        }
        self.blocker.notify_all();
    }

    pub fn new_piece(&self, piece: Piece) {
        if let Some(bot) = &mut self.state.lock().bot {
            bot.new_piece(piece);
        }
        self.blocker.notify_all();
    }

    pub fn work_loop(&self) {
        let mut guard = self.state.lock();
        loop {
            let state = &mut *guard;
            if state.shutdown {
                return;
            }
            let bot = match &mut state.bot {
                Some(bot) if state.stats.nodes <= state.node_limit && !bot.is_stuck() => bot,
                _ => {
                    self.blocker.wait(&mut guard);
                    continue;
                }
            };
            for _ in 0..crate::STEPS_PER_CHECK {
                let new_stats = bot.do_work();
                state.stats.accumulate(new_stats);
                state.nodes_since_start += new_stats.nodes;
            }
            MutexGuard::bump(&mut guard);
        }
    }
}

struct State {
    bot: Option<Bot>,
    shutdown: bool,
    stats: Statistics,
    last_advance: Instant,
    node_limit: u64,
    start: Instant,
    nodes_since_start: u64,
}

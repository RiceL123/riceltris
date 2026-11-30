//! Diagnostic: Cold Clear's efficiency in turn-based play.
//! cargo run --release -p riceltris-bot --example strength
use riceltris_bot::{BotConfig, BotPlayer};
use riceltris_core::{Config, Game, GameMode, GameState};
use std::time::{Duration, Instant};

fn run(label: &str, turn_ms: u64, garbage_every: u32, pieces: u32) {
    let cfg = Config { mode: GameMode::Versus, countdown_steps: 0, ..Config::default() };
    let mut bot = BotPlayer::new(Game::new(cfg, 99), 1.0, BotConfig::default());
    bot.turn_based = true;
    let mut nodes = Vec::new();
    let mut granted = 0;
    let t0 = Instant::now();
    while bot.game.stats().pieces < pieces && bot.game.state() != GameState::TopOut && t0.elapsed().as_secs() < 120 {
        if granted == bot.game.stats().pieces {
            std::thread::sleep(Duration::from_millis(turn_ms));
            bot.grant_turn();
            granted += 1;
            if garbage_every > 0 && granted % garbage_every == 0 {
                bot.game.receive_garbage(2);
            }
        }
        let before = bot.game.stats().pieces;
        bot.update(0.001);
        if bot.game.stats().pieces > before {
            nodes.push(bot.last_nodes);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let s = bot.game.stats();
    nodes.sort();
    let med = nodes.get(nodes.len() / 2).copied().unwrap_or(0);
    let low = nodes.get(nodes.len() / 10).copied().unwrap_or(0);
    println!(
        "{label:<38} pieces {:>3}  lines {:>3}  attack {:>3}  APP {:.2}  median nodes/move {:>7}  10th pct {:>6}  resyncs {:>3}  {:?}",
        s.pieces, s.lines, s.attack, s.attack as f64 / s.pieces.max(1) as f64, med, low, bot.resyncs, bot.game.state()
    );
}

fn main() {
    run("300ms/turn, no garbage", 300, 0, 100);
    run("300ms/turn, 2 garbage every 4 pieces", 300, 4, 100);
    run("100ms/turn, 2 garbage every 4 pieces", 100, 4, 100);
}

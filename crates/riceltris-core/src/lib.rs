//! riceltris-core: the single source of truth for game rules, input handling,
//! telemetry and frontend events. No I/O, no clocks, no dependencies — frontends
//! feed it `ActionEvent`s and wall-clock `dt`, and read back board bytes, events
//! and stats.

pub mod about;
pub mod board;
pub mod events;
pub mod finesse;
pub mod game;
pub mod input;
pub mod piece;
pub mod replay;
pub mod rng;
pub mod sfx;
pub mod skin;
pub mod stats;

pub use board::{Board, EXPORT_HEIGHT, LEEWAY_ROWS, SHOWN_ABOVE, VISIBLE_HEIGHT, WIDTH};
pub use events::{ClearInfo, GameEvent, SoundEvent, Spin};
pub use game::{Config, FRAME_MS, Game, GameMode, GameState};
pub use input::{ActionEvent, GameAction};
pub use piece::PieceKind;
pub use rng::Randomizer;
pub use stats::{Sample, Stats};

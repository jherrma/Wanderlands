//! The game tick: the game runs in ticks of 0.05 s, 20 per second.

use std::time::Duration;

/// One game tick lasts 0.05 s; breaking times are whole ticks
/// (`game-mechanics/BREAKING-TIMES.md`).
pub const TICK: Duration = Duration::from_millis(50);

/// Game ticks per second (one tick is 0.05 s).
pub const TICKS_PER_SECOND: f64 = 20.0;

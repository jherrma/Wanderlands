//! Breaking and burn times: the one place where the numbers behind them are
//! stated. Each block kind names its hardness here; its breaking times follow
//! from that hardness and the breaker's speed by the rule of
//! `game-mechanics/BREAKING-TIMES.md` (Hardness and tool speed), so no
//! breaking time is written down block by block.
//!
//! Equal hardness values are one value: each distinct hardness has one
//! constant, named for the value, and every kind of that hardness uses it.

use std::time::Duration;

use crate::items::tools::Material;
use crate::tick::TICK;

/// How hard a block is, in tenths (hardness 1.5 is `Hardness(15)`), so that
/// every time is reckoned in whole numbers and rounds the same on every
/// target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hardness(u32);

/// Hardness 0.2: leaves of every tree type (row "Leaves") and the bed (row
/// "Bed").
pub const HARDNESS_0_2: Hardness = Hardness(2);
/// Hardness 0.5: dirt and sand (row "Dirt, sand").
pub const HARDNESS_0_5: Hardness = Hardness(5);
/// Hardness 0.6: the grass block and gravel (row "Grass block, gravel").
pub const HARDNESS_0_6: Hardness = Hardness(6);
/// Hardness 1.5: stone (row "Stone") and stone stairs (row "Stone stairs").
pub const HARDNESS_1_5: Hardness = Hardness(15);
/// Hardness 2: logs, planks and wooden stairs of every tree type (row "Log,
/// planks, wooden stairs"), cobblestone (row "Cobblestone"), the fence gate
/// (row "Fence gate") and the fence (row "Fence").
pub const HARDNESS_2_0: Hardness = Hardness(20);
/// Hardness 2.5: the workbench (row "Workbench").
pub const HARDNESS_2_5: Hardness = Hardness(25);
/// Hardness 3: coal ore, copper ore and iron ore (row "Coal ore, copper ore,
/// iron ore") and gold ore and diamond ore (row "Gold ore, diamond ore").
pub const HARDNESS_3_0: Hardness = Hardness(30);
/// Hardness 3.5: the furnace (row "Furnace").
pub const HARDNESS_3_5: Hardness = Hardness(35);

/// The speed of the hand, and of a tool on a block outside its faster class.
const HAND_SPEED: u32 = 1;

/// The speed of each tool material, the same for its pickaxe, axe, shovel and
/// hoe, in the column order of `Material::column`: wood 2, stone 4, copper 5,
/// iron 6, gold 12, diamond 8.
const MATERIAL_SPEEDS: [u32; 6] = [2, 4, 5, 6, 12, 8];

/// The base time per unit of hardness, in half seconds: 1.5 s for a breaker
/// that can collect the block, 5 s for one that cannot.
const COLLECTING_HALF_SECONDS: u32 = 3;
/// See [`COLLECTING_HALF_SECONDS`].
const NOT_COLLECTING_HALF_SECONDS: u32 = 10;

impl Hardness {
    /// How long a block of this hardness takes to break by hand, or with a
    /// tool outside its faster class. `collects` says whether this breaker
    /// can collect the block.
    pub fn hand_time(self, collects: bool) -> Duration {
        self.time(HAND_SPEED, collects)
    }

    /// How long a block of this hardness takes to break with a tool of its
    /// faster class made of `material`. `collects` says whether this tool can
    /// collect the block.
    pub fn tool_time(self, material: Material, collects: bool) -> Duration {
        self.time(MATERIAL_SPEEDS[material.column()], collects)
    }

    /// The base time (1.5 or 5 times the hardness, in seconds) divided by
    /// `speed`, rounded up to the next whole tick.
    fn time(self, speed: u32, collects: bool) -> Duration {
        let half_seconds = if collects {
            COLLECTING_HALF_SECONDS
        } else {
            NOT_COLLECTING_HALF_SECONDS
        };
        // Half seconds times tenths of hardness, in milliseconds: whole
        // numbers only, so the rounding is exact.
        let base_millis = u128::from(half_seconds) * u128::from(self.0) * 1000 / (2 * 10);
        let ticks = base_millis.div_ceil(TICK.as_millis() * u128::from(speed));
        TICK * u32::try_from(ticks).unwrap_or(u32::MAX)
    }
}

/// How long one wooden stairs item, fence, fence gate or workbench burns in
/// the furnace, in ticks: 15 s (`game-mechanics/FURNACE.md`, Fuel).
pub const WOODEN_BLOCK_BURN_TICKS: u32 = 300;

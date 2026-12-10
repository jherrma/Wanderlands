//! Breaking and burn times: the one place where the numbers behind them are
//! stated. Each block kind names its hardness here; its breaking times follow
//! from that hardness and the breaker's speed by the rule of
//! `game-mechanics/BREAKING-TIMES.md` (Hardness and tool speed), so no
//! breaking time is written down block by block.
//!
//! The hardness names follow the rows of the Breaking times table: kinds that
//! share a row share one name; kinds on different rows have their own name,
//! even where the number is the same.

use std::time::Duration;

use crate::items::tools::Material;
use crate::tick::TICK;

/// How hard a block is, in tenths (hardness 1.5 is `Hardness(15)`), so that
/// every time is reckoned in whole numbers and rounds the same on every
/// target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hardness(u32);

/// Dirt and sand (row "Dirt, sand"): 0.5.
pub const DIRT_AND_SAND: Hardness = Hardness(5);
/// The grass block and gravel (row "Grass block, gravel"): 0.6.
pub const GRASS_BLOCK_AND_GRAVEL: Hardness = Hardness(6);
/// Leaves of every tree type (row "Leaves"): 0.2.
pub const LEAVES: Hardness = Hardness(2);
/// Logs, planks and wooden stairs of every tree type (row "Log, planks,
/// wooden stairs"): 2.
pub const WOOD: Hardness = Hardness(20);
/// The workbench (row "Workbench"): 2.5.
pub const WORKBENCH: Hardness = Hardness(25);
/// The furnace (row "Furnace"): 3.5.
pub const FURNACE: Hardness = Hardness(35);
/// Stone (row "Stone"): 1.5.
pub const STONE: Hardness = Hardness(15);
/// Cobblestone (row "Cobblestone"): 2.
pub const COBBLESTONE: Hardness = Hardness(20);
/// Coal ore, copper ore and iron ore (row "Coal ore, copper ore, iron ore"): 3.
pub const COAL_COPPER_AND_IRON_ORE: Hardness = Hardness(30);
/// Gold ore and diamond ore (row "Gold ore, diamond ore"): 3.
pub const GOLD_AND_DIAMOND_ORE: Hardness = Hardness(30);
/// Stone stairs (row "Stone stairs"): 1.5.
pub const STONE_STAIRS: Hardness = Hardness(15);
/// The bed (row "Bed"): 0.2.
pub const BED: Hardness = Hardness(2);
/// The fence gate (row "Fence gate"): 2.
pub const FENCE_GATE: Hardness = Hardness(20);
/// The fence (row "Fence"): 2.
pub const FENCE: Hardness = Hardness(20);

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

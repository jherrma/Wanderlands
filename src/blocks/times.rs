//! Breaking and burn times: the one place where the numbers behind them are
//! stated. Each block kind names its hardness here; its breaking times follow
//! from that hardness and the breaker's speed by the rule of
//! `game-mechanics/BREAKING-TIMES.md` (Hardness and tool speed), so no
//! breaking time is written down block by block.
//!
//! Equal hardness values are one value: each distinct hardness has one
//! constant, named for the value, and every kind of that hardness uses it.

use std::time::Duration;

use crate::items::tools::{Material, Tool, ToolClass};
use crate::modes::GameMode;
use crate::tick::TICK;

/// How hard a block is, in tenths (hardness 1.5 is `Hardness(15)`), so that
/// every time is reckoned in whole numbers and rounds the same on every
/// target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hardness(u32);

/// Hardness 0.2: leaves of every tree type (row "Leaves") and the bed (row
/// "Bed").
pub const HARDNESS_0_2: Hardness = Hardness(2);
/// Hardness 0.3: the glass block (row "Glass block, glass pane").
pub const HARDNESS_0_3: Hardness = Hardness(3);
/// Hardness 1.5: stone (row "Stone") and stone stairs (row "Stone stairs").
pub const HARDNESS_1_5: Hardness = Hardness(15);
/// Hardness 2: logs, planks and wooden stairs of every tree type (row "Log,
/// planks, wooden stairs"), cobblestone (row "Cobblestone"), the fence gate
/// (row "Fence gate") and the fence (row "Fence").
pub const HARDNESS_2_0: Hardness = Hardness(20);
/// Hardness 2.5: the workbench (row "Workbench") and the chest
/// (`game-mechanics/BLOCKS.md`, Blocks: drops and tools).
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
    /// The hardness of `tenths` tenths, as a script gives it (hardness 1.5 is 15).
    pub const fn from_tenths(tenths: u32) -> Hardness {
        Hardness(tenths)
    }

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

    /// How long a block of this hardness takes to break with `tool` (`None`
    /// is the hand): faster with a tool of the class `faster`, like the hand
    /// with any other (`specification/ITEMS.md`, Tools). `collects` says
    /// whether this breaker can collect the block. In creative mode every
    /// block breaks at once.
    pub fn break_time(
        self,
        faster: Option<ToolClass>,
        collects: bool,
        tool: Option<Tool>,
        mode: GameMode,
    ) -> Duration {
        match tool {
            _ if mode == GameMode::Creative => Duration::ZERO,
            Some(tool) if faster == Some(tool.class) => self.tool_time(tool.material, collects),
            _ => self.hand_time(collects),
        }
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

/// How long one wooden stairs item, fence, fence gate, workbench or chest burns
/// in the furnace, in ticks: 15 s (`game-mechanics/FURNACE.md`, Fuel).
pub const WOODEN_BLOCK_BURN_TICKS: u32 = 300;

/// How many crack stages a break shows, the same for every block kind and
/// every breaker (`game-mechanics/BREAKING-TIMES.md`, Break progress:
/// Stages).
pub const BREAK_STAGES: u32 = 15;

/// A breaking time in whole ticks, any remainder rounded up
/// (`game-mechanics/BREAKING-TIMES.md`, Time).
pub fn whole_ticks(time: Duration) -> u32 {
    let ticks = time.as_nanos().div_ceil(TICK.as_nanos());
    u32::try_from(ticks).unwrap_or(u32::MAX)
}

/// The tick a break that takes `breaking_ticks` ticks breaks on, counting
/// the tick breaking starts as tick 0: tick T - 1, the T-th tick the button
/// is held (`game-mechanics/BREAKING-TIMES.md`, Break progress: Break tick).
/// A block that breaks at once breaks on tick 0 too.
pub fn break_tick(breaking_ticks: u32) -> u32 {
    breaking_ticks.saturating_sub(1)
}

/// The crack stage, 1 to [`BREAK_STAGES`], shown on tick `tick` of a break
/// that takes `breaking_ticks` ticks, counting the tick breaking starts as
/// tick 0 (`game-mechanics/BREAKING-TIMES.md`, Break progress: Timing).
/// `None` from the break tick on ([`break_tick`]), and so for a block that
/// breaks at once or in 1 tick: then no stage is seen.
pub fn break_stage(tick: u32, breaking_ticks: u32) -> Option<u32> {
    if tick >= break_tick(breaking_ticks) {
        return None;
    }
    // Stage k has started when (k - 1) fifteenths of the breaking time,
    // rounded up to a whole tick, is at most `tick`; rounding up a share
    // keeps it at most `tick` exactly when the share itself is. So the stage
    // seen is one more than the whole fifteenths of the time that have
    // passed. A stage that starts on or after the break tick is dropped; as
    // `tick` is before the break tick, every stage started by `tick` starts
    // before it. In u64, so no product overflows.
    let shares = u64::from(tick) * u64::from(BREAK_STAGES) / u64::from(breaking_ticks);
    let stage = u32::try_from(shares).unwrap_or(u32::MAX).saturating_add(1);
    Some(stage.min(BREAK_STAGES))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule of Break progress, Timing, as written: the block breaks on
    /// tick T - 1 (Break tick), stage k starts at (k - 1) fifteenths of the
    /// breaking time, rounded up to a whole tick, a stage is shown only if
    /// it starts before the break tick, and the highest stage started and
    /// shown is the one seen. Nothing is seen from the break tick on.
    fn stage_by_the_rule(tick: u32, breaking_ticks: u32) -> Option<u32> {
        let break_tick = breaking_ticks.checked_sub(1)?;
        if tick >= break_tick {
            return None;
        }
        (1..=BREAK_STAGES)
            .map(|k| (k, ((k - 1) * breaking_ticks).div_ceil(BREAK_STAGES)))
            .filter(|&(_, start)| start < break_tick && start <= tick)
            .map(|(k, _)| k)
            .max()
    }

    #[test]
    fn a_break_of_30_ticks_shows_stage_15() {
        // Break progress: Examples. Stage 15 starts on tick 28 (14
        // fifteenths of 30), before the break tick, 29.
        assert_eq!(break_stage(28, 30), Some(15));
        assert_eq!(break_stage(29, 30), None, "broken on tick 29");
    }

    #[test]
    fn a_block_that_breaks_at_once_shows_no_stage() {
        // Break progress: Blocks that break at once.
        assert_eq!(break_stage(0, 0), None);
    }

    #[test]
    fn every_stage_follows_the_rule_of_equal_shares_rounded_up() {
        // Differential check against the rule as written, for every tick of
        // breaks up to 20 s, the obsidian times by hand (250 s) and with the
        // diamond pickaxe (9.4 s) included.
        for breaking_ticks in (0..=400).chain([188, 5000]) {
            for tick in 0..=breaking_ticks + 1 {
                assert_eq!(
                    break_stage(tick, breaking_ticks),
                    stage_by_the_rule(tick, breaking_ticks),
                    "tick {tick} of {breaking_ticks}"
                );
            }
        }
    }

    #[test]
    fn a_breaking_time_is_counted_in_whole_ticks_rounded_up() {
        // game-mechanics/BREAKING-TIMES.md, Time.
        assert_eq!(whole_ticks(Duration::from_millis(750)), 15);
        assert_eq!(whole_ticks(Duration::from_millis(9400)), 188);
        assert_eq!(whole_ticks(Duration::from_millis(751)), 16, "rounded up");
        assert_eq!(whole_ticks(Duration::ZERO), 0);
    }
}

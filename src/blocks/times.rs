//! Breaking times in ticks and the stages of a break. How hard each block is, and how its times
//! follow from that, is in the scripts (`data/scripts/core/blocks.lua` and `breaking.lua`).

use std::time::Duration;

use crate::tick::TICK;

/// How hard a block is, in tenths (hardness 1.5 is 15), so that every time is reckoned in whole
/// numbers and rounds the same on every target (`game-mechanics/BREAKING-TIMES.md`, Hardness and
/// tool speed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hardness(u32);

impl Hardness {
    /// The hardness of `tenths` tenths.
    pub const fn from_tenths(tenths: u32) -> Hardness {
        Hardness(tenths)
    }

    /// It in tenths.
    pub const fn tenths(self) -> u32 {
        self.0
    }
}

/// What makes breaking slower for a player (`game-mechanics/BREAKING-TIMES.md`, Pause and
/// slowdown); by default nothing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Hindered {
    /// Their feet are off the ground.
    pub off_ground: bool,
    /// Their head is under water.
    pub under_water: bool,
}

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

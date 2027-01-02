//! How long blocks take to break, from the script `data/scripts/core/breaking.lua` (`AGENTS.md`
//! rule 62). It is asked once for every case that can come up, when the content is loaded, so that
//! nothing is asked while the player breaks a block, and the times are part of the content.

use std::collections::BTreeMap;

use super::{Script, ScriptError, ScriptMemory};
use crate::blocks::times::{Hardness, Hindered};

/// The longest the pause after a block may be, in ticks.
const MOST_PAUSE: f64 = 1200.0;

/// The longest a block may take to break, in ticks.
const MOST_TICKS: u32 = 1_000_000;

/// One case of breaking a block, as far as its time goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BreakCase {
    pub hardness: Hardness,
    /// How many times faster than the hand it is broken.
    pub speed: u32,
    /// Whether what breaks it can collect it.
    pub collects: bool,
    /// Whether the player is in creative mode.
    pub creative: bool,
    /// What hinders them.
    pub hindered: Hindered,
}

/// How many ticks each case takes, and the pause after a block.
#[derive(Debug, Clone, Default)]
pub struct BreakTimes {
    pub cases: BTreeMap<BreakCase, u32>,
    /// How many ticks it is.
    pause: u32,
    /// There is none after a block that took up to so many ticks.
    no_pause_up_to: u32,
}

impl BreakTimes {
    /// How many ticks pass after a block that took `ticks` to break before the next
    /// begins to break.
    pub fn pause_after(&self, ticks: u32) -> u32 {
        if ticks > self.no_pause_up_to {
            self.pause
        } else {
            0
        }
    }
}

/// The times of `cases` by the script `source` of the name `name`, within the script memory
/// `memory`.
pub fn break_times(
    memory: &ScriptMemory,
    (name, source): (&str, &str),
    cases: impl IntoIterator<Item = BreakCase>,
) -> Result<BreakTimes, ScriptError> {
    let script = Script::load_within(memory, name, source, |_| Ok(()))?;
    let (pause, no_pause_up_to): (f64, f64) = script.call("pause", ())?;
    for ticks in [pause, no_pause_up_to] {
        if ticks.fract() != 0.0 || !(0.0..=MOST_PAUSE).contains(&ticks) {
            return Err(script.error("pause gave no whole numbers of ticks"));
        }
    }
    let mut times = BreakTimes {
        cases: BTreeMap::new(),
        pause: pause as u32,
        no_pause_up_to: no_pause_up_to as u32,
    };
    for case in cases {
        let args = (
            case.hardness.tenths(),
            case.speed,
            case.collects,
            case.creative,
            case.hindered.off_ground,
            case.hindered.under_water,
        );
        let ticks: f64 = script.call("break_time", args)?;
        if ticks.fract() != 0.0 || !(0.0..=f64::from(MOST_TICKS)).contains(&ticks) {
            return Err(script.error("break_time gave no whole number of ticks"));
        }
        times.cases.insert(case, ticks as u32);
    }
    Ok(times)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_gives_no_whole_number_of_ticks_is_an_error() {
        // AGENTS.md rules 28 and 35.
        let case = BreakCase {
            hardness: Hardness::from_tenths(5),
            speed: 1,
            collects: true,
            creative: false,
            hindered: Hindered::default(),
        };
        for answer in ["-1", "0.5", "0 / 0", "1 / 0", "'long'", "nil"] {
            for source in [
                format!(
                    "function break_time() return {answer} end function pause() return 6, 1 end"
                ),
                format!(
                    "function break_time() return 1 end function pause() return {answer}, 1 end"
                ),
                format!(
                    "function break_time() return 1 end function pause() return 6, {answer} end"
                ),
            ] {
                let times = break_times(ScriptMemory::game(), ("test", &source), [case]);
                assert!(times.is_err(), "{source}");
            }
        }
    }
}

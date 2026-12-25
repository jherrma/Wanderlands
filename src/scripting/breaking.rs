//! How long blocks take to break, from the script `data/scripts/core/breaking.lua` (`AGENTS.md`
//! rule 62). It is asked once for every case that can come up, when the content is loaded, so that
//! nothing is asked while the player breaks a block, and the times are part of the content.

use std::collections::BTreeMap;

use super::{Script, ScriptError, ScriptMemory};
use crate::blocks::times::Hardness;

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
}

/// How many ticks each case takes.
pub type BreakTimes = BTreeMap<BreakCase, u32>;

/// The times of `cases` by the script `source` of the name `name`, within the script memory
/// `memory`.
pub fn break_times(
    memory: &ScriptMemory,
    (name, source): (&str, &str),
    cases: impl IntoIterator<Item = BreakCase>,
) -> Result<BreakTimes, ScriptError> {
    let script = Script::load_within(memory, name, source, |_| Ok(()))?;
    let mut times = BreakTimes::new();
    for case in cases {
        let args = (
            case.hardness.tenths(),
            case.speed,
            case.collects,
            case.creative,
        );
        let ticks: f64 = script.call("break_time", args)?;
        if ticks.fract() != 0.0 || !(0.0..=f64::from(MOST_TICKS)).contains(&ticks) {
            return Err(script.error("break_time gave no whole number of ticks"));
        }
        times.insert(case, ticks as u32);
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
        };
        for answer in ["-1", "0.5", "0 / 0", "1 / 0", "'long'", "nil"] {
            let source = format!("function break_time() return {answer} end");
            let times = break_times(ScriptMemory::game(), ("test", &source), [case]);
            assert!(times.is_err(), "{answer}");
        }
    }
}

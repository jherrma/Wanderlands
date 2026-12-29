//! The script of sleeping, `data/scripts/core/sleeping.lua` (`AGENTS.md` rule 62). The game asks
//! it while somebody is in a bed, and carries out what it answers (`crate::player::sleeping`).

use super::ScriptError;
use super::behaviour::Behaviour;
use crate::assets::built_in::BuiltIn;
use crate::day_night::day;
use crate::tick::TICKS_PER_SECOND;

/// The longest sleep a script can give, in ticks.
const LONGEST: u32 = 60 * TICKS_PER_SECOND as u32;

/// How a night passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Night {
    /// For how many ticks the players sleep.
    pub lasts: u32,
    /// The time of day at which they wake.
    pub wakes_at: u32,
}

/// The script of sleeping. Once it failed, nobody sleeps. Each question gives `None` then, and
/// the error once.
pub struct SleepingScript(Behaviour);

impl Default for SleepingScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::SLEEPING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl SleepingScript {
    /// Whether a player can sleep at this `time` of day in a bed whose nearest `hostile` creature
    /// is so many blocks away.
    pub fn can_sleep(
        &mut self,
        time: u32,
        hostile: Option<f32>,
    ) -> Result<Option<bool>, ScriptError> {
        self.0
            .ask(|script| script.call("can_sleep", (time, hostile)))
    }

    /// How the night passes that passes now, if it does with this many `living` players of whom
    /// so many are `in_bed`.
    pub fn passes(
        &mut self,
        living: usize,
        in_bed: usize,
    ) -> Result<Option<Option<Night>>, ScriptError> {
        self.0.ask(|script| {
            if !script.call("passes", (living, in_bed))? {
                return Ok(None);
            }
            let (lasts, wakes_at) = script.call("night", ())?;
            if !(1..=LONGEST).contains(&lasts) || wakes_at >= day().lasts {
                return Err(script.error("night gave no sleep or no time of day"));
            }
            Ok(Some(Night { lasts, wakes_at }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AGENTS.md rules 28 and 35.
    #[test]
    fn a_script_that_gives_no_night_is_stopped() {
        for night in ["0, 0", "1e9, 0", "0.5, 0", "200, 24000", "200, -1", "nil"] {
            let source =
                format!("function passes() return true end function night() return {night} end");
            let mut script = SleepingScript(Behaviour::load("test", &source));
            assert!(script.passes(1, 1).is_err(), "{night}");
            assert_eq!(script.passes(1, 1), Ok(None), "{night}: only once");
        }
    }
}

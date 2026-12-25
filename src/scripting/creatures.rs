//! The scripts that say what a creature does (`AGENTS.md` rule 62). So far one: the leap of the
//! murkling, `data/scripts/core/murkling.lua`. The game asks it during play, and carries out what
//! it answers (`crate::creatures`).
//!
//! It is asked in a game tick, so what it gives has to be the same on every platform: it works
//! with the basic operations alone, as the tick does.

use super::ScriptError;
use super::behaviour::Behaviour;
use crate::assets::built_in::BuiltIn;

/// What a murkling knows when it may leap. Distances are in blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeforeLeap {
    /// How far away its target stands.
    pub apart: f32,
    /// How much higher its target stands.
    pub rise: f32,
    /// Whether it can bite its target from where it stands.
    pub can_bite: bool,
    /// The seconds since it last leapt, if it has.
    pub since: Option<f32>,
}

/// A leap: how high it goes, and how much higher or lower it may end, in blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leap {
    pub height: f32,
    pub most_rise: f32,
}

/// The murkling's script. One that fails is dropped, and no murkling leaps from then on.
pub struct MurklingScript(Behaviour);

impl Default for MurklingScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::MURKLING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl MurklingScript {
    /// Whether a murkling leaps now, and how. The error of the script is given once.
    pub fn leap(&mut self, before: BeforeLeap) -> Result<Option<Leap>, ScriptError> {
        let BeforeLeap {
            apart,
            rise,
            can_bite,
            since,
        } = before;
        let leap = self.0.ask(|script| {
            let (height, most_rise): (Option<f32>, Option<f32>) =
                script.call("leap", (apart, rise, can_bite, since))?;
            match (height, most_rise) {
                (None, _) => Ok(None),
                (Some(height), Some(most_rise))
                    if height > 0.0 && height.is_finite() && most_rise >= 0.0 =>
                {
                    Ok(Some(Leap { height, most_rise }))
                }
                _ => Err(script.error("leap gave no height and limit above 0")),
            }
        })?;
        Ok(leap.flatten())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripting::Stop;

    #[test]
    fn a_script_that_fails_during_play_is_stopped_and_reported_once() {
        // AGENTS.md rules 28 and 35.
        let before = BeforeLeap {
            apart: 2.0,
            rise: 0.0,
            can_bite: false,
            since: None,
        };
        for (source, stop) in [
            ("function leap() while true do end end", Stop::OutOfTime),
            ("function leap() error('no') end", Stop::Error),
            ("function leap() return 0 / 0, 1 end", Stop::Error),
            ("function leap() return 'high' end", Stop::Error),
            ("leap = nil", Stop::Error),
            ("function leap(", Stop::Error),
        ] {
            let mut script = MurklingScript(Behaviour::load("test", source));
            let error = script.leap(before).err().map(|error| error.stop);
            assert_eq!(error, Some(stop), "{source}");
            assert_eq!(script.leap(before), Ok(None), "{source}: only once");
        }
    }
}

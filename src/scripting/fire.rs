//! The script that says how a fire grows older and goes out, `data/scripts/core/fire.lua`
//! (`AGENTS.md` rule 62). The game asks it at each try of a fire and carries out what it answers
//! (`crate::fire`).
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does.

use super::ScriptError;
use super::behaviour::Behaviour;
use crate::assets::built_in::BuiltIn;
use crate::fire::OLDEST;

/// What a fire knows at one of its tries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeforeTry {
    /// How old it is, from 0 to [`OLDEST`].
    pub age: u8,
    /// Whether a flammable block shares a face with it.
    pub fed: bool,
    /// Whether the block beneath it is solid.
    pub carried: bool,
    /// How many chunks away the nearest player is, if there is one.
    pub apart: Option<u32>,
    /// A random number from 0 up to, but not including, 1.
    pub draw: f64,
}

/// The fire's script. Once it failed, every fire burns on as it is.
pub struct FireScript(Behaviour);

impl Default for FireScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::FIRE_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl FireScript {
    /// The ticks until a fire tries next, at least 1, for the random number `draw`, from 0 up to
    /// 1. `None` once the script failed, whose error is given once.
    pub fn wait(&mut self, draw: f64) -> Result<Option<u32>, ScriptError> {
        self.0.ask(|script| match script.call("wait", draw)? {
            0 => Err(script.error("wait gave no ticks")),
            ticks => Ok(ticks),
        })
    }

    /// How old a fire is after a try, `Some(None)` where it goes out. `None` once the script
    /// failed, whose error is given once.
    pub fn try_once(&mut self, before: BeforeTry) -> Result<Option<Option<u8>>, ScriptError> {
        let BeforeTry {
            age,
            fed,
            carried,
            apart,
            draw,
        } = before;
        self.0.ask(|script| {
            let age: Option<u8> = script.call("try", (age, fed, carried, apart, draw))?;
            if age.is_some_and(|age| age > OLDEST) {
                return Err(script.error("try gave an age that no fire has"));
            }
            Ok(age)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_gives_no_wait_or_no_age_of_a_fire_is_stopped() {
        // AGENTS.md rules 28 and 35; game-mechanics/BLOCKS.md, Blocks: ids and states: the age of
        // a fire is 0 to 15.
        let of = |source: String| FireScript(Behaviour::load("test", &source));
        for wait in ["0", "-1", "1.5", "0 / 0", "'long'"] {
            let mut script = of(format!("function wait() return {wait} end"));
            assert!(script.wait(0.5).is_err(), "a wait of {wait}");
            assert_eq!(script.wait(0.5), Ok(None), "a wait of {wait}: only once");
        }
        let before = BeforeTry {
            age: 0,
            fed: false,
            carried: true,
            apart: Some(0),
            draw: 0.5,
        };
        for age in ["16", "-1", "0.5", "{}"] {
            let mut script = of(format!("function try() return {age} end"));
            assert!(script.try_once(before).is_err(), "an age of {age}");
        }
    }
}

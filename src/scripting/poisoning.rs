//! The script of poisoning by raw food, `data/scripts/core/poisoning.lua` (`AGENTS.md` rule 62).
//! The game asks it when a player ate a food that can poison and in each tick for every player who
//! is poisoned, and carries out what it answers (`crate::player::poisoning`).
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does.

use std::cell::RefCell;

use super::behaviour::Behaviour;
use super::{Script, ScriptError};
use crate::assets::built_in::BuiltIn;
use crate::player::poisoning::LONGEST;

/// The script of poisoning. Once it failed, no food poisons and no poisoning hurts any more.
pub struct PoisoningScript(Behaviour);

impl Default for PoisoningScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::POISONING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl PoisoningScript {
    /// How many more ticks a player is poisoned who had `left` of them left and ate a food that
    /// can poison. `one_in` gives true once in so many times on average. `None` once the script
    /// failed, whose error is given once.
    pub fn ate(
        &mut self,
        left: u32,
        one_in: impl FnMut(u32) -> bool,
    ) -> Result<Option<u32>, ScriptError> {
        let one_in = RefCell::new(one_in);
        self.0.ask(|script| {
            let left = script.state.scope(|scope| {
                let one_in = scope.create_function(|_, n: u32| {
                    if n == 0 {
                        return Err(mlua::Error::runtime("one_in needs a number above 0"));
                    }
                    Ok((one_in.borrow_mut())(n))
                })?;
                Ok(script.call("ate", (left, one_in)))
            });
            let left = left.map_err(|error| script.error(&error.to_string()))??;
            not_too_long(script, "ate", left)
        })
    }

    /// How many health points a tick of poisoning takes from a player of `health` points who is
    /// poisoned for `left` more ticks, and those ticks after it. `None` once the script failed,
    /// whose error is given once.
    pub fn tick(&mut self, left: u32, health: f32) -> Result<Option<(f32, u32)>, ScriptError> {
        self.0.ask(|script| {
            let (hurt, left) = script.call("tick", (left, health))?;
            let hurt = script.points("tick", hurt)?;
            Ok((hurt, not_too_long(script, "tick", left)?))
        })
    }
}

/// `left`, which `function` of `script` gave, if a poisoning can last so long.
fn not_too_long(script: &Script, function: &str, left: u32) -> Result<u32, ScriptError> {
    if left > LONGEST {
        let message = format!("{function} gave a poisoning that lasts too long");
        return Err(script.error(&message));
    }
    Ok(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_gives_no_hurt_or_no_poisoning_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answer in ["-1, 0", "0 / 0, 0", "1 / 0, 0", "1, -1", "1, 1e9", ""] {
            let source = format!("function tick() return {answer} end");
            let mut script = PoisoningScript(Behaviour::load("test", &source));
            assert!(script.tick(5, 20.0).is_err(), "{answer:?}");
            assert_eq!(script.tick(5, 20.0), Ok(None), "{answer:?}: only once");
        }
        for answer in ["-1", "0.5", "1e9", "nil", "one_in(0) and 1 or 0"] {
            let source = format!("function ate(left, one_in) return {answer} end");
            let mut script = PoisoningScript(Behaviour::load("test", &source));
            assert!(script.ate(5, |_| true).is_err(), "{answer:?}");
            assert_eq!(script.ate(5, |_| true), Ok(None), "{answer:?}: only once");
        }
    }
}

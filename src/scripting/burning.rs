//! The script that says how fire, lava and burning hurt, `data/scripts/core/burning.lua`
//! (`AGENTS.md` rule 62). The game asks it in each tick for everyone who touches fire or lava or
//! burns, and carries out what it answers (`crate::combat::burning`).
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does.

use super::ScriptError;
use super::behaviour::Behaviour;
use crate::assets::built_in::BuiltIn;
use crate::combat::burning::{Burning, LONGEST, Touching};

/// The script of fire, lava and burning. Once it failed, none of them hurts any more.
pub struct BurningScript(Behaviour);

impl Default for BurningScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::BURNING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl BurningScript {
    /// How many health points a tick takes from one who burns as `burning` says and touches
    /// `touching`, and how they burn after it. `None` once the script failed, whose error is given
    /// once.
    pub fn tick(
        &mut self,
        burning: Burning,
        touching: Touching,
    ) -> Result<Option<(f32, Burning)>, ScriptError> {
        let Touching { fire, lava, water } = touching;
        self.0.ask(|script| {
            let (hurt, left, heated): (f32, u32, u32) =
                script.call("tick", (burning.left, burning.heated, fire, lava, water))?;
            if !hurt.is_finite() || hurt < 0.0 {
                return Err(script.error("tick gave no hurt"));
            }
            if left > LONGEST {
                return Err(script.error("tick gave a burning that lasts too long"));
            }
            Ok((hurt, Burning { left, heated }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_gives_no_hurt_or_no_burning_is_stopped() {
        // AGENTS.md rules 28 and 35.
        let answers = [
            "-1, 0, 0",
            "0 / 0, 0, 0",
            "1 / 0, 0, 0",
            "'much', 0, 0",
            "1, -1, 0",
            "1, 0.5, 0",
            "1, 1e9, 0",
            "1, 0, -1",
            "",
        ];
        for answer in answers {
            let source = format!("function tick() return {answer} end");
            let mut script = BurningScript(Behaviour::load("test", &source));
            let mut ask = || {
                script.tick(
                    Burning::default(),
                    Touching {
                        fire: true,
                        ..Touching::default()
                    },
                )
            };
            assert!(ask().is_err(), "{answer:?}");
            assert_eq!(ask(), Ok(None), "{answer:?}: only once");
        }
    }
}

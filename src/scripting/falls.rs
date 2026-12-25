//! The script that says how falls hurt, `data/scripts/core/falls.lua` (`AGENTS.md` rule 62): the
//! falls of the player and of creatures, and a block that lands on the player. The game asks it when
//! one of them lands, and in each tick for a player who falls through lava or is inside a landed
//! block, and carries out what it answers (`crate::player::fall`, `crate::falling::hurt`).
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does.

use super::ScriptError;
use super::behaviour::Behaviour;
use crate::assets::built_in::BuiltIn;

/// The script of falls. Once it failed, no fall and no landed block hurts any more.
pub struct FallsScript(Behaviour);

impl Default for FallsScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::FALLS_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl FallsScript {
    /// How many health points a fall of `blocks` blocks takes. `None` once the script failed,
    /// whose error is given once.
    pub fn fall(&mut self, blocks: f32) -> Result<Option<f32>, ScriptError> {
        self.0
            .ask(|script| script.points("fall", script.call("fall", blocks)?))
    }

    /// How many blocks of a fall of `blocks` blocks a tick in lava leaves. `None` once the script
    /// failed, whose error is given once.
    pub fn fall_in_lava(&mut self, blocks: f32) -> Result<Option<f32>, ScriptError> {
        self.0.ask(|script| {
            let left: f32 = script.call("fall_in_lava", blocks)?;
            if !left.is_finite() || left < 0.0 {
                return Err(script.error("fall_in_lava gave no height"));
            }
            Ok(left)
        })
    }

    /// How many health points a block takes from the player on whom it lands after falling
    /// `blocks` blocks. `None` once the script failed, whose error is given once.
    pub fn block_lands(&mut self, blocks: u32) -> Result<Option<f32>, ScriptError> {
        self.0
            .ask(|script| script.points("block_lands", script.call("block_lands", blocks)?))
    }

    /// How many health points a tick inside a landed block takes from a player who was last hurt
    /// there, or got inside, `since` ticks ago, and those ticks after it. `None` once the script
    /// failed, whose error is given once.
    pub fn buried(&mut self, since: u32) -> Result<Option<(f32, u32)>, ScriptError> {
        self.0.ask(|script| {
            let (hurt, since) = script.call("buried", since)?;
            Ok((script.points("buried", hurt)?, since))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_gives_no_hurt_or_no_height_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answer in ["-1", "0 / 0", "1 / 0", "'much'", "nil"] {
            let source = format!(
                "local function gives() return {answer}, 0 end \
                 fall, fall_in_lava, block_lands, buried = gives, gives, gives, gives"
            );
            let script = || FallsScript(Behaviour::load("test", &source));
            let (mut fall, mut lava, mut block, mut buried) =
                (script(), script(), script(), script());
            assert!(fall.fall(5.0).is_err(), "{answer}");
            assert_eq!(fall.fall(5.0), Ok(None), "{answer}: only once");
            assert!(lava.fall_in_lava(5.0).is_err(), "{answer}");
            assert!(block.block_lands(5).is_err(), "{answer}");
            assert!(buried.buried(5).is_err(), "{answer}");
        }
        let mut script = FallsScript(Behaviour::load(
            "test",
            "function buried() return 1, -1 end",
        ));
        assert!(script.buried(5).is_err(), "no time");
    }
}

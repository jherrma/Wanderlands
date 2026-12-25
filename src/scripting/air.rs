//! The script of air and drowning, `data/scripts/core/air.lua` (`AGENTS.md` rule 62). The game
//! asks it in each tick for everyone who is under water or has not all their air, and for the
//! creatures of the water that are out of it, and carries out what it answers
//! (`crate::player::air`, `crate::creatures::health`).
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does.

use super::ScriptError;
use super::behaviour::Behaviour;
use crate::assets::built_in::BuiltIn;
use crate::player::air::PlayerAir;

/// The script of air and drowning. Once it failed, nobody's air changes and nobody drowns.
pub struct AirScript(Behaviour);

impl Default for AirScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::AIR_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl AirScript {
    /// What a tick with the eyes under water or not leaves of `air`, and how many health points
    /// drowning takes in it. `None` once the script failed, whose error is given once.
    pub fn breathe(
        &mut self,
        air: PlayerAir,
        under_water: bool,
    ) -> Result<Option<(PlayerAir, f32)>, ScriptError> {
        self.0.ask(|script| {
            let (units, since_hit, hurt): (u32, u32, f32) =
                script.call("breathe", (air.units, air.since_hit, under_water))?;
            let air = PlayerAir { units, since_hit };
            if air != air.within_limits() {
                return Err(script.error("breathe gave more air or time than there is"));
            }
            if !hurt.is_finite() || hurt < 0.0 {
                return Err(script.error("breathe gave no hurt"));
            }
            Ok((air, hurt))
        })
    }

    /// Whether a creature of the water dies that has been out of it for `ticks` ticks. `None` once
    /// the script failed, whose error is given once.
    pub fn dies_out_of_water(&mut self, ticks: u32) -> Result<Option<bool>, ScriptError> {
        self.0.ask(|script| script.call("dies_out_of_water", ticks))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_gives_no_air_or_no_hurt_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answers in [
            "-1, 0, 0",
            "0.5, 0, 0",
            "1e9, 0, 0",
            "0, 1e9, 0",
            "0, 0, -1",
            "0, 0, 0 / 0",
            "0, 0, 1 / 0",
            "nil, 0, 0",
        ] {
            let source = format!("function breathe() return {answers} end");
            let mut script = AirScript(Behaviour::load("test", &source));
            let air = PlayerAir::default();
            assert!(script.breathe(air, true).is_err(), "{answers}");
            assert_eq!(script.breathe(air, true), Ok(None), "{answers}: only once");
        }
    }
}

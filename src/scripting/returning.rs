//! The script that says where a player returns after death, `data/scripts/core/returning.lua`
//! (`AGENTS.md` rule 62). The game asks it when it starts to look for a good place near the world's
//! original spawn point, and looks for one as it answers (`crate::player::start_place`).

use super::ScriptError;
use super::behaviour::Behaviour;
use crate::assets::built_in::BuiltIn;
use crate::player::start_place::{FARTHEST_REACH, GoodPlace, MOST_CHUNKS};

/// The script of returning after death. Once it failed, no good place is looked for: the player
/// returns at the world's original spawn point itself.
pub struct ReturningScript(Behaviour);

impl Default for ReturningScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::RETURNING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl ReturningScript {
    /// What a good place to return at is. `None` once the script failed, whose error is given
    /// once.
    pub fn good_place(&mut self) -> Result<Option<GoodPlace>, ScriptError> {
        self.0.ask(|script| {
            let (ground, reach, chunks) = script.call("good_place", ())?;
            if reach > FARTHEST_REACH || chunks > MOST_CHUNKS {
                return Err(script.error("good_place gave a distance that is too long"));
            }
            Ok(GoodPlace {
                ground,
                reach,
                chunks,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_gives_no_good_place_or_one_too_far_away_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answer in [
            "nil",
            "10",
            "-1, 16, 8",
            "10, 17, 8",
            "10, 16, 33",
            "10, 0.5, 8",
        ] {
            let source = format!("function good_place() return {answer} end");
            let mut script = ReturningScript(Behaviour::load("test", &source));
            assert!(script.good_place().is_err(), "{answer:?}");
            assert_eq!(script.good_place(), Ok(None), "{answer:?}: only once");
        }
    }
}

//! The script that says what a player who dies loses, where they return and what that gives them,
//! `data/scripts/core/returning.lua` (`AGENTS.md` rule 62). The game asks it when the player dies
//! (`crate::inventory::drops`), when they go back to the world, when it starts to look for a good
//! place near the world's original spawn point (`crate::player::start_place`), and when the player
//! arrives (`crate::player::death`), and carries out what it answers.

use mlua::Table;

use super::ScriptError;
use super::behaviour::Behaviour;
use super::content::{bad, required_whole_number};
use super::hits::real;
use super::smelting::yes_or_no;
use crate::assets::built_in::BuiltIn;
use crate::player::air::{FULL_AIR, PlayerAir};
use crate::player::health::{LONGEST_SAFE, MAX_HEALTH};
use crate::player::hunger::{MAX_HUNGER, MAX_SATURATION, PlayerHunger};
use crate::player::start_place::{DEEPEST_FALL, FARTHEST_REACH, GoodPlace, MOST_CHUNKS};

/// What becomes of everything a player carries when they die.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dies {
    /// They drop it where they died; otherwise they keep it.
    pub drops: bool,
    /// They can pick it up when they are back without having been away from it.
    pub at_once: bool,
}

/// What a player who returns has. By default, as when the script fails, what a new player has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Has {
    /// In points, more than none.
    pub health: f32,
    pub hunger: PlayerHunger,
    pub air: PlayerAir,
    /// They are still poisoned if they were.
    pub poisoned: bool,
    /// They still burn if they did.
    pub burns: bool,
}

impl Default for Has {
    fn default() -> Self {
        Self {
            health: MAX_HEALTH,
            hunger: PlayerHunger::default(),
            air: PlayerAir::default(),
            poisoned: false,
            burns: false,
        }
    }
}

/// The script of returning after death. Once it failed, a player who dies keeps what they carry
/// and returns at the world's original spawn point itself, with what a new player has. They can
/// then be hurt at once.
pub struct ReturningScript(Behaviour);

impl Default for ReturningScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::RETURNING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl ReturningScript {
    /// The script `source`, for tests of what the game does with its answers.
    #[cfg(test)]
    pub(crate) fn of(source: &str) -> Self {
        Self(Behaviour::load("test", source))
    }

    /// What becomes of everything a player who dies now carries. `None` once the script failed,
    /// whose error is given once.
    pub fn dies(&mut self) -> Result<Option<Dies>, ScriptError> {
        self.0.ask(|script| {
            let given: Table = script.call("dies", ())?;
            let read = || {
                Ok(Dies {
                    drops: yes_or_no(&given, "drops")?,
                    at_once: yes_or_no(&given, "at_once")?,
                })
            };
            read().map_err(|error: mlua::Error| script.error(&format!("dies: {error}")))
        })
    }

    /// Whether a player returns at their bed, not at the world's original spawn point: whether
    /// they have one (`has_bed`) and whether they chose that point (`wants_start`). `None` once
    /// the script failed, whose error is given once.
    pub fn returns_at_bed(
        &mut self,
        has_bed: bool,
        wants_start: bool,
    ) -> Result<Option<bool>, ScriptError> {
        self.0.ask(|script| {
            let place: String = script.call("returns_at", (has_bed, wants_start))?;
            match place.as_str() {
                "bed" if has_bed => Ok(true),
                "world_start" => Ok(false),
                _ => Err(script.error("returns_at gave no place to return at")),
            }
        })
    }

    /// What a player who returns now has. `None` once the script failed, whose error is given
    /// once.
    pub fn has(&mut self) -> Result<Option<Has>, ScriptError> {
        self.0.ask(|script| {
            let read = || {
                let full = script.state.create_table()?;
                full.raw_set("health", MAX_HEALTH)?;
                full.raw_set("hunger", MAX_HUNGER)?;
                full.raw_set("air", FULL_AIR)?;
                Ok(full)
            };
            let wrong = |error: mlua::Error| script.error(&format!("has: {error}"));
            let given: Table = script.call("has", read().map_err(wrong)?)?;
            has_in(&given).map_err(wrong)
        })
    }

    /// What a good place to return at is. `None` once the script failed, whose error is given
    /// once.
    pub fn good_place(&mut self) -> Result<Option<GoodPlace>, ScriptError> {
        self.0.ask(|script| {
            let (ground, reach, chunks, fall): (_, _, _, f32) = script.call("good_place", ())?;
            if reach > FARTHEST_REACH || chunks > MOST_CHUNKS {
                return Err(script.error("good_place gave a distance that is too long"));
            }
            if !(0.0..=DEEPEST_FALL).contains(&fall) {
                return Err(script.error("good_place gave no depth of a step down"));
            }
            Ok(GoodPlace {
                ground,
                reach,
                chunks,
                fall,
            })
        })
    }

    /// For how many ticks nothing hurts a player who returns now. `None` once the script failed,
    /// whose error is given once.
    pub fn safe(&mut self) -> Result<Option<u32>, ScriptError> {
        self.0.ask(|script| {
            let ticks = script.call("safe", ())?;
            if ticks > LONGEST_SAFE {
                return Err(script.error("safe gave a time that is too long"));
            }
            Ok(ticks)
        })
    }
}

/// What `given` says a player who returns has, if a living player can have it.
fn has_in(given: &Table) -> mlua::Result<Has> {
    let health = real(given, "health", MAX_HEALTH.into())?;
    if health <= 0.0 {
        return Err(bad("a player who returns must be alive"));
    }
    Ok(Has {
        health,
        hunger: PlayerHunger {
            points: required_whole_number(given, "hunger", (0, MAX_HUNGER))?,
            saturation: required_whole_number(given, "saturation", (0, MAX_SATURATION))?,
            ..PlayerHunger::default()
        },
        air: PlayerAir {
            units: required_whole_number(given, "air", (0, FULL_AIR))?,
            ..PlayerAir::default()
        },
        poisoned: yes_or_no(given, "poisoned")?,
        burns: yes_or_no(given, "burns")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_says_nothing_of_the_items_of_the_dead_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answer in [
            "nil",
            "{}",
            "{ drops = true }",
            "{ drops = 1, at_once = true }",
        ] {
            let mut script = ReturningScript::of(&format!("function dies() return {answer} end"));
            assert!(script.dies().is_err(), "{answer:?}");
            assert_eq!(script.dies(), Ok(None), "{answer:?}: only once");
        }
    }

    #[test]
    fn a_script_that_gives_no_place_to_return_at_is_stopped() {
        // AGENTS.md rules 28 and 35. There is no bed to return at.
        for answer in ["nil", "'here'", "'bed'", "{}"] {
            let mut script =
                ReturningScript::of(&format!("function returns_at() return {answer} end"));
            assert!(script.returns_at_bed(false, false).is_err(), "{answer:?}");
            let again = script.returns_at_bed(false, false);
            assert_eq!(again, Ok(None), "{answer:?}: only once");
        }
    }

    #[test]
    fn a_player_who_returns_has_what_the_script_says_if_they_can_have_it() {
        // AGENTS.md rules 28, 35 and 62.
        let has =
            "health = 1.5, hunger = 2, saturation = 3, air = 4, poisoned = true, burns = false";
        let ask = |has: &str| {
            ReturningScript::of(&format!("function has() return {{ {has} }} end")).has()
        };
        let expected = Has {
            health: 1.5,
            hunger: PlayerHunger {
                points: 2,
                saturation: 3,
                ..PlayerHunger::default()
            },
            air: PlayerAir {
                units: 4,
                ..PlayerAir::default()
            },
            poisoned: true,
            burns: false,
        };
        assert_eq!(ask(has), Ok(Some(expected)));
        for (part, wrong) in [
            // Left out: something else in its place keeps the script free of other errors.
            ("health = 1.5", "other = 1.5"),
            ("health = 1.5", "health = 0"),
            ("health = 1.5", "health = 21"),
            ("health = 1.5", "health = 0 / 0"),
            ("hunger = 2", "hunger = 21"),
            ("saturation = 3", "saturation = -1"),
            ("air = 4", "air = 0.5"),
            ("poisoned = true", "other = true"),
            ("burns = false", "burns = 'yes'"),
        ] {
            assert!(ask(&has.replace(part, wrong)).is_err(), "{part}: {wrong}");
        }
    }

    #[test]
    fn a_script_that_gives_no_good_place_or_one_too_far_away_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answer in [
            "nil",
            "10",
            "10, 16, 8",
            "-1, 16, 8, 3",
            "10, 17, 8, 3",
            "10, 16, 33, 3",
            "10, 0.5, 8, 3",
            "10, 16, 8, -1",
            "10, 16, 8, 17",
            "10, 16, 8, 0 / 0",
        ] {
            let source = format!("function good_place() return {answer} end");
            let mut script = ReturningScript::of(&source);
            assert!(script.good_place().is_err(), "{answer:?}");
            assert_eq!(script.good_place(), Ok(None), "{answer:?}: only once");
        }
    }

    #[test]
    fn a_script_that_gives_no_time_or_too_long_a_one_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answer in ["-1", "0.5", "1e9", "101", "nil"] {
            let source = format!("function safe() return {answer} end");
            let mut script = ReturningScript::of(&source);
            assert!(script.safe().is_err(), "{answer:?}");
            assert_eq!(script.safe(), Ok(None), "{answer:?}: only once");
        }
    }
}

//! The script that says where the lighter starts a fire, when lava does and how a fire spreads,
//! burns and goes out, `data/scripts/core/fire.lua` (`AGENTS.md` rule 62). The game asks it when the
//! lighter is used and at each try of lava and of a fire, and carries out what it answers
//! (`crate::fire`).
//!
//! Apart from `lights`, it is asked in a game tick, so it works with the basic operations alone, as
//! the tick does.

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
    /// A random number from 0 up to, but not including, 1.
    pub draw: f64,
}

/// How many blocks away a fire reaches the places it spreads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// To each side.
    pub aside: i32,
    pub below: i32,
    pub above: i32,
}

/// The most blocks a script may have a fire reach, so that a try stays quick.
const FARTHEST_REACH: i32 = 8;

/// The fire's script. Once it failed, every fire burns on as it is and none starts.
pub struct FireScript(Behaviour);

impl Default for FireScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::FIRE_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl FireScript {
    /// Whether the lighter starts a fire in the empty place beside the block it is used on:
    /// `on_fire` tells whether that block is a fire, `carried` whether the block beneath the place
    /// is solid, `fed` whether a flammable block shares a face with the place. `None` once the
    /// script failed, whose error is given once.
    pub fn lights(
        &mut self,
        on_fire: bool,
        carried: bool,
        fed: bool,
    ) -> Result<Option<bool>, ScriptError> {
        self.0
            .ask(|script| script.call("lights", (on_fire, carried, fed)))
    }

    /// The ticks until a fire tries next, at least 1, for the random number `draw`, from 0 up to
    /// 1. `None` once the script failed, whose error is given once.
    pub fn wait(&mut self, draw: f64) -> Result<Option<u32>, ScriptError> {
        self.ticks("wait", draw)
    }

    /// The ticks until lava tries next to start fires, at least 1, for the random number `draw`,
    /// from 0 up to 1. `None` once the script failed, whose error is given once.
    pub fn lava_wait(&mut self, draw: f64) -> Result<Option<u32>, ScriptError> {
        self.ticks("lava_wait", draw)
    }

    /// The ticks the function `wait` of the script gives for `draw`, at least 1.
    fn ticks(&mut self, wait: &str, draw: f64) -> Result<Option<u32>, ScriptError> {
        self.0.ask(|script| match script.call(wait, draw)? {
            0 => Err(script.error(&format!("{wait} gave no ticks"))),
            ticks => Ok(ticks),
        })
    }

    /// Whether a place near lava that touches a flammable block catches fire at a try of the lava.
    /// `None` once the script failed, whose error is given once.
    pub fn lava_lights(&mut self, draw: f64) -> Result<Option<bool>, ScriptError> {
        self.0.ask(|script| script.call("lava_lights", draw))
    }

    /// Whether a fire burns at a try, with the nearest player `apart` chunks away. `None` once
    /// the script failed, whose error is given once.
    pub fn burns(&mut self, apart: Option<u32>) -> Result<Option<bool>, ScriptError> {
        self.0.ask(|script| script.call("burns", apart))
    }

    /// How far a fire spreads. `None` once the script failed, whose error is given once.
    pub fn reach(&mut self) -> Result<Option<Reach>, ScriptError> {
        self.0.ask(|script| {
            let (aside, below, above) = script.call("reaches", ())?;
            let fits = |blocks: i32| (0..=FARTHEST_REACH).contains(&blocks);
            if ![aside, below, above].into_iter().all(fits) {
                return Err(script.error("reaches gave a number that is below 0 or too high"));
            }
            Ok(Reach {
                aside,
                below,
                above,
            })
        })
    }

    /// Whether a place `above` blocks above a fire that is `age` old catches fire, for the
    /// highest `spread` of the blocks beside it. `None` once the script failed, whose error is
    /// given once.
    pub fn catches(
        &mut self,
        age: u8,
        spread: u32,
        above: i32,
        draw: f64,
    ) -> Result<Option<bool>, ScriptError> {
        self.0
            .ask(|script| script.call("catches", (age, spread, above, draw)))
    }

    /// Whether a block beside a fire is burnt down at this try, for its `burn`. `None` once the
    /// script failed, whose error is given once.
    pub fn burns_down(&mut self, burn: u32, draw: f64) -> Result<Option<bool>, ScriptError> {
        self.0.ask(|script| script.call("burns_down", (burn, draw)))
    }

    /// How old a fire is after a try, `Some(None)` where it goes out. `None` once the script
    /// failed, whose error is given once.
    pub fn try_once(&mut self, before: BeforeTry) -> Result<Option<Option<u8>>, ScriptError> {
        let BeforeTry {
            age,
            fed,
            carried,
            draw,
        } = before;
        self.0.ask(|script| {
            let age: Option<u8> = script.call("try", (age, fed, carried, draw))?;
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
    fn a_script_that_gives_no_wait_no_age_or_no_reach_of_a_fire_is_stopped() {
        // AGENTS.md rules 28 and 35; game-mechanics/BLOCKS.md, Blocks: ids and states: the age of
        // a fire is 0 to 15.
        let of = |source: String| FireScript(Behaviour::load("test", &source));
        for wait in ["0", "-1", "1.5", "0 / 0", "'long'"] {
            let mut script = of(format!("function wait() return {wait} end"));
            assert!(script.wait(0.5).is_err(), "a wait of {wait}");
            assert_eq!(script.wait(0.5), Ok(None), "a wait of {wait}: only once");
            let mut script = of(format!("function lava_wait() return {wait} end"));
            assert!(script.lava_wait(0.5).is_err(), "a wait of lava of {wait}");
        }
        let before = BeforeTry {
            age: 0,
            fed: false,
            carried: true,
            draw: 0.5,
        };
        for age in ["16", "-1", "0.5", "{}"] {
            let mut script = of(format!("function try() return {age} end"));
            assert!(script.try_once(before).is_err(), "an age of {age}");
        }
        for reach in ["-1, 1, 1", "1, 1, 1000000", "1, 1"] {
            let mut script = of(format!("function reaches() return {reach} end"));
            assert!(script.reach().is_err(), "a reach of {reach}");
        }
    }

    /// How many of `rolls` evenly spread draws from 0 up to 1 `hits` is true for.
    fn hits(rolls: u32, mut hits: impl FnMut(f64) -> Result<Option<bool>, ScriptError>) -> usize {
        (0..rolls)
            .filter(|&roll| hits((f64::from(roll) + 0.5) / f64::from(rolls)) == Ok(Some(true)))
            .count()
    }

    #[test]
    fn a_place_catches_fire_by_its_neighbour_the_age_of_the_fire_and_the_height() {
        // game-mechanics/FIRE.md, Fire: a random whole number from 0 up to a base is at most
        // (spread + 40) / (age + 30). The base is 100 within 1 block, and 200, 300 or 400 for
        // places 2, 3 or 4 blocks up.
        let mut script = FireScript::default();
        for (age, spread, above, base, chance) in [
            (0, 5, 0, 100, 1),   // 45 / 30: 0 and 1
            (0, 30, 1, 100, 2),  // 70 / 30
            (0, 60, -1, 100, 3), // 100 / 30
            (15, 60, 0, 100, 2), // 100 / 45: less readily once it is old
            (0, 60, 2, 200, 3),
            (0, 60, 3, 300, 3),
            (0, 60, 4, 400, 3),
        ] {
            let caught = hits(base + 1, |draw| script.catches(age, spread, above, draw));
            assert_eq!(caught, chance + 1, "{age} {spread} {above}");
        }
    }

    #[test]
    fn a_block_beside_a_fire_burns_down_by_its_burn_value_in_two_hundred() {
        // game-mechanics/FIRE.md, Fire.
        let mut script = FireScript::default();
        for burn in [5, 20, 60, 100] {
            let burnt = hits(200, |draw| script.burns_down(burn, draw));
            assert_eq!(burnt, burn as usize, "of 200 tries with {burn}");
        }
    }
}

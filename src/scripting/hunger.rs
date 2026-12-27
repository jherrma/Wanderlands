//! The script of hunger, `data/scripts/core/hunger.lua` (`AGENTS.md` rule 62): how the bar and
//! saturation fall, starving, healing and eating. The game asks it about one player at a time and
//! carries out what it answers (`crate::player::hunger`, `crate::player::eating`).
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does.

use super::behaviour::Behaviour;
use super::{Script, ScriptError};
use crate::assets::built_in::BuiltIn;
use crate::difficulty::Difficulty;
use crate::player::hunger::{MOST_TICKS, MOST_WORK, PlayerHunger};

/// The longest that eating one item may take, in ticks: a minute.
const LONGEST_EATING: u32 = 1200;

/// What a player does that makes hunger fall faster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// Running, for each block.
    Run,
    /// Swimming, for each block.
    Swim,
    Jump,
    /// A jump while running.
    RunningJump,
    BreakBlock,
    Hit,
}

impl Deed {
    /// Its name in the script.
    fn name(self) -> &'static str {
        match self {
            Deed::Run => "run",
            Deed::Swim => "swim",
            Deed::Jump => "jump",
            Deed::RunningJump => "running_jump",
            Deed::BreakBlock => "break_block",
            Deed::Hit => "hit",
        }
    }
}

/// The name of `difficulty` in a script.
fn named(difficulty: Difficulty) -> &'static str {
    difficulty.of(["peaceful", "easy", "medium", "hard"])
}

/// What a tick of healing gives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Healed {
    /// The health points that come back.
    pub points: f32,
    /// The ticks counted toward the next ones.
    pub ticks: u32,
    /// The exhaustion it costs, in units.
    pub work: u32,
}

/// The script of hunger. Once it failed, hunger neither falls nor hurts, nobody heals and nobody
/// eats.
pub struct HungerScript(Behaviour);

impl Default for HungerScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::HUNGER_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl HungerScript {
    /// The exhaustion of `deed`, in units. `None` once the script failed, whose error is given
    /// once.
    pub fn work(&mut self, deed: Deed) -> Result<Option<u32>, ScriptError> {
        self.0.ask(|script| {
            let units = script.call("work", deed.name())?;
            within(script, "work", units, MOST_WORK)
        })
    }

    /// `hunger` after a tick in which its work is spent, of a player in `creative` mode or not.
    /// `None` once the script failed, whose error is given once.
    pub fn exhaust(
        &mut self,
        hunger: PlayerHunger,
        creative: bool,
        difficulty: Option<Difficulty>,
    ) -> Result<Option<PlayerHunger>, ScriptError> {
        self.0.ask(|script| {
            let (points, saturation, exhaustion) = script.call(
                "exhaust",
                (
                    hunger.points,
                    hunger.saturation,
                    hunger.exhaustion,
                    hunger.work,
                    creative,
                    difficulty.map(named),
                ),
            )?;
            let after = PlayerHunger {
                points,
                saturation,
                exhaustion,
                work: 0,
                ..hunger
            };
            possible(script, "exhaust", after)
        })
    }

    /// How many health points a tick with an empty bar takes from a player of `health` points who
    /// has starved for `ticks` ticks without a hurt, and those ticks after it. `None` once the
    /// script failed, whose error is given once.
    pub fn starve(
        &mut self,
        ticks: u32,
        health: f32,
        difficulty: Option<Difficulty>,
    ) -> Result<Option<(f32, u32)>, ScriptError> {
        self.0.ask(|script| {
            let (hurt, ticks) = script.call("starve", (ticks, health, difficulty.map(named)))?;
            let hurt = script.points("starve", hurt)?;
            Ok((hurt, within(script, "starve", ticks, MOST_TICKS)?))
        })
    }

    /// What a tick of healing gives a hurt player of `hunger`, who has `no_air` left under water
    /// or not. `None` once the script failed, whose error is given once.
    pub fn heal(
        &mut self,
        hunger: &PlayerHunger,
        no_air: bool,
        difficulty: Option<Difficulty>,
    ) -> Result<Option<Healed>, ScriptError> {
        self.0.ask(|script| {
            let (points, ticks, work) = script.call(
                "heal",
                (
                    hunger.healing,
                    hunger.points,
                    hunger.saturation,
                    no_air,
                    difficulty.map(named),
                ),
            )?;
            Ok(Healed {
                points: script.points("heal", points)?,
                ticks: within(script, "heal", ticks, MOST_TICKS)?,
                work: within(script, "heal", work, MOST_WORK)?,
            })
        })
    }

    /// For how many ticks a player whose bar holds `points` eats one item, at least 1;
    /// `Some(None)` for one who cannot start to eat. `None` once the script failed, whose error is
    /// given once.
    pub fn eating_lasts(&mut self, points: u32) -> Result<Option<Option<u32>>, ScriptError> {
        self.0.ask(|script| {
            let ticks: Option<u32> = script.call("eating_lasts", points)?;
            if ticks == Some(0) {
                return Err(script.error("eating_lasts gave no ticks"));
            }
            ticks
                .map(|ticks| within(script, "eating_lasts", ticks, LONGEST_EATING))
                .transpose()
        })
    }

    /// `hunger` after eating a food of `food` hunger points. `None` once the script failed, whose
    /// error is given once.
    pub fn eat(
        &mut self,
        hunger: PlayerHunger,
        food: u32,
    ) -> Result<Option<PlayerHunger>, ScriptError> {
        self.0.ask(|script| {
            let (points, saturation) =
                script.call("eat", (hunger.points, hunger.saturation, food))?;
            let after = PlayerHunger {
                points,
                saturation,
                ..hunger
            };
            possible(script, "eat", after)
        })
    }

    /// `hunger` after the world was set to `difficulty`. `None` once the script failed, whose
    /// error is given once.
    pub fn difficulty_set(
        &mut self,
        hunger: PlayerHunger,
        difficulty: Difficulty,
    ) -> Result<Option<PlayerHunger>, ScriptError> {
        self.0.ask(|script| {
            let (points, saturation) = script.call(
                "difficulty_set",
                (hunger.points, hunger.saturation, named(difficulty)),
            )?;
            let after = PlayerHunger {
                points,
                saturation,
                ..hunger
            };
            possible(script, "difficulty_set", after)
        })
    }
}

/// `number`, which `function` of `script` gave, if it is at most `most`.
fn within(script: &Script, function: &str, number: u32, most: u32) -> Result<u32, ScriptError> {
    if number > most {
        return Err(script.error(&format!("{function} gave a number that is too high")));
    }
    Ok(number)
}

/// `hunger`, which `function` of `script` gave, if a player can have it.
fn possible(
    script: &Script,
    function: &str,
    hunger: PlayerHunger,
) -> Result<PlayerHunger, ScriptError> {
    let counted = PlayerHunger {
        work: 0,
        starving: 0,
        healing: 0,
        ..hunger
    };
    if counted != counted.within_limits() {
        return Err(script.error(&format!("{function} gave more than a player can have")));
    }
    Ok(hunger)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `ask` fails once, and then gets nothing, from a script whose `function` returns
    /// `answer`.
    fn is_stopped<R>(
        function: &str,
        answer: &str,
        ask: impl Fn(&mut HungerScript) -> Result<Option<R>, ScriptError>,
    ) -> bool {
        let source = format!("function {function}() return {answer} end");
        let mut script = HungerScript(Behaviour::load("test", &source));
        ask(&mut script).is_err() && matches!(ask(&mut script), Ok(None))
    }

    #[test]
    fn a_script_that_gives_no_possible_hunger_is_stopped() {
        // AGENTS.md rules 28 and 35.
        let hunger = PlayerHunger::default();
        for answer in ["nil", "-1", "0.5", "1e9", "0 / 0"] {
            let work = |script: &mut HungerScript| script.work(Deed::Run);
            assert!(is_stopped("work", answer, work), "work: {answer}");
        }
        for answer in ["21, 0, 0", "20, 11, 0", "20, 0, 12000", "-1, 0, 0", "20"] {
            let tick = |script: &mut HungerScript| script.exhaust(hunger, false, None);
            assert!(is_stopped("exhaust", answer, tick), "exhaust: {answer}");
        }
        for answer in ["-1, 0", "0 / 0, 0", "1 / 0, 0", "1, -1", "1, 1e6"] {
            let tick = |script: &mut HungerScript| script.starve(0, 20.0, None);
            assert!(is_stopped("starve", answer, tick), "starve: {answer}");
        }
        for answer in ["-1, 0, 0", "1 / 0, 0, 0", "1, -1, 0", "1, 0, 1e9", "1"] {
            let tick = |script: &mut HungerScript| script.heal(&hunger, false, None);
            assert!(is_stopped("heal", answer, tick), "heal: {answer}");
        }
        for answer in ["0", "-1", "1e9", "'long'"] {
            let start = |script: &mut HungerScript| script.eating_lasts(0);
            assert!(
                is_stopped("eating_lasts", answer, start),
                "eating: {answer}"
            );
        }
        for answer in ["21, 0", "20, 11", "-1, 0", "nil, 0"] {
            let eat = |script: &mut HungerScript| script.eat(hunger, 5);
            assert!(is_stopped("eat", answer, eat), "eat: {answer}");
            let set = |script: &mut HungerScript| script.difficulty_set(hunger, Difficulty::Hard);
            assert!(is_stopped("difficulty_set", answer, set), "set: {answer}");
        }
    }
}

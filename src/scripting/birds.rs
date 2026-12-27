//! The script that says how the birds in the trees live, `data/scripts/core/birds.lua` (`AGENTS.md`
//! rule 62): when they come and go, how long they sit, what drives them off and where they fly. The
//! game asks it for its numbers once, and during play only when something is to be decided: when a
//! bird sat for its time or is driven off, when one is due to appear or to leave. What it asks and
//! wants goes through [`AroundBird`] and [`Trees`], which `crate::creatures::birds` carries out.
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does. Its
//! draws come from the streams the game gives it, never from anything else.

use std::cell::{Cell, RefCell};

use mlua::{IntoLuaMulti, Scope, Table, Value};

use super::behaviour::Behaviour;
use super::content::{bad, number_of, required_string, required_whole_number, valid_block_id};
use super::daylight::Daylight;
use super::defs::optional_table;
use super::hits::real;
use super::{Script, ScriptError};
use crate::assets::built_in::BuiltIn;

/// The longest time the script may give, in ticks.
const MOST_TICKS: u32 = 1_000_000;
/// The farthest distance it may give, in blocks.
const MOST_DISTANCE: f64 = 1000.0;
/// How far away a bird may look for its next seat.
const MOST_NEXT_SEAT: u32 = 32;
/// How far from a player birds may appear.
const MOST_AWAY: u32 = 128;
/// The fastest a bird may fly, in blocks per second.
const MOST_SPEED: f64 = 100.0;
/// The most birds of the day around a player it may ask for.
const MOST_AROUND: u32 = 1000;

/// The steps a look for the next seat counts as, which looks at many columns and ways.
const NEXT_SEAT_STEPS: u32 = 10_000;
/// The steps a look at one column or at the birds counts as.
const LOOK_STEPS: u32 = 100;

/// When birds of the day, or of the night, are about. Times of the day are at most as long as a
/// day, and so are all others here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times {
    /// From this time of the day on they are about, and new ones appear for `comes_for`.
    pub comes_at: u32,
    pub comes_for: u32,
    /// From this time on they leave, within `goes_for`.
    pub goes_at: u32,
    pub goes_for: u32,
}

/// The numbers the script gives once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BirdRules {
    /// The id of the block birds sit on.
    pub seats_on: &'static str,
    /// A player this near drives a sitting bird off, in blocks.
    pub shy: f32,
    /// How fast they fly, in blocks per second.
    pub speed: f32,
    /// How far one that leaves flies up for each block ahead.
    pub climbs: f32,
    /// One that leaves is gone farther than this from every player, in blocks.
    pub gone: f32,
    /// How near birds of the day count towards `day_birds`, in blocks.
    pub around: f32,
    /// With so many birds of the day around a player none falls due for them.
    pub day_birds: u32,
    /// The chance that one falls due for a player in a tick, as one in so many.
    pub day_bird_one_in: u32,
    /// For how many ticks birds of the day appear at the start of a new world.
    pub new_world_for: u32,
    pub by_day: Times,
    pub by_night: Times,
}

/// Why a bird has to move on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Restless,
    Hurt,
    SeatGone,
    Near,
    Lost,
}

impl Why {
    fn name(self) -> &'static str {
        match self {
            Why::Restless => "restless",
            Why::Hurt => "hurt",
            Why::SeatGone => "seat_gone",
            Why::Near => "near",
            Why::Lost => "lost",
        }
    }
}

/// What a bird does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// It sits for so many ticks.
    Sits(u32),
    /// It flies to the seat that was found last.
    Flies,
    /// It leaves for good.
    Leaves,
}

/// The draws of a script.
pub trait Drawing {
    /// A random whole number from `least` to `most`.
    fn whole(&mut self, least: u32, most: u32) -> u32;
    /// A random direction, in radians.
    fn direction(&mut self) -> f32;
}

/// What the game finds out about a bird for the script.
pub trait AroundBird: Drawing {
    /// The direction away from the nearest player who is alive.
    fn away(&self) -> Option<f32>;
    /// Looks for another seat within `within` blocks and farther than `apart` from every player.
    fn seat(&mut self, within: u32, apart: f32) -> bool;
}

/// What the game finds out about the trees around a player for the script, and does there. Kinds
/// and the seats it found are numbered from 0.
pub trait Trees: Drawing {
    /// How many birds of the night, or of the day, are within `within` blocks.
    fn count(&self, by_night: bool, within: f32) -> usize;
    /// Looks for a seat in a random column for a bird of the kind `kind`, no nearer and no farther
    /// than `away` says, in blocks; gives its number.
    fn seat(&mut self, kind: usize, away: (u32, u32)) -> Option<usize>;
    /// A bird appears on the seat `seat`, turned in `direction`, and sits for `ticks`. False if there
    /// is no such seat, or none any more.
    fn appears(&mut self, seat: usize, direction: f32, ticks: u32) -> bool;
}

/// The script of the birds. Once it failed, none appears, and those that are there stay where they
/// are.
pub struct BirdScript {
    script: Behaviour,
    rules: Option<BirdRules>,
}

impl Default for BirdScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::BIRDS_SCRIPT;
        Self::of(name, source)
    }
}

impl BirdScript {
    pub(crate) fn of(name: &str, source: &str) -> Self {
        Self {
            script: Behaviour::load(name, source),
            rules: None,
        }
    }

    /// The numbers it gives for a day like `day`. `None` once the script failed, whose error is
    /// given once.
    pub fn rules(&mut self, day: &Daylight) -> Result<Option<BirdRules>, ScriptError> {
        if self.script.is_off() {
            return Ok(None);
        }
        if self.rules.is_none() {
            self.rules = self.script.ask(|script| rules(script, day))?;
        }
        Ok(self.rules)
    }

    /// For how many ticks a bird sits that begins to. `None` once the script failed, whose error is
    /// given once, as for all below.
    pub fn sits(&mut self, bird: &mut impl AroundBird) -> Result<Option<u32>, ScriptError> {
        self.ask_bird("sits", bird, (), |given, _| ticks(given, 1))
    }

    /// What a bird does next that has to move on.
    pub fn moves_on(
        &mut self,
        bird: &mut impl AroundBird,
        why: Why,
    ) -> Result<Option<Next>, ScriptError> {
        self.ask_bird("moves_on", bird, why.name(), |given, found| match given {
            Value::String(does) if does == "flies" => {
                let found = found.then_some(Next::Flies);
                found.ok_or_else(|| bad("it flies, but found no seat"))
            }
            Value::String(does) if does == "leaves" => Ok(Next::Leaves),
            given => ticks(given, 1).map(Next::Sits),
        })
    }

    /// In how many ticks a bird leaves that has `left` ticks for it.
    pub fn leaves_in(
        &mut self,
        bird: &mut impl AroundBird,
        left: u32,
    ) -> Result<Option<u32>, ScriptError> {
        self.ask_bird("leaves_in", bird, left, |given, _| ticks(given, 0))
    }

    /// In which direction a bird leaves, or goes on to leave when it is `blocked`.
    pub fn leaves_to(
        &mut self,
        bird: &mut impl AroundBird,
        blocked: bool,
    ) -> Result<Option<f32>, ScriptError> {
        self.ask_bird("leaves_to", bird, blocked, |given, _| direction(given))
    }

    /// A bird of the day is due, of one of `kinds` kinds.
    pub fn day_bird(
        &mut self,
        trees: &mut impl Trees,
        kinds: usize,
    ) -> Result<Option<()>, ScriptError> {
        self.ask_trees("day_bird", trees, kinds, |_| Ok(()))
    }

    /// In how many ticks a bird of the night is due for a player, if one is: they still come for
    /// `left` of `lasts` ticks.
    pub fn owl_in(
        &mut self,
        trees: &mut impl Trees,
        (left, lasts): (u32, u32),
    ) -> Result<Option<Option<u32>>, ScriptError> {
        self.ask_trees("owl_in", trees, (left, lasts), |given| {
            (!given.is_nil()).then(|| ticks(given, 0)).transpose()
        })
    }

    /// Whether it is settled that a bird of the night, of one of `kinds` kinds, came for a player who
    /// is `dead` or not, or does not come.
    pub fn owl(
        &mut self,
        trees: &mut impl Trees,
        kinds: usize,
        dead: bool,
    ) -> Result<Option<bool>, ScriptError> {
        self.ask_trees("owl", trees, (kinds, dead), |given| {
            let neither = || bad("it is neither true nor false");
            given.as_boolean().ok_or_else(neither)
        })
    }

    /// What `function` of the script gives, which is told of `bird` and `told`, read with `read`.
    /// That gets, besides, whether a seat to fly to was found.
    fn ask_bird<R>(
        &mut self,
        function: &str,
        bird: &mut impl AroundBird,
        told: impl IntoLuaMulti,
        read: impl FnOnce(Value, bool) -> mlua::Result<R>,
    ) -> Result<Option<R>, ScriptError> {
        let (bird, found) = (RefCell::new(bird), Cell::new(false));
        self.script.ask(|script| {
            let given = script.state.scope(|scope| {
                let table = script.state.create_table()?;
                draws(scope, &table, &bird)?;
                let away = scope.create_function(|_, _: Value| Ok(bird.borrow().away()))?;
                table.raw_set("away", away)?;
                let seat = scope.create_function(|_, seat: (Value, u32, f32)| {
                    script.work.spend(NEXT_SEAT_STEPS)?;
                    let (_, within, apart) = seat;
                    if within > MOST_NEXT_SEAT {
                        return Err(bad(format!("a seat is at most {MOST_NEXT_SEAT} away")));
                    }
                    found.set(bird.borrow_mut().seat(within, apart));
                    Ok(found.get())
                })?;
                table.raw_set("seat", seat)?;
                call(script, function, table, told)
            });
            answered(script, function, given, |given| read(given, found.get()))
        })
    }

    /// The same for the trees around a player.
    fn ask_trees<R>(
        &mut self,
        function: &str,
        trees: &mut impl Trees,
        told: impl IntoLuaMulti,
        read: impl FnOnce(Value) -> mlua::Result<R>,
    ) -> Result<Option<R>, ScriptError> {
        let trees = RefCell::new(trees);
        self.script.ask(|script| {
            let given = script.state.scope(|scope| {
                let table = script.state.create_table()?;
                draws(scope, &table, &trees)?;
                let count = scope.create_function(|_, count: (Value, bool, f32)| {
                    script.work.spend(LOOK_STEPS)?;
                    Ok(trees.borrow().count(count.1, count.2))
                })?;
                table.raw_set("count", count)?;
                let seat = scope.create_function(|_, seat: (Value, usize, u32, u32)| {
                    script.work.spend(LOOK_STEPS)?;
                    let (_, kind, nearest, farthest) = seat;
                    if nearest > farthest || farthest > MOST_AWAY {
                        return Err(bad(format!("seats are at most {MOST_AWAY} away")));
                    }
                    let kind = kind.checked_sub(1).ok_or_else(|| bad("kinds begin at 1"))?;
                    let seat = trees.borrow_mut().seat(kind, (nearest, farthest));
                    Ok(seat.map(|seat| seat + 1))
                })?;
                table.raw_set("seat", seat)?;
                let appears = scope.create_function(|_, bird: (Value, usize, Value, Value)| {
                    let (_, seat, turn, time) = bird;
                    let (turn, time) = (direction(turn)?, ticks(time, 1)?);
                    let seat = seat.checked_sub(1).ok_or_else(|| bad("seats begin at 1"))?;
                    if !trees.borrow_mut().appears(seat, turn, time) {
                        return Err(bad("there is no such seat"));
                    }
                    Ok(())
                })?;
                table.raw_set("appears", appears)?;
                call(script, function, table, told)
            });
            answered(script, function, given, read)
        })
    }
}

/// Gives the script the draws of `own` in `table`.
fn draws<'scope, 'env, D: Drawing>(
    scope: &'scope Scope<'scope, 'env>,
    table: &Table,
    own: &'env RefCell<&mut D>,
) -> mlua::Result<()> {
    let whole = scope.create_function(|_, (_, least, most): (Value, u32, u32)| {
        if least > most {
            return Err(bad("whole needs a least and a most"));
        }
        Ok(own.borrow_mut().whole(least, most))
    })?;
    table.raw_set("whole", whole)?;
    let direction = scope.create_function(|_, _: Value| Ok(own.borrow_mut().direction()))?;
    table.raw_set("direction", direction)
}

/// Calls `function` of `script` with `table` and `told`.
fn call(
    script: &Script,
    function: &str,
    table: Table,
    told: impl IntoLuaMulti,
) -> mlua::Result<Result<Value, ScriptError>> {
    let mut told = told.into_lua_multi(&script.state)?;
    told.push_front(Value::Table(table));
    Ok(script.call(function, told))
}

/// What `function` of `script` gave, read with `read`.
fn answered<R>(
    script: &Script,
    function: &str,
    given: mlua::Result<Result<Value, ScriptError>>,
    read: impl FnOnce(Value) -> mlua::Result<R>,
) -> Result<R, ScriptError> {
    let wrong = |error: mlua::Error| script.error(&format!("{function}: {error}"));
    read(given.map_err(wrong)??).map_err(wrong)
}

/// The time `given`, in ticks, at least `least`.
fn ticks(given: Value, least: u32) -> mlua::Result<u32> {
    let ticks = number_of(given, "a time")?;
    if ticks.fract() != 0.0 || !(f64::from(least)..=f64::from(MOST_TICKS)).contains(&ticks) {
        return Err(bad(format!(
            "a time is a whole number of ticks from {least} to {MOST_TICKS}"
        )));
    }
    Ok(ticks as u32)
}

/// The direction `given`, in radians.
fn direction(given: Value) -> mlua::Result<f32> {
    const MOST: f64 = 100.0;
    let direction = number_of(given, "a direction")?;
    if !(-MOST..=MOST).contains(&direction) {
        return Err(bad(format!("a direction is from {} to {MOST}", -MOST)));
    }
    Ok(direction as f32)
}

/// The numbers `script` gives for a day like `day`.
fn rules(script: &Script, day: &Daylight) -> Result<BirdRules, ScriptError> {
    let wrong = |error: mlua::Error| script.error(&format!("rules: {error}"));
    let told = || {
        let told = script.state.create_table()?;
        told.raw_set("lasts", day.lasts)?;
        told.raw_set("dusk_at", day.dusk_at)?;
        told.raw_set("dawn_at", day.dawn_at())?;
        told.raw_set("twilight_lasts", day.twilight_lasts)?;
        Ok(told)
    };
    let given: Table = script.call("rules", told().map_err(wrong)?)?;
    rules_in(&given, day).map_err(wrong)
}

fn rules_in(given: &Table, day: &Daylight) -> mlua::Result<BirdRules> {
    let times = |key: &str| -> mlua::Result<Times> {
        let given: Option<Table> = optional_table(given, key, "a table of times")?;
        let given = given.ok_or_else(|| bad(format!("{key} is missing")))?;
        let time = |key: &str| required_whole_number(&given, key, (0, day.lasts));
        Ok(Times {
            comes_at: time("comes_at")?,
            comes_for: time("comes_for")?,
            goes_at: time("goes_at")?,
            goes_for: time("goes_for")?,
        })
    };
    Ok(BirdRules {
        seats_on: valid_block_id(&required_string(given, "seats_on")?, "seats_on")?,
        shy: real(given, "shy", MOST_DISTANCE)?,
        speed: real(given, "speed", MOST_SPEED)?,
        climbs: real(given, "climbs", MOST_SPEED)?,
        gone: real(given, "gone", MOST_DISTANCE)?,
        around: real(given, "around", MOST_DISTANCE)?,
        day_birds: required_whole_number(given, "day_birds", (0, MOST_AROUND))?,
        day_bird_one_in: required_whole_number(given, "day_bird_one_in", (1, MOST_TICKS))?,
        new_world_for: required_whole_number(given, "new_world_for", (0, MOST_TICKS))?,
        by_day: times("by_day")?,
        by_night: times("by_night")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripting::Stop;

    /// Draws that always give the most, and the direction 2.
    #[derive(Default)]
    struct Line {
        /// The bird that appeared: where, in which direction and for how long it sits.
        came: Option<(usize, f32, u32)>,
    }

    impl Drawing for Line {
        fn whole(&mut self, _least: u32, most: u32) -> u32 {
            most
        }
        fn direction(&mut self) -> f32 {
            2.0
        }
    }

    impl AroundBird for Line {
        fn away(&self) -> Option<f32> {
            Some(0.5)
        }
        fn seat(&mut self, within: u32, apart: f32) -> bool {
            (within, apart) == (9, 1.5)
        }
    }

    impl Trees for Line {
        fn count(&self, by_night: bool, within: f32) -> usize {
            usize::from(by_night) * 100 + within as usize
        }
        fn seat(&mut self, kind: usize, (nearest, farthest): (u32, u32)) -> Option<usize> {
            (nearest > 0).then_some(kind * 10 + farthest as usize)
        }
        fn appears(&mut self, seat: usize, direction: f32, ticks: u32) -> bool {
            self.came = Some((seat, direction, ticks));
            seat != 50
        }
    }

    fn script(source: &str) -> BirdScript {
        BirdScript::of("test", source)
    }

    #[test]
    fn the_script_learns_what_the_game_finds_out_about_a_bird() {
        // TOOLS.md, Scripting, Behaviour scripts; the head of birds.lua says what `bird` tells.
        for told in [
            "why == 'near'",
            "bird:whole(2, 5) == 5",
            "bird:direction() == 2",
            "bird:away() == 0.5",
            "bird:seat(9, 1.5) == true",
            "bird:seat(9, 1) == false",
        ] {
            let source = format!("function moves_on(bird, why) return {told} and 7 end");
            let next = script(&source).moves_on(&mut Line::default(), Why::Near);
            assert_eq!(next, Ok(Some(Next::Sits(7))), "{told}");
        }
    }

    #[test]
    fn the_script_learns_what_the_game_finds_out_about_the_trees_around_a_player() {
        for told in [
            "kinds == 4 and dead == true",
            "trees:whole(2, 5) == 5 and trees:direction() == 2",
            "trees:count(true, 5) == 105 and trees:count(false, 6) == 6",
            // Kinds and seats begin at 1.
            "trees:seat(3, 7, 8) == 29",
            "trees:seat(3, 0, 8) == nil",
        ] {
            let source = format!("function owl(trees, kinds, dead) return {told} end");
            let settled = script(&source).owl(&mut Line::default(), 4, true);
            assert_eq!(settled, Ok(Some(true)), "{told}");
        }
        let mut line = Line::default();
        let source = "function day_bird(trees) trees:appears(5, 1.5, 30) end";
        assert_eq!(script(source).day_bird(&mut line, 1), Ok(Some(())));
        assert_eq!(line.came, Some((4, 1.5, 30)));
    }

    #[test]
    fn a_bird_does_what_the_script_says() {
        let mut birds = script(
            "function sits() return 5 end
             function moves_on(bird, why)
                 if why == 'hurt' then return 'leaves' end
                 return bird:seat(9, 1.5) and 'flies'
             end
             function leaves_in(bird, left) return left - 1 end
             function leaves_to(bird, blocked) return blocked and 1 or -1 end
             function owl_in(trees, left, lasts) return if left < lasts then nil else left end",
        );
        let line = &mut Line::default();
        assert_eq!(birds.sits(line), Ok(Some(5)));
        assert_eq!(birds.moves_on(line, Why::Hurt), Ok(Some(Next::Leaves)));
        assert_eq!(birds.moves_on(line, Why::Lost), Ok(Some(Next::Flies)));
        assert_eq!(birds.leaves_in(line, 9), Ok(Some(8)));
        assert_eq!(birds.leaves_to(line, true), Ok(Some(1.0)));
        assert_eq!(birds.leaves_to(line, false), Ok(Some(-1.0)));
        assert_eq!(birds.owl_in(line, (3, 4)), Ok(Some(None)));
        assert_eq!(birds.owl_in(line, (4, 4)), Ok(Some(Some(4))));
    }

    #[test]
    fn a_script_that_asks_or_gives_what_makes_no_sense_is_stopped_and_reported_once() {
        // AGENTS.md rules 28 and 35.
        for (body, stop) in [
            ("", Stop::Error),
            ("return 0", Stop::Error),
            ("return 1.5", Stop::Error),
            ("return 1e9", Stop::Error),
            ("return 0 / 0", Stop::Error),
            ("return 'sings'", Stop::Error),
            // It found no seat to fly to.
            ("return 'flies'", Stop::Error),
            ("bird:seat(9, 1) return 'flies'", Stop::Error),
            ("bird:seat(1e6, 1) return 5", Stop::Error),
            ("bird:seat() return 5", Stop::Error),
            ("bird:whole(3, 2) return 5", Stop::Error),
            ("bird:whole(-1, 2) return 5", Stop::Error),
            ("error('no')", Stop::Error),
            ("while true do end", Stop::OutOfTime),
            ("while true do bird:seat(9, 1) end", Stop::OutOfTime),
        ] {
            let mut script = script(&format!("function moves_on(bird) {body} end"));
            let mut ask = || script.moves_on(&mut Line::default(), Why::Near);
            assert_eq!(ask().map_err(|error| error.stop), Err(stop), "{body}");
            assert_eq!(ask(), Ok(None), "{body}: only once");
        }
        for answer in ["nil", "0 / 0", "1 / 0", "'north'"] {
            let mut script = script(&format!("function leaves_to() return {answer} end"));
            let turn = script.leaves_to(&mut Line::default(), false);
            assert!(turn.is_err(), "leaves to {answer}");
        }
        for body in [
            "return 1",
            "return trees:count(true) == 1",
            "return trees:seat(0, 1, 2) == 1",
            "return trees:seat(1, 3, 2) == 1",
            "return trees:seat(1, 3, 1e6) == 1",
            "trees:appears(0, 1, 5) return true",
            "trees:appears(51, 1, 5) return true",
            "trees:appears(1, 0 / 0, 5) return true",
            "trees:appears(1, 1, 0) return true",
        ] {
            let mut script = script(&format!("function owl(trees) {body} end"));
            assert!(
                script.owl(&mut Line::default(), 1, false).is_err(),
                "{body}"
            );
        }
    }

    #[test]
    fn numbers_that_make_no_sense_stop_the_script() {
        // AGENTS.md rules 28, 35 and 62.
        const RULES: &str = "seats_on = 'test:block:nest', shy = 1, speed = 2, climbs = 3, \
             gone = 4, around = 5, day_birds = 6, day_bird_one_in = 7, new_world_for = 8, \
             by_day = { comes_at = 10, comes_for = 11, goes_at = 12, goes_for = 13 }, \
             by_night = { comes_at = day.dusk_at, comes_for = day.twilight_lasts, \
                 goes_at = day.dawn_at, goes_for = day.lasts }";
        let day = Daylight {
            lasts: 100,
            starts_at: 0,
            dusk_at: 50,
            twilight_lasts: 20,
            night: 3,
        };
        let ask = |rules: &str| {
            script(&format!("function rules(day) return {{ {rules} }} end")).rules(&day)
        };
        let expected = BirdRules {
            seats_on: "test:block:nest",
            shy: 1.0,
            speed: 2.0,
            climbs: 3.0,
            gone: 4.0,
            around: 5.0,
            day_birds: 6,
            day_bird_one_in: 7,
            new_world_for: 8,
            by_day: Times {
                comes_at: 10,
                comes_for: 11,
                goes_at: 12,
                goes_for: 13,
            },
            by_night: Times {
                comes_at: 50,
                comes_for: 20,
                goes_at: 80,
                goes_for: 100,
            },
        };
        assert_eq!(ask(RULES), Ok(Some(expected)));
        for (part, wrong) in [
            // Left out: something else in its place keeps the script free of other errors.
            ("seats_on = 'test:block:nest'", "other = 1"),
            ("seats_on = 'test:block:nest'", "seats_on = 'nest'"),
            ("shy = 1", "other = 1"),
            ("shy = 1", "shy = 0 / 0"),
            ("speed = 2", "speed = -2"),
            ("gone = 4", "gone = 1 / 0"),
            ("day_birds = 6", "other = 6"),
            ("day_birds = 6", "day_birds = 1e9"),
            ("day_bird_one_in = 7", "day_bird_one_in = 0"),
            ("new_world_for = 8", "new_world_for = 0.5"),
            ("by_day = {", "other = {"),
            ("comes_at = 10", "other = 10"),
            ("comes_at = 10", "comes_at = 101"),
            ("goes_for = 13", "goes_for = -1"),
        ] {
            assert!(RULES.contains(part), "{part}");
            assert!(ask(&RULES.replace(part, wrong)).is_err(), "{wrong}");
        }
    }
}

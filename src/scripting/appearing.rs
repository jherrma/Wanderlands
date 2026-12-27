//! The script that says which creatures appear where and when, `data/scripts/core/appearing.lua`
//! (`AGENTS.md` rule 62). The game asks it for its numbers once, and during play about each chunk
//! of new land, when a new group is due and when a hostile creature is due for a player. The script
//! draws, looks for a place and says who appears there; what it asks and wants goes through
//! [`Land`], which `crate::creatures::appearing` carries out.
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does. Its
//! draws come from the streams the game gives it, never from anything else.

use std::cell::RefCell;

use bevy::math::{IVec2, IVec3};
use mlua::{Function, IntoLuaMulti, Lua, Table, Value};

use super::behaviour::Behaviour;
use super::content::{bad, whole_number};
use super::{Script, ScriptError};
use crate::assets::built_in::BuiltIn;
use crate::creatures::kinds::{CreatureKind, Nature, all};
use crate::difficulty::Difficulty;
use crate::light::BRIGHTEST;
use crate::worldgen::Biome;

/// The steps a look at the blocks, the land, the light or the creatures counts as.
const LOOK_STEPS: u32 = 20;
/// The longest time and the most tries the script may give, in ticks.
const MOST_TICKS: u32 = 1_000_000;
/// The most creatures around a player it may allow.
const MOST_AROUND: u32 = 1000;
/// The farthest distance it may give, in blocks.
const MOST_DISTANCE: u32 = 1000;

/// Run in the script's state before it: what `land` is, and how the game asks the script.
const FRAME: &str = r##"
-- By which number the game knows each of its functions and natures.
local IS, NATURES = ...
local host

local land = {}
function land.whole(_, least, most)
  return host(IS.whole, least, most)
end
function land.pick(_, count)
  return host(IS.pick, count)
end
function land.chunk()
  return host(IS.chunk)
end
function land.biome(_, x, z)
  return host(IS.biome, x, z)
end
function land.highest(_, x, z, below)
  return host(IS.highest, x, z, below)
end
function land.water(_, x, y, z)
  return host(IS.water, x, y, z)
end
function land.floor(_, x, z)
  return host(IS.floor, x, z)
end
function land.players()
  return host(IS.players)
end
function land.count(_, player, nature, within)
  return host(IS.count, player, NATURES[nature], within)
end
function land.room(_, kind, young, x, y, z)
  return host(IS.room, kind.number, young and 1 or 0, x, y, z)
end
function land.apart(_, player, place)
  return host(IS.apart, player, place)
end
function land.light(_, place)
  return host(IS.light, place)
end
function land.appears(_, place)
  return host(IS.appears, place)
end

-- What the game calls.
return {
  -- These are all kinds of creatures there are.
  meet = function(kinds)
    for _, kind in kinds do
      table.freeze(kind.home)
      table.freeze(kind)
    end
    land.kinds = table.freeze(kinds)
    table.freeze(land)
  end,
  -- Calls a function of the script.
  ask = function(its_host, asked, ...)
    host = its_host
    return asked(land, ...)
  end,
}
"##;

/// What the script asks the game or wants of it, with up to five numbers.
#[derive(Clone, Copy)]
enum HostCall {
    Whole,
    Pick,
    Chunk,
    Biome,
    Highest,
    Water,
    Floor,
    Players,
    Count,
    Room,
    Apart,
    Light,
    Appears,
}

impl HostCall {
    /// All of them, with their names in [`FRAME`].
    const ALL: [(&'static str, HostCall); 13] = [
        ("whole", HostCall::Whole),
        ("pick", HostCall::Pick),
        ("chunk", HostCall::Chunk),
        ("biome", HostCall::Biome),
        ("highest", HostCall::Highest),
        ("water", HostCall::Water),
        ("floor", HostCall::Floor),
        ("players", HostCall::Players),
        ("count", HostCall::Count),
        ("room", HostCall::Room),
        ("apart", HostCall::Apart),
        ("light", HostCall::Light),
        ("appears", HostCall::Appears),
    ];
}

/// Which call it is, by its place in [`HostCall::ALL`] from 1 on, and its numbers.
type HostArgs = (
    u8,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

/// What a call gives: up to three values.
type Values = (Option<Value>, Option<Value>, Option<Value>);

/// The highest block of a column, or the highest below a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Highest<'a> {
    pub y: i32,
    pub id: &'a str,
    pub what: What,
}

/// What a block is to a creature that is to appear on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Leaves,
    Plant,
    Other,
}

/// The light of a place at this time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightThere {
    pub level: u8,
    /// How much of it comes from blocks.
    pub from_blocks: u8,
}

/// What the game finds out and does for the script. Players are numbered from 0, and so are the
/// places it found, in the order in which it did.
pub trait Land {
    /// A random whole number from `least` to `most`.
    fn whole(&mut self, least: u32, most: u32) -> u32;
    /// A random chunk that is loaded with all around it.
    fn chunk(&mut self) -> Option<IVec2>;
    fn biome(&self, column: IVec2) -> Biome;
    /// The highest block of `column`, or the highest below the level `below`.
    fn highest(&self, column: IVec2, below: Option<i32>) -> Option<Highest<'_>>;
    /// How many blocks of water lie on each other from `from` down.
    fn water(&self, from: IVec3) -> u32;
    /// The lowest level of a random place in `column` with a block below that carries a hostile
    /// creature.
    fn floor(&mut self, column: IVec2) -> Option<i32>;
    fn players(&self) -> usize;
    /// How many creatures of `nature` are within `within` blocks of `player`; `None` if there is
    /// no such player.
    fn count(&self, player: usize, nature: Nature, within: f32) -> Option<usize>;
    /// Looks for room for a creature in the block `at`; gives the place it found.
    fn room(&mut self, kind: &'static CreatureKind, young: bool, at: IVec3) -> Option<usize>;
    /// How far `place` is from `player`; `None` if one of them is not there.
    fn apart(&self, player: usize, place: usize) -> Option<f64>;
    /// The light at `place`, apart from that players hold; `None` if there is no such place.
    fn light(&self, place: usize) -> Option<LightThere>;
    /// The creature appears at `place`, unless another one is in the way; `None` if there is no
    /// such place, or none any more.
    fn appears(&mut self, place: usize) -> Option<bool>;
}

/// The numbers the script gives once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppearingRules {
    /// The ticks from one new group that may come near a player to the next.
    pub new_group_every: u32,
    /// In how many ticks a new group is tried.
    pub new_group_tries: u32,
    /// In how many ticks a hostile creature that is due is tried.
    pub hostile_tries: u32,
    /// How near hostile creatures count towards the most around a player, in blocks.
    pub hostile_around: f32,
    /// The most hostile creatures around a player on each difficulty, and the chance that one falls
    /// due for a player in a tick, as one in so many.
    hostile: [(u32, u32); 4],
    /// Whether a solid block carries a hostile creature, by [`AppearingRules::ground`].
    carries: [bool; 4],
}

impl AppearingRules {
    /// The most hostile creatures around a player on `difficulty`, and the chance that one falls due
    /// for a player in a tick, as one in so many.
    pub fn hostile(&self, difficulty: Difficulty) -> (u32, u32) {
        difficulty.of(self.hostile)
    }

    /// Whether a hostile creature can appear on a solid block that is `full` or not and
    /// `see_through` or not.
    pub fn carries(&self, full: bool, see_through: bool) -> bool {
        self.carries[Self::ground(full, see_through)]
    }

    fn ground(full: bool, see_through: bool) -> usize {
        usize::from(full) | usize::from(see_through) << 1
    }
}

/// The name of `difficulty` in the scripts.
pub(super) fn difficulty_name(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Peaceful => "peaceful",
        Difficulty::Easy => "easy",
        Difficulty::Medium => "medium",
        Difficulty::Hard => "hard",
    }
}

/// Every nature, with its name in the scripts.
pub(super) const NATURES: [(&str, Nature); 4] = [
    ("friendly", Nature::Friendly),
    ("neutral", Nature::Neutral),
    ("hostile", Nature::Hostile),
    ("bird", Nature::Bird),
];

/// The script of appearing. Once it failed, no creature appears.
pub struct AppearingScript {
    script: Behaviour,
    /// The function of [`FRAME`] by which the game asks.
    ask: Option<Function>,
    /// Those of [`FRAME`] it is told the kinds by, until it knows them.
    meet: Option<Function>,
    kinds: &'static [&'static CreatureKind],
    rules: Option<AppearingRules>,
}

impl Default for AppearingScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::APPEARING_SCRIPT;
        Self::of(name, source)
    }
}

impl AppearingScript {
    fn of(name: &str, source: &str) -> Self {
        let mut frame = None;
        let script = Script::load_with(name, source, |lua| {
            let numbers = lua.create_table()?;
            for (at, (name, _)) in (1..).zip(HostCall::ALL) {
                numbers.raw_set(name, at)?;
            }
            let natures = lua.create_table()?;
            for (at, (name, _)) in (1..).zip(NATURES) {
                natures.raw_set(name, at)?;
            }
            let load = lua.load(FRAME).set_name("appearing");
            let its: Table = load.call((numbers, natures))?;
            frame = Some((its.get("ask")?, its.get("meet")?));
            Ok(())
        });
        let (ask, meet) = frame.unzip();
        Self {
            script: Behaviour::of(script),
            ask,
            meet,
            kinds: &[],
            rules: None,
        }
    }

    /// The numbers it gives. `None` once the script failed, whose error is given once.
    pub fn rules(&mut self) -> Result<Option<AppearingRules>, ScriptError> {
        if self.script.is_off() {
            return Ok(None);
        }
        if self.rules.is_none() {
            self.rules = self.script.ask(rules)?;
        }
        Ok(self.rules)
    }

    /// The creatures of the chunk `chunk`, which was made for the first time, appear. `None` once
    /// the script failed, whose error is given once.
    pub fn new_land(
        &mut self,
        land: &mut dyn Land,
        lowest: IVec2,
    ) -> Result<Option<()>, ScriptError> {
        let given = self.ask("new_land", land, (lowest.x, lowest.y))?;
        Ok(given.map(|_| ()))
    }

    /// Whether a new group came near a player. `None` once the script failed, whose error is given
    /// once.
    pub fn new_group(&mut self, land: &mut dyn Land) -> Result<Option<bool>, ScriptError> {
        self.whether("new_group", land, ())
    }

    /// Whether the hostile creature came that is due for `player`, who can have `most` around them.
    /// `None` once the script failed, whose error is given once.
    pub fn hostile(
        &mut self,
        land: &mut dyn Land,
        player: usize,
        most: u32,
    ) -> Result<Option<bool>, ScriptError> {
        self.whether("hostile", land, (player + 1, most))
    }

    fn whether(
        &mut self,
        function: &str,
        land: &mut dyn Land,
        told: impl IntoLuaMulti,
    ) -> Result<Option<bool>, ScriptError> {
        let given = self.ask(function, land, told)?;
        let Some(given) = given else {
            return Ok(None);
        };
        if let Some(given) = given.as_boolean() {
            return Ok(Some(given));
        }
        let wrong = format!("{function} gave neither true nor false");
        self.script.ask(|script| Err(script.error(&wrong)))
    }

    /// What `function` of the script gives, which is told of `land` and `told`.
    fn ask(
        &mut self,
        function: &str,
        land: &mut dyn Land,
        told: impl IntoLuaMulti,
    ) -> Result<Option<Value>, ScriptError> {
        let Self {
            script,
            ask,
            meet,
            kinds,
            ..
        } = self;
        script.ask(|script| {
            let ask = ask.as_ref().ok_or_else(|| script.error("no frame"))?;
            let fail =
                |error: mlua::Error| ScriptError::from_lua(&script.name, &error, &script.work);
            if let Some(meet) = meet.take() {
                *kinds = all();
                let table = kinds_table(&script.state, kinds).map_err(fail)?;
                script.work.begin(super::WORK_BUDGET);
                meet.call::<()>(table).map_err(fail)?;
            }
            asked(script, ask, kinds, function, land, told).map_err(fail)
        })
    }
}

/// Calls `function` of `script` through `ask` of its [`FRAME`].
fn asked(
    script: &Script,
    ask: &Function,
    kinds: &[&'static CreatureKind],
    function: &str,
    land: &mut dyn Land,
    told: impl IntoLuaMulti,
) -> mlua::Result<Value> {
    let (lua, work) = (&script.state, &script.work);
    let land = RefCell::new(land);
    let gone = || mlua::Error::runtime("there is no such player or place");
    // One function for all of it: many of them in a scope are slow (`super::creature_behaviours`).
    let host = |lua: &Lua, (call, a, b, c, d, e): HostArgs| -> mlua::Result<Values> {
        let call = usize::from(call).checked_sub(1);
        let call = call.and_then(|call| HostCall::ALL.get(call));
        let Some((_, call)) = call else {
            return Err(mlua::Error::runtime("the game has no such function"));
        };
        let mut land = land.borrow_mut();
        match call {
            HostCall::Whole => {
                let (least, most): (u32, u32) = (whole(a)?, whole(b)?);
                if least > most {
                    return Err(mlua::Error::runtime("whole needs a least and a most"));
                }
                Ok(one(land.whole(least, most)))
            }
            HostCall::Pick => {
                // One is drawn in any case, so that what is drawn later is the same.
                let count: u32 = whole(a)?;
                let drawn = land.whole(1, count.max(1));
                Ok(if count == 0 { nothing() } else { one(drawn) })
            }
            HostCall::Chunk => Ok(land.chunk().map_or_else(nothing, |chunk| {
                let lowest = chunk * crate::world::block_world::CHUNK_WIDTH;
                (number(lowest.x), number(lowest.y), None)
            })),
            HostCall::Biome => {
                work.spend(LOOK_STEPS)?;
                let biome = land.biome(IVec2::new(level(a)?, level(b)?));
                Ok(text(lua, biome_name(biome))?)
            }
            HostCall::Highest => {
                work.spend(LOOK_STEPS)?;
                let below = c.map(|below| level(Some(below))).transpose()?;
                let highest = land.highest(IVec2::new(level(a)?, level(b)?), below);
                let Some(Highest { y, id, what }) = highest else {
                    return Ok(nothing());
                };
                let what = match what {
                    What::Leaves => "leaves",
                    What::Plant => "plant",
                    What::Other => "other",
                };
                Ok((number(y), text(lua, id)?.0, text(lua, what)?.0))
            }
            HostCall::Water => {
                work.spend(LOOK_STEPS)?;
                Ok(one(land.water(block(a, b, c)?)))
            }
            HostCall::Floor => {
                work.spend(LOOK_STEPS)?;
                let floor = land.floor(IVec2::new(level(a)?, level(b)?));
                Ok(floor.map_or_else(nothing, one))
            }
            HostCall::Players => Ok((Some(Value::Number(land.players() as f64)), None, None)),
            HostCall::Count => {
                work.spend(LOOK_STEPS)?;
                let nature = NATURES.get(at(b)?).map(|(_, nature)| *nature);
                let nature =
                    nature.ok_or_else(|| mlua::Error::runtime("there is no such nature"))?;
                let count = land.count(at(a)?, nature, given(c)? as f32);
                let count = count.ok_or_else(gone)?;
                Ok((Some(Value::Number(count as f64)), None, None))
            }
            HostCall::Room => {
                work.spend(LOOK_STEPS)?;
                let kind = kinds.get(at(a)?).copied();
                let kind = kind.ok_or_else(|| mlua::Error::runtime("there is no such kind"))?;
                let found = land.room(kind, b == Some(1.0), block(c, d, e)?);
                Ok(found.map_or_else(nothing, |place| {
                    (Some(Value::Number((place + 1) as f64)), None, None)
                }))
            }
            HostCall::Apart => {
                let apart = land.apart(at(a)?, at(b)?).ok_or_else(gone)?;
                Ok((Some(Value::Number(apart)), None, None))
            }
            HostCall::Light => {
                work.spend(LOOK_STEPS)?;
                let place = at(a)?;
                for player in 0..land.players() {
                    if land.apart(player, place).ok_or_else(gone)? <= f64::from(BRIGHTEST) {
                        return Err(mlua::Error::runtime(
                            "the light near a player is not known, as they may hold some",
                        ));
                    }
                }
                let light = land.light(place).ok_or_else(gone)?;
                Ok((number(light.level), number(light.from_blocks), None))
            }
            HostCall::Appears => {
                work.spend(LOOK_STEPS)?;
                let appears = land.appears(at(a)?).ok_or_else(gone)?;
                Ok((Some(Value::Boolean(appears)), None, None))
            }
        }
    };
    lua.scope(|scope| {
        let host = scope.create_function(host)?;
        let function: Function = lua.globals().get(function)?;
        let mut args = told.into_lua_multi(lua)?;
        args.push_front(Value::Function(function));
        args.push_front(Value::Function(host));
        work.begin(super::WORK_BUDGET);
        ask.call(args)
    })
}

/// The name of `biome` in the scripts, as in `home` of a kind.
pub(super) fn biome_name(biome: Biome) -> &'static str {
    match biome {
        Biome::ConiferForest => "conifer_forest",
        biome => biome.label(),
    }
}

/// What the script reads of `kinds`.
fn kinds_table(lua: &Lua, kinds: &[&CreatureKind]) -> mlua::Result<Table> {
    let all = lua.create_table()?;
    for (number, kind) in (1..).zip(kinds) {
        let table = lua.create_table()?;
        table.raw_set("number", number)?;
        table.raw_set("id", kind.id)?;
        let nature = NATURES.iter().find(|(_, nature)| *nature == kind.nature);
        table.raw_set("nature", nature.map(|(name, _)| *name))?;
        table.raw_set("swims", kind.swims)?;
        table.raw_set("least", kind.group.0)?;
        table.raw_set("most", kind.group.1)?;
        let home = lua.create_table()?;
        for &biome in kind.home {
            home.raw_set(biome_name(biome), true)?;
        }
        table.raw_set("home", home)?;
        all.raw_push(table)?;
    }
    Ok(all)
}

fn rules(script: &Script) -> Result<AppearingRules, ScriptError> {
    let wrong = |function: &str, error: mlua::Error| script.error(&format!("{function}: {error}"));
    let given: Table = script.call("rules", ())?;
    let rule = |key: &str, most: u32| {
        // Left out, it is 0, which none of them can be.
        match whole_number(&given, key, key, 0, (1, most)) {
            Ok(0) => Err(wrong("rules", bad(format!("{key} is missing")))),
            Ok(number) => Ok(number),
            Err(error) => Err(wrong("rules", error)),
        }
    };
    let mut hostile = [(0, 0); 4];
    for (difficulty, hostile) in Difficulty::ALL.into_iter().zip(&mut hostile) {
        let function = "hostile_most";
        let (most, one_in): (Option<f64>, Option<f64>) =
            script.call(function, difficulty_name(difficulty))?;
        let most: u32 = whole(most).map_err(|error| wrong(function, error))?;
        let one_in: u32 = match one_in {
            None if most == 0 => 1,
            one_in => whole(one_in).map_err(|error| wrong(function, error))?,
        };
        if most > MOST_AROUND || one_in == 0 {
            return Err(script.error("hostile_most gave no chance, or too many creatures"));
        }
        *hostile = (most, one_in);
    }
    let mut carries = [false; 4];
    for (full, see_through) in [(false, false), (true, false), (false, true), (true, true)] {
        let answer: Value = script.call("carries_hostile", (full, see_through))?;
        carries[AppearingRules::ground(full, see_through)] = answer
            .as_boolean()
            .ok_or_else(|| script.error("carries_hostile gave neither true nor false"))?;
    }
    Ok(AppearingRules {
        new_group_every: rule("new_group_every", MOST_TICKS)?,
        new_group_tries: rule("new_group_tries", MOST_TICKS)?,
        hostile_tries: rule("hostile_tries", MOST_TICKS)?,
        // At most 1000, so it is exact.
        hostile_around: rule("hostile_around", MOST_DISTANCE)? as f32,
        hostile,
        carries,
    })
}

fn nothing() -> Values {
    (None, None, None)
}

fn number(number: impl Into<f64>) -> Option<Value> {
    Some(Value::Number(number.into()))
}

fn one(value: impl Into<f64>) -> Values {
    (number(value), None, None)
}

fn text(lua: &Lua, text: &str) -> mlua::Result<Values> {
    Ok((Some(Value::String(lua.create_string(text)?)), None, None))
}

fn given(number: Option<f64>) -> mlua::Result<f64> {
    number.ok_or_else(|| mlua::Error::runtime("a number is missing"))
}

/// A whole number the script gave, not below 0.
fn whole(number: Option<f64>) -> mlua::Result<u32> {
    let number = given(number)?;
    let is_whole = number.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&number);
    is_whole
        .then_some(number as u32)
        .ok_or_else(|| mlua::Error::runtime("it takes a whole number, not below 0"))
}

/// The place in a list that the script gave: there lists begin at 1.
fn at(number: Option<f64>) -> mlua::Result<usize> {
    (whole(number)? as usize)
        .checked_sub(1)
        .ok_or_else(|| mlua::Error::runtime("lists begin at 1"))
}

/// One of the three numbers of a block, which are far from the bounds of `i32`.
fn level(number: Option<f64>) -> mlua::Result<i32> {
    const FARTHEST: f64 = (1 << 30) as f64;
    let number = given(number)?;
    let is_level = number.fract() == 0.0 && number.abs() <= FARTHEST;
    is_level
        .then_some(number as i32)
        .ok_or_else(|| mlua::Error::runtime("a block is at whole numbers"))
}

fn block(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> mlua::Result<IVec3> {
    Ok(IVec3::new(level(x)?, level(y)?, level(z)?))
}

#[cfg(test)]
impl AppearingScript {
    /// The script `source`, for a test.
    pub(crate) fn test(source: &str) -> Self {
        Self::of("test", source)
    }

    /// The script of the base game with `more` at its end, which can use all of it.
    pub(crate) fn with(more: &str) -> Self {
        let (name, source) = BuiltIn::APPEARING_SCRIPT;
        Self::of(name, &format!("{source}\n{more}"))
    }

    /// Asks `function` of the script, which is told of `land` and `told`.
    pub(crate) fn ask_for(
        &mut self,
        function: &str,
        land: &mut dyn Land,
        told: impl IntoLuaMulti,
    ) -> Result<Option<Value>, ScriptError> {
        self.ask(function, land, told)
    }

    /// Whether it says that a place is dark enough for a hostile creature.
    pub(crate) fn is_dark(&mut self, level: u8, from_blocks: u8) -> bool {
        let dark = (self.script).ask(|script| script.call("is_dark", (level, from_blocks)));
        assert!(matches!(dark, Ok(Some(_))), "{dark:?}");
        dark == Ok(Some(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripting::Stop;

    /// Land in which one player stands at x = 0, and every place found is at the x asked for.
    #[derive(Default)]
    struct Line {
        found: Vec<i32>,
        drawn: u32,
    }

    impl Land for Line {
        fn whole(&mut self, _least: u32, most: u32) -> u32 {
            self.drawn += 1;
            most
        }
        fn chunk(&mut self) -> Option<IVec2> {
            Some(IVec2::new(2, -3))
        }
        fn biome(&self, column: IVec2) -> Biome {
            if column.x < 0 {
                Biome::Ocean
            } else {
                Biome::ConiferForest
            }
        }
        fn highest(&self, _column: IVec2, below: Option<i32>) -> Option<Highest<'_>> {
            let (y, id, what) = match below {
                None => (9, "test:leaves", What::Leaves),
                Some(9) => (7, "test:plant", What::Plant),
                Some(7) => (6, "test:ground", What::Other),
                _ => return None,
            };
            Some(Highest { y, id, what })
        }
        fn water(&self, from: IVec3) -> u32 {
            from.y.unsigned_abs()
        }
        fn floor(&mut self, column: IVec2) -> Option<i32> {
            (column.x > 0).then_some(column.y)
        }
        fn players(&self) -> usize {
            1
        }
        fn count(&self, player: usize, nature: Nature, within: f32) -> Option<usize> {
            (player == 0).then_some(nature as usize * 100 + within as usize)
        }
        fn room(&mut self, _: &'static CreatureKind, _: bool, at: IVec3) -> Option<usize> {
            self.found.push(at.x);
            Some(self.found.len() - 1)
        }
        fn apart(&self, player: usize, place: usize) -> Option<f64> {
            let place = self.found.get(place).filter(|_| player == 0)?;
            Some(f64::from(place.abs()))
        }
        fn light(&self, place: usize) -> Option<LightThere> {
            self.found.get(place).map(|_| LightThere {
                level: 6,
                from_blocks: 4,
            })
        }
        fn appears(&mut self, place: usize) -> Option<bool> {
            let at = *self.found.get(place)?;
            Some(at != 50)
        }
    }

    /// What `hostile` of a script gives that is made of `body`, in [`Line`].
    fn hostile(body: &str) -> (Result<Option<bool>, ScriptError>, Line) {
        let source = format!("function hostile(land, player, most) {body} end");
        let mut line = Line::default();
        let given = AppearingScript::test(&source).hostile(&mut line, 0, 7);
        (given, line)
    }

    #[test]
    fn the_script_learns_of_the_land_what_the_game_finds_out() {
        // TOOLS.md, Scripting, Behaviour scripts: what `land` tells.
        for told in [
            "player == 1 and most == 7",
            "land:whole(2, 5) == 5",
            "land:pick(3) == 3 and land:pick(0) == nil",
            // The lowest corner of the chunk.
            "select(2, land:chunk()) == -48 and land:chunk() == 32",
            "land:biome(1, 0) == 'conifer_forest' and land:biome(-1, 0) == 'ocean'",
            "table.concat({ land:highest(0, 0) }, ' ') == '9 test:leaves leaves'",
            "table.concat({ land:highest(0, 0, 9) }, ' ') == '7 test:plant plant'",
            "table.concat({ land:highest(0, 0, 7) }, ' ') == '6 test:ground other'",
            "land:highest(0, 0, 6) == nil",
            "land:water(0, 12, 0) == 12",
            "land:floor(3, 70) == 70 and land:floor(-3, 70) == nil",
            "land:players() == 1",
            // The number of the nature in `Line`, and the distance.
            "land:count(1, 'hostile', 28) == 228 and land:count(1, 'friendly', 5) == 5",
            "land:apart(1, land:room(land.kinds[1], false, 30, 64, 0)) == 30",
            "table.concat({ land:light(land:room(land.kinds[1], false, 30, 64, 0)) }, ' ') == '6 4'",
            "land:appears(land:room(land.kinds[1], true, 30, 64, 0)) == true",
            "land:appears(land:room(land.kinds[1], true, 50, 64, 0)) == false",
        ] {
            let (given, _) = hostile(&format!("return {told}"));
            assert_eq!(given, Ok(Some(true)), "{told}");
        }
    }

    #[test]
    fn the_script_knows_every_kind_and_cannot_change_it() {
        let same = |kind: &CreatureKind| {
            let nature = NATURES.iter().find(|(_, nature)| *nature == kind.nature);
            let (nature, homes) = (nature.map_or("", |it| it.0), kind.home.len());
            let homes_too: String = (kind.home.iter())
                .map(|&biome| format!(" and kind.home.{}", biome_name(biome)))
                .collect();
            format!(
                "for _, kind in land.kinds do
                     if kind.id == '{}' then
                         local homes = 0
                         for _ in kind.home do homes += 1 end
                         return kind.nature == '{nature}' and kind.swims == {} and homes == {homes}
                             and kind.least == {} and kind.most == {}{homes_too}
                     end
                 end
                 return false",
                kind.id, kind.swims, kind.group.0, kind.group.1
            )
        };
        assert!(!all().is_empty());
        for kind in all() {
            assert_eq!(hostile(&same(kind)).0, Ok(Some(true)), "{}", kind.id);
        }
        for change in [
            "land.kinds[1].least = 9",
            "land.kinds[1].home.moon = true",
            "land.x = 1",
        ] {
            assert!(
                hostile(&format!("{change} return true")).0.is_err(),
                "{change}"
            );
        }
    }

    #[test]
    fn a_draw_from_nothing_is_a_draw_too() {
        // So that a player without a place to go does not change what others get.
        assert_eq!(hostile("land:pick(0) return true").1.drawn, 1);
    }

    #[test]
    fn a_script_that_asks_or_gives_what_makes_no_sense_is_stopped_and_reported_once() {
        // AGENTS.md rules 28 and 35. The light near a player: they may hold a torch
        // (specification/PLAYER.md, Light in hand).
        let room = "land:room(land.kinds[1], false, 15, 64, 0)";
        for (body, stop) in [
            ("", Stop::Error),
            ("return 1", Stop::Error),
            ("error('no')", Stop::Error),
            ("while true do end", Stop::OutOfTime),
            ("while true do land:floor(0, 0) end", Stop::OutOfTime),
            ("return land:whole(3, 2) == 3", Stop::Error),
            ("return land:whole(-1, 2) == 3", Stop::Error),
            ("return land:pick(0.5) == 1", Stop::Error),
            ("return land:pick(0 / 0) == 1", Stop::Error),
            ("return land:biome(0.5, 0) == ''", Stop::Error),
            ("return land:biome(1e300, 0) == ''", Stop::Error),
            ("return land:highest() == 1", Stop::Error),
            ("return land:count(2, 'hostile', 5) == 1", Stop::Error),
            ("return land:count(1, 'grumpy', 5) == 1", Stop::Error),
            ("return land:room({}, false, 0, 0, 0) == 1", Stop::Error),
            (
                "return land:room({ number = 1000 }, false, 0, 0, 0) == 1",
                Stop::Error,
            ),
            ("return land:apart(1, 1) == 1", Stop::Error),
            ("return land:appears(1)", Stop::Error),
            (&format!("return land:light({room}) == 1"), Stop::Error),
        ] {
            let source = format!("function hostile(land) {body} end");
            let mut script = AppearingScript::test(&source);
            let mut ask = || script.hostile(&mut Line::default(), 0, 7);
            assert_eq!(ask().map_err(|error| error.stop), Err(stop), "{body}");
            assert_eq!(ask(), Ok(None), "{body}: only once");
        }
    }

    #[test]
    fn numbers_that_make_no_sense_stop_the_script() {
        // AGENTS.md rules 28, 35 and 62.
        const RULES: &str = "new_group_every = 9, new_group_tries = 8, hostile_tries = 7, \
                             hostile_around = 6";
        let ask = |rules: &str, most: &str, carries: &str| {
            AppearingScript::test(&format!(
                "function rules() return {{ {rules} }} end
                 function hostile_most(difficulty) return {most} end
                 function carries_hostile(full, see_through) return {carries} end"
            ))
            .rules()
        };
        let good = "if difficulty == 'peaceful' then 0 else #difficulty, 5";
        let rules = ask(RULES, good, "full and not see_through").ok().flatten();
        assert!(rules.is_some());
        let Some(rules) = rules else { return };
        assert_eq!((rules.new_group_every, rules.new_group_tries), (9, 8));
        assert_eq!((rules.hostile_tries, rules.hostile_around), (7, 6.0));
        assert_eq!(rules.hostile(Difficulty::Peaceful).0, 0);
        assert_eq!(rules.hostile(Difficulty::Medium), (6, 5));
        assert!(rules.carries(true, false) && !rules.carries(true, true));
        assert!(!rules.carries(false, false));
        for (part, wrong) in [
            ("new_group_every = 9", "new_group_every = 0"),
            // Left out: something else in its place keeps the script free of other errors.
            ("new_group_tries = 8", "other = 8"),
            ("hostile_tries = 7", "hostile_tries = 0.5"),
            ("hostile_around = 6", "hostile_around = 1 / 0"),
        ] {
            assert!(
                ask(&RULES.replace(part, wrong), good, "true").is_err(),
                "{wrong}"
            );
        }
        for most in ["", "5", "-1, 5", "5, 0", "1e9, 5", "5, 0.5"] {
            assert!(ask(RULES, most, "true").is_err(), "{most:?}");
        }
        assert!(ask(RULES, good, "1").is_err());
    }
}

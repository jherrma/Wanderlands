//! How water and lava spread and meet, from the script `data/scripts/core/fluids.lua` (`AGENTS.md`
//! rule 62). It is asked once for every case that can come up, when the content is loaded, so that
//! no script is called while fluids spread, however large a flood is, and the answers are part of
//! the content (`crate::fluids`).

use bevy::platform::collections::HashMap;
use mlua::Value;

use super::content::{bad, number_of, valid_block_id};
use super::place_defs::Place;
use super::{Script, ScriptError, ScriptMemory};
use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::blocks::kinds::air::AIR_ID;
use crate::fluids::is_fluid;
use crate::fluids::water::{FALLING, STILL};

/// The longest pace of a fluid, in ticks.
const MOST_TICKS: u32 = 1_000_000;

/// The highest level of fluid that flows to the side.
const LAST_FLOWING: u8 = FALLING - 1;

/// How many levels there are.
const LEVELS: usize = FALLING as usize + 1;

/// How many places beside a place there are, and none of them.
const COUNTS: usize = 5;

/// What happens when a fluid comes to the place of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Enters {
    /// The block stops it.
    #[default]
    Stop,
    /// It takes the place, and the block gives nothing.
    Take,
    /// It takes the place, and the block gives what the hand gets of it.
    Sweep,
}

/// Where a fluid goes from its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Goes {
    #[default]
    Nowhere,
    /// Into the place below it.
    Down,
    /// Into the places beside it.
    Sides,
}

/// What is in the place below a fluid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Below {
    /// Nothing that stops the fluid.
    Open,
    /// A block that stops it.
    Blocked,
    /// The same fluid, still.
    Still,
    /// The same fluid, flowing to the side.
    Flowing,
    /// The same fluid, falling straight down.
    Falling,
    /// The other fluid.
    Other,
    /// No place of the world.
    Outside,
}

impl Below {
    /// Every one, in the order of their numbers, with its name in the script.
    const ALL: [(Below, &'static str); 7] = [
        (Below::Open, "open"),
        (Below::Blocked, "blocked"),
        (Below::Still, "still"),
        (Below::Flowing, "flowing"),
        (Below::Falling, "falling"),
        (Below::Other, "other"),
        (Below::Outside, "outside"),
    ];
}

/// What flows into each kind of block.
#[derive(Debug, Clone, Default, PartialEq)]
struct Ways {
    kinds: HashMap<&'static str, Enters>,
    /// Air, which is asked for most.
    air: Enters,
    /// A block no script defines.
    unknown: Enters,
}

/// How one fluid spreads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FluidRules {
    /// The id of its block.
    pub id: &'static str,
    /// The ticks it takes from one block to the next; 0 while no script said it.
    pub pace: u32,
    ways: Ways,
    goes: [Goes; Below::ALL.len()],
    /// The level one block to the side of each level.
    beside: [Option<u8>; LEVELS],
    /// The level flowing fluid of each level has from then on, by [`fed_case`].
    fed: [[Option<u8>; LEVELS]; LEVELS],
    /// Whether it turns still, by the number of still places beside it and what is below it.
    still: [[bool; Below::ALL.len()]; COUNTS],
    /// Whether it turns still in any case.
    ever_still: bool,
}

/// Where in [`FluidRules::fed`] the case is that a fluid has its own kind `above` it, or else is
/// given the level `beside` by the fluid beside it.
fn fed_case(above: bool, beside: Option<u8>) -> usize {
    usize::from(if above { FALLING } else { beside.unwrap_or(0) })
}

/// Where in the lists by level `level` is. A level higher than there are counts as flowing fluid
/// that goes no farther.
fn at_level(level: u8) -> usize {
    usize::from(if level > FALLING { LAST_FLOWING } else { level })
}

impl FluidRules {
    /// What happens when the fluid comes to the place of the block with the full id `id`, or of air
    /// for `None`.
    pub fn enters(&self, id: Option<&str>) -> Enters {
        let ways = &self.ways;
        id.map_or(ways.air, |id| {
            ways.kinds.get(id).copied().unwrap_or(ways.unknown)
        })
    }

    /// Where the fluid goes with `below` in the place below it.
    pub fn goes(&self, below: Below) -> Goes {
        self.goes.get(below as usize).copied().unwrap_or_default()
    }

    /// The level of the fluid one block to the side of fluid of the level `level`, if it comes that
    /// far.
    pub fn level_beside(&self, level: u8) -> Option<u8> {
        self.beside.get(at_level(level)).copied().flatten()
    }

    /// The level that flowing fluid of the level `level` has from now on, with its own kind
    /// `above` it or else given the level `beside` by the fluid beside it. `None` where it dries up.
    pub fn level_fed(&self, level: u8, above: bool, beside: Option<u8>) -> Option<u8> {
        let cases = self.fed.get(at_level(level))?;
        cases.get(fed_case(above, beside)).copied().flatten()
    }

    /// Whether flowing fluid can turn into still fluid at all.
    pub fn ever_turns_still(&self) -> bool {
        self.ever_still
    }

    /// Whether flowing fluid with `still_beside` still places of its kind beside it, and `below` in
    /// the place below it, turns into still fluid.
    pub fn turns_still(&self, still_beside: usize, below: Below) -> bool {
        let cases = self.still.get(still_beside);
        cases.and_then(|cases| cases.get(below as usize)) == Some(&true)
    }

    /// The rules of the fluid the script calls `name`, whose block is `id`, without its ways.
    fn ask(script: &Script, name: &str, id: &'static str) -> Result<FluidRules, ScriptError> {
        let mut rules = FluidRules {
            id,
            pace: ask(script, "pace", name, |pace| {
                whole(pace, (1, MOST_TICKS)).and_then(|pace| pace.ok_or_else(|| bad("no pace")))
            })?,
            ..FluidRules::default()
        };
        for (to, (_, below)) in rules.goes.iter_mut().zip(Below::ALL) {
            *to = ask(script, "goes", (name, below), |goes| {
                Ok(match text(&goes)?.as_str() {
                    "nowhere" => Goes::Nowhere,
                    "down" => Goes::Down,
                    "sides" => Goes::Sides,
                    other => return Err(bad(format!("`{other}` is nowhere to go"))),
                })
            })?;
        }
        let flowing = (1, u32::from(LAST_FLOWING));
        for (level, beside) in (STILL..).zip(&mut rules.beside) {
            *beside = ask(script, "level_beside", (name, level), |given| {
                level_in(given, flowing)
            })?;
        }
        let any = (u32::from(STILL), u32::from(FALLING));
        for (level, cases) in (STILL..).zip(&mut rules.fed).skip(1) {
            for beside in std::iter::once(None).chain((1..=LAST_FLOWING).map(Some)) {
                let told = (name, level, false, beside);
                cases[fed_case(false, beside)] =
                    ask(script, "level_fed", told, |given| level_in(given, any))?;
            }
            let told = (name, level, true, None::<u8>);
            cases[fed_case(true, None)] =
                ask(script, "level_fed", told, |given| level_in(given, any))?;
        }
        for (count, cases) in rules.still.iter_mut().enumerate() {
            for (turns, (_, below)) in cases.iter_mut().zip(Below::ALL) {
                *turns = ask(script, "turns_still", (name, count, below), |turns| {
                    turns
                        .as_boolean()
                        .ok_or_else(|| bad("it must be true or false"))
                })?;
            }
        }
        rules.ever_still = rules.still.iter().flatten().any(|&turns| turns);
        Ok(rules)
    }
}

/// How the fluids spread and what comes of it when they meet. By default, as when the script fails,
/// no script said it: they rest.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fluids {
    pub water: FluidRules,
    /// Lava in the surface world.
    pub lava: FluidRules,
    /// Lava in the hot underworld, which is not in the game yet.
    pub hot_lava: FluidRules,
    /// What lava becomes next to water, by [`lava_case`].
    lava_becomes: [Option<&'static str>; 8],
    /// What water becomes under flowing lava, and under still lava.
    water_becomes: [Option<&'static str>; 2],
}

/// Where in [`Fluids::lava_becomes`] a case is.
fn lava_case(still: bool, beside: bool, above: bool) -> usize {
    usize::from(still) | usize::from(beside) << 1 | usize::from(above) << 2
}

impl Fluids {
    /// Asks the script `source` of the name `name` for what it was not asked before, within the
    /// script memory `memory`: at first for all of it, later only about those of `blocks` that are
    /// new. Where it fails, nothing changes.
    pub fn ask<'a>(
        &mut self,
        memory: &ScriptMemory,
        (name, source): (&str, &str),
        blocks: impl IntoIterator<Item = (&'static str, &'a Place)>,
    ) -> Result<(), ScriptError> {
        let known = &self.water.ways.kinds;
        let blocks = blocks.into_iter();
        let new: Vec<_> = blocks.filter(|(id, _)| !known.contains_key(id)).collect();
        if self.is_known() && new.is_empty() {
            return Ok(());
        }
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let mut asked = self.clone();
        if !self.is_known() {
            asked.water = FluidRules::ask(&script, "water", WATER_ID)?;
            asked.lava = FluidRules::ask(&script, "lava", LAVA_ID)?;
            asked.hot_lava = FluidRules::ask(&script, "hot_lava", LAVA_ID)?;
            for still in [false, true] {
                for (beside, above) in [(true, false), (false, true), (true, true)] {
                    asked.lava_becomes[lava_case(still, beside, above)] =
                        ask(&script, "lava_becomes", (still, beside, above), block)?;
                }
                asked.water_becomes[usize::from(still)] =
                    ask(&script, "water_under_lava_becomes", still, block)?;
            }
        }
        for (name, rules) in [
            ("water", &mut asked.water),
            ("lava", &mut asked.lava),
            ("hot_lava", &mut asked.hot_lava),
        ] {
            let ways = &mut rules.ways;
            for &(id, place) in &new {
                // A fluid never comes to the place of a fluid as to that of a block.
                let enters = if is_fluid(id) {
                    Enters::Stop
                } else {
                    enters(&script, name, Some(id), place)?
                };
                ways.kinds.insert(id, enters);
            }
            if !self.is_known() {
                ways.unknown = enters(&script, name, None, &Place::UNKNOWN)?;
            }
            ways.air = ways.kinds.get(AIR_ID).copied().unwrap_or(ways.unknown);
        }
        *self = asked;
        Ok(())
    }

    /// Whether a script said how the fluids spread.
    pub fn is_known(&self) -> bool {
        self.water.pace > 0
    }

    /// The block that lava becomes, `still` or not, with water `beside` it or `above` it. `None`
    /// where it stays lava.
    pub fn lava_becomes(&self, still: bool, beside: bool, above: bool) -> Option<&'static str> {
        let case = self.lava_becomes.get(lava_case(still, beside, above));
        case.copied().flatten()
    }

    /// The block that water becomes under lava that moves, which is `still` or not. `None` where it
    /// stays water.
    pub fn water_under_lava_becomes(&self, still: bool) -> Option<&'static str> {
        self.water_becomes[usize::from(still)]
    }
}

/// What `function` of the script answers to `args`, read by `read`.
fn ask<R>(
    script: &Script,
    function: &str,
    args: impl mlua::IntoLuaMulti,
    read: impl FnOnce(Value) -> mlua::Result<R>,
) -> Result<R, ScriptError> {
    let given: Value = script.call(function, args)?;
    read(given).map_err(|error| script.error(&format!("{function}: {error}")))
}

fn enters(
    script: &Script,
    fluid: &str,
    id: Option<&str>,
    place: &Place,
) -> Result<Enters, ScriptError> {
    let told = script.state.create_table().and_then(|told| {
        told.raw_set("id", id)?;
        told.raw_set("replaceable", place.replaceable)?;
        told.raw_set("swept_away", place.swept_away)?;
        Ok(told)
    });
    let told = told.map_err(|error| script.error(&error.to_string()))?;
    ask(script, "enters", (fluid, told), |given| {
        Ok(match text(&given)?.as_str() {
            "stop" => Enters::Stop,
            "take" => Enters::Take,
            "sweep" => Enters::Sweep,
            other => return Err(bad(format!("`{other}` is no way into a place"))),
        })
    })
}

fn text(given: &Value) -> mlua::Result<String> {
    match given {
        Value::String(text) => Ok(text.to_str()?.to_owned()),
        _ => Err(bad("it must be text")),
    }
}

/// The whole number from `least` to `most` that `given` is; `None` for nil.
fn whole(given: Value, (least, most): (u32, u32)) -> mlua::Result<Option<u32>> {
    if given.is_nil() {
        return Ok(None);
    }
    let number = number_of(given, "it")?;
    if number.fract() != 0.0 || !(f64::from(least)..=f64::from(most)).contains(&number) {
        return Err(bad(format!(
            "it must be a whole number from {least} to {most}"
        )));
    }
    Ok(Some(number as u32))
}

fn level_in(given: Value, bounds: (u32, u32)) -> mlua::Result<Option<u8>> {
    // At most the falling level, so it fits.
    Ok(whole(given, bounds)?.map(|level| level as u8))
}

/// The block that `given` names; `None` for nil. A fluid is none: it would have no level.
fn block(given: Value) -> mlua::Result<Option<&'static str>> {
    if given.is_nil() {
        return Ok(None);
    }
    valid_block_id(&text(&given)?, "the block").map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::built_in::BuiltIn;

    const FLUIDS: &str = BuiltIn::FLUIDS_SCRIPT.1;

    /// What the base game's script says with `part` of it replaced by `other`.
    fn ask_with(part: &str, other: &str) -> Result<Fluids, ScriptError> {
        assert!(FLUIDS.contains(part), "the script says `{part}`");
        let mut fluids = Fluids::default();
        let source = FLUIDS.replacen(part, other, 1);
        let blocks = [(AIR_ID, &Place::UNKNOWN)];
        let asked = fluids.ask(ScriptMemory::game(), ("test", &source), blocks);
        assert_eq!(asked.is_ok(), fluids != Fluids::default(), "all or nothing");
        asked.map(|()| fluids)
    }

    #[test]
    fn the_fluids_follow_what_the_script_says() {
        // AGENTS.md rule 62. Each change is one a script may make.
        let base = ask_with("", "").unwrap_or_default();
        let slow = ask_with("pace = 5", "pace = 9").unwrap_or_default();
        assert_eq!((slow.water.pace, slow.lava.pace), (9, base.lava.pace));
        let near = ask_with("reach = 7", "reach = 4").unwrap_or_default();
        assert_eq!(near.water.level_beside(3), Some(4));
        assert_eq!(near.water.level_beside(4), None);
        let renewed = ask_with("fluid == \"water\" and still", "still").unwrap_or_default();
        assert!(renewed.lava.turns_still(2, Below::Blocked));
        assert!(!base.lava.ever_turns_still());
        let part = "if still then\n    return \"wanderlands:block:obsidian\"";
        let other = "if above then\n    return \"wanderlands:block:sand\"";
        let made = ask_with(part, other).unwrap_or_default();
        let sand = Some("wanderlands:block:sand");
        assert_eq!(made.lava_becomes(false, false, true), sand);
        assert_eq!(made.lava_becomes(true, false, true), sand);
        assert_ne!(made.lava_becomes(true, true, false), sand);
    }

    #[test]
    fn answers_that_make_no_sense_are_an_error() {
        // AGENTS.md rules 28 and 35. A level of flowing fluid is 1 to 7
        // (game-mechanics/FLUIDS.md, Water); a block has an id of a block
        // (game-mechanics/BLOCKS.md, Ids).
        assert!(ask_with("", "").is_ok(), "nothing else is wrong with it");
        let pace = "return SPREADS[fluid].pace";
        let beside = "return beside\n  end";
        let obsidian = "\"wanderlands:block:obsidian\"";
        for (part, other) in [
            (pace, "return nil"),
            (pace, "return 0"),
            (pace, "return -5"),
            (pace, "return 0.5"),
            (pace, "return 0 / 0"),
            (pace, "return 1e18"),
            (pace, "while true do end"),
            ("return \"down\"", "return \"up\""),
            ("return \"down\"", "return nil"),
            (beside, "return 8 end"),
            (beside, "return 0 end"),
            (beside, "return 'far' end"),
            ("return FALLING\n", "return 9\n"),
            ("return FALLING\n", "return -1\n"),
            ("return fluid == \"water\" and", "return still_beside or"),
            ("and \"sweep\" or \"stop\"", ""),
            ("and \"take\" or \"stop\"", "and 'burn' or 'burn'"),
            (obsidian, "true"),
            (obsidian, "'obsidian'"),
            (obsidian, "'wanderlands:fluid:water'"),
            ("function goes", "function went"),
        ] {
            assert!(ask_with(part, other).is_err(), "{other} for {part}");
        }
    }
}

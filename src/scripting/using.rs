//! The script of using things, `data/scripts/core/using.lua` (`AGENTS.md` rule 62): what a click on
//! a block does besides placing one, and what treading on a block does. The game asks it about one
//! player at a time, tells it what it needs to know, and carries out what it wishes
//! (`crate::player::placing`, `crate::player::item_use`, `crate::player::treading`).

use std::cell::Cell;

use mlua::{Lua, Table, Value};

use super::ScriptError;
use super::behaviour::Behaviour;
use super::content::{active, bad, optional_bool};
use super::defs::optional_table;
use crate::assets::built_in::BuiltIn;
use crate::blocks::drops::NumberState;
use crate::blocks::state::BlockStates;
use crate::items::tools::ToolClass;
use crate::worldgen::seed::SplitMix64;

/// What using a block itself does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockUse {
    OpenWorkbench,
    OpenFurnace,
    OpenChest,
    TurnDoor,
    SetSpawnPoint,
}

impl BlockUse {
    /// The use a script names `name`.
    fn named(name: &str) -> Option<BlockUse> {
        Some(match name {
            "open_workbench" => BlockUse::OpenWorkbench,
            "open_furnace" => BlockUse::OpenFurnace,
            "open_chest" => BlockUse::OpenChest,
            "turn_door" => BlockUse::TurnDoor,
            "set_spawn_point" => BlockUse::SetSpawnPoint,
            _ => return None,
        })
    }
}

/// What is at a place, as the script is told.
#[derive(Debug, Clone, Default)]
pub struct Found<'a> {
    /// The full id of the block there; `None` for none.
    pub id: Option<&'a str>,
    /// Whether it is a still fluid.
    pub still: bool,
    pub states: BlockStates,
}

/// A use of an item on a block, as the script is told.
pub struct Used<'a> {
    /// The full id of the item.
    pub item: &'a str,
    /// Which class of tool it is, if it is one.
    pub tool: Option<ToolClass>,
    /// The full id of the block it is placed as.
    pub places: Option<&'a str>,
    /// Whether the player who uses it is in creative mode.
    pub creative: bool,
    /// The block it is used on.
    pub block: Found<'a>,
    pub above: Found<'a>,
    /// The place beside the block on the side the player looks at, if there is one.
    pub beside: Option<Found<'a>>,
    /// The light level above the block, which takes long to find out.
    pub light_above: &'a dyn Fn() -> u8,
    /// Whether a block can stand on the one the item is used on.
    pub carries: &'a dyn Fn(&str) -> bool,
    /// The random bits of this use.
    pub roll: u64,
}

/// A place at the block an item is used on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Here,
    Above,
    Beside,
}

/// What is to happen to the world.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Change {
    #[default]
    Nothing,
    /// A block is put somewhere, in place of what is there.
    Put {
        at: Spot,
        block: String,
        states: BlockStates,
        /// Whether it is not heard.
        silent: bool,
    },
    /// The block the item is used on gets these states.
    Set(BlockStates),
    /// That block is taken away.
    Take,
    /// That block, a sapling, grows into a tree.
    Grow,
}

/// What the script wishes to happen when an item is used on a block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UseWish {
    /// Where this cannot be done, nothing else happens either.
    pub change: Change,
    /// Whether one of the item is used up.
    pub use_up: bool,
    /// How many uses of the tool it costs.
    pub wear: u32,
    /// The full id of the item that one of the item in hand becomes.
    pub turns_into: Option<String>,
    /// The full id of an item the player gets besides.
    pub gives: Option<String>,
    /// Whether a button held on does not do it again.
    pub once: bool,
    /// Whether a button held on does not eat the item then.
    pub stops_eating: bool,
}

/// What treading on a block does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trod {
    /// The full id of the block it turns into; `None` where it stays as it is.
    pub turns_into: Option<String>,
    /// Whether the block above it breaks.
    pub breaks_above: bool,
}

/// The script of using things. Once it failed, no block is used, items do nothing but be placed or
/// start a fire, and nothing is trodden down.
pub struct UseScript(Behaviour);

impl Default for UseScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::USING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl UseScript {
    /// One of the source `source`, for tests.
    #[cfg(test)]
    pub(crate) fn of(source: &str) -> Self {
        Self(Behaviour::load("test", source))
    }

    /// What using the block with the full id `id` does; `Some(None)` for one that cannot be used.
    /// `None` once the script failed, whose error is given once.
    pub fn use_block(&mut self, id: &str) -> Result<Option<Option<BlockUse>>, ScriptError> {
        self.0.ask(|script| {
            let name: Option<String> = script.call("use_block", id)?;
            name.map(|name| {
                BlockUse::named(&name).ok_or_else(|| {
                    script.error(&format!("use_block gave `{name}`, which is no use"))
                })
            })
            .transpose()
        })
    }

    /// What using an item as `used` tells does; `Some(None)` where it does nothing special. `None`
    /// once the script failed, whose error is given once.
    pub fn use_item(&mut self, used: &Used) -> Result<Option<Option<UseWish>>, ScriptError> {
        self.0.ask(|script| {
            let roll = Cell::new(used.roll);
            let wish = script.state.scope(|scope| {
                let told = told(&script.state, used)?;
                let light = scope.create_function(|_, ()| Ok((used.light_above)()))?;
                told.raw_set("light_above", light)?;
                let carries =
                    scope.create_function(|_, block: String| Ok((used.carries)(&block)))?;
                told.raw_set("carries", carries)?;
                let random = scope.create_function(|_, below: u32| {
                    // Each call gives another number.
                    let draw = roll.replace(SplitMix64(roll.get()).next_u64());
                    draw.checked_rem(u64::from(below))
                        .ok_or_else(|| mlua::Error::runtime("random needs a number above 0"))
                })?;
                told.raw_set("random", random)?;
                Ok(script.call::<Option<Table>>("use_item", told))
            });
            let fail = |error: mlua::Error| script.error(&error.to_string());
            let wish = wish.map_err(fail)??;
            wish.map(|wish| parse_wish(&wish, used.block.id).map_err(fail))
                .transpose()
        })
    }

    /// What it does to the block with the full id `ground` that a player falls onto it or runs
    /// across it, with the block `above` on it. `None` once the script failed, whose error is
    /// given once.
    pub fn tread(
        &mut self,
        ground: &str,
        above: Option<&str>,
    ) -> Result<Option<Trod>, ScriptError> {
        self.0.ask(|script| {
            let (turns_into, breaks_above): (Option<String>, bool) =
                script.call("tread", (ground, above))?;
            if let Some(id) = turns_into.as_ref().filter(|id| !is_block(id)) {
                return Err(script.error(&format!("tread gave `{id}`, which is no block")));
            }
            Ok(Trod {
                turns_into,
                breaks_above,
            })
        })
    }
}

/// The table that tells the script of `used`, without its functions.
fn told(lua: &Lua, used: &Used) -> mlua::Result<Table> {
    let item = lua.create_table()?;
    item.raw_set("id", used.item)?;
    item.raw_set("tool", used.tool.map(ToolClass::name))?;
    item.raw_set("places", used.places)?;
    let told = lua.create_table()?;
    told.raw_set("item", item)?;
    told.raw_set("creative", used.creative)?;
    told.raw_set("block", place(lua, &used.block)?)?;
    told.raw_set("above", place(lua, &used.above)?)?;
    if let Some(beside) = &used.beside {
        told.raw_set("beside", place(lua, beside)?)?;
    }
    Ok(told)
}

fn place(lua: &Lua, found: &Found) -> mlua::Result<Table> {
    let states = lua.create_table()?;
    for state in number_states(found.id) {
        states.raw_set(state.name, state.of(&found.states))?;
    }
    let place = lua.create_table()?;
    place.raw_set("id", found.id)?;
    place.raw_set("still", found.still)?;
    place.raw_set("states", states)?;
    Ok(place)
}

/// The states of the block `id` that are numbers.
pub(super) fn number_states(id: Option<&str>) -> &'static [NumberState] {
    id.and_then(|id| active().block_data(id))
        .map_or(&[], |data| &data.states)
}

fn is_block(id: &str) -> bool {
    active().block_data(id).is_some()
}

/// What the script wishes in `wish` for an item used on the block with the full id `on`.
fn parse_wish(wish: &Table, on: Option<&str>) -> mlua::Result<UseWish> {
    let mut changes = Vec::new();
    if let Some(put) = optional_table(wish, "put", "a table")? {
        let block: String = put.raw_get("block")?;
        if !is_block(&block) {
            return Err(bad(format!("`{block}` is no block")));
        }
        let at: String = put.raw_get("at")?;
        changes.push(Change::Put {
            at: match at.as_str() {
                "here" => Spot::Here,
                "above" => Spot::Above,
                "beside" => Spot::Beside,
                _ => return Err(bad(format!("`{at}` is no place to put a block"))),
            },
            states: states_of(&block, optional_table(&put, "states", "a table of states")?)?,
            silent: flag(&put, "silent")?,
            block,
        });
    }
    if let Some(states) = optional_table(wish, "set", "a table of states")? {
        let on = on.ok_or_else(|| bad("there is no block to set the states of"))?;
        changes.push(Change::Set(states_of(on, Some(states))?));
    }
    if flag(wish, "take")? {
        changes.push(Change::Take);
    }
    if flag(wish, "grow")? {
        changes.push(Change::Grow);
    }
    if changes.len() > 1 {
        return Err(bad("a use does one of put, set, take and grow"));
    }
    Ok(UseWish {
        change: changes.pop().unwrap_or_default(),
        use_up: flag(wish, "use_up")?,
        wear: wish.raw_get::<Option<u32>>("wear")?.unwrap_or(0),
        turns_into: known_item(wish, "turns_into")?,
        gives: known_item(wish, "gives")?,
        once: flag(wish, "once")?,
        stops_eating: flag(wish, "stops_eating")?,
    })
}

fn flag(table: &Table, key: &str) -> mlua::Result<bool> {
    optional_bool(table, key, false)
}

fn known_item(wish: &Table, key: &str) -> mlua::Result<Option<String>> {
    let id: Option<String> = wish.raw_get(key)?;
    if let Some(id) = id.as_ref().filter(|id| active().item(id).is_none()) {
        return Err(bad(format!("{key} is `{id}`, which is no item")));
    }
    Ok(id)
}

/// The states `given` of the block `id`: numbers for those of its states that are numbers, text for
/// others.
pub(super) fn states_of(id: &str, given: Option<Table>) -> mlua::Result<BlockStates> {
    let mut states = BlockStates::new();
    let Some(given) = given else {
        return Ok(states);
    };
    let numbers = number_states(Some(id));
    for state in given.pairs::<String, Value>() {
        let (name, value) = state?;
        let of_numbers = numbers.iter().find(|state| state.name == name);
        let value = match (&value, of_numbers) {
            (Value::String(text), None) => text.to_str()?.to_owned(),
            _ => {
                let number = value.as_u32().filter(|number| {
                    of_numbers.is_some_and(|state| (state.least..=state.most).contains(number))
                });
                number
                    .ok_or_else(|| bad(format!("`{id}` has no state {name} of {value:?}")))?
                    .to_string()
            }
        };
        states
            .set(&name, &value)
            .map_err(|error| bad(error.to_string()))?;
    }
    Ok(states)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::blocks::breaking::{LAVA_ID, WATER_ID, drop_roll};
    use crate::blocks::kinds::crops::{Crop, DIRT_ID, TILLED_DIRT_ID, stage, stage_states};
    use crate::blocks::kinds::snow::{SNOW_ID, layer_states, layers};
    use crate::items::buckets::WOOD_BUCKET_ID;
    use crate::items::tools::{Material, Tool};

    const STONE: &str = "wanderlands:block:stone";
    const STICK: &str = "wanderlands:item:stick";

    fn block(id: &str, states: BlockStates) -> Found<'_> {
        Found {
            id: Some(id),
            still: false,
            states,
        }
    }

    /// A survival player's use of the item `item` on `block`, with nothing around it, in full light
    /// and where anything can stand.
    fn used<'a>(item: &'a str, block: Found<'a>) -> Used<'a> {
        Used {
            item,
            tool: None,
            places: None,
            creative: false,
            block,
            above: Found::default(),
            beside: Some(Found::default()),
            light_above: &|| 15,
            carries: &|_| true,
            roll: 0,
        }
    }

    /// What the base game's script wishes at `used`.
    fn wish(used: &Used) -> Option<UseWish> {
        let wish = UseScript::default().use_item(used);
        assert!(matches!(wish, Ok(Some(_))), "the script runs: {wish:?}");
        wish.ok().flatten().flatten()
    }

    #[test]
    fn a_workbench_a_furnace_a_chest_a_door_and_a_bed_are_used_and_no_other_block() {
        // specification/BLOCKS.md, Workbench, Furnace, Chest, Wooden door; specification/PLAYER.md,
        // Spawn point.
        let mut script = UseScript::default();
        for (name, used) in [
            ("workbench", Some(BlockUse::OpenWorkbench)),
            ("furnace", Some(BlockUse::OpenFurnace)),
            ("chest", Some(BlockUse::OpenChest)),
            ("wooden_door", Some(BlockUse::TurnDoor)),
            ("bed", Some(BlockUse::SetSpawnPoint)),
            ("dirt", None),
            ("planks", None),
            ("stone", None),
            ("cobblestone", None),
        ] {
            let id = format!("wanderlands:block:{name}");
            assert_eq!(script.use_block(&id), Ok(Some(used)), "{name}");
        }
    }

    #[test]
    fn a_hoe_of_any_material_tills_dirt_and_grass_blocks_only() {
        // specification/ITEMS.md, Hoe: alike in every material.
        let tills = |tool: Option<Tool>, ground: &str| {
            let item = tool.and_then(|tool| active().tool_id(tool));
            let on = block(ground, BlockStates::new());
            let wish = wish(&Used {
                tool: tool.map(|tool| tool.class),
                ..used(item.unwrap_or(STICK), on)
            });
            wish.is_some_and(|wish| {
                matches!(wish.change, Change::Put { at: Spot::Here, block, .. } if block == TILLED_DIRT_ID)
            })
        };
        let grass = "wanderlands:block:grass_block";
        for material in Material::ALL {
            let hoe = Some(Tool {
                class: ToolClass::Hoe,
                material,
            });
            assert!(tills(hoe, DIRT_ID), "{material:?}");
            assert!(tills(hoe, grass), "{material:?}");
            assert!(!tills(hoe, STONE), "{material:?}");
            assert!(!tills(hoe, TILLED_DIRT_ID), "{material:?}");
        }
        let shovel = Some(Tool {
            class: ToolClass::Shovel,
            material: Material::Iron,
        });
        assert!(!tills(shovel, DIRT_ID), "only the hoe tills");
        assert!(!tills(None, DIRT_ID), "another item does not till");
    }

    #[test]
    fn a_potato_a_carrot_and_wheat_seeds_grow_into_their_crops() {
        // specification/BLOCKS.md, Crops.
        let planted = |item: &str| {
            let wish = wish(&used(item, block(TILLED_DIRT_ID, BlockStates::new())))?;
            match wish.change {
                Change::Put { block, .. } => Crop::from_id(&block),
                _ => None,
            }
        };
        for crop in Crop::ALL {
            assert_eq!(planted(crop.planted_item()), Some(crop));
        }
        assert_eq!(
            planted("wanderlands:item:wheat"),
            None,
            "wheat is not planted"
        );
    }

    /// The stage of a crop at `before` after one bonemeal with the random bits `roll`.
    fn fertilised(before: u8, roll: u64) -> Option<u8> {
        let on = block(Crop::Wheat.id(), stage_states(before));
        let wish = wish(&Used {
            roll,
            ..used("wanderlands:item:bonemeal", on)
        })?;
        match wish.change {
            Change::Set(states) => Some(stage(&states)),
            _ => None,
        }
    }

    #[test]
    fn a_crop_moves_two_to_five_stages_on_and_never_past_grown() {
        // game-mechanics/CROPS.md, Crops.
        let after =
            |before: u8| -> BTreeSet<_> { (0..64).map(|roll| fertilised(before, roll)).collect() };
        assert_eq!(after(0), BTreeSet::from([2, 3, 4, 5].map(Some)));
        assert_eq!(after(3), BTreeSet::from([5, 6, 7].map(Some)));
        assert_eq!(after(6), BTreeSet::from([Some(7)]));
        assert_eq!(after(7), BTreeSet::from([None]), "a grown one stays");
    }

    #[test]
    fn bonemeal_used_again_on_one_place_does_not_always_do_the_same() {
        // The jump is random (game-mechanics/CROPS.md, Crops), also while the button is held and
        // uses come every fourth tick.
        let place = bevy::math::IVec3::new(3, 66, 0);
        let jumps: BTreeSet<_> = (0..64)
            .map(|use_| fertilised(0, drop_roll(place, use_ * 4)))
            .collect();
        assert_eq!(jumps, BTreeSet::from([2, 3, 4, 5].map(Some)));
    }

    #[test]
    fn placing_snow_on_snow_adds_a_layer_up_to_eight() {
        // game-mechanics/BLOCKS.md, Blocks: snow.
        let piled = |before: u8| {
            let wish = wish(&Used {
                places: Some(SNOW_ID),
                ..used(
                    "wanderlands:item:snow",
                    block(SNOW_ID, layer_states(before)),
                )
            })?;
            match wish.change {
                Change::Put { states, .. } => Some(layers(&states)),
                _ => None,
            }
        };
        for before in 1..8 {
            assert_eq!(piled(before), Some(before + 1));
        }
        assert_eq!(piled(8), None);
    }

    #[test]
    fn a_wood_bucket_takes_water_and_no_lava() {
        // specification/ITEMS.md, Containers.
        for (fluid, taken) in [(WATER_ID, true), (LAVA_ID, false)] {
            let on = Found {
                still: true,
                ..block(fluid, BlockStates::new())
            };
            let wish = wish(&used(WOOD_BUCKET_ID, on));
            let filled = wish.map(|wish| (wish.change == Change::Take, wish.turns_into.is_some()));
            assert_eq!(filled, Some((taken, taken)), "{fluid}");
        }
    }

    #[test]
    fn an_answer_that_makes_no_sense_stops_the_script() {
        // AGENTS.md rules 28 and 35.
        for answer in [
            "3",
            "{ take = 1 }",
            "{ take = true, grow = true }",
            "{ wear = -1 }",
            "{ gives = 'wanderlands:item:nothing' }",
            "{ turns_into = 5 }",
            "{ set = { growth_stage = 8 } }",
            "{ set = { layers = 1 } }",
            "{ set = { growth_stage = 0.5 } }",
            "{ put = { at = 'here' } }",
            "{ put = { at = 'here', block = 'wanderlands:block:nothing' } }",
            "{ put = { at = 'there', block = 'wanderlands:block:dirt' } }",
            "{ put = { block = 'wanderlands:block:dirt' } }",
            "{ wear = used.random(0) }",
        ] {
            let mut script = UseScript::of(&format!("function use_item(used) return {answer} end"));
            let used = used(STICK, block(Crop::Wheat.id(), stage_states(0)));
            assert!(script.use_item(&used).is_err(), "{answer}");
            assert_eq!(script.use_item(&used), Ok(None), "{answer}: only once");
        }
        let mut script = UseScript::of("function use_block() return 'eat_it' end");
        assert!(script.use_block(STONE).is_err());
        let mut script = UseScript::of("function tread() return 'nothing', false end");
        assert!(script.tread(STONE, None).is_err());
    }
}

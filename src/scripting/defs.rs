//! What a script says about an item, a tool material and a block, and how it is read
//! (`super::content`). The fields are explained where the base game's scripts use them, in
//! `data/scripts/core/items.lua` and `data/scripts/core/blocks.lua`.

use mlua::{Table, Value};

use super::breaking_defs::{Breaking, Felled, parse_breaking, parse_felled, parse_states};
use super::content::{
    bad, number_of, optional_bool, optional_string, required_string, texture_name, tool_class,
    tool_material, valid_id, whole_number,
};
use super::place_defs::{Place, parse_place};
use crate::blocks::drops::NumberState;
use crate::blocks::material::Material as SoundMaterial;
use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::blocks::tree_type::{TreeType, tree_of};
use crate::ids::{IdKind, intern, is_id_of};
use crate::items::tools::{Material, Tool, ToolClass};
use crate::light::BRIGHTEST;
use crate::player::hunger::MAX_HUNGER;

/// The longest time an item may burn and the most uses a tool may last.
const MOST_TICKS_OR_USES: u32 = 1_000_000;
/// The most health points a hit with an item may take.
const MOST_DAMAGE: f64 = 1000.0;
/// The most times faster than the hand a tool material may be.
const MOST_SPEED: u32 = 1000;
/// The longest name of an item.
const MAX_NAME: usize = 128;

/// A text of an item, such as its name: one for the item, or one for each tree type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text {
    Same(&'static str),
    /// In the order of [`TreeType::ALL`]; `None` for a tree type the script left out.
    ByTree([Option<&'static str>; TreeType::ALL.len()]),
}

impl Text {
    /// The text for an item in the states `states`. An item given no tree type is oak
    /// (`specification/BLOCKS.md`, Trees: Oak); one of a tree type the game does not know has none.
    pub fn of(self, states: &BlockStates) -> Option<&'static str> {
        match self {
            Text::Same(text) => Some(text),
            Text::ByTree(texts) => {
                let tree = tree_of(states)?;
                let (_, text) = TreeType::ALL
                    .into_iter()
                    .zip(texts)
                    .find(|(known, _)| *known == tree)?;
                text
            }
        }
    }
}

/// What eating an item does (`specification/FOOD-AND-HUNGER.md`; `game-mechanics/FOOD.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Food {
    /// The hunger points it fills the hunger bar by.
    pub hunger: u32,
    /// Whether eating it has a chance to poison the player.
    pub can_poison: bool,
}

/// An item a script defines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemDef {
    pub id: &'static str,
    /// What the player reads; `None` for the descriptor of its id in plain writing.
    pub name: Option<Text>,
    /// The logical name of the picture a slot shows; `None` for the look of its block.
    pub picture: Option<Text>,
    pub food: Option<Food>,
    /// How many ticks one of it burns as fuel, if it is fuel.
    pub fuel: Option<u32>,
    /// Which tool the item is, if it is one.
    pub tool: Option<Tool>,
    /// How many uses the tool lasts, where it is not those of its material.
    pub uses: Option<u32>,
    /// The health points a hit with it takes, where it is not those of its tool or of the hand.
    pub damage: Option<f32>,
    /// Whether items of this kind join into stacks; a kind that does not stack takes a slot for
    /// each item (`game-mechanics/MISC.md`, Stacking and inventory). No tool or sword stacks.
    pub stacks: bool,
    /// The item this one becomes when a recipe that says so uses it up, such as the empty bucket
    /// of a bucket of water (`specification/RECIPES.md`, Food).
    pub emptied: Option<&'static str>,
    /// Whether the reach stops at still water and lava while it is in hand, as with an empty
    /// bucket (`specification/FLUIDS.md`, Buckets).
    pub takes_fluid: bool,
    /// Whether items of this kind carry a tree type, as planks do.
    pub tree_type: bool,
}

/// What a tool material gives its tools.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolMaterialDef {
    pub material: Material,
    /// How many times faster than the hand a tool breaks the blocks of its class.
    pub speed: u32,
    /// How many uses a tool or sword lasts.
    pub uses: u32,
    /// The health points a hit takes, by the class of the tool.
    pub damage: Vec<(ToolClass, f32)>,
}

/// What every block kind says, whatever its shape and behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockData {
    pub id: &'static str,
    /// The material it sounds like; `None` for one that makes no sound.
    pub sound: Option<SoundMaterial>,
    /// The light level it always gives.
    pub light: u8,
    /// The light level it gives only while its state `lit` is yes.
    pub light_when_lit: u8,
    /// Whether the cackler's blast leaves it whole.
    pub survives_blast: bool,
    /// How well it burns; `None` for one that never does.
    pub flammable: Option<Flammable>,
    /// Its states that are numbers.
    pub states: Vec<NumberState>,
    /// How it is broken; `None` for one that never is.
    pub breaking: Option<Breaking>,
    /// How it comes down with those joined to it; `None` for one that does not.
    pub felled: Option<Felled>,
    /// What it stands on, what gives way to it and what passes through it.
    pub place: Place,
}

/// How well a block burns (`game-mechanics/FIRE.md`, the table of flammable blocks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flammable {
    /// How readily fire spreads to it.
    pub spread: u32,
    /// How fast it burns down.
    pub burn: u32,
}

pub(super) fn optional_table(table: &Table, key: &str, what: &str) -> mlua::Result<Option<Table>> {
    match table.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Table(table) => Ok(Some(table)),
        _ => Err(bad(format!("{key} must be {what}"))),
    }
}

/// The whole number `key` of `table` from 1 to `most`, if it is there.
pub(super) fn optional_count(table: &Table, key: &str, most: u32) -> mlua::Result<Option<u32>> {
    // 0 stands for a number that is left out, so one that is there may not be 0.
    let least = u32::from(table.contains_key(key)?);
    Ok(Some(whole_number(table, key, key, 0, (least, most))?).filter(|&count| count > 0))
}

fn damage_of(value: Value) -> mlua::Result<f32> {
    let points = number_of(value, "damage")?;
    if (0.0..=MOST_DAMAGE).contains(&points) {
        Ok(points as f32)
    } else {
        Err(bad(format!("damage must be from 0 to {MOST_DAMAGE}")))
    }
}

/// The text `key` of an item, read with `read`: one text or, for an item with a tree type, a
/// table with one for each tree type.
fn text(
    table: &Table,
    key: &str,
    tree_type: bool,
    read: impl Fn(String, &str) -> mlua::Result<&'static str>,
) -> mlua::Result<Option<Text>> {
    match table.get::<Value>(key)? {
        Value::Table(by_tree) if tree_type => {
            for name in by_tree.pairs::<String, Value>() {
                let (name, _) = name?;
                if TreeType::from_state_value(&name).is_none() {
                    return Err(bad(format!("`{name}` is not a tree type")));
                }
            }
            let mut texts = [None; TreeType::ALL.len()];
            for (tree, slot) in TreeType::ALL.into_iter().zip(&mut texts) {
                *slot = optional_string(&by_tree, tree.state_value())?
                    .map(|text| read(text, key))
                    .transpose()?;
            }
            Ok(Some(Text::ByTree(texts)))
        }
        Value::Table(_) => Err(bad(format!(
            "{key} is a table only for an item with a tree type"
        ))),
        _ => optional_string(table, key)?
            .map(|one| read(one, key).map(Text::Same))
            .transpose(),
    }
}

fn item_name(name: String, what: &str) -> mlua::Result<&'static str> {
    if name.trim().is_empty() || name.len() > MAX_NAME || name.contains(char::is_control) {
        return Err(bad(format!("{what} is not a name")));
    }
    Ok(intern(&name))
}

pub(super) fn parse_item(table: &Table) -> mlua::Result<ItemDef> {
    let id = valid_id(&required_string(table, "id")?, "the item")?;
    let about_tool = optional_table(table, "tool", "a table with a class and a material")?;
    let (mut tool, mut uses) = (None, None);
    if let Some(about) = about_tool {
        tool = Some(Tool {
            class: tool_class(&required_string(&about, "class")?)?,
            material: tool_material(&required_string(&about, "material")?)?,
        });
        uses = optional_count(&about, "uses", MOST_TICKS_OR_USES)?;
    }
    let mut tree_type = false;
    if let Some(states) = optional_table(table, "states", "a list of state names")? {
        for state in states.sequence_values::<String>() {
            match state?.as_str() {
                TREE_TYPE => tree_type = true,
                other => return Err(bad(format!("`{other}` is not an item state"))),
            }
        }
    }
    let food = match optional_table(table, "food", "a table with its hunger points")? {
        None => None,
        Some(food) => Some(Food {
            hunger: optional_count(&food, "hunger", MAX_HUNGER)?
                .ok_or_else(|| bad("food needs its hunger points"))?,
            can_poison: optional_bool(&food, "can_poison", false)?,
        }),
    };
    Ok(ItemDef {
        id,
        name: text(table, "name", tree_type, item_name)?,
        picture: text(table, "picture", tree_type, texture_name)?,
        food,
        fuel: optional_count(table, "fuel", MOST_TICKS_OR_USES)?,
        tool,
        uses,
        damage: match table.get::<Value>("damage")? {
            Value::Nil => None,
            value => Some(damage_of(value)?),
        },
        // A tool or sword never stacks, whatever its script says.
        stacks: optional_bool(table, "stacks", true)? && tool.is_none(),
        emptied: optional_string(table, "emptied")?
            .map(|emptied| valid_id(&emptied, "emptied"))
            .transpose()?,
        takes_fluid: optional_bool(table, "takes_fluid", false)?,
        tree_type,
    })
}

pub(super) fn parse_tool_material(table: &Table) -> mlua::Result<ToolMaterialDef> {
    let mut damage = Vec::new();
    if let Some(by_class) = optional_table(table, "damage", "a table by tool class")? {
        for pair in by_class.pairs::<String, Value>() {
            let (class, points) = pair?;
            damage.push((tool_class(&class)?, damage_of(points)?));
        }
    }
    let needed = |key: &str, most| {
        optional_count(table, key, most)?.ok_or_else(|| bad(format!("a tool material needs {key}")))
    };
    Ok(ToolMaterialDef {
        material: tool_material(&required_string(table, "name")?)?,
        speed: needed("speed", MOST_SPEED)?,
        uses: needed("uses", MOST_TICKS_OR_USES)?,
        damage,
    })
}

/// What the block `id` says that every block may say.
pub(super) fn parse_block_data(table: &Table, id: &'static str) -> mlua::Result<BlockData> {
    let sound = optional_string(table, "sound")?
        .map(|name| {
            SoundMaterial::ALL
                .into_iter()
                .find(|material| material.key() == name)
                .ok_or_else(|| bad(format!("`{name}` is not a sound material")))
        })
        .transpose()?;
    // Whole numbers up to the brightest light, so they fit.
    let brightest = u32::from(BRIGHTEST);
    let light =
        |key: &str| whole_number(table, key, key, 0, (0, brightest)).map(|level| level as u8);
    Ok(BlockData {
        id,
        sound,
        light: light("light")?,
        light_when_lit: light("light_when_lit")?,
        survives_blast: optional_bool(table, "survives_blast", false)?,
        flammable: parse_flammable(table)?,
        states: parse_states(table)?,
        breaking: parse_breaking(table, id)?,
        felled: parse_felled(table)?,
        place: parse_place(table)?,
    })
}

/// The most a block's `spread` or `burn` may be, far above that of every block of the base game.
const MOST_FLAMMABLE: u32 = 1000;

/// What the block `table` says of how well it burns.
fn parse_flammable(table: &Table) -> mlua::Result<Option<Flammable>> {
    let Some(flammable) = optional_table(table, "flammable", "a table")? else {
        return Ok(None);
    };
    let needed = |key: &str| {
        optional_count(&flammable, key, MOST_FLAMMABLE)?
            .ok_or_else(|| bad(format!("a flammable block needs {key}")))
    };
    Ok(Some(Flammable {
        spread: needed("spread")?,
        burn: needed("burn")?,
    }))
}

/// What a block or fluid whose shape and behaviour the game's code holds says.
pub(super) fn parse_properties(table: &Table) -> mlua::Result<BlockData> {
    let id = required_string(table, "id")?;
    if !is_id_of(&id, IdKind::Block) && !is_id_of(&id, IdKind::Fluid) {
        return Err(bad(format!("`{id}` is not a valid block or fluid id")));
    }
    parse_block_data(table, intern(&id))
}

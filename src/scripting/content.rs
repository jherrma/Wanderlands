//! The content scripts define: items, blocks, creatures and recipes (issue 777, a spike).
//!
//! A definition script calls functions the game gives it, such as `item{...}`, `block{...}` and
//! `recipe{...}`. They only record what the script defines; the script cannot reach anything else
//! (`AGENTS.md` rule 35). The base game's own content is such scripts, built into the program
//! (`data/scripts/core/`), and a mod is a script of the same kind that adds to it. A mod adds
//! content: its ids live in its own namespace and an id that exists is never defined again. It
//! may replace a recipe of the base game by naming the recipe's id (`replaces`); two recipes that
//! would match the same grid otherwise are an error, and neither is used
//! (`specification/RECIPES.md`, Recipes of mods).
//!
//! The definition formats are written in `data/scripts/core/`, which uses every one of them.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::iter;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock};

use bevy::platform::collections::HashMap as QuickMap;
use mlua::{Lua, Table, Value};

use super::breaking::{BreakCase, BreakTimes, break_times};
use super::breaking_defs::Breaking;
use super::calling::Calling;
use super::carrying::Carrying;
use super::creature_defs::parse_creature;
use super::daylight::Daylight;
use super::defs::{
    BlockData, ItemDef, ToolMaterialDef, parse_block_data, parse_item, parse_properties,
    parse_tool_material,
};
use super::falling::{FallingWays, Meets};
use super::fluids::Fluids;
use super::hits::{Hits, StrikeRules};
use super::smelting::Smelting;
use super::vanishing::Vanishing;
use super::vein_defs::parse_vein;
use super::world_rules::WorldRules;
use super::{Script, ScriptError, ScriptMemory};
use crate::assets::built_in::BuiltIn;
use crate::blocks::def::{BlockDef, SideAndBottom};
use crate::blocks::kinds::furnace::FurnaceRecipe;
use crate::blocks::kinds::stone::StoneDef;
use crate::blocks::state::TREE_TYPE;
use crate::blocks::times::Hindered;
use crate::blocks::tree_type::TreeType;
use crate::crafting::recipes::{Key, Loose, Out, Recipe};
use crate::creatures::kinds::CreatureKind;
use crate::ids::{BASE_NAMESPACE, IdKind, intern, is_id_of, item_of_defined_block};
use crate::items::tools::{Material, Tool, ToolClass};
use crate::modes::GameMode;
use crate::worldgen::features::ores::VeinKind;

/// The most things one script may define, so that a script cannot fill the memory with
/// definitions (the ids and names of definitions are kept for as long as the program runs).
pub const MAX_DEFINITIONS: usize = 1000;

/// The longest name of a texture.
const MAX_TEXTURE_NAME: usize = 128;

/// The largest crafting grid is 3 by 3.
const MAX_PATTERN: usize = 3;

/// The most items one craft of a recipe may make.
const MAX_COUNT: u32 = 64;

/// The speed of the hand, and of a tool on a block of another class: a tool material says how many
/// times faster its tools are.
const HAND_SPEED: u32 = 1;

/// The content of the game: what the base game's scripts and the loaded mods define.
#[derive(Debug, Clone, Default)]
pub struct Content {
    items: Vec<ItemDef>,
    /// Where in `items` each item is, by its id.
    item_at: HashMap<&'static str, usize>,
    tool_materials: Vec<ToolMaterialDef>,
    /// What every block kind says, by its id.
    block_data: QuickMap<&'static str, BlockData>,
    /// How long breaking the blocks takes.
    break_times: BreakTimes,
    /// What a falling block does to each of them.
    falling: FallingWays,
    /// How water and lava spread and meet.
    fluids: Fluids,
    blocks: Vec<&'static BlockDef>,
    block_by_id: HashMap<&'static str, &'static BlockDef>,
    stones: Vec<&'static StoneDef>,
    recipes: Vec<Recipe>,
    furnace: Vec<FurnaceRecipe>,
    /// How furnaces work.
    smelting: Smelting,
    /// How damage hurts.
    hits: Hits,
    /// How strikes up close land.
    strikes: StrikeRules,
    /// The day and the light of the open sky; `None` while no script said it.
    daylight: Option<Daylight>,
    /// How items are carried and lie; `None` while no script said it.
    carrying: Option<Carrying>,
    /// Every item id a recipe takes, to look up the items of a grid.
    taken: HashSet<&'static str>,
    creatures: Vec<&'static CreatureKind>,
    creature_by_id: HashMap<&'static str, &'static CreatureKind>,
    /// How creatures vanish.
    vanishing: Vanishing,
    /// When creatures call.
    calling: Calling,
    /// The ore veins and pockets world generation puts in the ground.
    veins: Vec<VeinKind>,
}

/// One name and source of a definition script.
pub type ScriptSource = (String, String);

/// What a script defined, before it is checked against the rest of the content.
#[derive(Default)]
struct Draft {
    items: Vec<ItemDef>,
    tool_materials: Vec<ToolMaterialDef>,
    blocks: Vec<(BlockDef, BlockData)>,
    stones: Vec<(StoneDef, BlockData)>,
    /// The blocks and fluids whose shape and behaviour the game's code holds.
    properties: Vec<BlockData>,
    recipes: Vec<Recipe>,
    furnace: Vec<FurnaceRecipe>,
    creatures: Vec<CreatureKind>,
    veins: Vec<VeinKind>,
}

impl Draft {
    fn count(&self) -> usize {
        self.items.len()
            + self.tool_materials.len()
            + self.blocks.len()
            + self.stones.len()
            + self.properties.len()
            + self.recipes.len()
            + self.furnace.len()
            + self.creatures.len()
            + self.veins.len()
    }
}

pub(super) fn bad(message: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(message.to_string())
}

fn string_of(value: Value, what: &str) -> mlua::Result<String> {
    match value {
        Value::String(text) => Ok(text.to_str()?.to_owned()),
        _ => Err(bad(format!("{what} must be text"))),
    }
}

pub(super) fn required_string(table: &Table, key: &str) -> mlua::Result<String> {
    string_of(table.get::<Value>(key)?, key)
}

pub(super) fn optional_string(table: &Table, key: &str) -> mlua::Result<Option<String>> {
    match table.get::<Value>(key)? {
        Value::Nil => Ok(None),
        value => string_of(value, key).map(Some),
    }
}

pub(super) fn optional_bool(table: &Table, key: &str, default: bool) -> mlua::Result<bool> {
    match table.get::<Value>(key)? {
        Value::Nil => Ok(default),
        Value::Boolean(flag) => Ok(flag),
        _ => Err(bad(format!("{key} must be true or false"))),
    }
}

pub(super) fn number_of(value: Value, what: &str) -> mlua::Result<f64> {
    match value {
        // Whole numbers of any size read as the number they are; the checks below bound them.
        Value::Integer(whole) => Ok(whole as f64),
        Value::Number(number) if number.is_finite() => Ok(number),
        _ => Err(bad(format!("{what} must be a number"))),
    }
}

/// The whole number `key` of `table`, or `default` when it is left out; `what` names it in the
/// error of a number outside `least` to `most`.
pub(super) fn whole_number(
    table: &Table,
    key: &str,
    what: &str,
    default: u32,
    (least, most): (u32, u32),
) -> mlua::Result<u32> {
    let number = match table.get::<Value>(key)? {
        Value::Nil => return Ok(default),
        value => number_of(value, key)?,
    };
    if number.fract() != 0.0 || !(f64::from(least)..=f64::from(most)).contains(&number) {
        return Err(bad(format!(
            "{what} must be a whole number from {least} to {most}"
        )));
    }
    Ok(number as u32)
}

/// The whole number `key` of `table`, which must be there.
pub(super) fn required_whole_number(
    table: &Table,
    key: &str,
    bounds: (u32, u32),
) -> mlua::Result<u32> {
    if !table.contains_key(key)? {
        return Err(bad(format!("{key} is missing")));
    }
    whole_number(table, key, key, bounds.0, bounds)
}

/// `id` kept for as long as the program runs, if it is a valid id of the kind `kind`
/// (`game-mechanics/BLOCKS.md`, Ids). An id of another kind or of the earlier form
/// `namespace:name` is an error that names it.
pub(super) fn valid_id_of(id: &str, kind: IdKind, what: &str) -> mlua::Result<&'static str> {
    if is_id_of(id, kind) {
        Ok(intern(id))
    } else {
        Err(bad(format!(
            "{what} `{id}` is not a valid {} id, `namespace:{}:descriptor`",
            kind.name(),
            kind.name()
        )))
    }
}

/// `id` as an item id (see [`valid_id_of`]).
pub(super) fn valid_id(id: &str, what: &str) -> mlua::Result<&'static str> {
    valid_id_of(id, IdKind::Item, what)
}

/// `id` as a block id (see [`valid_id_of`]).
pub(super) fn valid_block_id(id: &str, what: &str) -> mlua::Result<&'static str> {
    valid_id_of(id, IdKind::Block, what)
}

/// `id` as a recipe id (see [`valid_id_of`]).
fn valid_recipe_id(id: &str, what: &str) -> mlua::Result<&'static str> {
    valid_id_of(id, IdKind::Recipe, what)
}

pub(super) fn tool_class(name: &str) -> mlua::Result<ToolClass> {
    ToolClass::ALL
        .into_iter()
        .find(|class| class.name() == name)
        .ok_or_else(|| bad(format!("`{name}` is not a tool class")))
}

pub(super) fn tool_material(name: &str) -> mlua::Result<Material> {
    Material::ALL
        .into_iter()
        .find(|material| material.name() == name)
        .ok_or_else(|| bad(format!("`{name}` is not a tool material")))
}

pub(super) fn texture_name(text: String, what: &str) -> mlua::Result<&'static str> {
    if text.is_empty() || text.len() > MAX_TEXTURE_NAME {
        return Err(bad(format!("{what} is not a texture name")));
    }
    Ok(intern(&text))
}

/// What the block `id` says that every block may say; it must be one that can be broken.
fn parse_breakable(table: &Table, id: &'static str) -> mlua::Result<(Breaking, BlockData)> {
    let mut data = parse_block_data(table, id)?;
    match data.breaking.take() {
        Some(breaking) => Ok((breaking, data)),
        None => Err(bad("hardness is missing")),
    }
}

/// A block of the stone family: stone, an ore, obsidian. It needs a pickaxe to give its drop.
fn parse_stone(table: &Table) -> mlua::Result<(StoneDef, BlockData)> {
    let id = valid_block_id(&required_string(table, "id")?, "the block")?;
    let stone = StoneDef { id };
    if !table.contains_key("drop")? && !table.contains_key("drops")? {
        return Err(bad("drop is missing"));
    }
    let (mut breaking, data) = parse_breakable(table, id)?;
    if breaking.needs.is_none() {
        return Err(bad("needs is missing"));
    }
    breaking.faster_with.get_or_insert(ToolClass::Pickaxe);
    let breaking = Some(breaking);
    Ok((stone, BlockData { breaking, ..data }))
}

fn parse_block(table: &Table) -> mlua::Result<(BlockDef, BlockData)> {
    let id = valid_block_id(&required_string(table, "id")?, "the block")?;
    let texture = texture_name(required_string(table, "texture")?, "texture")?;
    let faces = match (
        optional_string(table, "side")?,
        optional_string(table, "bottom")?,
    ) {
        (None, None) => None,
        (Some(side), Some(bottom)) => Some(SideAndBottom {
            side: texture_name(side, "side")?,
            bottom: texture_name(bottom, "bottom")?,
        }),
        _ => return Err(bad("side and bottom go together")),
    };
    let block = BlockDef {
        id,
        falls: optional_bool(table, "falls", false)?,
        texture: Some(texture),
        faces,
    };
    let (breaking, mut data) = parse_breakable(table, id)?;
    // The player can place it, unless it says that they cannot.
    data.place.placeable.get_or_insert(true);
    if breaking.faster_with.is_none() {
        return Err(bad("tool is missing"));
    }
    let breaking = Some(breaking);
    Ok((block, BlockData { breaking, ..data }))
}

/// The variants of a key or an output: a table from a variant's name to an item id.
fn parse_variants(table: &Table) -> mlua::Result<Vec<(&'static str, &'static str)>> {
    let mut variants = Vec::new();
    for pair in table.pairs::<String, String>() {
        let (name, id) = pair?;
        variants.push((intern(&name), valid_id(&id, "the item")?));
    }
    if variants.is_empty() || variants.len() > MAX_DEFINITIONS {
        return Err(bad("variants must name between 1 and 1000 items"));
    }
    variants.sort_unstable();
    Ok(variants)
}

/// The tree type a `state` table gives: `{ tree_type = "oak" }`.
fn parse_state(value: Value) -> mlua::Result<TreeType> {
    let Value::Table(state) = value else {
        return Err(bad("state must be a table"));
    };
    let mut tree = None;
    for pair in state.pairs::<String, String>() {
        let (name, value) = pair?;
        if name != TREE_TYPE {
            return Err(bad(format!("`{name}` is not an item state")));
        }
        tree = Some(
            TreeType::from_state_value(&value)
                .ok_or_else(|| bad(format!("`{value}` is not a tree type")))?,
        );
    }
    tree.ok_or_else(|| bad("state names no tree type"))
}

/// The key `value` of the recipe `recipe`, named in an error.
fn parse_key(value: Value, recipe: Option<&str>) -> mlua::Result<Key> {
    match value {
        Value::String(id) => Ok(Key::Ids(vec![valid_id(&id.to_str()?, "the item")?])),
        Value::Table(table) if table.contains_key("item")? => {
            let ids = parse_ids(table.get::<Value>("item")?, "a key")?;
            match table.get::<Value>("state")? {
                Value::Nil => Ok(Key::Ids(ids)),
                _ => Err(bad(format!(
                    "the recipe `{}` asks for a state in a key, but recipes do not tell tree \
                     types apart",
                    recipe.unwrap_or("without an id")
                ))),
            }
        }
        Value::Table(table) => match table.get::<Value>("variants")? {
            Value::Table(variants) => Ok(Key::Variants(parse_variants(&variants)?)),
            Value::Nil => {
                let mut ids = Vec::new();
                for id in table.sequence_values::<String>() {
                    ids.push(valid_id(&id?, "the item")?);
                }
                if ids.is_empty() || ids.len() > MAX_DEFINITIONS {
                    return Err(bad("a key names between 1 and 1000 items"));
                }
                Ok(Key::Ids(ids))
            }
            _ => Err(bad("variants must be a table")),
        },
        _ => Err(bad(
            "a key is an item id, a list of ids or a table of variants",
        )),
    }
}

fn parse_out(value: Value) -> mlua::Result<Out> {
    match value {
        Value::String(id) => Ok(Out::Id(valid_id(&id.to_str()?, "the output")?)),
        Value::Table(table) => {
            if let Value::Table(variants) = table.get::<Value>("variants")? {
                return Ok(Out::Variants(parse_variants(&variants)?));
            }
            let id = valid_id(&required_string(&table, "id")?, "the output")?;
            match (
                optional_string(&table, "copy")?.as_deref(),
                table.get::<Value>("state")?,
            ) {
                (None, Value::Nil) => Ok(Out::Id(id)),
                (Some(TREE_TYPE), Value::Nil) => Ok(Out::Tree(id)),
                (None, state) => Ok(Out::InTree(id, parse_state(state)?)),
                (Some(TREE_TYPE), _) => Err(bad("an output copies a state or gives one, not both")),
                (Some(other), _) => Err(bad(format!("`{other}` is not an item state"))),
            }
        }
        _ => Err(bad("output is an item id or a table")),
    }
}

/// The ids of an input: one id or a list of ids.
fn parse_ids(value: Value, what: &str) -> mlua::Result<Vec<&'static str>> {
    match value {
        Value::String(id) => Ok(vec![valid_id(&id.to_str()?, what)?]),
        Value::Table(table) => {
            let mut ids = Vec::new();
            for id in table.sequence_values::<String>() {
                ids.push(valid_id(&id?, what)?);
            }
            if ids.is_empty() || ids.len() > MAX_DEFINITIONS {
                return Err(bad(format!("{what} names between 1 and 1000 items")));
            }
            Ok(ids)
        }
        _ => Err(bad(format!("{what} is an item id or a list of ids"))),
    }
}

/// The inputs of a recipe that may lie in any slot outside its pattern: each names its items, how
/// many slots hold one of them, and whether each item leaves what it is emptied into.
fn parse_loose(value: Value) -> mlua::Result<Vec<Loose>> {
    let Value::Table(list) = value else {
        return Err(bad("loose must be a list of inputs"));
    };
    let mut loose = Vec::new();
    for input in list.sequence_values::<Table>() {
        let input = input?;
        let ids = parse_ids(input.get::<Value>("item")?, "a loose input")?;
        let count = whole_number(&input, "count", "the count of a loose input", 1, (1, 9))?;
        let leaves = match optional_string(&input, "leaves")?.as_deref() {
            None => false,
            Some("emptied") => true,
            Some(_) => return Err(bad("leaves can only be \"emptied\"")),
        };
        loose.push(Loose { ids, count, leaves });
    }
    let slots: u32 = loose.iter().map(|input| input.count).sum();
    if loose.is_empty() || slots as usize > MAX_PATTERN * MAX_PATTERN {
        return Err(bad("loose names 1 to 9 slots"));
    }
    let mut seen = HashSet::new();
    for id in loose.iter().flat_map(|input| &input.ids) {
        if !seen.insert(*id) {
            return Err(bad(format!("`{id}` is in two loose inputs")));
        }
    }
    Ok(loose)
}

fn parse_recipe(table: &Table) -> mlua::Result<Recipe> {
    let id = optional_string(table, "id")?
        .map(|id| valid_recipe_id(&id, "the recipe"))
        .transpose()?;
    let replaces = optional_string(table, "replaces")?
        .map(|id| valid_recipe_id(&id, "the replaced recipe"))
        .transpose()?;
    let loose = match table.get::<Value>("loose")? {
        Value::Nil => Vec::new(),
        value => parse_loose(value)?,
    };
    let mut pattern = Vec::new();
    match table.get::<Value>("pattern")? {
        Value::Table(rows) => {
            for row in rows.sequence_values::<String>() {
                pattern.push(row?);
            }
        }
        Value::Nil if !loose.is_empty() => {}
        _ => return Err(bad("pattern must be a list of rows")),
    }
    let width = pattern.first().map_or(0, String::len);
    if pattern.is_empty() && !loose.is_empty() {
        // Every input is loose: the recipe takes its inputs in any arrangement.
    } else if pattern.is_empty()
        || pattern.len() > MAX_PATTERN
        || width == 0
        || width > MAX_PATTERN
        || pattern
            .iter()
            .any(|row| row.len() != width || !row.is_ascii())
    {
        return Err(bad(
            "pattern must be 1 to 3 rows of 1 to 3 letters, all as long as the first",
        ));
    }
    let mut keys = Vec::new();
    match table.get::<Value>("keys")? {
        Value::Nil if pattern.is_empty() => {}
        Value::Table(table) => {
            for pair in table.pairs::<String, Value>() {
                let (letter, value) = pair?;
                match letter.as_bytes() {
                    [letter] if *letter != b'.' && letter.is_ascii_graphic() => {
                        keys.push((*letter, parse_key(value, id)?));
                    }
                    _ => return Err(bad("a key is one letter, not \".\"")),
                }
            }
        }
        _ => return Err(bad("keys must be a table")),
    }
    keys.sort_by_key(|(letter, _)| *letter);
    let used = pattern
        .iter()
        .flat_map(|row| row.bytes())
        .filter(|b| *b != b'.');
    let mut anything = false;
    for letter in used {
        anything = true;
        if !keys.iter().any(|(key, _)| *key == letter) {
            return Err(bad(format!(
                "the pattern uses `{}`, which has no key",
                letter as char
            )));
        }
    }
    if !anything && loose.is_empty() {
        return Err(bad("a pattern needs at least one item"));
    }
    if pattern.len() * width
        + loose
            .iter()
            .map(|input| input.count as usize)
            .sum::<usize>()
        > MAX_PATTERN * MAX_PATTERN
    {
        return Err(bad(
            "the pattern and the loose inputs need more than 9 slots",
        ));
    }
    let count = whole_number(table, "count", "count", 1, (1, MAX_COUNT))?;
    let output = parse_out(table.get::<Value>("output")?)?;
    let recipe = Recipe {
        id,
        replaces,
        from: String::new(),
        pattern,
        keys,
        loose,
        output,
        count,
    };
    recipe.check_variants().map_err(bad)?;
    Ok(recipe)
}

fn parse_furnace(table: &Table) -> mlua::Result<FurnaceRecipe> {
    Ok(FurnaceRecipe {
        id: optional_string(table, "id")?
            .map(|id| valid_recipe_id(&id, "the recipe"))
            .transpose()?,
        replaces: optional_string(table, "replaces")?
            .map(|id| valid_recipe_id(&id, "the replaced recipe"))
            .transpose()?,
        from: String::new(),
        input: parse_ids(table.get::<Value>("input")?, "the input")?,
        output: valid_id(&required_string(table, "output")?, "the output")?,
    })
}

/// Checks the ids of a script's new recipes of one kind, `new` as (id, the id it replaces), against
/// the ids of the recipes there are, `existing`: an id is new and, for a mod, not in the base
/// game's namespace, and a recipe replaces a base game recipe that exists, once. Returns the ids
/// the new recipes replace.
fn check_ids(
    existing: impl Iterator<Item = Option<&'static str>>,
    new: &[(Option<&'static str>, Option<&'static str>)],
    trusted: bool,
) -> Result<HashSet<&'static str>, String> {
    let existing: HashSet<&'static str> = existing.flatten().collect();
    let in_base = |id: &str| {
        id.split_once(':')
            .is_some_and(|(namespace, _)| namespace == BASE_NAMESPACE)
    };
    let mut taken = existing.clone();
    for id in new.iter().filter_map(|(id, _)| *id) {
        if !taken.insert(id) {
            return Err(format!("the recipe `{id}` is already defined"));
        }
        if !trusted && in_base(id) {
            return Err(format!(
                "the recipe `{id}` is in the namespace of the base game"
            ));
        }
    }
    let mut replaced = HashSet::new();
    for wanted in new.iter().filter_map(|(_, replaces)| *replaces) {
        if !in_base(wanted) || !existing.contains(wanted) {
            return Err(format!(
                "replaces `{wanted}`, which is not a recipe of the base game"
            ));
        }
        if !replaced.insert(wanted) {
            return Err(format!("replaces `{wanted}` twice"));
        }
    }
    Ok(replaced)
}

/// Whether `recipe` gives tree types only where the items have them: an output that has one
/// copies or gives it (`specification/RECIPES.md`, What a recipe is). `has_tree` says whether an
/// item has one.
fn check_states(recipe: &Recipe, has_tree: &dyn Fn(&str) -> bool) -> Result<(), String> {
    match &recipe.output {
        Out::Id(id) if has_tree(id) => Err(format!(
            "the output `{id}` has a tree type, which the recipe neither copies nor gives"
        )),
        Out::Variants(made) => match made.iter().find(|(_, id)| has_tree(id)) {
            Some((_, id)) => Err(format!(
                "the output `{id}` has a tree type, which the recipe neither copies nor gives"
            )),
            None => Ok(()),
        },
        Out::Tree(id) | Out::InTree(id, _) if !has_tree(id) => {
            Err(format!("the output `{id}` has no tree type"))
        }
        _ => Ok(()),
    }
}

/// Adds `new` to `recipes`, except where two recipes clash: neither of those is used, and what
/// `clash` says of each such pair is returned (`specification/RECIPES.md`, Recipes of mods).
fn add_unless_clashing<R>(
    recipes: &mut Vec<R>,
    new: impl Iterator<Item = R>,
    clash: impl Fn(&R, &R) -> Option<String>,
) -> Vec<String> {
    let first_new = recipes.len();
    recipes.extend(new);
    let mut clashing = HashSet::new();
    let mut clashes = Vec::new();
    for (at, b) in recipes.iter().enumerate().skip(first_new) {
        for (other, a) in recipes.iter().enumerate().take(at) {
            if let Some(message) = clash(a, b) {
                clashing.extend([other, at]);
                clashes.push(message);
            }
        }
    }
    let mut index = 0;
    recipes.retain(|_| {
        index += 1;
        !clashing.contains(&(index - 1))
    });
    clashes
}

/// Runs the definition script `name` within the script memory `memory` and returns what it
/// defined.
fn run(memory: &ScriptMemory, name: &str, source: &str) -> Result<Draft, ScriptError> {
    use std::sync::{Arc, Mutex, PoisonError};

    let draft = Arc::new(Mutex::new(Draft::default()));
    fn define<T>(
        lua: &Lua,
        draft: &Arc<Mutex<Draft>>,
        global: &str,
        add: impl Fn(&mut Draft, T) + Send + 'static,
        parse: impl Fn(&Table) -> mlua::Result<T> + Send + 'static,
    ) -> mlua::Result<()> {
        let draft = Arc::clone(draft);
        let function = lua.create_function(move |_, table: Table| {
            let thing = parse(&table)?;
            let mut draft = draft.lock().unwrap_or_else(PoisonError::into_inner);
            if draft.count() >= MAX_DEFINITIONS {
                return Err(bad(format!(
                    "a script may define at most {MAX_DEFINITIONS} things"
                )));
            }
            add(&mut draft, thing);
            Ok(())
        })?;
        lua.globals().set(global, function)
    }
    Script::load_within(memory, name, source, |lua| {
        define(
            lua,
            &draft,
            "item",
            |d, item| d.items.push(item),
            parse_item,
        )?;
        define(
            lua,
            &draft,
            "tool_material",
            |d, material| d.tool_materials.push(material),
            parse_tool_material,
        )?;
        define(
            lua,
            &draft,
            "properties",
            |d, data| d.properties.push(data),
            parse_properties,
        )?;
        define(
            lua,
            &draft,
            "block",
            |d, block| d.blocks.push(block),
            parse_block,
        )?;
        define(
            lua,
            &draft,
            "stone",
            |d, stone| d.stones.push(stone),
            parse_stone,
        )?;
        define(
            lua,
            &draft,
            "recipe",
            |d, recipe| d.recipes.push(recipe),
            parse_recipe,
        )?;
        define(
            lua,
            &draft,
            "furnace",
            |d, recipe| d.furnace.push(recipe),
            parse_furnace,
        )?;
        define(
            lua,
            &draft,
            "creature",
            |d, creature| d.creatures.push(creature),
            parse_creature,
        )?;
        define(
            lua,
            &draft,
            "vein",
            |d, vein| d.veins.push(vein),
            parse_vein,
        )
    })?;
    let mut draft = draft.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(std::mem::take(&mut *draft))
}

impl Content {
    /// No content at all.
    pub fn empty() -> Content {
        Content::default()
    }

    /// The content the scripts `scripts` define, in order. These are trusted: they are the base
    /// game's own, so they may use the base game's namespace and any id. A script that fails
    /// is left out and reported, with its name.
    pub fn from_scripts(scripts: &[ScriptSource]) -> (Content, Vec<ScriptError>) {
        Content::empty().with_scripts(ScriptMemory::game(), scripts, true)
    }

    /// This content with the scripts `scripts` added, as a mod's scripts are: in a namespace of
    /// their own, defining nothing that exists, making and taking only items that exist. A script
    /// that fails is left out and reported, with its name; the others still load.
    pub fn extended(&self, scripts: &[ScriptSource]) -> (Content, Vec<ScriptError>) {
        self.extended_within(ScriptMemory::game(), scripts)
    }

    /// Like [`Content::extended`], with the scripts held to the script memory `memory`.
    pub fn extended_within(
        &self,
        memory: &ScriptMemory,
        scripts: &[ScriptSource],
    ) -> (Content, Vec<ScriptError>) {
        self.clone().with_scripts(memory, scripts, false)
    }

    fn with_scripts(
        mut self,
        memory: &ScriptMemory,
        scripts: &[ScriptSource],
        trusted: bool,
    ) -> (Content, Vec<ScriptError>) {
        let mut errors = Vec::new();
        // Before the creatures, whose strikes have to fit these rules. Where the scripts fail,
        // nothing hurts anybody, and no creature strikes.
        if !self.hits.is_known() {
            match Hits::ask(memory, BuiltIn::HITS_SCRIPT) {
                Ok(hits) => self.hits = hits,
                Err(error) => errors.push(error),
            }
        }
        if !self.strikes.is_known() {
            match StrikeRules::ask(memory, BuiltIn::STRIKING_SCRIPT) {
                Ok(strikes) => self.strikes = strikes,
                Err(error) => errors.push(error),
            }
        }
        // Where these fail, it is always day, and nothing is picked up or disappears.
        if self.daylight.is_none() {
            match Daylight::ask(memory, BuiltIn::DAYLIGHT_SCRIPT) {
                Ok(daylight) => self.daylight = Some(daylight),
                Err(error) => errors.push(error),
            }
        }
        if self.carrying.is_none() {
            match Carrying::ask(memory, BuiltIn::CARRYING_SCRIPT) {
                Ok(carrying) => self.carrying = Some(carrying),
                Err(error) => errors.push(error),
            }
        }
        for (name, source) in scripts {
            let result = run(memory, name, source).and_then(|draft| {
                self.accept(name, draft, trusted)
                    .map_err(|message| ScriptError::new(name, message))
            });
            match result {
                Ok(clashes) => errors.extend(
                    clashes
                        .into_iter()
                        .map(|message| ScriptError::new(name, message)),
                ),
                Err(error) => errors.push(error),
            }
        }
        if let Err(error) = self.work_out_break_times(memory) {
            errors.push(error);
        }
        // Where the script fails, every block holds up a falling one.
        let places = (self.block_data.iter()).map(|(&id, data)| (id, &data.place));
        if let Err(error) = self.falling.ask(memory, BuiltIn::FALLING_SCRIPT, places) {
            errors.push(error);
        }
        // Where the script fails, the fluids rest.
        let places = (self.block_data.iter()).map(|(&id, data)| (id, &data.place));
        if let Err(error) = self.fluids.ask(memory, BuiltIn::FLUIDS_SCRIPT, places) {
            errors.push(error);
        }
        if !self.smelting.is_known() {
            match Smelting::ask(memory, BuiltIn::SMELTING_SCRIPT) {
                Ok(smelting) => self.smelting = smelting,
                Err(error) => errors.push(error),
            }
        }
        // Where these fail, no creature vanishes, and none calls.
        if !self.vanishing.is_known() {
            match Vanishing::ask(memory, BuiltIn::VANISHING_SCRIPT) {
                Ok(vanishing) => self.vanishing = vanishing,
                Err(error) => errors.push(error),
            }
        }
        if !self.calling.is_known() {
            match Calling::ask(memory, BuiltIn::CALLING_SCRIPT) {
                Ok(calling) => self.calling = calling,
                Err(error) => errors.push(error),
            }
        }
        (self, errors)
    }

    /// Works out how long the blocks take to break that no earlier script brought. Without them,
    /// where the script of the times fails, a block is never broken.
    fn work_out_break_times(&mut self, memory: &ScriptMemory) -> Result<(), ScriptError> {
        let mut cases = BTreeSet::new();
        for breaking in (self.block_data.values()).filter_map(|data| data.breaking.as_ref()) {
            for speed in iter::once(HAND_SPEED).chain(self.tool_materials.iter().map(|t| t.speed)) {
                for (collects, creative) in
                    [(false, false), (false, true), (true, false), (true, true)]
                {
                    for (off_ground, under_water) in
                        [(false, false), (false, true), (true, false), (true, true)]
                    {
                        let case = BreakCase {
                            hardness: breaking.hardness,
                            speed,
                            collects,
                            creative,
                            hindered: Hindered {
                                off_ground,
                                under_water,
                            },
                        };
                        if !self.break_times.cases.contains_key(&case) {
                            cases.insert(case);
                        }
                    }
                }
            }
        }
        if !cases.is_empty() {
            let mut times = break_times(memory, BuiltIn::BREAKING_SCRIPT, cases)?;
            times.cases.append(&mut self.break_times.cases);
            self.break_times = times;
        }
        Ok(())
    }

    /// Adds what the script `name` defined, all of it or, when any of it is not allowed, none of
    /// it. The one exception is a pair of recipes that would match the same grid: neither is used,
    /// the rest is added, and the pair is returned as a problem to report.
    fn accept(&mut self, name: &str, draft: Draft, trusted: bool) -> Result<Vec<String>, String> {
        let mut added = self.clone();
        let mut known: HashSet<&'static str> = self.known_ids();
        let new_ids = draft
            .items
            .iter()
            .map(|item| item.id)
            .chain(draft.blocks.iter().map(|(block, _)| block.id))
            .chain(draft.stones.iter().map(|(stone, _)| stone.id))
            .chain(draft.properties.iter().map(|data| data.id))
            .chain(draft.creatures.iter().map(|creature| creature.id));
        let mut defined = HashSet::new();
        for id in new_ids {
            if !defined.insert(id) || known.contains(id) {
                return Err(format!("`{id}` is already defined"));
            }
            let namespace = id.split_once(':').map_or("", |(namespace, _)| namespace);
            if !trusted && namespace == BASE_NAMESPACE {
                return Err(format!("`{id}` is in the namespace of the base game"));
            }
        }
        if let Some(data) = draft.properties.first()
            && !trusted
        {
            return Err(format!(
                "`{}` is not a block of the game's own code: define it with `block` or `stone`",
                data.id
            ));
        }
        let lands_after = self.strikes.lands_after;
        for creature in &draft.creatures {
            if creature.strikes.is_some_and(|it| it.every <= lands_after) {
                return Err(format!(
                    "`{}`: every must be more than the {lands_after} ticks after which a strike \
                     lands",
                    creature.id
                ));
            }
        }
        for new in draft.tool_materials {
            if added.tool_material(new.material).is_some() {
                return Err(format!(
                    "the tool material `{}` is already defined",
                    new.material.name()
                ));
            }
            added.tool_materials.push(new);
        }
        known.extend(
            defined
                .into_iter()
                .flat_map(|id| [id, item_of_defined_block(id)]),
        );
        for item in &draft.items {
            if let Some(tool) = item.tool
                && added.tool_material(tool.material).is_none()
            {
                return Err(format!(
                    "`{}` is of the tool material `{}`, which is not defined",
                    item.id,
                    tool.material.name()
                ));
            }
            if let Some(emptied) = item.emptied
                && !known.contains(emptied)
            {
                return Err(format!(
                    "`{}` is emptied into `{emptied}`, which is not a known item",
                    item.id
                ));
            }
            if item.emptied.is_some() && item.stacks {
                return Err(format!(
                    "`{}` is emptied into another item, so it must not stack",
                    item.id
                ));
            }
        }
        let emptied = |id: &str| {
            draft
                .items
                .iter()
                .chain(&self.items)
                .find(|item| item.id == id)
                .and_then(|item| item.emptied)
        };
        let data = || {
            (draft.blocks.iter().map(|(_, data)| data))
                .chain(draft.stones.iter().map(|(_, data)| data))
                .chain(&draft.properties)
        };
        for data in data() {
            let drops = data.breaking.iter().flat_map(|about| &about.drops.list);
            // An item that is simply given may be one no script tells anything of.
            if let Some(drop) = drops
                .into_iter()
                .find(|drop| !drop.is_plain() && !known.contains(drop.item))
            {
                return Err(format!(
                    "`{}` drops `{}`, which is not a known item",
                    data.id, drop.item
                ));
            }
        }
        for data in data() {
            let grounds = data.place.stands_on.iter().flat_map(|on| on.named());
            if let Some(ground) = grounds.into_iter().find(|ground| !known.contains(ground)) {
                return Err(format!(
                    "`{}` stands on `{ground}`, which is not a known block",
                    data.id
                ));
            }
        }
        for creature in &draft.creatures {
            if let Some(drop) = creature
                .drops
                .iter()
                .flat_map(|drop| iter::once(drop.item).chain(drop.cooked))
                .find(|&item| !known.contains(item))
            {
                return Err(format!(
                    "`{}` drops `{}`, which is not a known item",
                    creature.id, drop
                ));
            }
        }
        if !draft.veins.is_empty() && !trusted {
            // `specification/WORLD.md`, Seeds and generation.
            return Err("only the base game says what lies in the ground".to_owned());
        }
        for vein in draft.veins {
            if !known.contains(vein.block) {
                return Err(format!(
                    "a vein is of `{}`, which is not a known block",
                    vein.block
                ));
            }
            added.veins.push(vein);
        }
        for recipe in &draft.recipes {
            for input in recipe.loose.iter().filter(|input| input.leaves) {
                if let Some(id) = input.ids.iter().find(|id| emptied(id).is_none()) {
                    return Err(format!(
                        "a recipe leaves the emptied `{id}`, which is emptied into nothing"
                    ));
                }
            }
        }
        for recipe in &draft.recipes {
            for id in recipe.ids() {
                if !known.contains(id) {
                    return Err(format!("a recipe uses `{id}`, which is not a known item"));
                }
            }
        }
        let has_tree = |id: &str| {
            draft
                .items
                .iter()
                .chain(&self.items)
                .any(|item| item.id == id && item.tree_type)
        };
        for recipe in &draft.recipes {
            check_states(recipe, &has_tree)?;
        }
        for recipe in &draft.furnace {
            if let Some(id) = recipe
                .input
                .iter()
                .chain([&recipe.output])
                .find(|id| !known.contains(*id))
            {
                return Err(format!(
                    "a furnace recipe uses `{id}`, which is not a known item"
                ));
            }
        }
        let furnace_ids: Vec<_> = draft
            .furnace
            .iter()
            .map(|recipe| (recipe.id, recipe.replaces))
            .collect();
        let replaced_in_furnace = check_ids(
            self.furnace.iter().map(|recipe| recipe.id),
            &furnace_ids,
            trusted,
        )?;
        let crafting_ids: Vec<_> = draft
            .recipes
            .iter()
            .map(|recipe| (recipe.id, recipe.replaces))
            .collect();
        let replaced = check_ids(
            self.recipes.iter().map(|recipe| recipe.id),
            &crafting_ids,
            trusted,
        )?;
        for item in draft.items {
            added.item_at.insert(item.id, added.items.len());
            added.items.push(item);
        }
        added
            .block_data
            .extend(data().map(|data| (data.id, data.clone())));
        for (block, _) in draft.blocks {
            let block: &'static BlockDef = Box::leak(Box::new(block));
            added.blocks.push(block);
            added.block_by_id.insert(block.id, block);
        }
        for (stone, _) in draft.stones {
            added.stones.push(Box::leak(Box::new(stone)));
        }
        for creature in draft.creatures {
            let creature: &'static CreatureKind = Box::leak(Box::new(creature));
            added.creatures.push(creature);
            added.creature_by_id.insert(creature.id, creature);
        }
        added
            .recipes
            .retain(|recipe| recipe.id.is_none_or(|id| !replaced.contains(id)));
        added
            .furnace
            .retain(|recipe| recipe.id.is_none_or(|id| !replaced_in_furnace.contains(id)));
        let named = draft.recipes.into_iter().map(|recipe| Recipe {
            from: name.to_owned(),
            ..recipe
        });
        let mut clashes = add_unless_clashing(&mut added.recipes, named, |a, b| {
            crate::crafting::overlap::overlap(a, b).then(|| {
                format!(
                    "{} and {} would make something from the same grid; neither is used",
                    a.name(),
                    b.name()
                )
            })
        });
        let named = draft.furnace.into_iter().map(|recipe| FurnaceRecipe {
            from: name.to_owned(),
            ..recipe
        });
        clashes.extend(add_unless_clashing(&mut added.furnace, named, |a, b| {
            a.input.iter().any(|id| b.input.contains(id)).then(|| {
                format!(
                    "{} and {} take the same input; neither is used",
                    a.name(),
                    b.name()
                )
            })
        }));
        added.taken = added.recipes.iter().flat_map(Recipe::taken_ids).collect();
        *self = added;
        Ok(clashes)
    }

    /// Every id the content defines, and the items that stand for its blocks.
    fn known_ids(&self) -> HashSet<&'static str> {
        let items = self.items.iter().map(|item| item.id);
        // A block and the item that places it are two ids (`game-mechanics/BLOCKS.md`, Ids).
        let of_blocks = (self.blocks.iter().map(|block| block.id))
            .chain(self.stones.iter().map(|stone| stone.id))
            .map(item_of_defined_block);
        items
            .chain(of_blocks)
            .chain(self.block_data.keys().copied())
            .chain(self.creature_by_id.keys().copied())
            .collect()
    }

    /// [`Content::known_ids`] in a fixed order.
    pub fn ids(&self) -> Vec<&'static str> {
        let mut ids: Vec<_> = self.known_ids().into_iter().collect();
        ids.sort_unstable();
        ids
    }

    /// All that is defined, as text: the same text for the same definitions, on
    /// every computer.
    pub fn listing(&self) -> String {
        let of_blocks: Vec<_> = (self.ids().into_iter())
            .map(|id| (id, self.block_data(id)))
            .collect();
        let kinds = (
            &self.items,
            &self.tool_materials,
            &self.blocks,
            &self.stones,
        );
        let recipes = (&self.recipes, &self.furnace, &self.smelting);
        let creatures = (&self.creatures, &self.vanishing, &self.calling);
        let rules = (&self.hits, self.strikes, self.daylight, self.carrying);
        format!("{of_blocks:?}{kinds:?}{recipes:?}{creatures:?}{rules:?}")
    }

    /// What the block or fluid `id` says that every block may say.
    pub fn block_data(&self, id: &str) -> Option<&BlockData> {
        self.block_data.get(id)
    }

    /// What happens when a falling block comes to the place of the block `id` (`None` for air).
    pub fn meets_falling(&self, id: Option<&str>) -> Meets {
        self.falling.at(id)
    }

    /// How water and lava spread and meet.
    pub fn fluids(&self) -> &Fluids {
        &self.fluids
    }

    /// How the block `id` is broken; `None` for one that never is.
    pub fn breaking(&self, id: &str) -> Option<&Breaking> {
        self.block_data(id)?.breaking.as_ref()
    }

    /// How many ticks breaking the block `id` takes with `tool` (`None` is the hand) in `mode`
    /// for a player who is `hindered`; `None` for one that is never broken.
    pub fn break_ticks(
        &self,
        id: &str,
        tool: Option<Tool>,
        mode: GameMode,
        hindered: Hindered,
    ) -> Option<u32> {
        let breaking = self.breaking(id)?;
        let faster = tool.filter(|tool| breaking.faster_with == Some(tool.class));
        let material = faster.and_then(|tool| self.tool_material(tool.material));
        let case = BreakCase {
            hardness: breaking.hardness,
            speed: material.map_or(HAND_SPEED, |material| material.speed),
            collects: breaking.collected_by(tool),
            creative: mode == GameMode::Creative,
            hindered,
        };
        self.break_times.cases.get(&case).copied()
    }

    /// How many ticks pass after a block that took `ticks` to break before the next begins to
    /// break.
    pub fn pause_after(&self, ticks: u32) -> u32 {
        self.break_times.pause_after(ticks)
    }

    /// The definition of the table block `id`.
    pub fn block(&self, id: &str) -> Option<&'static BlockDef> {
        self.block_by_id.get(id).copied()
    }

    /// The stone-family block `id`: stone, an ore, obsidian.
    pub fn stone(&self, id: &str) -> Option<&'static StoneDef> {
        self.stones.iter().copied().find(|stone| stone.id == id)
    }

    /// Every stone-family block, in the order the scripts defined them.
    pub fn stones(&self) -> &[&'static StoneDef] {
        &self.stones
    }

    /// Every block of the table, in the order the scripts defined them.
    pub fn blocks(&self) -> &[&'static BlockDef] {
        &self.blocks
    }

    /// The creature kind `id`, if a script defines it.
    pub fn creature(&self, id: &str) -> Option<&'static CreatureKind> {
        self.creature_by_id.get(id).copied()
    }

    /// Every creature kind, in the order the scripts define them.
    pub fn creatures(&self) -> &[&'static CreatureKind] {
        &self.creatures
    }

    /// How creatures vanish.
    pub fn vanishing(&self) -> &Vanishing {
        &self.vanishing
    }

    /// When creatures call.
    pub fn calling(&self) -> &Calling {
        &self.calling
    }

    /// The ore veins and pockets world generation puts in the ground, the first to take a
    /// place first.
    pub fn veins(&self) -> &[VeinKind] {
        &self.veins
    }

    /// Every item the scripts define.
    pub fn items(&self) -> &[ItemDef] {
        &self.items
    }

    /// The crafting recipes, in the order the first match wins.
    pub fn recipes(&self) -> &[Recipe] {
        &self.recipes
    }

    /// The item `id`, if a script defines it.
    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.item_at.get(id).and_then(|&at| self.items.get(at))
    }

    /// What the tool material `material` gives its tools.
    pub fn tool_material(&self, material: Material) -> Option<&ToolMaterialDef> {
        self.tool_materials
            .iter()
            .find(|def| def.material == material)
    }

    /// The id of the item that is `tool`, if the content has one.
    pub fn tool_id(&self, tool: Tool) -> Option<&'static str> {
        self.items
            .iter()
            .find(|item| item.tool == Some(tool))
            .map(|item| item.id)
    }

    /// The tool the item `id` is, if it is one.
    pub fn tool_of(&self, id: &str) -> Option<Tool> {
        self.item(id)?.tool
    }

    /// How many uses the tool `id` lasts, its own or those of its material
    /// (`game-mechanics/TOOLS-AND-WEAPONS.md`, Wear); `None` for an item that is no tool.
    pub fn uses(&self, id: &str) -> Option<u32> {
        let item = self.item(id)?;
        let material = self.tool_material(item.tool?.material);
        item.uses.or(material.map(|material| material.uses))
    }

    /// The health points a hit with the item `id` takes, its own or those of its tool material
    /// and class (`game-mechanics/TOOLS-AND-WEAPONS.md`, Hitting creatures); `None` for an item
    /// that hurts as the hand does.
    pub fn damage(&self, id: &str) -> Option<f32> {
        let item = self.item(id)?;
        item.damage.or_else(|| {
            let tool = item.tool?;
            let by_class = &self.tool_material(tool.material)?.damage;
            by_class
                .iter()
                .find(|(class, _)| *class == tool.class)
                .map(|(_, points)| *points)
        })
    }

    /// The item the item `id` becomes when a recipe uses it up and leaves what is left of it,
    /// such as the empty bucket of a bucket of water.
    pub fn emptied(&self, id: &str) -> Option<&'static str> {
        self.item(id)?.emptied
    }

    /// The most items of the kind `id` one slot holds: the stack limit, or one for a kind that
    /// does not stack (`game-mechanics/MISC.md`, Stacking and inventory).
    pub fn stack_limit(&self, id: &str) -> u32 {
        match self.item(id) {
            Some(item) if !item.stacks => 1,
            _ => self.carrying().stack,
        }
    }

    /// The furnace recipes.
    pub fn furnace_recipes(&self) -> &[FurnaceRecipe] {
        &self.furnace
    }

    /// How furnaces work.
    pub fn smelting(&self) -> &Smelting {
        &self.smelting
    }

    /// How damage hurts.
    pub fn hits(&self) -> &Hits {
        &self.hits
    }

    /// How strikes up close land.
    pub fn strikes(&self) -> StrikeRules {
        self.strikes
    }

    /// The day and the light of the open sky.
    pub fn daylight(&self) -> Daylight {
        self.daylight.unwrap_or_default()
    }

    /// How items are carried, picked up and lie on the ground.
    pub fn carrying(&self) -> Carrying {
        self.carrying.unwrap_or_default()
    }

    /// What the furnace turns one item of the kind `id` into, if a furnace recipe takes it.
    pub fn smelted(&self, id: &str) -> Option<&'static str> {
        self.furnace
            .iter()
            .find(|recipe| recipe.input.contains(&id))
            .map(|recipe| recipe.output)
    }

    /// The id `id` as the crafting recipes name it, if some recipe takes that item.
    pub fn takes(&self, id: &str) -> Option<&'static str> {
        self.taken.get(id).copied()
    }
}

/// The content of the base game, from its built-in scripts, what they say about new land, and the
/// errors of the scripts that failed, which are left out; the game goes on with the rest.
struct Core {
    content: Content,
    world: WorldRules,
    errors: Vec<ScriptError>,
}

/// What the built-in scripts say. It is made once, the first time it is asked for.
fn loaded_core() -> &'static Core {
    static CORE: OnceLock<Core> = OnceLock::new();
    CORE.get_or_init(|| {
        let scripts: Vec<ScriptSource> = BuiltIn::scripts()
            .iter()
            .map(|(name, source)| ((*name).to_owned(), (*source).to_owned()))
            .collect();
        let (content, mut errors) = Content::from_scripts(&scripts);
        let is_block = |id: &str| content.block_data(id).is_some();
        let (world, failed) = WorldRules::of_the_game(ScriptMemory::game(), &is_block);
        errors.extend(failed);
        for error in &errors {
            bevy::log::error!("{error}");
        }
        Core {
            content,
            world,
            errors,
        }
    })
}

/// The content of the base game, from its built-in scripts. A built-in script that fails is
/// logged and left out ([`core_errors`]), and the game goes on with the rest.
pub fn core() -> &'static Content {
    &loaded_core().content
}

/// What the base game's scripts say about new land. It is the same whichever mods are on: a mod
/// changes nothing world generation makes (`specification/WORLD.md`, Seeds and generation).
pub fn world_rules() -> &'static WorldRules {
    &loaded_core().world
}

/// The errors of the base game's built-in scripts that failed.
pub fn core_errors() -> &'static [ScriptError] {
    &loaded_core().errors
}

static ACTIVE: RwLock<Option<&'static Content>> = RwLock::new(None);

/// How often [`ACTIVE`] was set.
static INSTALLED: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The content this thread was given last, and how often [`ACTIVE`] was set before. Light and
    /// drawing ask for the content for every block on many threads at once, which would wait for
    /// each other at the lock.
    static KNOWN: Cell<Option<(u64, &'static Content)>> = const { Cell::new(None) };
}

/// The content of the world that is open: the base game's, with the mods of that world added
/// ([`install`]). While no world is open it is the base game's alone.
pub fn active() -> &'static Content {
    let installed = INSTALLED.load(Ordering::Acquire);
    if let Some((at, content)) = KNOWN.get()
        && at == installed
    {
        return content;
    }
    let content = *ACTIVE.read().unwrap_or_else(PoisonError::into_inner);
    let content = content.unwrap_or_else(core);
    KNOWN.set(Some((installed, content)));
    content
}

/// Makes `content` the content the game runs with, in place of the one before: a world brings its
/// own when it opens, and [`core`] takes its place when the player leaves. One program plays one
/// world at a time.
pub fn install(content: &'static Content) {
    *ACTIVE.write().unwrap_or_else(PoisonError::into_inner) = Some(content);
    INSTALLED.fetch_add(1, Ordering::Release);
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]

    use super::*;
    use crate::blocks::state::{BlockStates, tree_states};
    use crate::crafting::recipes::{Grid, Item, craft_in, plan_in};
    use crate::items::stack::ItemStack;
    use crate::scripting::defs::Flammable;
    use crate::scripting::fluids::Enters;

    /// A mod script by the name `name`.
    fn script(name: &str, source: &str) -> ScriptSource {
        (name.to_owned(), source.to_owned())
    }

    /// The base game's content with one mod script added; the errors of the load.
    fn with_mod(source: &str) -> (Content, Vec<ScriptError>) {
        core().extended(&[script("mod", source)])
    }

    /// The items the block `id` may give.
    fn drops_of(content: &Content, id: &str) -> Vec<&'static str> {
        let breaking = content.breaking(id).into_iter();
        breaking
            .flat_map(|about| about.drops.list.iter().map(|drop| drop.item))
            .collect()
    }

    /// A grid of the workbench size with `items` in its top row.
    fn top_row(items: &[&'static str]) -> Grid {
        let mut grid = Grid::workbench();
        for (column, id) in items.iter().enumerate() {
            assert!(grid.put(column, 0, Some(Item::plain(id))));
        }
        grid
    }

    #[test]
    fn the_base_game_scripts_load_without_an_error() {
        // issue 777: the base game's own recipes, items and blocks are scripts.
        let scripts: Vec<ScriptSource> = BuiltIn::scripts()
            .iter()
            .map(|(name, source)| script(name, source))
            .collect();
        let (content, errors) = Content::from_scripts(&scripts);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            content.stones().len(),
            8,
            "stone, cobblestone, five ores, obsidian"
        );
        assert_eq!(
            content.blocks().len(),
            6,
            "dirt, grass block, tilled dirt, sand, gravel, workbench"
        );
        assert!(
            content
                .block("wanderlands:block:sand")
                .is_some_and(|sand| sand.falls)
        );
    }

    // PROTOCOL.md, Joining: two games compare what the digest of the listing says.
    #[test]
    fn a_listing_tells_every_difference_and_no_other() {
        let scripts = BuiltIn::scripts().iter();
        let scripts: Vec<_> = scripts.map(|(name, it)| script(name, it)).collect();
        let (again, _) = Content::from_scripts(&scripts);
        assert!(again.listing() == core().listing(), "the same scripts");
        let gem = |picture: &str| {
            let block = format!(
                r#"block {{ id = "gem:block:gem", tool = "pickaxe", hardness = 3, texture = "{picture}" }}"#
            );
            let (content, errors) = with_mod(&block);
            assert_eq!(errors, vec![]);
            content.listing()
        };
        assert!(gem("gem:block/red") == gem("gem:block/red"));
        assert!(
            gem("gem:block/red") != gem("gem:block/blue"),
            "another look"
        );
        assert!(gem("gem:block/red") != core().listing(), "one block more");
    }

    // game-mechanics/BLOCKS.md, Ids: every block, item, fluid and recipe id of the base game is
    // `wanderlands:kind:descriptor`, and a block is placed from and drops items, never blocks.
    #[test]
    fn every_id_of_the_base_game_is_of_the_current_form_and_of_its_kind() {
        use crate::ids::{IdKind, parse_id};
        let of_kind = |id: &str, kind: IdKind| {
            parse_id(id).is_some_and(|id| id.kind == kind && id.namespace == BASE_NAMESPACE)
        };
        let content = core();
        let ids = (content.blocks().iter().map(|block| block.id))
            .chain(content.stones().iter().map(|stone| stone.id));
        let blocks = ids.flat_map(|block| {
            let drops = drops_of(content, block);
            assert!(!drops.is_empty(), "{block} gives something");
            drops.into_iter().map(move |drop| (block, drop))
        });
        for (block, drop) in blocks {
            assert!(of_kind(block, IdKind::Block), "{block} is a block id");
            assert!(of_kind(drop, IdKind::Item), "{block} drops the item {drop}");
        }
        let items = content
            .items()
            .iter()
            .flat_map(|item| [Some(item.id), item.emptied])
            .flatten()
            .chain(content.recipes().iter().flat_map(Recipe::ids))
            .chain(
                content
                    .furnace_recipes()
                    .iter()
                    .flat_map(|recipe| recipe.input.iter().copied().chain([recipe.output])),
            );
        for item in items {
            assert!(of_kind(item, IdKind::Item), "{item} is an item id");
        }
        let recipes = content
            .recipes()
            .iter()
            .map(|recipe| recipe.id)
            .chain(content.furnace_recipes().iter().map(|recipe| recipe.id));
        for recipe in recipes {
            assert!(
                recipe.is_some_and(|id| of_kind(id, IdKind::Recipe)),
                "{recipe:?} is a recipe id"
            );
        }
    }

    // game-mechanics/BLOCKS.md, Ids: a mod that defines an id of the earlier form gets an error
    // that names the mod and the id.
    #[test]
    fn a_mod_that_defines_an_id_of_the_earlier_form_gets_an_error_naming_the_mod_and_the_id() {
        for (source, id) in [
            (r#"item { id = "gem:ruby" }"#, "gem:ruby"),
            (
                r#"block { id = "gem:ruby_block", tool = "pickaxe", hardness = 3, texture = "t" }"#,
                "gem:ruby_block",
            ),
            (
                r#"stone { id = "gem:ruby_ore", drop = "wanderlands:item:diamond", needs = "any_pickaxe", hardness = 3 }"#,
                "gem:ruby_ore",
            ),
            (
                r#"recipe { id = "gem:wool", pattern = { "SSS" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:wool" }"#,
                "gem:wool",
            ),
            (
                r#"recipe { id = "gem:recipe:sticks", replaces = "wanderlands:workbench", pattern = { "PP", "PP" }, keys = { P = "wanderlands:item:planks" }, output = "wanderlands:item:stick" }"#,
                "wanderlands:workbench",
            ),
            (
                r#"furnace { id = "gem:melted_snow", input = "wanderlands:item:snowball", output = "wanderlands:item:iron_water_bucket" }"#,
                "gem:melted_snow",
            ),
        ] {
            let (content, errors) = with_mod(source);
            assert_eq!(errors.len(), 1, "{source}");
            assert_eq!(errors[0].script, "mod", "the error names the mod");
            assert!(
                errors[0].message.contains(&format!("`{id}`")),
                "the error names {id}: {}",
                errors[0]
            );
            assert_eq!(
                (
                    content.items().len(),
                    content.recipes().len(),
                    content.furnace_recipes().len()
                ),
                (
                    core().items().len(),
                    core().recipes().len(),
                    core().furnace_recipes().len()
                ),
                "{source}: nothing was added"
            );
        }
    }

    #[test]
    fn a_mod_adds_an_item_a_block_and_a_recipe_after_the_built_in_ones() {
        // issue 777: a script can add a recipe, and items and blocks of its own.
        let (content, errors) = with_mod(
            r#"
            item { id = "gem:item:ruby" }
            block { id = "gem:block:ruby_block", tool = "pickaxe", hardness = 3, texture = "gem:block/ruby" }
            recipe { pattern = { "S", "C" },
                     keys = { S = "wanderlands:item:stick", C = "wanderlands:item:cobblestone" },
                     output = "gem:item:ruby", count = 2 }
            "#,
        );
        assert_eq!(errors, vec![]);
        assert!(
            content
                .items()
                .iter()
                .any(|item| item.id == "gem:item:ruby")
        );
        let block = content
            .block("gem:block:ruby_block")
            .expect("the block is defined");
        let place = &content.block_data(block.id).expect("defined").place;
        assert_eq!(
            (
                place.solid,
                place.can_be_placed(),
                drops_of(&content, block.id)
            ),
            (true, true, vec!["gem:item:ruby_block"])
        );
        let grid = {
            let mut grid = Grid::workbench();
            assert!(grid.put(0, 0, Some(Item::plain("wanderlands:item:stick"))));
            assert!(grid.put(0, 1, Some(Item::plain("wanderlands:item:cobblestone"))));
            grid
        };
        assert_eq!(
            craft_in(&content, &grid),
            Some((Item::plain("gem:item:ruby"), 2))
        );
        assert_eq!(
            craft_in(core(), &grid),
            None,
            "the base game alone makes nothing of it"
        );
    }

    #[test]
    fn a_mod_adds_an_ore_that_needs_the_pickaxe_it_names() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools: which pickaxe an ore needs.
        let (content, errors) = with_mod(
            r#"item { id = "gem:item:ruby" }
               stone { id = "gem:block:ruby_ore", drop = "gem:item:ruby", needs = "diamond_pickaxe", hardness = 4 }"#,
        );
        assert_eq!(errors, vec![]);
        let ore = content
            .stone("gem:block:ruby_ore")
            .expect("the ore is defined");
        let about = content.block_data(ore.id).expect("defined");
        assert_eq!(about.place.placeable, None);
        let given = |material| {
            let tool = Tool {
                class: ToolClass::Pickaxe,
                material,
            };
            let breaking = content.breaking(ore.id).expect("it can be broken");
            breaking.given(&BlockStates::new(), Some(tool), || 0)
        };
        assert_eq!(given(Material::Gold), vec![]);
        assert_eq!(
            given(Material::Diamond),
            vec![ItemStack::new("gem:item:ruby", 1)]
        );
        let (_, errors) = with_mod(
            r#"stone { id = "gem:block:x", drop = "gem:item:x", needs = "spoon", hardness = 1 }"#,
        );
        assert_eq!(
            errors.len(),
            1,
            "an unknown pickaxe requirement is an error"
        );
    }

    #[test]
    fn a_mod_block_gives_what_its_list_of_drops_says() {
        // data/scripts/core/blocks.lua, the entries of `drops`; proposals/MODDING.md, Goals.
        let (content, errors) = with_mod(
            r#"block { id = "gem:block:bush", tool = "axe", hardness = 0.7, texture = "t",
                       needs = { class = "axe", materials = { "gold", "iron" } },
                       states = { berries = { 0, 3 } },
                       drops = {
                         { item = "wanderlands:item:flint", count = "berries", when = { berries = 2 } },
                         { item = "wanderlands:item:sapling", tree_type = true, to = { class = "axe", materials = { "gold" } } },
                         { item = "wanderlands:item:stick", count = { 4, 5 }, otherwise = true },
                       } }"#,
        );
        assert_eq!(errors, vec![]);
        let bush = "gem:block:bush";
        let given = |material, berries: &str, roll| {
            let tool = Tool {
                class: ToolClass::Axe,
                material,
            };
            let states = tree_states("pine").with("berries", berries).expect("valid");
            let breaking = content.breaking(bush).expect("it can be broken");
            breaking.given(&states, Some(tool), || roll)
        };
        let flint = ItemStack::new("wanderlands:item:flint", 2);
        let sapling =
            ItemStack::new("wanderlands:item:sapling", 1).with_states(tree_states("pine"));
        let sticks = |count| ItemStack::new("wanderlands:item:stick", count);
        assert_eq!(given(Material::Gold, "2", 0), vec![flint.clone(), sapling]);
        assert_eq!(given(Material::Iron, "2", 0), vec![flint]);
        let counts: BTreeSet<u32> = (0..64)
            .flat_map(|roll| given(Material::Iron, "4", roll))
            .map(|stack| stack.count)
            .collect();
        assert_eq!(counts, BTreeSet::from([4, 5]), "no such number of berries");
        assert!([sticks(4), sticks(5)].contains(&given(Material::Iron, "0", 0)[0]));
        assert_eq!(given(Material::Diamond, "2", 0), vec![], "not collected");
        // game-mechanics/BREAKING-TIMES.md, Hardness and tool speed: 1.5 times the hardness for
        // what collects the block and 5 times for what does not, over the speed of the tool.
        let ticks = |tool| content.break_ticks(bush, tool, GameMode::Survival, Hindered::default());
        let axe = |material| {
            Some(Tool {
                class: ToolClass::Axe,
                material,
            })
        };
        assert_eq!(ticks(None), Some(70), "3.5 s");
        assert_eq!(ticks(axe(Material::Diamond)), Some(9), "0.4375 s");
        assert_eq!(ticks(axe(Material::Iron)), Some(4), "0.175 s");
    }

    #[test]
    fn a_list_of_drops_that_makes_no_sense_is_an_error() {
        // AGENTS.md rules 28 and 35.
        for drops in [
            "7",
            "{ 7 }",
            "{ { item = 'wanderlands:block:dirt' } }",
            "{ { item = 'gem:item:nothing', count = 2 } }",
            "{ { count = 0 } }",
            "{ { count = 65 } }",
            "{ { count = 1.5 } }",
            "{ { count = { 3, 2 } } }",
            "{ { count = { 1 } } }",
            "{ { count = { 1, 1e18 } } }",
            "{ { count = 'berries' } }",
            "{ { when = { berries = 1 } } }",
            "{ { when = { size = 9 } } }",
            "{ { one_in = 0 } }",
            "{ { one_in = 2, chance = 0.5 } }",
            "{ { chance = 0 } }",
            "{ { chance = 0 / 0 } }",
            "{ { chance = 2 } }",
            "{ { to = 'spoon' } }",
            "{ {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {} }",
            "{}, drop = 'wanderlands:item:stick'",
            "{}, states = { size = { 5, 1 } }",
            "{}, states = { ['a b'] = { 0, 1 } }",
        ] {
            let states = if drops.contains("states") {
                ""
            } else {
                "states = { size = { 0, 3 } },"
            };
            let (content, errors) = with_mod(&format!(
                r#"block {{ id = "gem:block:b", tool = "axe", hardness = 1, texture = "t", {states} drops = {drops} }}"#
            ));
            assert_eq!(errors.len(), 1, "{drops}");
            assert!(content.block("gem:block:b").is_none(), "{drops}");
        }
    }

    #[test]
    fn a_falling_block_meets_the_block_of_a_mod_as_it_says() {
        // specification/FALLING-BLOCKS.md, How a block lands; proposals/MODDING.md, Goals.
        for (says, meets) in [
            ("replaceable = true", Meets::Crush),
            ("breaks_falling = true", Meets::Break),
            ("solid = false", Meets::Land),
        ] {
            let (content, errors) = with_mod(&format!(
                r#"block {{ id = "gem:block:b", tool = "axe", hardness = 1, texture = "t", {says} }}"#
            ));
            assert_eq!(errors, vec![], "{says}");
            assert_eq!(content.meets_falling(Some("gem:block:b")), meets, "{says}");
        }
        let gone = core().meets_falling(Some("gem:block:b"));
        assert_eq!(gone, Meets::Land, "the block of a mod that is gone");
    }

    #[test]
    fn water_and_lava_meet_the_block_of_a_mod_as_it_says() {
        // specification/FLUIDS.md, Water sweeps small blocks away; How lava spreads;
        // proposals/MODDING.md, Goals.
        for (says, water, lava) in [
            ("swept_away = true", Enters::Sweep, Enters::Stop),
            ("replaceable = true", Enters::Stop, Enters::Take),
            ("solid = false", Enters::Stop, Enters::Stop),
        ] {
            let (content, errors) = with_mod(&format!(
                r#"block {{ id = "gem:block:b", tool = "axe", hardness = 1, texture = "t", {says} }}"#
            ));
            assert_eq!(errors, vec![], "{says}");
            let id = Some("gem:block:b");
            assert_eq!(content.fluids().water.enters(id), water, "{says}");
            assert_eq!(content.fluids().lava.enters(id), lava, "{says}");
        }
    }

    #[test]
    fn a_mod_block_says_where_it_can_be_and_what_passes_through_it() {
        // data/scripts/core/blocks.lua, What it stands on, what gives way to it and what passes
        // through it; proposals/MODDING.md, Goals.
        let (content, errors) = with_mod(
            r#"block { id = "gem:block:moss", tool = "hoe", hardness = 0, texture = "t",
                       solid = false, opaque = false, dims = 2, replaceable = true,
                       states = { height = { 1, 4 } }, opaque_when = { height = 4 },
                       stands_on = { "wanderlands:block:sapling", solid = true,
                                     except = { "gem:block:slick" } },
                       breaks_with_support = true }
               block { id = "gem:block:slick", tool = "axe", hardness = 1, texture = "t",
                       placeable = false }"#,
        );
        assert_eq!(errors, vec![]);
        let place = |id| &content.block_data(id).expect("defined").place;
        let moss = place("gem:block:moss");
        assert!(!moss.solid && moss.replaceable && moss.breaks_with_support);
        assert!(moss.can_be_placed(), "as every `block` that says nothing");
        assert_eq!(moss.dims, 2);
        let on = moss.stands_on.as_ref().expect("it says so");
        for (ground, solid, takes) in [
            (Some("wanderlands:block:stone"), true, true),
            (Some("wanderlands:block:stone"), false, false),
            (Some("wanderlands:block:sapling"), false, true),
            (Some("gem:block:slick"), true, false),
            (None, false, false),
        ] {
            assert_eq!(on.takes(ground, solid), takes, "{ground:?}, solid: {solid}");
        }
        for (height, passes) in [("1", true), ("3", true), ("4", false), ("9", true)] {
            let states = BlockStates::new().with("height", height).expect("a state");
            assert_eq!(moss.lets_light_through(&states), passes, "{height} high");
        }

        let slick = place("gem:block:slick");
        assert!(slick.solid && !slick.can_be_placed());
        assert!(!slick.lets_light_through(&BlockStates::new()));
    }

    #[test]
    fn what_a_block_says_of_its_place_that_makes_no_sense_is_an_error() {
        // AGENTS.md rules 28 and 35.
        for about in [
            "solid = 1",
            "placeable = 'yes'",
            "dims = 16",
            "dims = -1",
            "space_over = 5",
            "stands_on = 'soil'",
            "stands_on = 7",
            "stands_on = {}",
            "stands_on = { 'wanderlands:item:dirt' }",
            "stands_on = { 'gem:block:nothing' }",
            "stands_on = { solid = true, except = { 'gem:block:nothing' } }",
            "breaks_with_support = true",
            "opaque_when = { size = 3 }, states = { size = { 0, 3 } }",
            "opaque = false, opaque_when = { size = 3 }",
            "opaque = false, opaque_when = { size = 4 }, states = { size = { 0, 3 } }",
        ] {
            let (content, errors) = with_mod(&format!(
                r#"block {{ id = "gem:block:b", tool = "axe", hardness = 1, texture = "t", {about} }}"#
            ));
            assert_eq!(errors.len(), 1, "{about}");
            assert!(content.block("gem:block:b").is_none(), "{about}");
        }
    }

    #[test]
    fn a_mod_says_of_its_items_and_blocks_what_the_base_game_says_of_its_own() {
        // proposals/MODDING.md, Goals: a mod can add items and blocks; the fields are those of
        // data/scripts/core/items.lua and blocks.lua.
        let (content, errors) = with_mod(
            r#"item { id = "gem:item:ruby", name = "big ruby", picture = "gem:item/red_ruby",
                      food = { hunger = 2, can_poison = true }, fuel = 40, damage = 3.5 }
               item { id = "gem:item:ruby_axe", tool = { class = "axe", material = "iron", uses = 7 } }
               item { id = "gem:item:plain_axe", tool = { class = "axe", material = "iron" } }
               block { id = "gem:block:ruby_block", tool = "pickaxe", hardness = 3, texture = "t",
                       sound = "glass", light = 6, survives_blast = true,
                       flammable = { spread = 7, burn = 8 } }"#,
        );
        assert_eq!(errors, vec![]);
        let ruby = content.item("gem:item:ruby").expect("the item is defined");
        let any = BlockStates::new();
        assert_eq!(ruby.name.and_then(|name| name.of(&any)), Some("big ruby"));
        assert_eq!(
            ruby.picture.and_then(|picture| picture.of(&any)),
            Some("gem:item/red_ruby")
        );
        assert_eq!(
            (ruby.food.map(|f| (f.hunger, f.can_poison)), ruby.fuel),
            (Some((2, true)), Some(40))
        );
        assert_eq!(content.damage("gem:item:ruby"), Some(3.5));
        assert_eq!(content.uses("gem:item:ruby_axe"), Some(7), "its own uses");
        let iron_axe = "wanderlands:item:iron_axe";
        assert_eq!(
            (
                content.uses("gem:item:plain_axe"),
                content.damage("gem:item:plain_axe")
            ),
            (content.uses(iron_axe), content.damage(iron_axe)),
            "a tool that says nothing is like every tool of its material"
        );
        let block = content.block_data("gem:block:ruby_block").expect("defined");
        assert_eq!(block.sound, Some(crate::blocks::material::Material::Glass));
        assert_eq!(
            (block.light, block.survives_blast, block.flammable),
            (6, true, Some(Flammable { spread: 7, burn: 8 }))
        );
    }

    #[test]
    fn a_mod_recipe_may_use_every_item_of_the_item_list() {
        // specification/RECIPES.md, Recipes of mods: a mod's recipe uses the items that exist.
        for stack in crate::items::list::every_item(core()) {
            let (_, errors) = with_mod(&format!(
                r#"recipe {{ pattern = {{ "X.X", "...", "X.X" }}, keys = {{ X = "{}" }},
                             output = "wanderlands:item:stick" }}"#,
                stack.id
            ));
            assert_eq!(errors, vec![], "{}", stack.id);
        }
    }

    /// The inventory grid filled with four planks: the workbench recipe.
    fn four_planks() -> Grid {
        let mut grid = Grid::inventory();
        for (column, row) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            assert!(grid.put(column, row, Some(Item::plain("wanderlands:item:planks"))));
        }
        grid
    }

    #[test]
    fn a_mod_recipe_that_matches_a_built_in_ones_grid_is_an_error_and_neither_is_used() {
        // specification/RECIPES.md, Recipes of mods: the error names both recipes and where each
        // comes from, and neither recipe is used.
        let (content, errors) = with_mod(
            r#"recipe { id = "gem:recipe:sticks", pattern = { "PP", "PP" },
                        keys = { P = "wanderlands:item:planks" },
                        output = "wanderlands:item:stick", count = 64 }"#,
        );
        assert_eq!(errors.len(), 1, "{errors:?}");
        let message = &errors[0].message;
        for named in [
            "gem:recipe:sticks",
            "`mod`",
            "wanderlands:recipe:workbench",
            "wanderlands:core/recipes",
        ] {
            assert!(message.contains(named), "{named} in {message}");
        }
        assert_eq!(craft_in(&content, &four_planks()), None);
    }

    #[test]
    fn a_mod_replaces_a_built_in_recipe_it_names() {
        // specification/RECIPES.md, Recipes of mods.
        let (content, errors) = with_mod(
            r#"recipe { id = "gem:recipe:sticks", replaces = "wanderlands:recipe:workbench",
                        pattern = { "PP", "PP" }, keys = { P = "wanderlands:item:planks" },
                        output = "wanderlands:item:stick", count = 64 }"#,
        );
        assert_eq!(errors, vec![]);
        assert_eq!(
            craft_in(&content, &four_planks()),
            Some((Item::plain("wanderlands:item:stick"), 64))
        );
        assert_eq!(
            craft_in(core(), &four_planks()),
            Some((Item::plain("wanderlands:item:workbench"), 1)),
            "the base game alone is unchanged"
        );
    }

    #[test]
    fn a_mod_creature_whose_hits_would_never_land_is_an_error_that_names_it() {
        // AGENTS.md rule 35. A strike that is over before its hit lands never hurts.
        let lands_after = core().strikes().lands_after;
        for (every, fits) in [(lands_after, false), (lands_after + 1, true)] {
            let (content, errors) = with_mod(&format!(
                "creature {{ id = 'gem:creature:golem', nature = 'hostile', health = 30,
                   grown = {{ model = 'gem:model/creature/golem', width = 0.9, height = 2,
                             hit = {{ 1, 1, 2 }} }},
                   strikes = {{ damage = 7, every = {every} }} }}"
            ));
            assert_eq!(content.creature("gem:creature:golem").is_some(), fits);
            let named = |error: &ScriptError| error.message.contains("gem:creature:golem");
            assert_eq!(errors.iter().any(named), !fits, "every {every}: {errors:?}");
        }
    }

    #[test]
    fn a_mod_cannot_define_what_already_exists_or_use_the_base_namespace() {
        // game-mechanics/BLOCKS.md, Ids: a feature pack's namespace is not the base game's.
        for source in [
            r#"item { id = "wanderlands:item:stick" }"#,
            r#"item { id = "wanderlands:item:new_thing" }"#,
            r#"block { id = "wanderlands:block:sand", tool = "shovel", hardness = 1, texture = "x" }"#,
            r#"item { id = "gem:item:a" } item { id = "gem:item:a" }"#,
        ] {
            let (content, errors) = with_mod(source);
            assert_eq!(errors.len(), 1, "{source}");
            assert_eq!(errors[0].script, "mod", "the error names the script");
            assert_eq!(
                (
                    content.items().len(),
                    content.recipes().len(),
                    content.furnace_recipes().len()
                ),
                (
                    core().items().len(),
                    core().recipes().len(),
                    core().furnace_recipes().len()
                ),
                "{source}: nothing was added"
            );
        }
    }

    // specification/WORLD.md, Seeds and generation: a feature pack never changes what world
    // generation places, so a mod defines no vein, not even of a block of the base game.
    #[test]
    fn only_the_base_game_says_what_lies_in_the_ground() {
        let vein = r#"vein { block = "wanderlands:block:coal_ore", size = { 3, 8 },
                             tries = { 1, 2 }, levels = { 0, 192 }, spread = "uniform" }"#;
        let (content, errors) = with_mod(vein);
        assert_eq!(errors.len(), 1);
        assert_eq!(content.veins(), core().veins());
        // The same line is right in a script of the base game, and wrong with any of these.
        let trusted = |source: &str| {
            let blocks = r#"stone { id = "wanderlands:block:coal_ore", needs = "any_pickaxe",
                                    drop = "wanderlands:item:coal", hardness = 3 }"#;
            let scripts = [script("blocks", blocks), script("ores", source)];
            let (content, errors) = Content::from_scripts(&scripts);
            (content.veins().len(), errors.len())
        };
        assert_eq!(trusted(vein), (1, 0));
        for (right, wrong) in [
            ("coal_ore", "no_such_block"),
            ("{ 3, 8 }", "{ 8, 3 }"),
            ("{ 3, 8 }", "{ 3, 1e9 }"),
            ("{ 1, 2 }", "{ 0, 2 }"),
            ("{ 1, 2 }", "2"),
            ("{ 0, 192 }", "{ -1, 192 }"),
            ("{ 0, 192 }", "{ 0, 256 }"),
            ("\"uniform\"", "\"everywhere\""),
            ("spread", "chance = 101, spread"),
        ] {
            let source = vein.replace(right, wrong);
            assert_eq!(trusted(&source), (0, 1), "`{source}` must be an error");
        }
    }

    #[test]
    fn a_second_mod_cannot_redefine_what_the_first_defined() {
        let scripts = [
            script("first", r#"item { id = "gem:item:ruby" }"#),
            script("second", r#"item { id = "gem:item:ruby" }"#),
        ];
        let (content, errors) = core().extended(&scripts);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].script, "second");
        assert_eq!(
            content
                .items()
                .iter()
                .filter(|item| item.id == "gem:item:ruby")
                .count(),
            1
        );
    }

    #[test]
    fn a_mod_recipe_may_only_use_items_that_exist() {
        let (content, errors) = with_mod(
            r#"item { id = "gem:item:ruby" }
               recipe { pattern = { "R" }, keys = { R = "gem:item:ruby" }, output = "gem:item:nothing" }"#,
        );
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].message.contains("gem:item:nothing"),
            "{}",
            errors[0]
        );
        assert!(
            !content
                .items()
                .iter()
                .any(|item| item.id == "gem:item:ruby"),
            "a script that fails adds none of its definitions"
        );
    }

    #[test]
    fn bad_definitions_give_an_error_and_no_crash() {
        let cases = [
            r#"item { }"#,
            r#"item { id = 5 }"#,
            r#"item { id = "Gem:Ruby" }"#,
            r#"item { id = "gem:item:x", tool = { class = "spoon", material = "wood" } }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 0.55, texture = "t" }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 99, texture = "t" }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 1, texture = "t", light = 16 }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 1, texture = "t", side = "s" }"#,
            r#"recipe { pattern = { "S", "SS" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:stick" }"#,
            r#"recipe { pattern = { "S" }, keys = { }, output = "wanderlands:item:stick" }"#,
            r#"recipe { pattern = { "." }, keys = { }, output = "wanderlands:item:stick" }"#,
            r#"recipe { pattern = { "S" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:stick", count = 65 }"#,
            r#"recipe { pattern = { "S" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:stick", count = 0 }"#,
            r#"recipe { pattern = { "S" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:stick", count = 1.5 }"#,
            r#"recipe { pattern = { "SSSS" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:stick" }"#,
            r#"recipe { pattern = { "S" }, keys = { S = "wanderlands:item:stick" }, output = { variants = { a = "wanderlands:item:stick" } } }"#,
            r#"recipe { pattern = { "S" }, keys = { S = 7 }, output = "wanderlands:item:stick" }"#,
            r#"recipe { pattern = { "V" }, keys = { V = { variants = { red = "wanderlands:item:stick", blue = "wanderlands:item:wool" } } }, output = { variants = { red = "wanderlands:item:stick" } } }"#,
            r#"recipe "not a table""#,
            r#"item { id = "gem:item:x", name = "" }"#,
            r#"item { id = "gem:item:x", name = { oak = "oak x" } }"#,
            r#"item { id = "gem:item:x", states = { "tree_type" }, picture = { fir = "gem:item/x" } }"#,
            r#"item { id = "gem:item:x", food = { hunger = 0 } }"#,
            r#"item { id = "gem:item:x", food = { hunger = 21 } }"#,
            r#"item { id = "gem:item:x", food = { can_poison = true } }"#,
            r#"item { id = "gem:item:x", fuel = -1 }"#,
            r#"item { id = "gem:item:x", fuel = 0 / 0 }"#,
            r#"item { id = "gem:item:x", damage = -1 }"#,
            r#"item { id = "gem:item:x", damage = 1 / 0 }"#,
            r#"item { id = "gem:item:x", tool = { class = "axe", material = "wood", uses = 0 } }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 1, texture = "t", sound = "loud" }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 1, texture = "t", flammable = true }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 1, texture = "t", flammable = { spread = 5 } }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 1, texture = "t", rare_drop = { item = "wanderlands:item:stick" } }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", hardness = 1, texture = "t", rare_drop = { item = "gem:item:nothing", one_in = 2 } }"#,
            r#"block { id = "gem:block:b", tool = "pickaxe", texture = "t" }"#,
            r#"block { id = "gem:block:b", hardness = 1, texture = "t" }"#,
            r#"stone { id = "gem:block:b", hardness = 1, drop = "wanderlands:item:stick" }"#,
            r#"stone { id = "gem:block:b", hardness = 1, needs = "any_pickaxe" }"#,
            r#"block { id = "gem:block:b", tool = "axe", hardness = 1, texture = "t", needs = { class = "axe", materials = {} } }"#,
            r#"block { id = "gem:block:b", tool = "axe", hardness = 1, texture = "t", felled = { state = "grown", tool = "axe" } }"#,
            r#"properties { id = "gem:block:b", sound = "stone" }"#,
            r#"properties { id = "wanderlands:block:torch", light = 3 }"#,
            r#"tool_material { name = "wood", speed = 1000, uses = 1000 }"#,
            r#"creature { id = "gem:creature:x" }"#,
            r#"creature { id = "gem:item:x", nature = "hostile", health = 1, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "wanderlands:creature:cow", nature = "friendly", health = 1, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "grumpy", health = 1, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 0 / 0, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, grown = { model = "m", width = 1.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, grown = { model = "m", width = 0.5, height = 1, hit = { 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "friendly", health = 1, home = { "moon" }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "friendly", health = 1, hunts = { speed = 1, sees = 1 }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "bird", health = 1, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, strikes = { damage = { easy = 1 }, every = 20 }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, strikes = { damage = 1, every = 1 }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, drops = { { item = "gem:item:nothing" } }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, drops = { { item = "wanderlands:item:bone", cooked = "gem:item:nothing" } }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, drops = { { item = "wanderlands:item:bone", count = { 3, 1 } } }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"creature { id = "gem:creature:x", nature = "hostile", health = 1, gait = { stride = 0, motions = {} }, grown = { model = "m", width = 0.5, height = 1, hit = { 1, 1, 1 } } }"#,
            r#"item { id = "gem:item:full", emptied = "wanderlands:item:iron_bucket" }"#,
            r#"recipe { loose = { { item = "wanderlands:item:stick", leaves = "emptied" } }, output = "wanderlands:item:wool" }"#,
            r#"recipe { loose = { { item = "wanderlands:item:stick", count = 10 } }, output = "wanderlands:item:wool" }"#,
            r#"recipe { pattern = { "SS" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:wooden_stairs" }"#,
            r#"recipe { pattern = { "SS" }, keys = { S = { item = "wanderlands:item:stick", state = { tree_type = "oak" } } }, output = "wanderlands:item:wool" }"#,
            r#"recipe { id = "wanderlands:recipe:x", pattern = { "SSS" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:wool" }"#,
            r#"recipe { id = "gem:recipe:x", replaces = "wanderlands:recipe:no_such_recipe", pattern = { "SSS" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:wool" }"#,
            r#"recipe { id = "gem:recipe:x", pattern = { "SSS" }, keys = { S = "wanderlands:item:stick" }, output = "wanderlands:item:wool" }
               recipe { id = "gem:recipe:x", pattern = { "WWW" }, keys = { W = "wanderlands:item:wool" }, output = "wanderlands:item:stick" }"#,
        ];
        for source in cases {
            let (content, errors) = with_mod(source);
            assert_eq!(errors.len(), 1, "`{source}` must be an error");
            assert_eq!(
                content.creatures().len(),
                core().creatures().len(),
                "`{source}`"
            );
            assert_eq!(
                content.recipes().len(),
                core().recipes().len(),
                "`{source}`"
            );
        }
    }

    #[test]
    fn a_recipe_takes_loose_inputs_in_any_slots_and_leaves_what_it_says() {
        // specification/RECIPES.md, What a recipe is: some recipes accept the inputs in any
        // arrangement, and an input may leave an item behind in the grid.
        let (content, errors) = with_mod(
            r#"item { id = "gem:item:jar" } item { id = "gem:item:candy" }
               item { id = "gem:item:honey_jar", stacks = false, emptied = "gem:item:jar" }
               recipe { loose = { { item = "gem:item:honey_jar", leaves = "emptied" },
                                  { item = "wanderlands:item:stick", count = 2 } },
                        output = "gem:item:candy" }"#,
        );
        assert_eq!(errors, vec![]);
        let mut grid = Grid::workbench();
        assert!(grid.put(2, 0, Some(Item::plain("wanderlands:item:stick"))));
        assert!(grid.put(0, 1, Some(Item::plain("gem:item:honey_jar"))));
        assert!(grid.put(1, 2, Some(Item::plain("wanderlands:item:stick"))));
        let craft = plan_in(&content, &grid).expect("the grid makes candy");
        assert_eq!(
            (craft.item, craft.count),
            (Item::plain("gem:item:candy"), 1)
        );
        let mut uses = craft.uses;
        uses.sort_by_key(|used| used.slot);
        let leaves: Vec<_> = uses.iter().map(|used| (used.slot, used.leaves)).collect();
        assert_eq!(
            leaves,
            [(2, None), (3, Some("gem:item:jar")), (7, None)],
            "one item from each slot; the jar is left where the honey jar lay"
        );
        assert!(grid.put(1, 1, Some(Item::plain("wanderlands:item:stick"))));
        assert_eq!(craft_in(&content, &grid), None, "a third stick is too many");
    }

    #[test]
    fn an_output_may_give_a_tree_type_and_takes_planks_of_every_tree_type() {
        // specification/RECIPES.md, What a recipe is: an output may give a state, such as a tree
        // type; Tree types in recipes: a recipe takes planks of every tree type, mixed.
        let (content, errors) = with_mod(
            r#"recipe { id = "gem:recipe:birch_logs", pattern = { "P.P" },
                        keys = { P = "wanderlands:item:planks" },
                        output = { id = "wanderlands:item:log", state = { tree_type = "birch" } } }"#,
        );
        assert_eq!(errors, vec![]);
        let mut grid = Grid::workbench();
        assert!(grid.put(0, 0, Some(Item::planks(TreeType::Oak))));
        assert!(grid.put(2, 0, Some(Item::planks(TreeType::Pine))));
        assert_eq!(
            craft_in(&content, &grid),
            Some((Item::log(TreeType::Birch), 1))
        );
    }

    #[test]
    fn a_mod_recipe_that_asks_for_one_tree_type_is_an_error_and_not_used() {
        // specification/RECIPES.md, Recipes of mods: a recipe that asks for an item of one
        // particular tree type is a load error that names the recipe and the mod, and the
        // recipe is not used.
        let (content, errors) = with_mod(
            r#"item { id = "gem:item:oak_box" }
               recipe { id = "gem:recipe:oak_box", pattern = { "P.P" },
                        keys = { P = { item = "wanderlands:item:planks", state = { tree_type = "oak" } } },
                        output = "gem:item:oak_box" }"#,
        );
        assert_eq!(errors.len(), 1, "{errors:?}");
        let error = errors.first().map(ToString::to_string).unwrap_or_default();
        assert!(
            error.contains("mod") && error.contains("gem:recipe:oak_box"),
            "the error names the mod and the recipe: {error}"
        );
        let mut grid = Grid::workbench();
        assert!(grid.put(0, 0, Some(Item::planks(TreeType::Oak))));
        assert!(grid.put(2, 0, Some(Item::planks(TreeType::Oak))));
        assert_eq!(craft_in(&content, &grid), None, "the recipe is not used");
    }

    #[test]
    fn a_mod_adds_a_furnace_recipe_and_replaces_one_it_names() {
        // specification/RECIPES.md, Recipes of mods: a mod adds and replaces furnace recipes
        // like crafting recipes.
        let (content, errors) = with_mod(
            r#"furnace { id = "gem:recipe:melted_snow", input = "wanderlands:item:snowball",
                         output = "wanderlands:item:iron_water_bucket" }
               furnace { id = "gem:recipe:sand_to_stone", replaces = "wanderlands:recipe:glass",
                         input = "wanderlands:item:sand", output = "wanderlands:item:stone" }"#,
        );
        assert_eq!(errors, vec![]);
        assert_eq!(
            content.smelted("wanderlands:item:snowball"),
            Some("wanderlands:item:iron_water_bucket")
        );
        assert_eq!(
            content.smelted("wanderlands:item:sand"),
            Some("wanderlands:item:stone")
        );
        assert_eq!(core().smelted("wanderlands:item:snowball"), None);
    }

    #[test]
    fn a_mod_furnace_recipe_that_takes_a_built_in_ones_input_is_an_error_and_neither_is_used() {
        // specification/RECIPES.md, Recipes of mods.
        let (content, errors) = with_mod(
            r#"furnace { id = "gem:recipe:sand", input = "wanderlands:item:sand", output = "wanderlands:item:stone" }"#,
        );
        assert_eq!(errors.len(), 1, "{errors:?}");
        for named in ["gem:recipe:sand", "wanderlands:recipe:glass"] {
            assert!(errors[0].message.contains(named), "{named}: {}", errors[0]);
        }
        assert_eq!(content.smelted("wanderlands:item:sand"), None);
    }

    #[test]
    fn without_the_script_of_carrying_no_item_is_lost() {
        // AGENTS.md rule 28. No spec says what holds then.
        let content = Content::empty();
        assert_eq!(content.stack_limit("wanderlands:item:dirt"), 64);
        let rules = content.carrying();
        assert!(rules.picks_up_within < 0.0, "not even what is touched");
        assert_eq!((rules.item_lies, rules.arrow_lies), (u32::MAX, u32::MAX));
    }

    #[test]
    fn a_broken_mod_is_reported_by_name_and_the_next_mod_still_loads() {
        let scripts = [
            script("broken", "this is not lua"),
            script("loops", "while true do end"),
            script("good", r#"item { id = "gem:item:ruby" }"#),
        ];
        let (content, errors) = core().extended(&scripts);
        let names: Vec<_> = errors.iter().map(|error| error.script.as_str()).collect();
        assert_eq!(names, ["broken", "loops"]);
        assert!(
            content
                .items()
                .iter()
                .any(|item| item.id == "gem:item:ruby")
        );
    }

    #[test]
    fn a_mod_cannot_reach_the_files_or_the_programs_of_the_machine() {
        // AGENTS.md rule 35, issue 777: no access to files, the network or other programs.
        for source in [
            r#"io.open("/etc/hostname")"#,
            r#"os.execute("true")"#,
            r#"dofile("/etc/hostname")"#,
            r#"require("os")"#,
            r#"loadfile("/etc/hostname")"#,
        ] {
            let (content, errors) =
                with_mod(&format!("{source} item {{ id = \"gem:item:escaped\" }}"));
            assert_eq!(errors.len(), 1, "{source}");
            assert!(
                !content
                    .items()
                    .iter()
                    .any(|item| item.id == "gem:item:escaped"),
                "{source}"
            );
        }
    }

    #[test]
    fn a_script_may_define_only_so_many_things() {
        let source = format!(
            "for i = 1, {} do item {{ id = 'gem:item:i' .. i }} end",
            MAX_DEFINITIONS + 1
        );
        let (_, errors) = with_mod(&source);
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn a_recipe_by_variant_follows_the_variant_of_its_slots() {
        // game-mechanics/RECIPES.md, Tool materials: one material per tool.
        let (content, errors) = with_mod(
            r#"item { id = "gem:item:ruby" } item { id = "gem:item:a" } item { id = "gem:item:b" }
               recipe { pattern = { "VV" },
                        keys = { V = { variants = { red = "gem:item:ruby", blue = "gem:item:a" } } },
                        output = { variants = { red = "gem:item:b", blue = "wanderlands:item:stick" } } }"#,
        );
        assert_eq!(errors, vec![]);
        assert_eq!(
            craft_in(&content, &top_row(&["gem:item:ruby", "gem:item:ruby"])),
            Some((Item::plain("gem:item:b"), 1))
        );
        assert_eq!(
            craft_in(&content, &top_row(&["gem:item:a", "gem:item:a"])),
            Some((Item::plain("wanderlands:item:stick"), 1))
        );
        assert_eq!(
            craft_in(&content, &top_row(&["gem:item:ruby", "gem:item:a"])),
            None,
            "two variants"
        );
    }
}

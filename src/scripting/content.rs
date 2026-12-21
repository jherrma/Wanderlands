//! The content scripts define: items, the block table and crafting recipes (issue 777, a spike).
//!
//! A definition script calls three functions the game gives it: `item{...}`, `block{...}` and
//! `recipe{...}`. They only record what the script defines; the script cannot reach anything else
//! (`AGENTS.md` rule 35). The base game's own content is such scripts, built into the program
//! (`data/scripts/core/`), and a mod is a script of the same kind that adds to it. A mod can add
//! content but never replace any: its ids live in its own namespace, an id that exists is never
//! defined again, and its recipes come after the base game's, so a grid the base game's recipes
//! make is always made by them.
//!
//! The definition formats are written in `data/scripts/core/`, which uses every one of them.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock, PoisonError, RwLock};

use mlua::{Lua, Table, Value};

use super::{Script, ScriptError};
use crate::assets::built_in::BuiltIn;
use crate::blocks::def::{BlockDef, SideAndBottom};
use crate::blocks::times::Hardness;
use crate::crafting::recipes::{Key, Out, Recipe};
use crate::ids::{BASE_NAMESPACE, is_valid_id};
use crate::items::tools::{Material, Tool, ToolClass};

/// The most things one script may define, so that a script cannot fill the memory with
/// definitions (the ids and names of definitions are kept for as long as the program runs).
pub const MAX_DEFINITIONS: usize = 1000;

/// The longest name of a texture.
const MAX_TEXTURE_NAME: usize = 128;

/// The largest crafting grid is 3 by 3.
const MAX_PATTERN: usize = 3;

/// An item a script defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemDef {
    pub id: &'static str,
    /// Which tool the item is, if it is one.
    pub tool: Option<Tool>,
}

/// The content of the game: what the base game's scripts and the loaded mods define.
#[derive(Debug, Clone, Default)]
pub struct Content {
    items: Vec<ItemDef>,
    blocks: Vec<&'static BlockDef>,
    block_by_id: HashMap<&'static str, &'static BlockDef>,
    recipes: Vec<Recipe>,
}

/// One name and source of a definition script.
pub type ScriptSource = (String, String);

/// Keeps one copy of every id and name for as long as the program runs, so that definitions can
/// hold `&'static str` like the game's own constants. A script may define at most
/// [`MAX_DEFINITIONS`] things, and each name is kept once.
fn intern(text: &str) -> &'static str {
    static POOL: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut pool = POOL
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = pool.get(text) {
        return known;
    }
    let kept: &'static str = Box::leak(text.to_owned().into_boxed_str());
    pool.insert(kept);
    kept
}

/// What a script defined, before it is checked against the rest of the content.
#[derive(Default)]
struct Draft {
    items: Vec<ItemDef>,
    blocks: Vec<BlockDef>,
    recipes: Vec<Recipe>,
}

impl Draft {
    fn count(&self) -> usize {
        self.items.len() + self.blocks.len() + self.recipes.len()
    }
}

fn bad(message: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(message.to_string())
}

fn string_of(value: Value, what: &str) -> mlua::Result<String> {
    match value {
        Value::String(text) => Ok(text.to_str()?.to_owned()),
        _ => Err(bad(format!("{what} must be text"))),
    }
}

fn required_string(table: &Table, key: &str) -> mlua::Result<String> {
    string_of(table.get::<Value>(key)?, key)
}

fn optional_string(table: &Table, key: &str) -> mlua::Result<Option<String>> {
    match table.get::<Value>(key)? {
        Value::Nil => Ok(None),
        value => string_of(value, key).map(Some),
    }
}

fn optional_bool(table: &Table, key: &str, default: bool) -> mlua::Result<bool> {
    match table.get::<Value>(key)? {
        Value::Nil => Ok(default),
        Value::Boolean(flag) => Ok(flag),
        _ => Err(bad(format!("{key} must be true or false"))),
    }
}

fn number_of(value: Value, what: &str) -> mlua::Result<f64> {
    match value {
        // Whole numbers of any size read as the number they are; the checks below bound them.
        Value::Integer(whole) => Ok(whole as f64),
        Value::Number(number) if number.is_finite() => Ok(number),
        _ => Err(bad(format!("{what} must be a number"))),
    }
}

fn valid_id(id: &str, what: &str) -> mlua::Result<&'static str> {
    if is_valid_id(id) {
        Ok(intern(id))
    } else {
        Err(bad(format!("{what} `{id}` is not a valid id")))
    }
}

fn tool_class(name: &str) -> mlua::Result<ToolClass> {
    match name {
        "pickaxe" => Ok(ToolClass::Pickaxe),
        "axe" => Ok(ToolClass::Axe),
        "shovel" => Ok(ToolClass::Shovel),
        "hoe" => Ok(ToolClass::Hoe),
        "sword" => Ok(ToolClass::Sword),
        "scissors" => Ok(ToolClass::Scissors),
        _ => Err(bad(format!("`{name}` is not a tool class"))),
    }
}

fn tool_material(name: &str) -> mlua::Result<Material> {
    match name {
        "wood" => Ok(Material::Wood),
        "stone" => Ok(Material::Stone),
        "copper" => Ok(Material::Copper),
        "iron" => Ok(Material::Iron),
        "gold" => Ok(Material::Gold),
        "diamond" => Ok(Material::Diamond),
        _ => Err(bad(format!("`{name}` is not a tool material"))),
    }
}

fn texture_name(text: String, what: &str) -> mlua::Result<&'static str> {
    if text.is_empty() || text.len() > MAX_TEXTURE_NAME {
        return Err(bad(format!("{what} is not a texture name")));
    }
    Ok(intern(&text))
}

fn parse_item(table: &Table) -> mlua::Result<ItemDef> {
    let id = valid_id(&required_string(table, "id")?, "the item")?;
    let tool = match table.get::<Value>("tool")? {
        Value::Nil => None,
        Value::Table(tool) => Some(Tool {
            class: tool_class(&required_string(&tool, "class")?)?,
            material: tool_material(&required_string(&tool, "material")?)?,
        }),
        _ => return Err(bad("tool must be a table with a class and a material")),
    };
    Ok(ItemDef { id, tool })
}

fn parse_block(table: &Table) -> mlua::Result<BlockDef> {
    let id = valid_id(&required_string(table, "id")?, "the block")?;
    let light = match table.get::<Value>("light")? {
        Value::Nil => 0.0,
        value => number_of(value, "light")?,
    };
    if !(0.0..=15.0).contains(&light) || light.fract() != 0.0 {
        return Err(bad("light must be a whole number from 0 to 15"));
    }
    let tenths = number_of(table.get::<Value>("hardness")?, "hardness")? * 10.0;
    if !(0.0..=500.0).contains(&tenths) || (tenths - tenths.round()).abs() > 1e-6 {
        return Err(bad("hardness must be from 0 to 50, in steps of 0.1"));
    }
    let drop = match optional_string(table, "drop")? {
        Some(drop) => valid_id(&drop, "the drop")?,
        None => id,
    };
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
    Ok(BlockDef {
        id,
        solid: optional_bool(table, "solid", true)?,
        opaque: optional_bool(table, "opaque", true)?,
        placeable: optional_bool(table, "placeable", true)?,
        // Checked above to be a whole number from 0 to 15.
        light: light as u8,
        falls: optional_bool(table, "falls", false)?,
        drop,
        faster_with: tool_class(&required_string(table, "tool")?)?,
        hardness: Hardness::from_tenths(tenths.round() as u32),
        texture: Some(texture),
        faces,
    })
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

fn parse_key(value: Value) -> mlua::Result<Key> {
    match value {
        Value::String(id) => Ok(Key::Ids(vec![valid_id(&id.to_str()?, "the item")?])),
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
            match optional_string(&table, "tree")?.as_deref() {
                None => Ok(Out::Id(id)),
                Some("same") => Ok(Out::Tree(id)),
                Some(_) => Err(bad("tree can only be \"same\"")),
            }
        }
        _ => Err(bad("output is an item id or a table")),
    }
}

fn parse_recipe(table: &Table) -> mlua::Result<Recipe> {
    let mut pattern = Vec::new();
    match table.get::<Value>("pattern")? {
        Value::Table(rows) => {
            for row in rows.sequence_values::<String>() {
                pattern.push(row?);
            }
        }
        _ => return Err(bad("pattern must be a list of rows")),
    }
    let width = pattern.first().map_or(0, String::len);
    if pattern.is_empty()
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
        Value::Table(table) => {
            for pair in table.pairs::<String, Value>() {
                let (letter, value) = pair?;
                match letter.as_bytes() {
                    [letter] if *letter != b'.' && letter.is_ascii_graphic() => {
                        keys.push((*letter, parse_key(value)?));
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
    if !anything {
        return Err(bad("a pattern needs at least one item"));
    }
    let count = match table.get::<Value>("count")? {
        Value::Nil => 1.0,
        value => number_of(value, "count")?,
    };
    if count.fract() != 0.0 || !(1.0..=super::craft::MAX_COUNT as f64).contains(&count) {
        return Err(bad(format!(
            "count must be a whole number from 1 to {}",
            super::craft::MAX_COUNT
        )));
    }
    let output = parse_out(table.get::<Value>("output")?)?;
    let recipe = Recipe {
        pattern,
        keys,
        output,
        count: count as u32,
    };
    recipe.check_variants().map_err(bad)?;
    Ok(recipe)
}

/// Runs the definition script `name` and returns what it defined.
fn run(name: &str, source: &str) -> Result<Draft, ScriptError> {
    use std::cell::RefCell;
    use std::rc::Rc;

    let draft = Rc::new(RefCell::new(Draft::default()));
    fn define<T>(
        lua: &Lua,
        draft: &Rc<RefCell<Draft>>,
        global: &str,
        add: impl Fn(&mut Draft, T) + 'static,
        parse: impl Fn(&Table) -> mlua::Result<T> + 'static,
    ) -> mlua::Result<()> {
        let draft = Rc::clone(draft);
        let function = lua.create_function(move |_, table: Table| {
            let thing = parse(&table)?;
            let mut draft = draft.borrow_mut();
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
    Script::load_with(name, source, |lua| {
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
            "block",
            |d, block| d.blocks.push(block),
            parse_block,
        )?;
        define(
            lua,
            &draft,
            "recipe",
            |d, recipe| d.recipes.push(recipe),
            parse_recipe,
        )
    })?;
    Ok(draft.take())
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
        Content::empty().with_scripts(scripts, true)
    }

    /// This content with the scripts `scripts` added, as a mod's scripts are: in a namespace of
    /// their own, defining nothing that exists, making and taking only items that exist. A script
    /// that fails is left out and reported, with its name; the others still load.
    pub fn extended(&self, scripts: &[ScriptSource]) -> (Content, Vec<ScriptError>) {
        self.clone().with_scripts(scripts, false)
    }

    fn with_scripts(
        mut self,
        scripts: &[ScriptSource],
        trusted: bool,
    ) -> (Content, Vec<ScriptError>) {
        let mut errors = Vec::new();
        for (name, source) in scripts {
            let result = run(name, source).and_then(|draft| {
                self.accept(draft, trusted)
                    .map_err(|message| ScriptError::new(name, message))
            });
            if let Err(error) = result {
                errors.push(error);
            }
        }
        (self, errors)
    }

    /// Adds what a script defined, all of it or, when any of it is not allowed, none of it.
    fn accept(&mut self, draft: Draft, trusted: bool) -> Result<(), String> {
        let mut added = Content {
            items: self.items.clone(),
            blocks: self.blocks.clone(),
            block_by_id: self.block_by_id.clone(),
            recipes: self.recipes.clone(),
        };
        let mut known: HashSet<&'static str> = self.known_ids();
        let new_ids = draft
            .items
            .iter()
            .map(|item| item.id)
            .chain(draft.blocks.iter().map(|block| block.id));
        let mut defined = HashSet::new();
        for id in new_ids {
            if !defined.insert(id) || known.contains(id) && !trusted {
                return Err(format!("`{id}` is already defined"));
            }
            let namespace = id.split_once(':').map_or("", |(namespace, _)| namespace);
            if !trusted && namespace == BASE_NAMESPACE {
                return Err(format!("`{id}` is in the namespace of the base game"));
            }
        }
        known.extend(defined);
        for recipe in &draft.recipes {
            if !trusted {
                for id in recipe.ids() {
                    if !known.contains(id) {
                        return Err(format!("a recipe uses `{id}`, which is not a known item"));
                    }
                }
            }
        }
        added.items.extend(draft.items);
        for block in draft.blocks {
            let block: &'static BlockDef = Box::leak(Box::new(block));
            added.blocks.push(block);
            added.block_by_id.insert(block.id, block);
        }
        added.recipes.extend(draft.recipes);
        *self = added;
        Ok(())
    }

    /// Every id the content defines or has a recipe take or make, and the ids of the game's
    /// code (`crate::crafting::recipes::code_ids`).
    fn known_ids(&self) -> HashSet<&'static str> {
        let mut known: HashSet<&'static str> =
            crate::crafting::recipes::code_ids().into_iter().collect();
        known.extend(self.items.iter().map(|item| item.id));
        known.extend(self.block_by_id.keys().copied());
        known.extend(self.recipes.iter().flat_map(Recipe::ids));
        known
    }

    /// The definition of the table block `id`.
    pub fn block(&self, id: &str) -> Option<&'static BlockDef> {
        self.block_by_id.get(id).copied()
    }

    /// Every block of the table, in the order the scripts defined them.
    pub fn blocks(&self) -> &[&'static BlockDef] {
        &self.blocks
    }

    /// Every item the scripts define.
    pub fn items(&self) -> &[ItemDef] {
        &self.items
    }

    /// The crafting recipes, in the order the first match wins.
    pub fn recipes(&self) -> &[Recipe] {
        &self.recipes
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
        self.items
            .iter()
            .find(|item| item.id == id)
            .and_then(|item| item.tool)
    }

    /// The id `id` as the crafting recipes name it, if some recipe takes that item.
    pub fn takes(&self, id: &str) -> Option<&'static str> {
        self.recipes
            .iter()
            .flat_map(Recipe::taken_ids)
            .find(|taken| *taken == id)
    }
}

/// The content of the base game, from its built-in scripts. A built-in script that fails is
/// logged and left out, and the game goes on with the rest.
pub fn core() -> &'static Content {
    static CORE: OnceLock<Content> = OnceLock::new();
    CORE.get_or_init(|| {
        let scripts: Vec<ScriptSource> = BuiltIn::scripts()
            .iter()
            .map(|(name, source)| ((*name).to_owned(), (*source).to_owned()))
            .collect();
        let (content, errors) = Content::from_scripts(&scripts);
        for error in errors {
            bevy::log::error!("{error}");
        }
        content
    })
}

static ACTIVE: RwLock<Option<&'static Content>> = RwLock::new(None);

/// The content the game runs with: the base game's, or the base game's with the mods loaded when
/// the game started ([`install`]).
pub fn active() -> &'static Content {
    let installed = *ACTIVE.read().unwrap_or_else(PoisonError::into_inner);
    installed.unwrap_or_else(core)
}

/// Makes `content` the content the game runs with. The game does this once, when it has loaded
/// its mods; the content is kept for as long as the program runs.
pub fn install(content: Content) {
    let content: &'static Content = Box::leak(Box::new(content));
    *ACTIVE.write().unwrap_or_else(PoisonError::into_inner) = Some(content);
}

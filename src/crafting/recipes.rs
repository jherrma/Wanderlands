//! Crafting recipes: planks from a log, the sticks and the scissors of the
//! inventory grid, and the blocks of issues #133, #135, #136 and #137: the
//! workbench, wooden and stone stairs, the fence, the fence gate, the bed, the
//! furnace and the torch; the chest (issue #1003); bonemeal from a bone (issue #166); and the
//! pickaxe, the axe, the shovel, the hoe and the sword in each tool material
//! (issues #206, #163 and #645); glass panes from glass blocks (issue #218).
//!
//! A recipe is data: a fixed arrangement of inputs, written row by row, and an
//! output (`specification/RECIPES.md`, What a recipe is). Every pattern and
//! count comes from `game-mechanics/RECIPES.md` (Recipes: grids and counts).
//! A fixed arrangement may lie anywhere in the grid where it fits, and its
//! mirror image, left to right, gives the same output. The empty slots around
//! it do not matter. The inventory grid is 2 by 2 and the workbench grid 3 by
//! 3, so a recipe wider or taller than 2 cannot be made in the inventory.
//!
//! This module only says what a grid makes; the grid of an open screen, its
//! output slot and taking the output are in [`super::grid`]. The item ids
//! are open in the game spec (`game-mechanics/BLOCKS.md`, Ids); a block's item
//! uses the block's id here, as in the rest of the code.

#![allow(
    dead_code,
    reason = "the workbench screen does not call the recipes yet"
)]

use crate::blocks::kinds::torch;
use crate::blocks::kinds::wood::WoodKind;
use crate::scripting::content::{Content, active};

use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::blocks::tree_type::TreeType;
use crate::items::stack::ItemStack;

#[cfg(test)]
use crate::blocks::kinds::{crops::WHEAT_ID, stone::COBBLESTONE_ITEM_ID};
// Only the tests name these ids and the tool types; the recipes are in scripts.
/// The items of the furnace, the workbench and the glass block.
#[cfg(test)]
const FURNACE_ITEM_ID: &str = "wanderlands:item:furnace";
#[cfg(test)]
const WORKBENCH_ITEM_ID: &str = "wanderlands:item:workbench";
#[cfg(test)]
const GLASS_ITEM_ID: &str = "wanderlands:item:glass";
#[cfg(test)]
use crate::food::DOUGH_ID;
#[cfg(test)]
use crate::items::buckets::{
    IRON_BUCKET_ID, IRON_WATER_BUCKET_ID, WOOD_BUCKET_ID, WOOD_WATER_BUCKET_ID,
};
#[cfg(test)]
use crate::items::materials::STRING_ID;
#[cfg(test)]
use crate::items::tools::{Material, Tool, ToolClass};

/// The id of the glass pane (`specification/ITEMS.md`, Glass pane).
pub const GLASS_PANE_ID: &str = "wanderlands:item:glass_pane";
/// The id of sticks, one item for every tree type (`specification/ITEMS.md`).
pub const STICK_ID: &str = "wanderlands:item:stick";
/// The id of wool, white only (`specification/ITEMS.md`).
pub const WOOL_ID: &str = "wanderlands:item:wool";
/// The id of the wooden stairs item, which has a tree-type state.
pub const WOODEN_STAIRS_ID: &str = "wanderlands:item:wooden_stairs";
/// The id of the stone stairs item.
pub const STONE_STAIRS_ID: &str = "wanderlands:item:stone_stairs";
/// The id of the bed item.
pub const BED_ID: &str = "wanderlands:item:bed";
/// The id of the iron ingot.
pub const IRON_INGOT_ID: &str = "wanderlands:item:iron_ingot";
/// The id of the scissors.
pub const SCISSORS_ID: &str = "wanderlands:item:scissors";
/// The id of flint, which gravel now and then drops.
pub const FLINT_ID: &str = "wanderlands:item:flint";
/// The id of the lighter, which starts fires.
pub const LIGHTER_ID: &str = "wanderlands:item:lighter";
/// The id of coal, the drop of coal ore.
pub const COAL_ID: &str = "wanderlands:item:coal";
/// The id of charcoal, which a furnace makes from a log.
pub const CHARCOAL_ID: &str = "wanderlands:item:charcoal";
/// The id of the torch item.
pub const TORCH_ID: &str = torch::ITEM_ID;
/// The id of the bone, which wolves and hostile creatures drop.
pub const BONE_ID: &str = "wanderlands:item:bone";
/// The id of bonemeal, which a bone is crafted into.
pub const BONEMEAL_ID: &str = "wanderlands:item:bonemeal";
/// The id of the copper ingot.
pub const COPPER_INGOT_ID: &str = "wanderlands:item:copper_ingot";
/// The id of the gold ingot.
pub const GOLD_INGOT_ID: &str = "wanderlands:item:gold_ingot";
/// The id of the diamond, the drop of diamond ore.
pub const DIAMOND_ID: &str = "wanderlands:item:diamond";
/// The id of the fishing rod (`specification/ITEMS.md`, Fishing rod).
pub const FISHING_ROD_ID: &str = "wanderlands:item:fishing_rod";

/// An item in a slot: its kind and, for the tree-type kinds, its tree type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Item {
    pub id: &'static str,
    pub tree: Option<TreeType>,
}

impl Item {
    /// An item of a kind with no state.
    pub const fn plain(id: &'static str) -> Item {
        Item { id, tree: None }
    }

    /// Planks of one tree type.
    pub fn planks(tree: TreeType) -> Item {
        Item {
            id: WoodKind::Planks.item_id(),
            tree: Some(tree),
        }
    }

    /// A log of one tree type.
    pub fn log(tree: TreeType) -> Item {
        Item {
            id: WoodKind::Log.item_id(),
            tree: Some(tree),
        }
    }

    /// Wooden stairs of one tree type.
    pub const fn wooden_stairs(tree: TreeType) -> Item {
        Item {
            id: WOODEN_STAIRS_ID,
            tree: Some(tree),
        }
    }

    /// A stack of `count` of this item, with its tree type as a state.
    pub fn stack(self, count: u32) -> ItemStack {
        let stack = ItemStack::new(self.id, count);
        let states = self
            .tree
            .map(|tree| BlockStates::new().with(TREE_TYPE, tree.state_value()));
        match states {
            Some(Ok(states)) => stack.with_states(states),
            _ => stack,
        }
    }
}

/// A crafting grid: its width and height in slots and what each slot holds,
/// row by row from the top left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    width: usize,
    height: usize,
    slots: Vec<Option<Item>>,
}

impl Grid {
    /// The inventory grid, 2 by 2 (`game-mechanics/RECIPES.md`, Recipes: grids).
    pub fn inventory() -> Grid {
        Grid::empty(2, 2)
    }

    /// The workbench grid, 3 by 3.
    pub fn workbench() -> Grid {
        Grid::empty(3, 3)
    }

    /// How many slots wide the grid is.
    pub fn width(&self) -> usize {
        self.width
    }

    /// How many slots high the grid is.
    pub fn height(&self) -> usize {
        self.height
    }

    fn empty(width: usize, height: usize) -> Grid {
        Grid {
            width,
            height,
            slots: vec![None; width * height],
        }
    }

    /// Puts `item` in the slot at `column` and `row`, counted from the top
    /// left. Returns `false`, and changes nothing, outside the grid.
    pub fn put(&mut self, column: usize, row: usize, item: Option<Item>) -> bool {
        match self.index(column, row).and_then(|i| self.slots.get_mut(i)) {
            Some(slot) => {
                *slot = item;
                true
            }
            None => false,
        }
    }

    /// What the slot at `column` and `row` holds; `None` when empty or outside.
    pub fn get(&self, column: usize, row: usize) -> Option<Item> {
        self.index(column, row)
            .and_then(|i| self.slots.get(i))
            .copied()
            .flatten()
    }

    /// A grid `width` slots wide and `height` high that holds the item
    /// kinds of `stacks`, with their tree types, row by row from the top
    /// left. A kind that no recipe takes still fills its slot, so that a
    /// grid holding it makes nothing (`specification/RECIPES.md`, Crafting).
    pub fn of_stacks(width: usize, height: usize, stacks: &[Option<ItemStack>]) -> Grid {
        let mut grid = Grid::empty(width, height);
        for (slot, stack) in grid.slots.iter_mut().zip(stacks) {
            *slot = stack.as_ref().map(|stack| Item {
                id: recipe_id(&stack.id),
                tree: stack
                    .states
                    .get(TREE_TYPE)
                    .and_then(TreeType::from_state_value),
            });
        }
        grid
    }

    fn index(&self, column: usize, row: usize) -> Option<usize> {
        (column < self.width && row < self.height).then_some(row * self.width + column)
    }
}

/// One slot a craft takes an item from, row by row from the top left, and the item it leaves in
/// that slot, if any, such as the empty bucket of a bucket of water.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Use {
    pub slot: usize,
    pub leaves: Option<&'static str>,
}

/// What one craft of a grid makes, how many, and which slots it takes an item from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Craft {
    pub item: Item,
    pub count: u32,
    pub uses: Vec<Use>,
}

/// What a slot of a recipe's pattern must hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Any one of these items, in any tree type: recipes do not tell tree types apart
    /// (`specification/RECIPES.md`, Tree types in recipes).
    Ids(Vec<&'static str>),
    /// One item for each variant, such as each tool material: every slot with such a key holds
    /// an item of the same variant, and an [`Out::Variants`] output follows that variant. The
    /// pairs are (variant, item id).
    Variants(Vec<(&'static str, &'static str)>),
}

/// What a recipe gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    /// Always the same item.
    Id(&'static str),
    /// This item in the tree type of the items in the grid, which must all be of one tree type:
    /// the output copies the state (`specification/RECIPES.md`, Planks from a log, Stairs).
    Tree(&'static str),
    /// This item in this tree type.
    InTree(&'static str, TreeType),
    /// The item of the variant the pattern's [`Key::Variants`] slots hold: the pairs are
    /// (variant, item id) (`game-mechanics/RECIPES.md`, Tool materials).
    Variants(Vec<(&'static str, &'static str)>),
}

/// Inputs of a recipe that may lie in any slot outside its pattern: `count` slots, each holding
/// one of the items `ids`. With `leaves`, each such item leaves what it is emptied into in its
/// slot (`crate::scripting::content::ItemDef::emptied`), such as the empty bucket of a bucket of
/// water. The loose inputs of one recipe name different items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loose {
    pub ids: Vec<&'static str>,
    pub count: u32,
    pub leaves: bool,
}

/// One recipe: its pattern, row by row from the top, "." for an empty slot, what each other
/// letter stands for, the inputs that may lie anywhere outside the pattern, what it gives and how
/// many. Recipes are defined by scripts (`data/scripts/core/recipes.lua`;
/// `crate::scripting::content`). A recipe with no pattern takes its loose inputs in any
/// arrangement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    /// The recipe's id, by which a mod's recipe may replace it (`specification/RECIPES.md`).
    pub id: Option<&'static str>,
    /// The id of the base game's recipe this one replaces, if any.
    pub replaces: Option<&'static str>,
    /// The name of the script that defined the recipe, to name it in an error.
    pub from: String,
    pub pattern: Vec<String>,
    pub keys: Vec<(u8, Key)>,
    pub loose: Vec<Loose>,
    pub output: Out,
    pub count: u32,
}

impl Recipe {
    /// The recipe as an error names it: its id, or that it has none, and its script.
    pub fn name(&self) -> String {
        match self.id {
            Some(id) => format!("the recipe `{id}` of `{}`", self.from),
            None => format!("a recipe without an id of `{}`", self.from),
        }
    }

    fn key(&self, letter: u8) -> Option<&Key> {
        self.keys
            .iter()
            .find(|(key, _)| *key == letter)
            .map(|(_, key)| key)
    }

    /// Whether the output and the keys agree on the variants: an output by variant needs a key
    /// by variant, and an output for every variant the keys can hold.
    pub fn check_variants(&self) -> Result<(), String> {
        let Out::Variants(made) = &self.output else {
            return Ok(());
        };
        let mut any = false;
        for (_, key) in &self.keys {
            if let Key::Variants(variants) = key {
                any = true;
                for (name, _) in variants {
                    if !made.iter().any(|(made_name, _)| made_name == name) {
                        return Err(format!("the output has no item for the variant `{name}`"));
                    }
                }
            }
        }
        if any {
            Ok(())
        } else {
            Err("an output by variant needs a key by variant".to_owned())
        }
    }

    /// The ids of the items the recipe takes.
    pub fn taken_ids(&self) -> Vec<&'static str> {
        self.keys
            .iter()
            .flat_map(|(_, key)| match key {
                Key::Ids(ids) => ids.clone(),
                Key::Variants(variants) => variants.iter().map(|(_, id)| *id).collect(),
            })
            .chain(
                self.loose
                    .iter()
                    .flat_map(|input| input.ids.iter().copied()),
            )
            .collect()
    }

    /// The ids of the items the recipe makes.
    pub fn made_ids(&self) -> Vec<&'static str> {
        match &self.output {
            Out::Id(id) | Out::Tree(id) | Out::InTree(id, _) => vec![*id],
            Out::Variants(variants) => variants.iter().map(|(_, id)| *id).collect(),
        }
    }

    /// The ids of the items the recipe takes and makes.
    pub fn ids(&self) -> Vec<&'static str> {
        let mut ids = self.taken_ids();
        ids.extend(self.made_ids());
        ids
    }
}

/// The id of the kind `id` among the kinds that recipes take, or an empty id, which no recipe
/// takes, for every other kind.
fn recipe_id(id: &str) -> &'static str {
    active().takes(id).unwrap_or("")
}

/// The full ids of the item kinds the recipes make; planks and wooden
/// stairs stand for every tree type, and a tool recipe makes its tool in
/// every material.
#[cfg(test)]
pub(crate) fn output_ids() -> impl Iterator<Item = &'static str> {
    active()
        .recipes()
        .iter()
        .flat_map(Recipe::made_ids)
        .collect::<Vec<_>>()
        .into_iter()
}

/// The full ids of the item kinds the recipes take.
#[cfg(test)]
pub(crate) fn input_ids() -> impl Iterator<Item = &'static str> {
    active()
        .recipes()
        .iter()
        .flat_map(Recipe::taken_ids)
        .collect::<Vec<_>>()
        .into_iter()
}

/// What the grid makes: the output item and how many, or `None` when the
/// items in it match no recipe.
pub fn craft(grid: &Grid) -> Option<(Item, u32)> {
    craft_in(active(), grid)
}

/// What the grid makes and which slots one craft takes an item from, or `None` when the items in
/// it match no recipe.
pub fn plan(grid: &Grid) -> Option<Craft> {
    plan_in(active(), grid)
}

/// What the grid makes in `content`, the base game's content or the base game's with mods. No
/// two recipes of a content match the same grid (`super::overlap`).
pub fn craft_in(content: &Content, grid: &Grid) -> Option<(Item, u32)> {
    plan_in(content, grid).map(|craft| (craft.item, craft.count))
}

/// What the grid makes in `content`, with the slots one craft takes an item from.
pub fn plan_in(content: &Content, grid: &Grid) -> Option<Craft> {
    content
        .recipes()
        .iter()
        .find_map(|recipe| make(content, recipe, grid))
}

/// What `recipe` makes of `grid`, if the grid holds its pattern, as it is or mirrored, somewhere
/// it fits, its loose inputs in the other slots, and nothing else.
fn make(content: &Content, recipe: &Recipe, grid: &Grid) -> Option<Craft> {
    let height = recipe.pattern.len();
    let width = recipe.pattern.first().map_or(0, String::len);
    if width > grid.width || height > grid.height {
        return None;
    }
    if recipe.pattern.is_empty() {
        return make_at(content, recipe, grid, (0, 0), false);
    }
    for row in 0..=grid.height - height {
        for column in 0..=grid.width - width {
            for mirrored in [false, true] {
                if let Some(craft) = make_at(content, recipe, grid, (column, row), mirrored) {
                    return Some(craft);
                }
            }
        }
    }
    None
}

/// What `recipe` makes of `grid` with its pattern's top left corner at `at`, as it is or
/// `mirrored`.
fn make_at(
    content: &Content,
    recipe: &Recipe,
    grid: &Grid,
    at: (usize, usize),
    mirrored: bool,
) -> Option<Craft> {
    let height = recipe.pattern.len();
    let width = recipe.pattern.first().map_or(0, String::len);
    let inside = |column: usize, row: usize| {
        (at.0..at.0 + width).contains(&column) && (at.1..at.1 + height).contains(&row)
    };
    // The variant the pattern's slots by variant hold, if it has any.
    let mut chosen: Option<&'static str> = None;
    let mut uses = Vec::new();
    let mut loose_found = vec![0; recipe.loose.len()];
    for row in 0..grid.height {
        for column in 0..grid.width {
            let slot = row * grid.width + column;
            let held = grid.get(column, row);
            if !inside(column, row) {
                let Some(item) = held else { continue };
                let (index, input) = recipe
                    .loose
                    .iter()
                    .enumerate()
                    .find(|(_, input)| input.ids.contains(&item.id))?;
                *loose_found.get_mut(index)? += 1;
                let leaves = if input.leaves {
                    Some(content.emptied(item.id)?)
                } else {
                    None
                };
                uses.push(Use { slot, leaves });
                continue;
            }
            let c = column - at.0;
            let letter_column = if mirrored { width - 1 - c } else { c };
            let wanted = recipe
                .pattern
                .get(row - at.1)
                .and_then(|line| line.as_bytes().get(letter_column))
                .and_then(|&letter| recipe.key(letter));
            match (wanted, held) {
                (None, None) => continue,
                (Some(Key::Ids(ids)), Some(item)) => {
                    if !ids.contains(&item.id) {
                        return None;
                    }
                }
                (Some(Key::Variants(variants)), Some(item)) => {
                    let (variant, _) = variants.iter().find(|(_, id)| *id == item.id)?;
                    if chosen.is_some_and(|first| first != *variant) {
                        return None;
                    }
                    chosen = Some(variant);
                }
                _ => return None,
            }
            uses.push(Use { slot, leaves: None });
        }
    }
    let all_loose = recipe
        .loose
        .iter()
        .zip(&loose_found)
        .all(|(input, found)| input.count == *found);
    if !all_loose {
        return None;
    }
    let item = match &recipe.output {
        Out::Id(id) => Item::plain(id),
        Out::Tree(id) => Item {
            id,
            tree: Some(one_tree_type(grid)?),
        },
        Out::InTree(id, tree) => Item {
            id,
            tree: Some(*tree),
        },
        Out::Variants(made) => {
            let (_, id) = made.iter().find(|(variant, _)| Some(*variant) == chosen)?;
            Item::plain(id)
        }
    };
    Some(Craft {
        item,
        count: recipe.count,
        uses,
    })
}

/// Whether `recipe` makes something of `grid` in `content`.
#[cfg(test)]
pub(crate) fn matches(content: &Content, recipe: &Recipe, grid: &Grid) -> bool {
    make(content, recipe, grid).is_some()
}

/// The tree type of every item with one in the grid, if they all share it.
fn one_tree_type(grid: &Grid) -> Option<TreeType> {
    let mut trees = grid.slots.iter().flatten().filter_map(|item| item.tree);
    let first = trees.next()?;
    trees.all(|tree| tree == first).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STICK: Item = Item::plain(STICK_ID);
    const WOOL: Item = Item::plain(WOOL_ID);
    const COBBLE: Item = Item::plain(COBBLESTONE_ITEM_ID);

    /// A grid filled from rows of letters: P planks of the tree types in
    /// `trees`, one after another, S stick, W wool, C cobblestone, I iron
    /// ingot, G glass block, "." empty.
    fn grid(mut grid: Grid, rows: &[&str], trees: &[TreeType]) -> Grid {
        let mut next_tree = trees.iter().copied().cycle();
        for (row, line) in rows.iter().enumerate() {
            for (column, letter) in line.bytes().enumerate() {
                let item = match letter {
                    b'P' => next_tree.next().map(Item::planks),
                    b'S' => Some(STICK),
                    b'W' => Some(WOOL),
                    b'C' => Some(COBBLE),
                    b'I' => Some(Item::plain(IRON_INGOT_ID)),
                    b'G' => Some(Item::plain(GLASS_ITEM_ID)),
                    _ => None,
                };
                assert!(
                    grid.put(column, row, item),
                    "{column}, {row} is in the grid"
                );
            }
        }
        grid
    }

    fn bench(rows: &[&str], trees: &[TreeType]) -> Option<(Item, u32)> {
        craft(&grid(Grid::workbench(), rows, trees))
    }

    /// What the workbench makes from rows of letters: M the items of
    /// `materials`, one after another, S stick, "." empty.
    fn tool_bench(rows: &[&str], materials: &[Item]) -> Option<(Item, u32)> {
        let mut next_material = materials.iter().copied().cycle();
        let mut grid = Grid::workbench();
        for (row, line) in rows.iter().enumerate() {
            for (column, letter) in line.bytes().enumerate() {
                let item = match letter {
                    b'M' => next_material.next(),
                    b'S' => Some(STICK),
                    _ => None,
                };
                assert!(
                    grid.put(column, row, item),
                    "{column}, {row} is in the grid"
                );
            }
        }
        craft(&grid)
    }

    /// The item of each tool material (`game-mechanics/RECIPES.md`, Tool
    /// materials), wood as oak planks.
    fn material_item(material: Material) -> Item {
        match material {
            Material::Wood => Item::planks(TreeType::Oak),
            Material::Stone => COBBLE,
            Material::Copper => Item::plain(COPPER_INGOT_ID),
            Material::Iron => Item::plain(IRON_INGOT_ID),
            Material::Gold => Item::plain(GOLD_INGOT_ID),
            Material::Diamond => Item::plain(DIAMOND_ID),
        }
    }

    /// One of the item of `class` in `material`.
    fn one_tool(class: ToolClass, material: Material) -> Option<(Item, u32)> {
        Tool { class, material }.id().map(|id| (Item::plain(id), 1))
    }

    const PICKAXE: [&str; 3] = ["MMM", ".S.", ".S."];
    const AXE: [&str; 3] = ["MM.", "MS.", ".S."];
    const SHOVEL: [&str; 3] = [".M.", ".S.", ".S."];
    const SWORD: [&str; 3] = [".M.", ".M.", ".S."];
    const HOE: [&str; 3] = ["MM.", ".S.", ".S."];

    #[test]
    fn each_tool_comes_from_its_pattern_in_each_material() {
        // game-mechanics/RECIPES.md: Pickaxe MMM / .S. / .S., Axe MM. / MS. /
        // .S., Shovel .M. / .S. / .S., Hoe MM. / .S. / .S., each gives 1, in
        // every tool material.
        for (class, rows) in [
            (ToolClass::Pickaxe, PICKAXE),
            (ToolClass::Axe, AXE),
            (ToolClass::Shovel, SHOVEL),
            (ToolClass::Hoe, HOE),
        ] {
            for material in Material::ALL {
                let made = tool_bench(&rows, &[material_item(material)]);
                assert_eq!(made, one_tool(class, material), "{class:?} {material:?}");
            }
        }
    }

    #[test]
    fn each_sword_comes_from_its_pattern_in_each_material() {
        // game-mechanics/RECIPES.md: Sword .M. / .M. / .S., gives 1, in every
        // tool material.
        for material in Material::ALL {
            let made = tool_bench(&SWORD, &[material_item(material)]);
            assert_eq!(made, one_tool(ToolClass::Sword, material), "{material:?}");
        }
    }

    #[test]
    fn a_wood_tool_from_planks_of_mixed_tree_types_is_the_wood_tool() {
        // game-mechanics/RECIPES.md, Tool materials: wood is planks of any
        // tree type, which may be mixed.
        let mixed = [TreeType::Oak, TreeType::Beech, TreeType::Birch].map(Item::planks);
        let made = tool_bench(&PICKAXE, &mixed);
        assert_eq!(made, one_tool(ToolClass::Pickaxe, Material::Wood));
    }

    #[test]
    fn the_axe_also_comes_from_its_mirror_image() {
        // game-mechanics/RECIPES.md: every pattern also works mirrored left
        // to right; the axe with the material on the right.
        let made = tool_bench(&[".MM", ".SM", ".S."], &[material_item(Material::Iron)]);
        assert_eq!(made, one_tool(ToolClass::Axe, Material::Iron));
    }

    #[test]
    fn a_tool_or_sword_of_two_materials_gives_nothing() {
        // Issue #206, acceptance: a pattern mixing two materials gives
        // nothing. game-mechanics/RECIPES.md, Tool materials: copper ingots
        // stand in place of iron ingots.
        let iron_and_copper = [Material::Iron, Material::Copper].map(material_item);
        for rows in [PICKAXE, AXE, SWORD, HOE] {
            assert_eq!(tool_bench(&rows, &iron_and_copper), None, "{rows:?}");
        }
    }

    #[test]
    fn two_planks_of_different_tree_types_one_above_the_other_give_four_sticks() {
        // specification/RECIPES.md: sticks from planks of any tree type,
        // which one recipe may mix.
        let made = craft(&grid(
            Grid::inventory(),
            &["P.", "P."],
            &[TreeType::Oak, TreeType::Beech],
        ));
        assert_eq!(made, Some((STICK, 4)));
    }

    #[test]
    fn a_stack_of_a_kind_no_recipe_uses_spoils_the_pattern() {
        // specification/RECIPES.md, Crafting: an item beside the pattern
        // makes the grid make nothing, whatever its kind.
        let stacks = [
            Some(ItemStack::of_block(WoodKind::Planks.id(), 1)),
            Some(ItemStack::new("wanderlands:item:dirt", 1)),
            Some(ItemStack::of_block(WoodKind::Planks.id(), 1)),
            None,
        ];
        assert_eq!(craft(&Grid::of_stacks(2, 2, &stacks)), None);
    }

    #[test]
    fn planks_from_the_inventory_give_sticks() {
        // specification/RECIPES.md: sticks from planks of any tree type,
        // here planks that carry none.
        let stacks = [
            Some(ItemStack::of_block(WoodKind::Planks.id(), 5)),
            None,
            Some(ItemStack::of_block(WoodKind::Planks.id(), 1)),
            None,
        ];
        assert_eq!(craft(&Grid::of_stacks(2, 2, &stacks)), Some((STICK, 4)));
    }

    #[test]
    fn the_workbench_takes_mixed_planks() {
        // specification/RECIPES.md: a workbench from birch and pine planks.
        let made = craft(&grid(
            Grid::inventory(),
            &["PP", "PP"],
            &[TreeType::Birch, TreeType::Pine],
        ));
        assert_eq!(made, Some((Item::plain(WORKBENCH_ITEM_ID), 1)));
    }

    #[test]
    fn the_workbench_recipe_works_anywhere_in_the_larger_grid() {
        for rows in [
            &["PP.", "PP.", "..."][..],
            &[".PP", ".PP", "..."],
            &["...", "PP.", "PP."],
            &["...", ".PP", ".PP"],
        ] {
            assert_eq!(
                bench(rows, &[TreeType::Beech]),
                Some((Item::plain(WORKBENCH_ITEM_ID), 1)),
                "{rows:?}"
            );
        }
    }

    #[test]
    fn three_planks_or_a_stray_item_make_nothing() {
        assert_eq!(
            craft(&grid(Grid::inventory(), &["PP", "P."], &[TreeType::Oak])),
            None
        );
        assert_eq!(bench(&["PP.", "PP.", "..S"], &[TreeType::Oak]), None);
        assert_eq!(
            craft(&Grid::workbench()),
            None,
            "an empty grid makes nothing"
        );
    }

    /// A workbench grid holding `items` row by row ("None" for empty).
    fn bench_of(items: [Option<&'static str>; 9]) -> Option<(Item, u32)> {
        let mut grid = Grid::workbench();
        for (i, id) in items.into_iter().enumerate() {
            grid.put(i % 3, i / 3, id.map(Item::plain));
        }
        craft(&grid)
    }

    const W: Option<&str> = Some(WHEAT_ID);
    const WB: Option<&str> = Some(WOOD_WATER_BUCKET_ID);
    const IB: Option<&str> = Some(IRON_WATER_BUCKET_ID);

    #[test]
    fn three_sticks_and_two_string_give_a_fishing_rod() {
        // game-mechanics/RECIPES.md, Fishing rod: ..S / .ST / S.T.
        let s = Some(STICK_ID);
        let t = Some(STRING_ID);
        let rod = bench_of([None, None, s, None, s, t, s, None, t]);
        assert_eq!(rod, Some((Item::plain(FISHING_ROD_ID), 1)));
        let mirrored = bench_of([s, None, None, t, s, None, t, None, s]);
        assert_eq!(mirrored, rod, "the mirror image too");
        assert_eq!(bench_of([None, None, s, None, s, None, s, None, t]), None);
    }

    #[test]
    fn three_iron_ingots_or_planks_in_a_vee_give_a_bucket_in_either_two_rows() {
        // game-mechanics/RECIPES.md: I.I / .I. and P.P / .P.; issue #172.
        let i = Some(IRON_INGOT_ID);
        let iron = Some((Item::plain(IRON_BUCKET_ID), 1));
        assert_eq!(
            bench_of([i, None, i, None, i, None, None, None, None]),
            iron
        );
        assert_eq!(
            bench_of([None, None, None, i, None, i, None, i, None]),
            iron
        );
        let wood = Some((Item::plain(WOOD_BUCKET_ID), 1));
        let made = bench(
            &["P.P", ".P."],
            &[TreeType::Oak, TreeType::Pine, TreeType::Birch],
        );
        assert_eq!(made, wood, "mixed planks give the one wood bucket");
        assert_eq!(bench(&["...", "P.P", ".P."], &[TreeType::Oak]), wood);
    }

    #[test]
    fn three_wheat_in_a_row_and_a_bucket_of_water_give_three_dough() {
        // game-mechanics/RECIPES.md, Dough; issue #209: any row, the bucket
        // in any other slot, wood or iron.
        let dough = Some((Item::plain(DOUGH_ID), 3));
        assert_eq!(bench_of([W, W, W, WB, None, None, None, None, None]), dough);
        assert_eq!(bench_of([None, IB, None, W, W, W, None, None, None]), dough);
        assert_eq!(bench_of([None, None, None, None, None, WB, W, W, W]), dough);
        assert_eq!(bench_of([IB, None, None, None, None, None, W, W, W]), dough);
    }

    #[test]
    fn wheat_without_water_or_not_in_one_row_gives_no_dough() {
        assert_eq!(
            bench_of([W, W, W, None, None, None, None, None, None]),
            None
        );
        assert_eq!(bench_of([W, W, None, W, WB, None, None, None, None]), None);
        let empty = Some(WOOD_BUCKET_ID);
        assert_eq!(
            bench_of([W, W, W, empty, None, None, None, None, None]),
            None
        );
        assert_eq!(bench_of([W, W, W, WB, IB, None, None, None, None]), None);
        assert_eq!(bench_of([W, W, W, WB, W, None, None, None, None]), None);
    }

    #[test]
    fn six_planks_of_one_tree_type_give_four_stairs_of_that_type() {
        // game-mechanics/RECIPES.md: Wooden stairs, P.. / PP. / PPP, gives 4.
        for tree in TreeType::ALL {
            assert_eq!(
                bench(&["P..", "PP.", "PPP"], &[tree]),
                Some((Item::wooden_stairs(tree), 4)),
                "{tree:?}"
            );
        }
    }

    #[test]
    fn six_planks_of_mixed_tree_types_give_three_wooden_doors() {
        // game-mechanics/RECIPES.md: Wooden door, PP. / PP. / PP., gives 3;
        // specification/RECIPES.md, Tree types in recipes: any mix of
        // planks makes the one door.
        let door = Item::plain(crate::blocks::kinds::door::ITEM_ID);
        let trees = [TreeType::Oak, TreeType::Birch, TreeType::Pine];
        assert_eq!(bench(&["PP.", "PP.", "PP."], &trees), Some((door, 3)));
    }

    #[test]
    fn mixed_planks_make_no_stairs() {
        // specification/RECIPES.md, Stairs.
        assert_eq!(
            bench(&["P..", "PP.", "PPP"], &[TreeType::Oak, TreeType::Birch]),
            None
        );
    }

    #[test]
    fn the_inventory_grid_cannot_make_stairs() {
        // A 3 by 3 pattern does not fit in the 2 by 2 grid; its corner is
        // three planks, which make nothing.
        let made = craft(&grid(Grid::inventory(), &["P.", "PP"], &[TreeType::Oak]));
        assert_eq!(made, None);
        assert!(
            !Grid::inventory().put(2, 2, Some(STICK)),
            "no third row or column"
        );
    }

    #[test]
    fn eight_cobblestone_round_an_empty_centre_give_one_furnace() {
        // game-mechanics/RECIPES.md: Furnace, 3 by 3, CCC / C.C / CCC, gives 1.
        assert_eq!(
            bench(&["CCC", "C.C", "CCC"], &[]),
            Some((Item::plain(FURNACE_ITEM_ID), 1))
        );
        assert_eq!(
            bench(&["CCC", "CCC", "CCC"], &[]),
            None,
            "a filled centre is no furnace"
        );
        assert_eq!(
            craft(&grid(Grid::inventory(), &["CC", "CC"], &[])),
            None,
            "the inventory grid is too small for it"
        );
    }

    #[test]
    fn eight_planks_of_any_tree_types_round_an_empty_centre_give_one_chest() {
        // game-mechanics/RECIPES.md: Chest, 3 by 3, PPP / P.P / PPP, gives 1;
        // specification/RECIPES.md, Tree types in recipes: planks may be
        // mixed.
        let chest = Some((Item::plain("wanderlands:item:chest"), 1));
        for trees in [&[TreeType::Oak][..], &[TreeType::Birch, TreeType::Pine]] {
            assert_eq!(bench(&["PPP", "P.P", "PPP"], trees), chest, "{trees:?}");
        }
        let oak = &[TreeType::Oak];
        assert_eq!(bench(&["PPP", "PPP", "PPP"], oak), None, "a filled centre");
        assert_eq!(bench(&["PPP", "P.P", "PP."], oak), None, "seven planks");
    }

    /// A grid of the given size with `top` above a stick in the given column.
    fn above_a_stick(mut grid: Grid, column: usize, top: Item) -> Grid {
        assert!(grid.put(column, 0, Some(top)));
        assert!(grid.put(column, 1, Some(STICK)));
        grid
    }

    #[test]
    fn charcoal_above_a_stick_gives_the_same_four_torches_as_coal() {
        // game-mechanics/RECIPES.md: Torch, K is coal or charcoal, "4 torches,
        // from coal and from charcoal alike": the same item, so they share a
        // slot.
        for grid in [Grid::inventory(), Grid::workbench()] {
            let from_coal = above_a_stick(grid.clone(), 0, Item::plain(COAL_ID));
            let from_charcoal = above_a_stick(grid, 0, Item::plain(CHARCOAL_ID));
            assert_eq!(craft(&from_charcoal), Some((Item::plain(TORCH_ID), 4)));
            assert_eq!(craft(&from_charcoal), craft(&from_coal));
        }
    }

    #[test]
    fn a_stick_above_coal_gives_nothing() {
        // game-mechanics/RECIPES.md: Torch, K / S, the coal above the stick.
        let mut grid = Grid::workbench();
        assert!(grid.put(0, 0, Some(STICK)));
        assert!(grid.put(0, 1, Some(Item::plain(COAL_ID))));
        assert_eq!(craft(&grid), None, "the coal goes above the stick");
    }

    #[test]
    fn an_iron_ingot_and_a_flint_anywhere_in_the_inventory_grid_give_a_lighter() {
        // game-mechanics/RECIPES.md: Lighter, 2 by 2, any arrangement.
        let slots = [(0, 0), (1, 0), (0, 1), (1, 1)];
        for iron in slots {
            for flint in slots.into_iter().filter(|&flint| flint != iron) {
                let mut grid = Grid::inventory();
                assert!(grid.put(iron.0, iron.1, Some(Item::plain(IRON_INGOT_ID))));
                assert!(grid.put(flint.0, flint.1, Some(Item::plain(FLINT_ID))));
                assert_eq!(
                    craft(&grid),
                    Some((Item::plain(LIGHTER_ID), 1)),
                    "the iron at {iron:?}, the flint at {flint:?}"
                );
            }
        }
    }

    /// What `grid` makes with one bone in each of the slots `at`.
    fn with_bones(mut grid: Grid, at: &[(usize, usize)]) -> Option<(Item, u32)> {
        for &(column, row) in at {
            assert!(grid.put(column, row, Some(Item::plain(BONE_ID))));
        }
        craft(&grid)
    }

    #[test]
    fn one_bone_in_any_slot_of_the_inventory_grid_gives_one_bonemeal() {
        // game-mechanics/RECIPES.md: Bonemeal, any grid, 1 bone in any slot,
        // gives 1 bonemeal.
        for column in 0..2 {
            for row in 0..2 {
                assert_eq!(
                    with_bones(Grid::inventory(), &[(column, row)]),
                    Some((Item::plain(BONEMEAL_ID), 1)),
                    "the bone at {column}, {row}"
                );
            }
        }
    }

    #[test]
    fn two_bones_in_two_slots_give_nothing() {
        // specification/RECIPES.md, Bonemeal: a single bone placed alone.
        assert_eq!(with_bones(Grid::workbench(), &[(0, 0), (1, 0)]), None);
    }
}

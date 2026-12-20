//! Crafting recipes: planks from a log, the sticks and the scissors of the
//! inventory grid, and the blocks of issues #133, #135, #136 and #137: the
//! workbench, wooden and stone stairs, the fence, the fence gate, the bed, the
//! furnace and the torch; bonemeal from a bone (issue #166); and the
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

use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
use crate::blocks::kinds::furnace::FURNACE_ID;
use crate::blocks::kinds::glass;
use crate::blocks::kinds::stone::COBBLESTONE_ID;
use crate::blocks::kinds::torch;
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::kinds::workbench::WORKBENCH_ID;

use crate::blocks::kinds::crops::WHEAT_ID;
use crate::blocks::kinds::snow::SNOW_BLOCK_ID;
use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::blocks::tree_type::TreeType;
use crate::food::DOUGH_ID;
use crate::items::buckets::{
    self, IRON_BUCKET_ID, IRON_WATER_BUCKET_ID, WOOD_BUCKET_ID, WOOD_WATER_BUCKET_ID,
};
use crate::items::materials::{SNOWBALL_ID, STRING_ID};
use crate::items::stack::ItemStack;
use crate::items::tools::{Material, Tool, ToolClass};

/// The id of the glass pane (`specification/ITEMS.md`, Glass pane).
pub const GLASS_PANE_ID: &str = "wanderlands:glass_pane";
/// The id of sticks, one item for every tree type (`specification/ITEMS.md`).
pub const STICK_ID: &str = "wanderlands:stick";
/// The id of wool, white only (`specification/ITEMS.md`).
pub const WOOL_ID: &str = "wanderlands:wool";
/// The id of the wooden stairs item, which has a tree-type state.
pub const WOODEN_STAIRS_ID: &str = "wanderlands:wooden_stairs";
/// The id of the stone stairs item.
pub const STONE_STAIRS_ID: &str = "wanderlands:stone_stairs";
/// The id of the bed item.
pub const BED_ID: &str = "wanderlands:bed";
/// The id of the iron ingot.
pub const IRON_INGOT_ID: &str = "wanderlands:iron_ingot";
/// The id of the scissors.
pub const SCISSORS_ID: &str = "wanderlands:scissors";
/// The id of coal, the drop of coal ore.
pub const COAL_ID: &str = "wanderlands:coal";
/// The id of charcoal, which a furnace makes from a log.
pub const CHARCOAL_ID: &str = "wanderlands:charcoal";
/// The id of the torch item.
pub const TORCH_ID: &str = torch::ID;
/// The id of the bone, which wolves and hostile creatures drop.
pub const BONE_ID: &str = "wanderlands:bone";
/// The id of bonemeal, which a bone is crafted into.
pub const BONEMEAL_ID: &str = "wanderlands:bonemeal";
/// The id of the copper ingot.
pub const COPPER_INGOT_ID: &str = "wanderlands:copper_ingot";
/// The id of the gold ingot.
pub const GOLD_INGOT_ID: &str = "wanderlands:gold_ingot";
/// The id of the diamond, the drop of diamond ore.
pub const DIAMOND_ID: &str = "wanderlands:diamond";
/// The id of the fishing rod (`specification/ITEMS.md`, Fishing rod).
pub const FISHING_ROD_ID: &str = "wanderlands:fishing_rod";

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
            id: WoodKind::Planks.id(),
            tree: Some(tree),
        }
    }

    /// A log of one tree type.
    pub fn log(tree: TreeType) -> Item {
        Item {
            id: WoodKind::Log.id(),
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

    /// The smallest box of columns and rows that holds every item:
    /// (first column, first row, width, height). `None` for an empty grid.
    fn used_box(&self) -> Option<(usize, usize, usize, usize)> {
        let used = (0..self.height)
            .flat_map(|row| (0..self.width).map(move |column| (column, row)))
            .filter(|&(column, row)| self.get(column, row).is_some());
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for (column, row) in used {
            bounds = Some(match bounds {
                None => (column, row, column, row),
                Some((c0, r0, c1, r1)) => {
                    (c0.min(column), r0.min(row), c1.max(column), r1.max(row))
                }
            });
        }
        bounds.map(|(c0, r0, c1, r1)| (c0, r0, c1 - c0 + 1, r1 - r0 + 1))
    }
}

/// The id of the kind `id` among the kinds that recipes take, or an empty
/// id, which no recipe takes, for every other kind.
fn recipe_id(id: &str) -> &'static str {
    [
        WoodKind::Log.id(),
        WoodKind::Planks.id(),
        STICK_ID,
        WOOL_ID,
        COBBLESTONE_ID,
        IRON_INGOT_ID,
        COAL_ID,
        CHARCOAL_ID,
        BONE_ID,
        COPPER_INGOT_ID,
        GOLD_INGOT_ID,
        DIAMOND_ID,
        glass::ID,
        STRING_ID,
        SNOWBALL_ID,
        WHEAT_ID,
        WOOD_WATER_BUCKET_ID,
        IRON_WATER_BUCKET_ID,
    ]
    .into_iter()
    .find(|known| *known == id)
    .unwrap_or("")
}

/// One letter of a pattern: what the slot must hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    /// A log of any tree type.
    Log,
    /// Planks of any tree type.
    Planks,
    Stick,
    Wool,
    Cobblestone,
    IronIngot,
    /// Coal or charcoal, which make the same torch.
    Fuel,
    Bone,
    /// A glass block.
    Glass,
    String,
    Snowball,
    /// A tool material: planks of any tree type, cobblestone, a copper, iron
    /// or gold ingot, or a diamond. One recipe takes one material.
    ToolMaterial,
}

impl Input {
    /// The input a pattern letter stands for (`game-mechanics/RECIPES.md`:
    /// P planks, S stick, C cobblestone, W wool, I iron ingot, K coal or
    /// charcoal, G glass block, M the tool material; L, a log, and B, a
    /// bone, are this module's own, as that table writes those recipes in
    /// words); `None` for "." or an unknown letter.
    fn from_letter(letter: u8) -> Option<Input> {
        match letter {
            b'L' => Some(Input::Log),
            b'P' => Some(Input::Planks),
            b'S' => Some(Input::Stick),
            b'W' => Some(Input::Wool),
            b'C' => Some(Input::Cobblestone),
            b'I' => Some(Input::IronIngot),
            b'K' => Some(Input::Fuel),
            b'B' => Some(Input::Bone),
            b'T' => Some(Input::String),
            b'N' => Some(Input::Snowball),
            b'G' => Some(Input::Glass),
            b'M' => Some(Input::ToolMaterial),
            _ => None,
        }
    }

    /// The full ids of the items the input takes.
    #[cfg(test)]
    fn ids(self) -> Vec<&'static str> {
        match self {
            Input::Log => vec![WoodKind::Log.id()],
            Input::Planks => vec![WoodKind::Planks.id()],
            Input::Stick => vec![STICK_ID],
            Input::Wool => vec![WOOL_ID],
            Input::Cobblestone => vec![COBBLESTONE_ID],
            Input::IronIngot => vec![IRON_INGOT_ID],
            Input::Fuel => vec![COAL_ID, CHARCOAL_ID],
            Input::Bone => vec![BONE_ID],
            Input::String => vec![STRING_ID],
            Input::Snowball => vec![SNOWBALL_ID],
            Input::Glass => vec![glass::ID],
            Input::ToolMaterial => vec![
                WoodKind::Planks.id(),
                COBBLESTONE_ID,
                COPPER_INGOT_ID,
                IRON_INGOT_ID,
                GOLD_INGOT_ID,
                DIAMOND_ID,
            ],
        }
    }

    fn accepts(self, item: Item) -> bool {
        match self {
            Input::Log => item.id == WoodKind::Log.id(),
            Input::Planks => item.id == WoodKind::Planks.id(),
            Input::Stick => item.id == STICK_ID,
            Input::Wool => item.id == WOOL_ID,
            Input::Cobblestone => item.id == COBBLESTONE_ID,
            Input::IronIngot => item.id == IRON_INGOT_ID,
            Input::Fuel => item.id == COAL_ID || item.id == CHARCOAL_ID,
            Input::Bone => item.id == BONE_ID,
            Input::String => item.id == STRING_ID,
            Input::Snowball => item.id == SNOWBALL_ID,
            Input::Glass => item.id == glass::ID,
            Input::ToolMaterial => tool_material(item).is_some(),
        }
    }
}

/// What a recipe gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Output {
    /// Always the same item.
    Fixed(&'static str),
    /// Planks of the tree type of the log (`specification/RECIPES.md`,
    /// Planks from a log).
    PlanksOfTheLog,
    /// Wooden stairs of the tree type of the planks, which must all be of one
    /// tree type (`specification/RECIPES.md`, Stairs).
    WoodenStairs,
    /// The tool or sword of this class in the material of the grid, which
    /// must be one material (`game-mechanics/RECIPES.md`, Tool materials).
    Tool(ToolClass),
}

/// One recipe: its pattern, row by row from the top, "." for an empty slot,
/// what it gives and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Recipe {
    pattern: &'static [&'static str],
    output: Output,
    count: u32,
}

/// The recipes of this module (`game-mechanics/RECIPES.md`, Recipes: grids
/// and counts). The bed's empty top row ("... / WWW / PPP") is left out: empty
/// slots around a pattern do not matter.
const RECIPES: &[Recipe] = &[
    Recipe {
        pattern: &["L"],
        output: Output::PlanksOfTheLog,
        count: 4,
    },
    Recipe {
        pattern: &["P", "P"],
        output: Output::Fixed(STICK_ID),
        count: 4,
    },
    Recipe {
        pattern: &[".I", "I."],
        output: Output::Fixed(SCISSORS_ID),
        count: 1,
    },
    Recipe {
        pattern: &["K", "S"],
        output: Output::Fixed(TORCH_ID),
        count: 4,
    },
    Recipe {
        pattern: &["PP", "PP"],
        output: Output::Fixed(WORKBENCH_ID),
        count: 1,
    },
    Recipe {
        pattern: &["CCC", "C.C", "CCC"],
        output: Output::Fixed(FURNACE_ID),
        count: 1,
    },
    Recipe {
        pattern: &["P..", "PP.", "PPP"],
        output: Output::WoodenStairs,
        count: 4,
    },
    Recipe {
        pattern: &["C..", "CC.", "CCC"],
        output: Output::Fixed(STONE_STAIRS_ID),
        count: 4,
    },
    Recipe {
        pattern: &["PSP", "PSP"],
        output: Output::Fixed(FENCE_ID),
        count: 3,
    },
    Recipe {
        pattern: &["SPS", "SPS"],
        output: Output::Fixed(FENCE_GATE_ID),
        count: 1,
    },
    Recipe {
        pattern: &["WWW", "PPP"],
        output: Output::Fixed(BED_ID),
        count: 1,
    },
    Recipe {
        pattern: &["B"],
        output: Output::Fixed(BONEMEAL_ID),
        count: 1,
    },
    Recipe {
        pattern: &["GGG", "GGG"],
        output: Output::Fixed(GLASS_PANE_ID),
        count: 16,
    },
    Recipe {
        pattern: &["..S", ".ST", "S.T"],
        output: Output::Fixed(FISHING_ROD_ID),
        count: 1,
    },
    Recipe {
        pattern: &["I.I", ".I."],
        output: Output::Fixed(IRON_BUCKET_ID),
        count: 1,
    },
    Recipe {
        pattern: &["P.P", ".P."],
        output: Output::Fixed(WOOD_BUCKET_ID),
        count: 1,
    },
    Recipe {
        pattern: &["NNN", "NNN", "NNN"],
        output: Output::Fixed(SNOW_BLOCK_ID),
        count: 1,
    },
    Recipe {
        pattern: &["MMM", ".S.", ".S."],
        output: Output::Tool(ToolClass::Pickaxe),
        count: 1,
    },
    Recipe {
        pattern: &["MM", "MS", ".S"],
        output: Output::Tool(ToolClass::Axe),
        count: 1,
    },
    Recipe {
        pattern: &["M", "S", "S"],
        output: Output::Tool(ToolClass::Shovel),
        count: 1,
    },
    Recipe {
        pattern: &["MM", ".S", ".S"],
        output: Output::Tool(ToolClass::Hoe),
        count: 1,
    },
    Recipe {
        pattern: &["M", "M", "S"],
        output: Output::Tool(ToolClass::Sword),
        count: 1,
    },
];

/// The full ids of the item kinds the recipes make; planks and wooden
/// stairs stand for every tree type, and a tool recipe makes its tool in
/// every material.
#[cfg(test)]
pub(crate) fn output_ids() -> impl Iterator<Item = &'static str> {
    let dough = std::iter::once(DOUGH_ID);
    dough.chain(RECIPES.iter().flat_map(|recipe| {
        match recipe.output {
            Output::Fixed(id) => vec![id],
            Output::PlanksOfTheLog => vec![WoodKind::Planks.id()],
            Output::WoodenStairs => vec![WOODEN_STAIRS_ID],
            Output::Tool(class) => Material::ALL
                .into_iter()
                .filter_map(|material| Tool { class, material }.id())
                .collect(),
        }
    }))
}

/// The full ids of the item kinds the recipes take.
#[cfg(test)]
pub(crate) fn input_ids() -> impl Iterator<Item = &'static str> {
    RECIPES
        .iter()
        .flat_map(|recipe| recipe.pattern.iter().flat_map(|line| line.bytes()))
        .filter_map(Input::from_letter)
        .flat_map(Input::ids)
        .chain([WHEAT_ID, WOOD_WATER_BUCKET_ID, IRON_WATER_BUCKET_ID])
}

/// What the grid makes: the output item and how many, or `None` when the
/// items in it match no recipe.
pub fn craft(grid: &Grid) -> Option<(Item, u32)> {
    dough(grid).or_else(|| RECIPES.iter().find_map(|recipe| make(recipe, grid)))
}

/// The dough recipe (`game-mechanics/RECIPES.md`, Dough): three wheat side
/// by side in one row of the workbench grid and one bucket of water, wood or
/// iron, in any other slot, and nothing else, give three dough. Only the
/// 3 by 3 grid has a row of three. The bucket is left empty in its slot when
/// the dough is taken ([`super::grid::CraftingGrid::use_inputs`]).
fn dough(grid: &Grid) -> Option<(Item, u32)> {
    if grid.width != 3 || grid.height != 3 {
        return None;
    }
    let items: Vec<Item> = grid.slots.iter().flatten().copied().collect();
    let buckets = items
        .iter()
        .filter(|item| buckets::left_after_recipe(item.id).is_some())
        .count();
    let wheat_row = (0..grid.height).any(|row| {
        (0..grid.width).all(|column| grid.get(column, row).is_some_and(|i| i.id == WHEAT_ID))
    });
    (items.len() == 4 && buckets == 1 && wheat_row).then_some((Item::plain(DOUGH_ID), 3))
}

/// The output of `recipe` for `grid`, if the grid holds its pattern, as it
/// is or mirrored, and nothing else.
fn make(recipe: &Recipe, grid: &Grid) -> Option<(Item, u32)> {
    let (column, row, width, height) = grid.used_box()?;
    let pattern_height = recipe.pattern.len();
    let pattern_width = recipe.pattern.first().map_or(0, |line| line.len());
    if (width, height) != (pattern_width, pattern_height) {
        return None;
    }
    let fits = |mirrored: bool| {
        (0..height).all(|r| {
            (0..width).all(|c| {
                let letter_column = if mirrored { width - 1 - c } else { c };
                let wanted = recipe
                    .pattern
                    .get(r)
                    .and_then(|line| line.as_bytes().get(letter_column))
                    .and_then(|&letter| Input::from_letter(letter));
                match (wanted, grid.get(column + c, row + r)) {
                    (None, None) => true,
                    (Some(input), Some(item)) => input.accepts(item),
                    _ => false,
                }
            })
        })
    };
    if !fits(false) && !fits(true) {
        return None;
    }
    let item = match recipe.output {
        Output::Fixed(id) => Item::plain(id),
        Output::PlanksOfTheLog => Item::planks(one_tree_type(grid)?),
        Output::WoodenStairs => Item::wooden_stairs(one_tree_type(grid)?),
        Output::Tool(class) => Item::plain(
            Tool {
                class,
                material: one_material(grid)?,
            }
            .id()?,
        ),
    };
    Some((item, recipe.count))
}

/// The tool material an item is, if it is one (`game-mechanics/RECIPES.md`,
/// Tool materials): planks of any tree type are wood, cobblestone is stone.
fn tool_material(item: Item) -> Option<Material> {
    [
        (WoodKind::Planks.id(), Material::Wood),
        (COBBLESTONE_ID, Material::Stone),
        (COPPER_INGOT_ID, Material::Copper),
        (IRON_INGOT_ID, Material::Iron),
        (GOLD_INGOT_ID, Material::Gold),
        (DIAMOND_ID, Material::Diamond),
    ]
    .into_iter()
    .find_map(|(id, material)| (id == item.id).then_some(material))
}

/// The tool material of every item in the grid that is one, if they are
/// all the same material.
fn one_material(grid: &Grid) -> Option<Material> {
    let mut materials = grid
        .slots
        .iter()
        .flatten()
        .filter_map(|&item| tool_material(item));
    let first = materials.next()?;
    materials.all(|material| material == first).then_some(first)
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
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const STICK: Item = Item::plain(STICK_ID);
    const WOOL: Item = Item::plain(WOOL_ID);
    const COBBLE: Item = Item::plain(COBBLESTONE_ID);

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
                    b'G' => Some(Item::plain(glass::ID)),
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
    fn the_hoe_also_comes_from_its_mirror_image() {
        // game-mechanics/RECIPES.md: the hoe with the material on the right.
        for material in Material::ALL {
            let made = tool_bench(&[".MM", ".S.", ".S."], &[material_item(material)]);
            assert_eq!(made, one_tool(ToolClass::Hoe, material), "{material:?}");
        }
    }

    #[test]
    fn every_tool_kind_in_every_material_has_a_recipe() {
        // Issue #645: the pickaxe, the shovel, the axe, the hoe and the sword
        // are made at the workbench in every tool material
        // (specification/RECIPES.md, Tools and weapons).
        let made: Vec<&str> = output_ids().collect();
        for class in [
            ToolClass::Pickaxe,
            ToolClass::Shovel,
            ToolClass::Axe,
            ToolClass::Hoe,
            ToolClass::Sword,
        ] {
            for material in Material::ALL {
                let tool = Tool { class, material };
                let id = tool.id();
                assert!(id.is_some_and(|id| made.contains(&id)), "{tool:?}: {id:?}");
            }
        }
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
    fn stone_gives_no_stone_tool() {
        // game-mechanics/RECIPES.md, Tool materials: stone is cobblestone.
        let stone = Item::plain(crate::blocks::kinds::stone::STONE_ID);
        assert_eq!(tool_bench(&PICKAXE, &[stone]), None);
    }

    #[test]
    fn ingots_and_diamonds_from_the_inventory_give_their_swords() {
        // game-mechanics/RECIPES.md: Sword .M. / .M. / .S., gives 1, with
        // copper ingot, gold ingot and diamond as tool materials; here as
        // the item stacks the inventory holds.
        for (id, material) in [
            (COPPER_INGOT_ID, Material::Copper),
            (GOLD_INGOT_ID, Material::Gold),
            (DIAMOND_ID, Material::Diamond),
        ] {
            let mut stacks = [const { None }; 9];
            stacks[1] = Some(ItemStack::new(id, 3));
            stacks[4] = Some(ItemStack::new(id, 1));
            stacks[7] = Some(ItemStack::new(STICK_ID, 2));
            let made = craft(&Grid::of_stacks(3, 3, &stacks));
            assert_eq!(made, one_tool(ToolClass::Sword, material), "{id}");
        }
    }

    #[test]
    fn every_tool_and_sword_pattern_is_taller_than_the_inventory_grid() {
        // game-mechanics/RECIPES.md: the tool and sword recipes are 3 by 3,
        // so they are made only at the workbench.
        for recipe in RECIPES {
            if let Output::Tool(class) = recipe.output {
                assert_eq!(recipe.pattern.len(), 3, "{class:?}");
            }
        }
    }

    #[test]
    fn one_log_gives_four_planks_of_its_tree_type_from_every_slot() {
        // game-mechanics/RECIPES.md: Planks, 2 by 2, 1 log of one tree type
        // in any slot, gives 4 planks of that tree type.
        for tree in TreeType::ALL {
            for (column, row) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let mut grid = Grid::inventory();
                assert!(grid.put(column, row, Some(Item::log(tree))));
                assert_eq!(
                    craft(&grid),
                    Some((Item::planks(tree), 4)),
                    "{tree:?} at {column}, {row}"
                );
            }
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
    fn two_planks_one_above_the_other_give_four_sticks_in_either_column() {
        // game-mechanics/RECIPES.md: Sticks, 2 by 2, P / P, gives 4.
        for rows in [&["P.", "P."], &[".P", ".P"]] {
            let made = craft(&grid(Grid::inventory(), rows, &[TreeType::Oak]));
            assert_eq!(made, Some((STICK, 4)), "{rows:?}");
        }
    }

    #[test]
    fn two_iron_ingots_on_a_diagonal_give_scissors_either_way_round() {
        // game-mechanics/RECIPES.md: Scissors, 2 by 2, .I / I., gives 1, and
        // every pattern also works mirrored left to right.
        for rows in [&[".I", "I."], &["I.", ".I"]] {
            let made = craft(&grid(Grid::inventory(), rows, &[]));
            assert_eq!(made, Some((Item::plain(SCISSORS_ID), 1)), "{rows:?}");
        }
    }

    #[test]
    fn a_stack_of_a_kind_no_recipe_uses_spoils_the_pattern() {
        // specification/RECIPES.md, Crafting: an item beside the pattern
        // makes the grid make nothing, whatever its kind.
        let stacks = [
            Some(ItemStack::new(WoodKind::Planks.id(), 1)),
            Some(ItemStack::new("wanderlands:dirt", 1)),
            Some(ItemStack::new(WoodKind::Planks.id(), 1)),
            None,
        ];
        assert_eq!(craft(&Grid::of_stacks(2, 2, &stacks)), None);
    }

    #[test]
    fn planks_from_the_inventory_give_sticks() {
        // specification/RECIPES.md: sticks from planks of any tree type,
        // here planks that carry none.
        let stacks = [
            Some(ItemStack::new(WoodKind::Planks.id(), 5)),
            None,
            Some(ItemStack::new(WoodKind::Planks.id(), 1)),
            None,
        ];
        assert_eq!(craft(&Grid::of_stacks(2, 2, &stacks)), Some((STICK, 4)));
    }

    #[test]
    fn four_planks_in_the_inventory_grid_give_one_workbench() {
        // game-mechanics/RECIPES.md: Workbench, 2 by 2, PP / PP, gives 1.
        let made = craft(&grid(Grid::inventory(), &["PP", "PP"], &[TreeType::Oak]));
        assert_eq!(made, Some((Item::plain(WORKBENCH_ID), 1)));
    }

    #[test]
    fn the_workbench_takes_mixed_planks() {
        // specification/RECIPES.md: a workbench from birch and pine planks.
        let made = craft(&grid(
            Grid::inventory(),
            &["PP", "PP"],
            &[TreeType::Birch, TreeType::Pine],
        ));
        assert_eq!(made, Some((Item::plain(WORKBENCH_ID), 1)));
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
                Some((Item::plain(WORKBENCH_ID), 1)),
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
    fn nine_snowballs_give_one_snow_block_and_eight_give_nothing() {
        // game-mechanics/RECIPES.md, Snow block: NNN / NNN / NNN.
        let n = Some(SNOWBALL_ID);
        assert_eq!(bench_of([n; 9]), Some((Item::plain(SNOW_BLOCK_ID), 1)));
        assert_eq!(bench_of([n, n, n, n, None, n, n, n, n]), None);
    }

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
    fn six_glass_blocks_in_the_top_two_rows_give_sixteen_glass_panes() {
        // game-mechanics/RECIPES.md: Glass pane, GGG / GGG, gives 16.
        assert_eq!(
            bench(&["GGG", "GGG", "..."], &[]),
            Some((Item::plain(GLASS_PANE_ID), 16))
        );
    }

    #[test]
    fn six_glass_blocks_in_the_bottom_two_rows_give_sixteen_glass_panes() {
        // specification/RECIPES.md, Crafting: a fixed arrangement may be
        // placed anywhere in the grid where it fits.
        assert_eq!(
            bench(&["...", "GGG", "GGG"], &[]),
            Some((Item::plain(GLASS_PANE_ID), 16))
        );
    }

    #[test]
    fn glass_blocks_from_the_inventory_give_glass_panes() {
        // game-mechanics/RECIPES.md: Glass pane, GGG / GGG, gives 16; here
        // as the item stacks the inventory holds.
        let mut stacks = [const { None }; 9];
        for slot in &mut stacks[..6] {
            *slot = Some(ItemStack::new(glass::ID, 1));
        }
        assert_eq!(
            craft(&Grid::of_stacks(3, 3, &stacks)),
            Some((Item::plain(GLASS_PANE_ID), 16))
        );
    }

    #[test]
    fn five_glass_blocks_give_no_glass_panes() {
        // game-mechanics/RECIPES.md: the pattern takes six glass blocks.
        assert_eq!(bench(&["GGG", "GG.", "..."], &[]), None);
    }

    #[test]
    fn glass_blocks_in_the_inventory_grid_make_nothing() {
        // specification/RECIPES.md: glass panes are made at the workbench;
        // the inventory grid cannot make a recipe that needs the larger grid.
        let full = grid(Grid::inventory(), &["GG", "GG"], &[]);
        assert_eq!(craft(&full), None);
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
    fn mirrored_stairs_give_the_same_stairs() {
        // specification/RECIPES.md: stairs that rise the other way.
        assert_eq!(
            bench(&["..P", ".PP", "PPP"], &[TreeType::Pine]),
            Some((Item::wooden_stairs(TreeType::Pine), 4))
        );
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
    fn six_cobblestone_give_four_stone_stairs() {
        // game-mechanics/RECIPES.md: Stone stairs, C.. / CC. / CCC, gives 4.
        for rows in [&["C..", "CC.", "CCC"][..], &["..C", ".CC", "CCC"]] {
            assert_eq!(
                bench(rows, &[]),
                Some((Item::plain(STONE_STAIRS_ID), 4)),
                "{rows:?}"
            );
        }
    }

    #[test]
    fn eight_cobblestone_round_an_empty_centre_give_one_furnace() {
        // game-mechanics/RECIPES.md: Furnace, 3 by 3, CCC / C.C / CCC, gives 1.
        assert_eq!(
            bench(&["CCC", "C.C", "CCC"], &[]),
            Some((Item::plain(FURNACE_ID), 1))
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

    /// A grid of the given size with `top` above a stick in the given column.
    fn above_a_stick(mut grid: Grid, column: usize, top: Item) -> Grid {
        assert!(grid.put(column, 0, Some(top)));
        assert!(grid.put(column, 1, Some(STICK)));
        grid
    }

    #[test]
    fn coal_above_a_stick_gives_four_torches_in_either_grid() {
        // game-mechanics/RECIPES.md: Torch, 2 by 2, K / S, gives 4 torches.
        for grid in [Grid::inventory(), Grid::workbench()] {
            for column in [0, 1] {
                let grid = above_a_stick(grid.clone(), column, Item::plain(COAL_ID));
                assert_eq!(craft(&grid), Some((Item::plain(TORCH_ID), 4)));
            }
        }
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
    fn four_planks_and_two_sticks_give_three_fences() {
        // game-mechanics/RECIPES.md: Fence, PSP / PSP, gives 3.
        for rows in [&["PSP", "PSP", "..."][..], &["...", "PSP", "PSP"]] {
            assert_eq!(
                bench(rows, &[TreeType::Oak, TreeType::Pine, TreeType::Beech]),
                Some((Item::plain(FENCE_ID), 3)),
                "{rows:?}"
            );
        }
    }

    #[test]
    fn four_sticks_and_two_planks_give_one_fence_gate() {
        // game-mechanics/RECIPES.md: Fence gate, SPS / SPS, gives 1.
        assert_eq!(
            bench(&["SPS", "SPS", "..."], &[TreeType::Birch, TreeType::Oak]),
            Some((Item::plain(FENCE_GATE_ID), 1))
        );
    }

    #[test]
    fn three_wool_above_three_planks_give_one_bed() {
        // game-mechanics/RECIPES.md: Bed, ... / WWW / PPP, gives 1.
        assert_eq!(
            bench(
                &["...", "WWW", "PPP"],
                &[TreeType::Oak, TreeType::Birch, TreeType::Pine]
            ),
            Some((Item::plain(BED_ID), 1))
        );
    }

    #[test]
    fn planks_above_wool_make_no_bed() {
        assert_eq!(bench(&["...", "PPP", "WWW"], &[TreeType::Oak]), None);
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
    fn one_bone_in_any_slot_of_the_workbench_grid_gives_one_bonemeal() {
        // game-mechanics/RECIPES.md: Bonemeal, any grid, 1 bone in any slot,
        // gives 1 bonemeal.
        for column in 0..3 {
            for row in 0..3 {
                assert_eq!(
                    with_bones(Grid::workbench(), &[(column, row)]),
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

    #[test]
    fn every_recipe_pattern_is_a_rectangle_of_known_letters() {
        for recipe in RECIPES {
            let width = recipe.pattern.first().map_or(0, |line| line.len());
            assert!(width > 0, "{recipe:?} is not empty");
            for line in recipe.pattern {
                assert_eq!(line.len(), width, "{recipe:?} has rows of one width");
                assert!(
                    line.bytes()
                        .all(|b| b == b'.' || Input::from_letter(b).is_some())
                );
            }
        }
    }
}

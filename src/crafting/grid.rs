//! The crafting grid of an open screen and its output slot
//! (`specification/RECIPES.md`, Crafting; `game-mechanics/RECIPES.md`,
//! Recipes: grids).
//!
//! The output slot shows what the items in the grid make, except while output
//! is left in it: output that did not all fit into the inventory stays in
//! the slot, whatever the player changes in the grid, until it is all
//! taken. Taking the output and closing the grid go through the inventory
//! (`crate::inventory`), which the output goes into.

use crate::items::buckets;
use crate::items::stack::ItemStack;

use super::recipes::{Grid, craft};

/// A crafting grid and its output slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftingGrid {
    width: usize,
    height: usize,
    slots: Vec<Option<ItemStack>>,
    output: Option<ItemStack>,
    /// Whether the output slot holds output left from a craft rather than
    /// what the grid makes.
    left_over: bool,
}

impl CraftingGrid {
    /// An empty grid `width` slots wide and `height` high.
    pub fn new(width: usize, height: usize) -> CraftingGrid {
        CraftingGrid {
            width,
            height,
            slots: vec![None; width * height],
            output: None,
            left_over: false,
        }
    }

    /// What the grid slot `slot` holds, row by row from the top left; `None`
    /// for an empty slot and a slot beyond the last.
    pub fn get(&self, slot: usize) -> Option<&ItemStack> {
        self.slots.get(slot).and_then(Option::as_ref)
    }

    /// What the grid slot `slot` holds, to change; `None` for a slot beyond
    /// the last. The output follows the change at [`CraftingGrid::refresh`].
    pub fn slot_mut(&mut self, slot: usize) -> Option<&mut Option<ItemStack>> {
        self.slots.get_mut(slot)
    }

    /// What the output slot shows.
    pub fn output(&self) -> Option<&ItemStack> {
        self.output.as_ref()
    }

    /// Whether the output slot holds output left from a craft.
    pub fn is_left_over(&self) -> bool {
        self.left_over
    }

    /// Shows in the output slot what the items in the grid make, unless
    /// output is left in it.
    pub fn refresh(&mut self) {
        if !self.left_over {
            let grid = Grid::of_stacks(self.width, self.height, &self.slots);
            self.output = craft(&grid).map(|(item, count)| item.stack(count));
        }
    }

    /// Uses the inputs of one craft: one item from each slot that holds
    /// any. A grid that makes something holds nothing but the recipe's
    /// inputs, so every such slot is one the recipe uses. A bucket of water
    /// leaves its empty bucket (`specification/ITEMS.md`, Containers): in
    /// its slot when it was the last there, and otherwise among the
    /// returned items, for the inventory to take.
    pub fn use_inputs(&mut self) -> Vec<ItemStack> {
        let mut left = Vec::new();
        for slot in &mut self.slots {
            if let Some(stack) = slot {
                let empty = buckets::left_after_recipe(&stack.id).map(|id| ItemStack::new(id, 1));
                stack.count -= 1;
                match (stack.count, empty) {
                    (0, Some(empty)) => *slot = Some(empty),
                    (0, None) => *slot = None,
                    (_, Some(empty)) => left.push(empty),
                    (_, None) => {}
                }
            }
        }
        left
    }

    /// Leaves `rest` in the output slot after a take: output left over when
    /// there is any, otherwise what the grid makes.
    pub fn leave(&mut self, rest: Option<ItemStack>) {
        self.left_over = rest.is_some();
        self.output = rest;
        self.refresh();
    }

    /// Empties the grid and the output slot, keeping the grid's size, and
    /// returns what they held:
    /// the items in the grid, then output left in the output slot. The
    /// output the grid only shows is not made.
    pub fn empty(&mut self) -> Vec<ItemStack> {
        let left_over = self.left_over;
        let taken = std::mem::replace(self, CraftingGrid::new(self.width, self.height));
        let mut items: Vec<ItemStack> = taken.slots.into_iter().flatten().collect();
        if left_over {
            items.extend(taken.output);
        }
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::workbench::WORKBENCH_ID;
    use crate::blocks::state::tree_states;
    use crate::blocks::tree_type::TreeType;
    use crate::crafting::recipes::{BONE_ID, BONEMEAL_ID, STICK_ID, WOODEN_STAIRS_ID};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const PLANKS: &str = "wanderlands:planks";
    const LOG: &str = "wanderlands:log";
    const DIRT: &str = "wanderlands:dirt";

    /// One item of the kind `id` of the tree type `tree`.
    fn wood(id: &str, tree: &str) -> Option<ItemStack> {
        Some(ItemStack::new(id, 1).with_states(tree_states(tree)))
    }

    /// A grid `width` slots wide holding `stacks` row by row.
    fn grid_of(width: usize, stacks: Vec<Option<ItemStack>>) -> CraftingGrid {
        let mut grid = CraftingGrid::new(width, stacks.len() / width);
        for (i, stack) in stacks.into_iter().enumerate() {
            if let Some(slot) = grid.slot_mut(i) {
                *slot = stack;
            }
        }
        grid.refresh();
        grid
    }

    /// The inventory's grid, 2 by 2, holding `stacks` row by row.
    fn grid(stacks: [Option<(&str, u32)>; 4]) -> CraftingGrid {
        let mut grid = CraftingGrid::new(2, 2);
        for (i, stack) in stacks.into_iter().enumerate() {
            if let Some(slot) = grid.slot_mut(i) {
                *slot = stack.map(|(id, count)| ItemStack::new(id, count));
            }
        }
        grid.refresh();
        grid
    }

    #[test]
    fn the_output_slot_shows_what_the_grid_makes_before_anything_is_taken() {
        // game-mechanics/RECIPES.md, Recipes: grids and counts: Sticks, P / P, 4.
        let grid = grid([Some((PLANKS, 1)), None, Some((PLANKS, 1)), None]);
        assert_eq!(grid.output(), Some(&ItemStack::new(STICK_ID, 4)));
    }

    #[test]
    fn a_log_shows_four_planks_of_its_tree_type() {
        // specification/RECIPES.md: a log always gives planks of its own tree
        // type; game-mechanics/RECIPES.md: Planks, gives 4.
        for tree in TreeType::ALL {
            let value = tree.state_value();
            let grid = grid_of(2, vec![None, None, wood(LOG, value), None]);
            let planks = ItemStack::new(PLANKS, 4).with_states(tree_states(value));
            assert_eq!(grid.output(), Some(&planks), "{value}");
        }
    }

    #[test]
    fn sticks_from_birch_planks_and_from_pine_planks_are_one_item() {
        // specification/RECIPES.md: the sticks are the same item whatever
        // the planks were.
        let birch = grid_of(
            2,
            vec![wood(PLANKS, "birch"), None, wood(PLANKS, "birch"), None],
        );
        let pine = grid_of(
            2,
            vec![wood(PLANKS, "pine"), None, wood(PLANKS, "pine"), None],
        );
        // Stacks of one kind in one state share a slot.
        let sticks = ItemStack::new(STICK_ID, 4);
        assert_eq!(birch.output(), Some(&sticks), "from birch planks");
        assert_eq!(pine.output(), Some(&sticks), "from pine planks");
    }

    #[test]
    fn four_planks_of_mixed_tree_types_show_one_workbench() {
        // specification/RECIPES.md: a workbench from planks of any tree
        // type, mixed; game-mechanics/RECIPES.md: Workbench, PP / PP, gives 1.
        let grid = grid_of(
            2,
            vec![
                wood(PLANKS, "oak"),
                wood(PLANKS, "birch"),
                wood(PLANKS, "beech"),
                wood(PLANKS, "pine"),
            ],
        );
        assert_eq!(grid.output(), Some(&ItemStack::new(WORKBENCH_ID, 1)));
    }

    #[test]
    fn wooden_stairs_keep_the_tree_type_of_their_planks() {
        // specification/RECIPES.md, Stairs; game-mechanics/RECIPES.md:
        // Wooden stairs, P.. / PP. / PPP, gives 4.
        let p = || wood(PLANKS, "beech");
        let grid = grid_of(3, vec![p(), None, None, p(), p(), None, p(), p(), p()]);
        let stairs = ItemStack::new(WOODEN_STAIRS_ID, 4).with_states(tree_states("beech"));
        assert_eq!(grid.output(), Some(&stairs));
    }

    #[test]
    fn a_pattern_with_another_item_beside_it_shows_no_output() {
        // specification/RECIPES.md, Crafting: the grid makes nothing.
        let grid = grid([Some((PLANKS, 1)), Some((DIRT, 1)), Some((PLANKS, 1)), None]);
        assert_eq!(grid.output(), None);
    }

    #[test]
    fn taking_dough_leaves_the_empty_bucket_where_the_water_was() {
        // Issue #209; specification/ITEMS.md, Containers: the dough recipe
        // leaves the bucket empty.
        let wheat = || Some(ItemStack::new(crate::blocks::kinds::crops::WHEAT_ID, 1));
        let water = Some(ItemStack::new(buckets::IRON_WATER_BUCKET_ID, 1));
        let mut grid = grid_of(
            3,
            vec![
                None,
                water,
                None,
                wheat(),
                wheat(),
                wheat(),
                None,
                None,
                None,
            ],
        );
        assert_eq!(
            grid.output().map(|stack| stack.id.as_str()),
            Some(crate::food::DOUGH_ID)
        );
        let left = grid.use_inputs();
        assert!(left.is_empty(), "the bucket stays in the grid");
        assert_eq!(
            grid.get(1),
            Some(&ItemStack::new(buckets::IRON_BUCKET_ID, 1))
        );
        for slot in 3..6 {
            assert_eq!(grid.get(slot), None, "the wheat is used");
        }
    }

    #[test]
    fn of_two_buckets_of_water_one_stays_and_the_empty_one_is_handed_back() {
        let wheat = || Some(ItemStack::new(crate::blocks::kinds::crops::WHEAT_ID, 1));
        let water = Some(ItemStack::new(buckets::WOOD_WATER_BUCKET_ID, 2));
        let mut grid = grid_of(
            3,
            vec![
                wheat(),
                wheat(),
                wheat(),
                water,
                None,
                None,
                None,
                None,
                None,
            ],
        );
        let left = grid.use_inputs();
        assert_eq!(left, vec![ItemStack::new(buckets::WOOD_BUCKET_ID, 1)]);
        assert_eq!(
            grid.get(3),
            Some(&ItemStack::new(buckets::WOOD_WATER_BUCKET_ID, 1))
        );
    }

    #[test]
    fn one_craft_uses_one_item_from_each_used_slot() {
        // game-mechanics/RECIPES.md, Recipes: grids: one item from each slot
        // the pattern uses; the rest of a stack stays in the grid.
        let mut grid = grid([Some((PLANKS, 5)), None, Some((PLANKS, 1)), None]);
        grid.use_inputs();
        assert_eq!(grid.get(0), Some(&ItemStack::new(PLANKS, 4)));
        assert_eq!(grid.get(2), None, "the last plank of its slot is used");
    }

    #[test]
    fn ten_crafts_use_ten_bones_and_give_ten_bonemeal() {
        // game-mechanics/RECIPES.md: Bonemeal, 1 bone gives 1 bonemeal; one
        // craft uses one item from each used slot.
        let mut grid = grid([None, None, Some((BONE_ID, 10)), None]);
        let mut made = 0;
        for _ in 0..10 {
            assert_eq!(
                grid.output().map(|stack| stack.id.as_str()),
                Some(BONEMEAL_ID)
            );
            made += grid.output().map_or(0, |stack| stack.count);
            grid.use_inputs();
            grid.refresh();
        }
        assert_eq!(made, 10);
        assert_eq!(grid.get(2), None, "all ten bones are used");
        assert_eq!(grid.output(), None, "nothing is left to craft");
    }

    #[test]
    fn left_over_output_stays_shown_whatever_the_grid_holds() {
        // game-mechanics/RECIPES.md, Recipes: grids: the slot keeps showing
        // output left in it until all of it is taken.
        let mut grid = grid([Some((PLANKS, 1)), None, Some((PLANKS, 1)), None]);
        grid.leave(Some(ItemStack::new(STICK_ID, 3)));
        if let Some(slot) = grid.slot_mut(2) {
            *slot = None;
        }
        grid.refresh();
        assert_eq!(grid.output(), Some(&ItemStack::new(STICK_ID, 3)));
    }

    #[test]
    fn once_the_left_over_output_is_taken_the_slot_shows_the_grid_again() {
        let mut grid = grid([Some((PLANKS, 2)), None, Some((PLANKS, 2)), None]);
        grid.leave(Some(ItemStack::new(STICK_ID, 3)));
        grid.leave(None);
        assert_eq!(grid.output(), Some(&ItemStack::new(STICK_ID, 4)));
        assert!(!grid.is_left_over());
    }

    #[test]
    fn emptying_gives_the_grid_items_and_the_left_over_output_but_not_the_shown_output() {
        // game-mechanics/RECIPES.md, Recipes: grids: on close the grid items
        // and output left in the output slot go back; shown output is not made.
        let mut shown = grid([Some((PLANKS, 1)), None, Some((PLANKS, 1)), None]);
        assert_eq!(shown.empty(), vec![ItemStack::new(PLANKS, 1); 2]);
        let mut left = grid([Some((DIRT, 1)), None, None, None]);
        left.leave(Some(ItemStack::new(STICK_ID, 3)));
        let items = left.empty();
        assert!(items.contains(&ItemStack::new(STICK_ID, 3)), "{items:?}");
        assert!(items.contains(&ItemStack::new(DIRT, 1)), "{items:?}");
        assert_eq!(left, CraftingGrid::new(2, 2), "empty, the same size");
    }
}

//! The crafting grid of an open screen and its output slot
//! (`specification/RECIPES.md`, Crafting; `game-mechanics/RECIPES.md`,
//! Recipes: grids).
//!
//! The output slot shows what the items in the grid make, except while output
//! is left in it: output that did not all fit into the inventory stays in
//! the slot, whatever the player changes in the grid, until it is all
//! taken. Taking the output and closing the grid go through the inventory
//! (`crate::inventory`), which the output goes into.

use crate::items::stack::ItemStack;
use crate::modes::GameMode;

use super::recipes::{Grid, Use, plan};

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
    /// The slots one craft of the shown output takes an item from, and what
    /// each leaves there.
    uses: Vec<Use>,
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
            uses: Vec::new(),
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

    /// How many slots it has, but for the output.
    pub fn slots(&self) -> usize {
        self.slots.len()
    }

    /// Shows `output` in the output slot, whatever the grid makes.
    pub fn show_output(&mut self, output: Option<ItemStack>) {
        self.output = output;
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
            let craft = plan(&grid).filter(|craft| self.leaves_fit(&craft.uses));
            self.output = craft.as_ref().map(|craft| craft.item.stack(craft.count));
            self.uses = craft.map(|craft| craft.uses).unwrap_or_default();
        }
    }

    /// Whether every item a craft leaves behind takes the place of the last
    /// item in its slot, so that it is never lost. A slot whose items leave
    /// something behind holds one item, because such items never stack
    /// (`game-mechanics/MISC.md`, Stacking and inventory); a grid that
    /// holds more makes nothing.
    fn leaves_fit(&self, uses: &[Use]) -> bool {
        uses.iter()
            .filter(|used| used.leaves.is_some())
            .all(|used| {
                self.slots
                    .get(used.slot)
                    .and_then(Option::as_ref)
                    .is_some_and(|stack| stack.count == 1)
            })
    }

    /// Uses the inputs of one craft of the shown output: one item from each
    /// slot the recipe takes, and an item a recipe leaves behind, such as the
    /// empty bucket of a bucket of water, takes its input's place in the slot
    /// (`specification/RECIPES.md`, Food). In creative mode every input stays
    /// as it is (`specification/GAME-MODES.md`, Creative). Returns `false`, and
    /// changes nothing, when the grid shows no output of its own.
    pub fn use_inputs(&mut self, mode: GameMode) -> bool {
        if self.left_over || self.output.is_none() || !self.leaves_fit(&self.uses) {
            return false;
        }
        if mode == GameMode::Creative {
            return true;
        }
        for used in std::mem::take(&mut self.uses) {
            let Some(slot) = self.slots.get_mut(used.slot) else {
                continue;
            };
            if let Some(stack) = slot {
                stack.count = stack.count.saturating_sub(1);
                if stack.count == 0 {
                    *slot = used.leaves.map(|id| ItemStack::new(id, 1));
                }
            }
        }
        true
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
    use crate::blocks::state::tree_states;
    use crate::blocks::tree_type::TreeType;
    use crate::crafting::recipes::STICK_ID;
    use crate::items::buckets;

    const PLANKS: &str = "wanderlands:item:planks";
    const LOG: &str = "wanderlands:item:log";
    const DIRT: &str = "wanderlands:item:dirt";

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
        assert!(grid.use_inputs(GameMode::Survival), "the dough is made");
        assert_eq!(
            grid.get(1),
            Some(&ItemStack::new(buckets::IRON_BUCKET_ID, 1))
        );
        for slot in 3..6 {
            assert_eq!(grid.get(slot), None, "the wheat is used");
        }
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

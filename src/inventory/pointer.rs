//! Moving items with the mouse on the inventory screen
//! (`specification/ITEMS.md`, The inventory screen; `game-mechanics/MISC.md`,
//! Stacking and inventory).
//!
//! The player takes items from a slot onto the pointer and places them in
//! another slot. The left mouse button takes or puts a whole stack, the
//! right mouse button takes half a stack, the pointer getting the larger
//! half, or puts one item. Placing the stack on the pointer on a slot of
//! another kind or state swaps the two; placing it on a slot of the same
//! kind and state merges them up to the stack limit, and what does not fit
//! stays on the pointer.
//! A left click on the crafting output slot takes the whole output onto the
//! pointer, or adds it to the same kind and state on the pointer when the
//! whole output fits; any other button takes the output into the inventory.
//! A left click on it with shift held crafts as often as the grid and the
//! pointer allow ([`Inventory::shift_click_output`]).
//! No move makes or loses an item.
//!
//! A stack still on the pointer when the screen closes, or after a right
//! click outside the screen's panels, is dropped into the world
//! ([`super::drops`]).

use bevy::prelude::*;

use crate::items::stack::ItemStack;
use crate::modes::GameMode;

#[cfg(test)]
use super::STACK_LIMIT;
use super::{Inventory, Slot, move_stack};

/// The stack a player carries on their pointer, if any. It never holds a
/// stack of 0 items or one above the stack limit.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldStack(pub Option<ItemStack>);

/// Asks for the stack on the pointer of `player` to be dropped into the world, as
/// items the player drops: they clicked the right mouse button outside the
/// screen's panels.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropHeldStack {
    pub player: Entity,
}

impl Inventory {
    /// What the slot `slot` holds, to change; `None` for a slot beyond the
    /// last.
    pub(super) fn slot_mut(&mut self, slot: Slot) -> Option<&mut Option<ItemStack>> {
        match slot {
            Slot::Hotbar(i) => self.hotbar.get_mut(i),
            Slot::Grid(i) => self.grid.get_mut(i),
            Slot::Craft(i) => self.crafting.slot_mut(i),
            Slot::Output => None,
        }
    }

    /// A click of `button` on the slot `slot`, with `held` on the pointer.
    /// A left click on the output slot takes the whole output onto the
    /// pointer; a click of any other button on it takes the output into the
    /// inventory, and the pointer keeps what it carries. On every other
    /// slot, other buttons than the left and the right one, and a slot
    /// beyond the last, change nothing.
    pub fn click(
        &mut self,
        slot: Slot,
        held: &mut Option<ItemStack>,
        button: MouseButton,
        mode: GameMode,
    ) {
        if slot == Slot::Output {
            if button == MouseButton::Left {
                self.take_output_onto(held, mode);
            } else {
                self.take_output(mode);
            }
        } else if let Some(slot) = self.slot_mut(slot) {
            click_slot(slot, held, button);
            self.crafting.refresh();
        }
    }

    /// Moves the stack of a backpack slot into the hotbar, or that of a hotbar
    /// slot into the backpack (`specification/CONTROLS.md`, Controller). What
    /// does not fit there stays in the slot. The other slots are in neither, so
    /// nothing happens to them.
    pub fn move_across(&mut self, slot: Slot) {
        let (from, to) = match slot {
            Slot::Hotbar(i) => (self.hotbar.get_mut(i), self.grid.iter_mut().collect()),
            Slot::Grid(i) => (self.grid.get_mut(i), self.hotbar.iter_mut().collect()),
            Slot::Craft(_) | Slot::Output => return,
        };
        if let Some(from) = from {
            move_stack(from, to);
        }
    }

    /// Moves the stack of a backpack or hotbar slot into the slots `to`, those
    /// of a chest. What does not fit there stays in the slot. The other slots
    /// give nothing.
    pub fn give_to(&mut self, slot: Slot, to: &mut [Option<ItemStack>]) {
        if let Slot::Hotbar(_) | Slot::Grid(_) = slot
            && let Some(from) = self.slot_mut(slot)
        {
            move_stack(from, to.iter_mut().collect());
        }
    }

    /// A left click with shift held on the output slot, with `held` on the
    /// pointer: crafts again and again onto the pointer, each craft as a
    /// plain left click makes it, until the grid makes nothing more or the
    /// pointer has no room for the whole output of the next craft
    /// (`specification/RECIPES.md`, Crafting). Output left in the slot is
    /// taken as a plain left click takes it, and nothing is crafted.
    pub fn shift_click_output(&mut self, held: &mut Option<ItemStack>, mode: GameMode) {
        if self.crafting.is_left_over() {
            self.take_output_onto(held, mode);
            return;
        }
        // Each craft adds at least one item to the pointer, whose stack
        // never goes above the stack limit, so the loop ends.
        while self.take_output_onto(held, mode) {}
    }

    /// Takes the whole output onto the pointer, which carries `held`: output
    /// left in the slot without crafting, otherwise one craft. When the
    /// pointer carries another kind or state, or has no room for the whole
    /// output, nothing is made and nothing moves. Returns whether the
    /// output was taken.
    fn take_output_onto(&mut self, held: &mut Option<ItemStack>, mode: GameMode) -> bool {
        let Some(output) = self.crafting.output().cloned() else {
            return false;
        };
        if output.count == 0 {
            return false;
        }
        let room = match held.as_ref() {
            None => output.limit(),
            Some(carried) if carried.stacks_with(&output) => {
                output.limit().saturating_sub(carried.count)
            }
            Some(_) => 0,
        };
        if room < output.count {
            return false;
        }
        if !self.crafting.is_left_over() && !self.crafting.use_inputs(mode) {
            return false;
        }
        match held.as_mut() {
            Some(carried) => carried.count += output.count,
            None => *held = Some(output),
        }
        self.crafting.leave(None);
        true
    }
}

/// A click on `item` in the item list in creative mode, with `held` on the
/// pointer (`specification/ITEMS.md`, The item list): one of the item goes onto
/// the pointer, or one more when the pointer carries it already, and with
/// `full` set a full stack. Another stack on the pointer is replaced.
pub fn pick_item(item: &ItemStack, held: &mut Option<ItemStack>, full: bool) {
    let carried = held
        .as_ref()
        .filter(|carried| carried.stacks_with(item))
        .map_or(0, |carried| carried.count);
    let count = if full {
        item.limit()
    } else {
        carried.saturating_add(1).min(item.limit())
    };
    *held = Some(item.of_count(count));
}

/// A click of `button` on a slot that holds `slot`, with `held` on the
/// pointer. A slot above its limit, such as a stack of tools an older save
/// left there ([`super::spread`]), gives an empty pointer as many as one slot
/// may hold, and does not swap.
pub(crate) fn click_slot(
    slot: &mut Option<ItemStack>,
    held: &mut Option<ItemStack>,
    button: MouseButton,
) {
    if let Some(lying) = slot.as_mut().filter(|lying| lying.count > lying.limit()) {
        if held.is_none() && matches!(button, MouseButton::Left | MouseButton::Right) {
            let taken = lying.of_count(lying.limit());
            lying.count -= taken.count;
            *held = Some(taken);
        }
        return;
    }
    match button {
        MouseButton::Left => match (slot.as_mut(), held.as_mut()) {
            // Taking a whole stack, putting a whole stack into an empty
            // slot, and swapping two stacks of different kinds or states.
            (Some(lying), Some(carried)) if lying.stacks_with(carried) => {
                let moved = carried.count.min(lying.limit().saturating_sub(lying.count));
                lying.count += moved;
                carried.count -= moved;
                if carried.count == 0 {
                    *held = None;
                }
            }
            _ => std::mem::swap(slot, held),
        },
        MouseButton::Right => match (slot.as_mut(), held.as_mut()) {
            (Some(lying), None) => {
                let taken = lying.count.div_ceil(2);
                lying.count -= taken;
                *held = Some(lying.of_count(taken));
                if lying.count == 0 {
                    *slot = None;
                }
            }
            (None, Some(carried)) => {
                *slot = Some(carried.of_count(1));
                carried.count -= 1;
                if carried.count == 0 {
                    *held = None;
                }
            }
            (Some(lying), Some(carried))
                if lying.stacks_with(carried) && lying.count < lying.limit() =>
            {
                lying.count += 1;
                carried.count -= 1;
                if carried.count == 0 {
                    *held = None;
                }
            }
            // Another kind, or the same kind in another state: the two
            // swap, as with the left button.
            (Some(lying), Some(carried)) if !lying.stacks_with(carried) => {
                std::mem::swap(slot, held)
            }
            // A full stack of the same kind and state takes no more.
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crafting::recipes::STICK_ID;
    use crate::inventory::{GRID_SLOTS, HOTBAR_SLOTS};

    const DIRT: &str = "wanderlands:item:dirt";
    const SAND: &str = "wanderlands:item:sand";
    const AXE: &str = "wanderlands:item:iron_axe";
    const LEFT: MouseButton = MouseButton::Left;
    const RIGHT: MouseButton = MouseButton::Right;

    fn stack(id: &str, count: u32) -> Option<ItemStack> {
        Some(ItemStack::new(id, count))
    }

    /// `count` planks of the tree type `tree`.
    fn planks(tree: &str, count: u32) -> Option<ItemStack> {
        let states = crate::blocks::state::tree_states(tree);
        Some(ItemStack::new("wanderlands:item:planks", count).with_states(states))
    }

    // specification/ITEMS.md, Wood and planks: planks of different tree
    // types do not stack together, so placing one on the other swaps them.
    #[test]
    fn placing_planks_on_planks_of_another_tree_type_swaps_the_two() {
        assert_eq!(
            after(planks("oak", 3), planks("birch", 5), LEFT),
            (planks("birch", 5), planks("oak", 3))
        );
    }

    // specification/ITEMS.md, What an item is: a part of a stack is of the
    // stack's tree type.
    #[test]
    fn half_a_stack_taken_keeps_its_tree_type() {
        assert_eq!(
            after(planks("pine", 10), None, RIGHT),
            (planks("pine", 5), planks("pine", 5))
        );
    }

    /// A click on a slot that holds `slot` with `held` on the pointer: what
    /// the slot and the pointer hold afterwards.
    fn after(
        slot: Option<ItemStack>,
        held: Option<ItemStack>,
        button: MouseButton,
    ) -> (Option<ItemStack>, Option<ItemStack>) {
        let (mut slot, mut held) = (slot, held);
        click_slot(&mut slot, &mut held, button);
        (slot, held)
    }

    #[test]
    fn the_left_button_takes_the_whole_stack_onto_the_pointer() {
        assert_eq!(after(stack(DIRT, 37), None, LEFT), (None, stack(DIRT, 37)));
    }

    #[test]
    fn the_left_button_puts_the_whole_stack_into_an_empty_slot() {
        assert_eq!(after(None, stack(DIRT, 37), LEFT), (stack(DIRT, 37), None));
    }

    #[test]
    fn the_pointer_gets_the_larger_half_of_an_odd_stack() {
        // specification/ITEMS.md: when the stack cannot be split evenly,
        // the pointer gets the larger half.
        assert_eq!(
            after(stack(DIRT, 7), None, RIGHT),
            (stack(DIRT, 3), stack(DIRT, 4))
        );
    }

    #[test]
    fn the_right_button_puts_one_item_into_an_empty_slot() {
        assert_eq!(
            after(None, stack(DIRT, 5), RIGHT),
            (stack(DIRT, 1), stack(DIRT, 4))
        );
    }

    #[test]
    fn the_right_button_puts_one_item_onto_the_same_kind() {
        assert_eq!(
            after(stack(DIRT, 9), stack(DIRT, 5), RIGHT),
            (stack(DIRT, 10), stack(DIRT, 4))
        );
    }

    #[test]
    fn the_right_button_swaps_a_stack_with_another_kind() {
        // specification/ITEMS.md: placing the stack on the pointer on a slot
        // that holds another item kind swaps the two, with either button.
        assert_eq!(
            after(stack(SAND, 3), stack(DIRT, 5), RIGHT),
            (stack(DIRT, 5), stack(SAND, 3))
        );
    }

    #[test]
    fn placing_a_stack_on_another_kind_swaps_the_two() {
        assert_eq!(
            after(stack(SAND, 3), stack(DIRT, 5), LEFT),
            (stack(DIRT, 5), stack(SAND, 3))
        );
    }

    #[test]
    fn placing_a_stack_on_the_same_kind_merges_the_two() {
        assert_eq!(
            after(stack(DIRT, 20), stack(DIRT, 30), LEFT),
            (stack(DIRT, 50), None)
        );
    }

    #[test]
    fn what_does_not_fit_in_a_merge_stays_on_the_pointer() {
        // game-mechanics/MISC.md: the slot fills up to 64; the items left
        // over stay on the pointer.
        assert_eq!(
            after(stack(DIRT, 50), stack(DIRT, 30), LEFT),
            (stack(DIRT, 64), stack(DIRT, 16))
        );
    }

    #[test]
    fn a_tool_placed_on_a_tool_of_its_kind_does_not_join_it() {
        // specification/ITEMS.md, Inventory and stacking.
        for button in [LEFT, RIGHT] {
            assert_eq!(
                after(stack(AXE, 1), stack(AXE, 1), button),
                (stack(AXE, 1), stack(AXE, 1)),
                "{button:?}"
            );
        }
    }

    #[test]
    fn a_stack_of_tools_of_an_older_save_comes_apart_on_the_pointer() {
        // specification/ITEMS.md, Inventory and stacking: tools never stack,
        // the pointer included.
        for button in [LEFT, RIGHT] {
            assert_eq!(
                after(stack(AXE, 5), None, button),
                (stack(AXE, 4), stack(AXE, 1)),
                "{button:?}"
            );
            assert_eq!(
                after(stack(AXE, 5), stack(DIRT, 3), button),
                (stack(AXE, 5), stack(DIRT, 3)),
                "the stack does not go onto the pointer, {button:?}"
            );
        }
    }

    #[test]
    fn picking_an_item_puts_it_on_the_pointer_and_replaces_another() {
        // specification/ITEMS.md, The item list; game-mechanics/MISC.md,
        // Stacking and inventory: 64 to a stack, one bucket of water to a slot.
        let water = "wanderlands:item:iron_water_bucket";
        for (carried, item, full, wanted) in [
            (None, stack(DIRT, 1), false, stack(DIRT, 1)),
            (None, stack(DIRT, 1), true, stack(DIRT, 64)),
            (stack(DIRT, 5), stack(DIRT, 1), false, stack(DIRT, 6)),
            (stack(DIRT, 5), stack(DIRT, 1), true, stack(DIRT, 64)),
            (stack(DIRT, 64), stack(DIRT, 1), false, stack(DIRT, 64)),
            (stack(SAND, 5), stack(DIRT, 1), false, stack(DIRT, 1)),
            (stack(SAND, 5), stack(DIRT, 1), true, stack(DIRT, 64)),
            (
                planks("oak", 5),
                planks("birch", 1),
                false,
                planks("birch", 1),
            ),
            (None, stack(water, 1), true, stack(water, 1)),
            (None, stack(AXE, 1), true, stack(AXE, 1)),
            (stack(AXE, 1), stack(AXE, 1), false, stack(AXE, 1)),
        ] {
            let mut held = carried.clone();
            if let Some(item) = &item {
                pick_item(item, &mut held, full);
            }
            assert_eq!(held, wanted, "{item:?} with {carried:?}, full: {full}");
        }
    }

    #[test]
    fn a_click_reaches_the_slot_it_names() {
        let mut inventory = Inventory::default();
        let mut held = stack(DIRT, 3);
        inventory.click(Slot::Grid(26), &mut held, LEFT, GameMode::Survival);
        assert_eq!(held, None);
        assert_eq!(inventory.get(Slot::Grid(26)), stack(DIRT, 3).as_ref());
        inventory.click(Slot::Hotbar(8), &mut held, LEFT, GameMode::Survival);
        assert_eq!(inventory.get(Slot::Hotbar(8)), None, "nothing was held");
        inventory.click(Slot::Grid(26), &mut held, RIGHT, GameMode::Survival);
        assert_eq!(held, stack(DIRT, 2), "half of 3, the larger half");
        inventory.click(Slot::Hotbar(8), &mut held, LEFT, GameMode::Survival);
        assert_eq!(inventory.get(Slot::Hotbar(8)), stack(DIRT, 2).as_ref());
    }

    /// The items of each kind in `inventory` and on the pointer, and whether
    /// every stack is within 1 and the stack limit.
    fn count(inventory: &Inventory, held: &Option<ItemStack>) -> (u32, u32, bool) {
        let stacks: Vec<&ItemStack> = inventory
            .hotbar()
            .iter()
            .chain(inventory.grid().iter())
            .chain(std::iter::once(held))
            .flatten()
            .collect();
        let of = |id: &str| stacks.iter().filter(|s| s.id == id).map(|s| s.count).sum();
        let in_bounds = stacks.iter().all(|s| (1..=STACK_LIMIT).contains(&s.count));
        (of(DIRT), of(SAND), in_bounds)
    }

    #[test]
    fn no_sequence_of_clicks_makes_or_loses_an_item() {
        // specification/ITEMS.md: no move ever creates or loses an item, and
        // no slot holds more than the stack limit.
        let mut hotbar: [Option<ItemStack>; HOTBAR_SLOTS] = Default::default();
        hotbar[0] = stack(DIRT, 64);
        hotbar[1] = stack(DIRT, 33);
        hotbar[2] = stack(SAND, 17);
        let mut grid: [Option<ItemStack>; GRID_SLOTS] = Default::default();
        grid[0] = stack(SAND, 64);
        grid[5] = stack(DIRT, 1);
        let mut inventory = Inventory::from_slots(hotbar, grid, 0);
        let mut held = None;
        let start = count(&inventory, &held);
        // A fixed sequence of clicks, from a small linear congruential
        // generator, over a few slots so that stacks meet often.
        let mut state: u32 = 12345;
        let mut next = |below: u32| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 16) % below
        };
        for _ in 0..5000 {
            let slot = match next(6) {
                0..3 => Slot::Hotbar(next(3) as usize),
                _ => Slot::Grid(next(6) as usize),
            };
            let button = if next(2) == 0 { LEFT } else { RIGHT };
            inventory.click(slot, &mut held, button, GameMode::Survival);
            assert_eq!(
                count(&inventory, &held),
                start,
                "after {button:?} on {slot:?}"
            );
        }
    }

    const PLANKS: &str = "wanderlands:item:planks";

    /// `inventory` with planks in the left column of its crafting grid,
    /// `count` in each of the two slots: the pattern of sticks
    /// (`game-mechanics/RECIPES.md`, Recipes: grids and counts: P / P, 4).
    fn with_sticks_pattern(mut inventory: Inventory, count: u32) -> Inventory {
        for slot in [0, 2] {
            inventory.click(
                Slot::Craft(slot),
                &mut stack(PLANKS, count),
                LEFT,
                GameMode::Survival,
            );
        }
        inventory
    }

    /// An inventory whose every slot holds a full stack of sand, but for the
    /// hotbar slot 0, which holds `first`.
    fn full_but_first(first: Option<ItemStack>) -> Inventory {
        let mut hotbar: [Option<ItemStack>; HOTBAR_SLOTS] =
            std::array::from_fn(|_| stack(SAND, STACK_LIMIT));
        hotbar[0] = first;
        let grid = std::array::from_fn(|_| stack(SAND, STACK_LIMIT));
        Inventory::from_slots(hotbar, grid, 0)
    }

    /// How many items of the kind `id` the hotbar and the grid hold.
    fn items_of(inventory: &Inventory, id: &str) -> u32 {
        let slots = inventory.hotbar().iter().chain(inventory.grid().iter());
        slots
            .flatten()
            .filter(|s| s.id == id)
            .map(|s| s.count)
            .sum()
    }

    /// What the two slots of the sticks pattern hold.
    fn pattern_slots(inventory: &Inventory) -> (Option<&ItemStack>, Option<&ItemStack>) {
        (inventory.get(Slot::Craft(0)), inventory.get(Slot::Craft(2)))
    }

    #[test]
    fn taking_the_output_puts_it_into_the_inventory_and_uses_one_item_of_each_input() {
        // game-mechanics/RECIPES.md, Recipes: grids: each craft uses one item
        // from each grid slot the recipe uses.
        let mut inventory = with_sticks_pattern(Inventory::default(), 3);
        inventory.click(Slot::Output, &mut None, RIGHT, GameMode::Survival);
        assert_eq!(items_of(&inventory, STICK_ID), 4);
        let left = stack(PLANKS, 2);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
    }

    #[test]
    fn dough_taken_with_a_full_inventory_leaves_the_empty_bucket_in_the_grid() {
        // specification/RECIPES.md, Food: three wheat in a row and a bucket of
        // water give dough, and the bucket is left empty in the slot where it
        // lay; an item left behind is never lost, also with a full inventory.
        let mut inventory = full_but_first(stack(SAND, STACK_LIMIT));
        assert_eq!(inventory.open_workbench(), vec![]);
        for slot in 0..3 {
            inventory.click(
                Slot::Craft(slot),
                &mut stack("wanderlands:item:wheat", 1),
                LEFT,
                GameMode::Survival,
            );
        }
        let water = "wanderlands:item:iron_water_bucket";
        inventory.click(
            Slot::Craft(4),
            &mut stack(water, 1),
            LEFT,
            GameMode::Survival,
        );
        let mut held = None;
        inventory.click(Slot::Output, &mut held, LEFT, GameMode::Survival);
        assert_eq!(
            held.map(|dough| dough.id),
            Some("wanderlands:item:dough".to_owned())
        );
        assert_eq!(
            inventory.get(Slot::Craft(4)),
            stack("wanderlands:item:iron_bucket", 1).as_ref(),
            "the empty bucket is in the grid"
        );
    }

    #[test]
    fn with_no_room_for_any_of_the_output_nothing_is_made() {
        // game-mechanics/RECIPES.md, Recipes: grids.
        let mut inventory = with_sticks_pattern(full_but_first(stack(SAND, STACK_LIMIT)), 1);
        inventory.click(Slot::Output, &mut None, RIGHT, GameMode::Survival);
        assert_eq!(items_of(&inventory, STICK_ID), 0);
        let left = stack(PLANKS, 1);
        assert_eq!(
            pattern_slots(&inventory),
            (left.as_ref(), left.as_ref()),
            "the inputs stay"
        );
    }

    #[test]
    fn with_room_for_part_of_the_output_the_craft_is_made_and_the_rest_stays_in_the_output_slot() {
        // game-mechanics/RECIPES.md, Recipes: grids. Room for 2 of the 4.
        let first = stack(STICK_ID, STACK_LIMIT - 2);
        let mut inventory = with_sticks_pattern(full_but_first(first), 2);
        inventory.click(Slot::Output, &mut None, RIGHT, GameMode::Survival);
        assert_eq!(items_of(&inventory, STICK_ID), STACK_LIMIT);
        assert_eq!(inventory.get(Slot::Output), stack(STICK_ID, 2).as_ref());
        let left = stack(PLANKS, 1);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
    }

    #[test]
    fn a_click_on_the_output_leaves_the_stack_on_the_pointer() {
        // specification/ITEMS.md, The inventory screen: the pointer keeps
        // its stack.
        let mut inventory = with_sticks_pattern(Inventory::default(), 1);
        let mut held = stack(DIRT, 5);
        inventory.click(Slot::Output, &mut held, RIGHT, GameMode::Survival);
        assert_eq!(held, stack(DIRT, 5));
        assert_eq!(items_of(&inventory, STICK_ID), 4, "the output was taken");
    }

    #[test]
    fn any_mouse_button_but_the_left_one_takes_the_output_into_the_inventory() {
        // game-mechanics/RECIPES.md, Recipes: grids.
        let mut inventory = with_sticks_pattern(Inventory::default(), 1);
        inventory.click(
            Slot::Output,
            &mut None,
            MouseButton::Middle,
            GameMode::Survival,
        );
        assert_eq!(items_of(&inventory, STICK_ID), 4);
    }

    #[test]
    fn a_left_click_on_the_output_puts_the_whole_output_on_the_pointer() {
        // specification/ITEMS.md, The inventory screen: a left click on the
        // output slot takes the whole output onto the pointer, as on any
        // other slot, and makes one craft.
        let mut inventory = with_sticks_pattern(Inventory::default(), 3);
        let mut held = None;
        inventory.click(Slot::Output, &mut held, LEFT, GameMode::Survival);
        assert_eq!(held, stack(STICK_ID, 4));
        assert_eq!(
            items_of(&inventory, STICK_ID),
            0,
            "none went into the inventory"
        );
        let left = stack(PLANKS, 2);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
        assert_eq!(
            inventory.get(Slot::Output),
            stack(STICK_ID, 4).as_ref(),
            "the output slot shows the next craft"
        );
    }

    #[test]
    fn a_left_click_on_the_output_with_another_kind_on_the_pointer_changes_nothing() {
        let mut inventory = with_sticks_pattern(Inventory::default(), 3);
        let before = inventory.clone();
        let mut held = stack(DIRT, 5);
        inventory.click(Slot::Output, &mut held, LEFT, GameMode::Survival);
        assert_eq!(held, stack(DIRT, 5));
        assert_eq!(inventory, before);
    }

    #[test]
    fn a_shift_click_leaves_the_inputs_too_few_for_another_craft() {
        // specification/RECIPES.md, Crafting: crafting stops when the inputs
        // are not enough for another craft, and those stay in their slots.
        // game-mechanics/RECIPES.md: sticks, P / P, give 4.
        let mut inventory = Inventory::default();
        inventory.click(
            Slot::Craft(0),
            &mut stack(PLANKS, 3),
            LEFT,
            GameMode::Survival,
        );
        inventory.click(
            Slot::Craft(2),
            &mut stack(PLANKS, 5),
            LEFT,
            GameMode::Survival,
        );
        let mut held = None;
        inventory.shift_click_output(&mut held, GameMode::Survival);
        assert_eq!(held, stack(STICK_ID, 12), "3 crafts of 4 sticks");
        assert_eq!(pattern_slots(&inventory), (None, stack(PLANKS, 2).as_ref()));
    }

    #[test]
    fn a_shift_click_stops_before_the_craft_whose_output_the_pointer_cannot_take() {
        // specification/RECIPES.md, Crafting: crafting stops before the first
        // craft whose whole output the pointer cannot take; its inputs stay.
        // game-mechanics/MISC.md: the stack limit; RECIPES.md: sticks give 4.
        let mut inventory = with_sticks_pattern(Inventory::default(), 5);
        let mut held = stack(STICK_ID, STACK_LIMIT - 6);
        inventory.shift_click_output(&mut held, GameMode::Survival);
        assert_eq!(held, stack(STICK_ID, STACK_LIMIT - 2), "one craft fits");
        let left = stack(PLANKS, 4);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
    }

    #[test]
    fn a_shift_click_on_dough_keeps_the_bucket() {
        // specification/RECIPES.md, Crafting and Food: items a recipe leaves
        // behind are left at each craft and never lost; the empty bucket is
        // no bucket of water, so no second dough is made.
        let mut inventory = Inventory::default();
        assert_eq!(inventory.open_workbench(), vec![]);
        for slot in 0..3 {
            inventory.click(
                Slot::Craft(slot),
                &mut stack("wanderlands:item:wheat", 2),
                LEFT,
                GameMode::Survival,
            );
        }
        let water = "wanderlands:item:iron_water_bucket";
        inventory.click(
            Slot::Craft(4),
            &mut stack(water, 1),
            LEFT,
            GameMode::Survival,
        );
        let mut held = None;
        inventory.shift_click_output(&mut held, GameMode::Survival);
        assert_eq!(held, stack("wanderlands:item:dough", 3), "one craft");
        assert_eq!(
            inventory.get(Slot::Craft(4)),
            stack("wanderlands:item:iron_bucket", 1).as_ref(),
            "the empty bucket is in the grid"
        );
        for slot in 0..3 {
            let wheat = stack("wanderlands:item:wheat", 1);
            assert_eq!(inventory.get(Slot::Craft(slot)), wheat.as_ref(), "{slot}");
        }
    }

    #[test]
    fn in_creative_mode_crafting_uses_up_no_ingredient() {
        // specification/GAME-MODES.md, Creative: each item of the recipe stays
        // in the grid as it is, a bucket of water included. A shift click ends
        // when the pointer has no room for the next craft.
        let mut inventory = Inventory::default();
        assert_eq!(inventory.open_workbench(), vec![]);
        let wheat = stack("wanderlands:item:wheat", 1);
        let water = stack("wanderlands:item:iron_water_bucket", 1);
        let creative = GameMode::Creative;
        for (slot, item) in [(0, &wheat), (1, &wheat), (2, &wheat), (4, &water)] {
            inventory.click(Slot::Craft(slot), &mut item.clone(), LEFT, creative);
        }
        let dough = |count| stack("wanderlands:item:dough", count);
        let mut held = None;
        inventory.click(Slot::Output, &mut held, LEFT, creative);
        assert_eq!(held, dough(3), "onto the pointer");
        inventory.click(Slot::Output, &mut held, RIGHT, creative);
        assert_eq!(inventory.get(Slot::Hotbar(0)), dough(3).as_ref());
        inventory.shift_click_output(&mut held, creative);
        assert_eq!(held, dough(STACK_LIMIT / 3 * 3), "as many as fit");
        for (slot, item) in [(0, &wheat), (1, &wheat), (2, &wheat), (4, &water)] {
            assert_eq!(inventory.get(Slot::Craft(slot)), item.as_ref(), "{slot}");
        }
        assert_eq!(inventory.get(Slot::Output), dough(3).as_ref());
    }

    #[test]
    fn a_left_click_on_left_over_output_takes_it_onto_the_pointer_and_crafts_nothing() {
        // specification/RECIPES.md, Crafting: a take from output left in the
        // output slot crafts nothing.
        let first = stack(STICK_ID, STACK_LIMIT - 2);
        let mut inventory = with_sticks_pattern(full_but_first(first), 2);
        inventory.click(Slot::Output, &mut None, RIGHT, GameMode::Survival);
        let mut held = None;
        inventory.click(Slot::Output, &mut held, LEFT, GameMode::Survival);
        assert_eq!(held, stack(STICK_ID, 2), "the 2 left over");
        let left = stack(PLANKS, 1);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
        assert_eq!(
            inventory.get(Slot::Output),
            stack(STICK_ID, 4).as_ref(),
            "the slot shows what the grid makes again"
        );
    }
}

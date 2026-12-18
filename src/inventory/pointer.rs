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
//! No move makes or loses an item.
//!
//! A stack still on the pointer when the screen closes, or after a right
//! click outside the screen's panels, is dropped into the world
//! ([`super::drops`]).

use bevy::prelude::*;

use crate::items::stack::ItemStack;

use super::{Inventory, STACK_LIMIT, Slot};

/// The stack the player carries on the pointer, if any. It never holds a
/// stack of 0 items or one above the stack limit.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldStack(pub Option<ItemStack>);

/// Asks for the stack on the pointer to be dropped into the world, as items
/// the player drops: the player clicked the right mouse button outside the
/// screen's panels.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropHeldStack;

impl Inventory {
    /// What the slot `slot` holds, to change; `None` for a slot beyond the
    /// last.
    fn slot_mut(&mut self, slot: Slot) -> Option<&mut Option<ItemStack>> {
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
    pub fn click(&mut self, slot: Slot, held: &mut Option<ItemStack>, button: MouseButton) {
        if slot == Slot::Output {
            if button == MouseButton::Left {
                self.take_output_onto(held);
            } else {
                self.take_output();
            }
        } else if let Some(slot) = self.slot_mut(slot) {
            click_slot(slot, held, button);
            self.crafting.refresh();
        }
    }

    /// Takes the whole output onto the pointer, which carries `held`: output
    /// left in the slot without crafting, otherwise one craft. When the
    /// pointer carries another kind or state, or has no room for the whole
    /// output, nothing is made and nothing moves.
    fn take_output_onto(&mut self, held: &mut Option<ItemStack>) {
        let Some(output) = self.crafting.output().cloned() else {
            return;
        };
        let room = match held.as_ref() {
            None => STACK_LIMIT,
            Some(carried) if carried.stacks_with(&output) => {
                STACK_LIMIT.saturating_sub(carried.count)
            }
            Some(_) => 0,
        };
        if room < output.count {
            return;
        }
        if !self.crafting.is_left_over() {
            for empty in self.crafting.use_inputs() {
                self.add(&empty);
            }
        }
        match held.as_mut() {
            Some(carried) => carried.count += output.count,
            None => *held = Some(output),
        }
        self.crafting.leave(None);
    }
}

/// A click of `button` on a slot that holds `slot`, with `held` on the
/// pointer.
pub(crate) fn click_slot(
    slot: &mut Option<ItemStack>,
    held: &mut Option<ItemStack>,
    button: MouseButton,
) {
    match button {
        MouseButton::Left => match (slot.as_mut(), held.as_mut()) {
            // Taking a whole stack, putting a whole stack into an empty
            // slot, and swapping two stacks of different kinds or states.
            (Some(lying), Some(carried)) if lying.stacks_with(carried) => {
                let moved = carried.count.min(STACK_LIMIT.saturating_sub(lying.count));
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
                if lying.stacks_with(carried) && lying.count < STACK_LIMIT =>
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
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const DIRT: &str = "wanderlands:dirt";
    const SAND: &str = "wanderlands:sand";
    const LEFT: MouseButton = MouseButton::Left;
    const RIGHT: MouseButton = MouseButton::Right;

    fn stack(id: &str, count: u32) -> Option<ItemStack> {
        Some(ItemStack::new(id, count))
    }

    /// `count` planks of the tree type `tree`.
    fn planks(tree: &str, count: u32) -> Option<ItemStack> {
        let states = crate::blocks::state::tree_states(tree);
        Some(ItemStack::new("wanderlands:planks", count).with_states(states))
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

    #[test]
    fn the_right_button_swaps_planks_with_planks_of_another_tree_type() {
        assert_eq!(
            after(planks("oak", 3), planks("birch", 5), RIGHT),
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

    #[test]
    fn one_item_put_down_keeps_its_tree_type() {
        assert_eq!(
            after(None, planks("pine", 5), RIGHT),
            (planks("pine", 1), planks("pine", 4))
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
    fn the_right_button_takes_half_a_stack_onto_the_pointer() {
        assert_eq!(
            after(stack(DIRT, 10), None, RIGHT),
            (stack(DIRT, 5), stack(DIRT, 5))
        );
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
    fn taking_half_of_a_single_item_takes_it_and_empties_the_slot() {
        assert_eq!(after(stack(DIRT, 1), None, RIGHT), (None, stack(DIRT, 1)));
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
    fn putting_the_last_item_from_the_pointer_empties_the_pointer() {
        assert_eq!(after(None, stack(DIRT, 1), RIGHT), (stack(DIRT, 1), None));
    }

    #[test]
    fn the_right_button_puts_nothing_onto_a_full_stack() {
        // The stack limit, game-mechanics/MISC.md: 64.
        assert_eq!(
            after(stack(DIRT, 64), stack(DIRT, 5), RIGHT),
            (stack(DIRT, 64), stack(DIRT, 5))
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
    fn placing_a_stack_on_a_full_stack_of_the_same_kind_changes_nothing() {
        assert_eq!(
            after(stack(DIRT, 64), stack(DIRT, 30), LEFT),
            (stack(DIRT, 64), stack(DIRT, 30))
        );
    }

    #[test]
    fn a_click_reaches_the_slot_it_names() {
        let mut inventory = Inventory::default();
        let mut held = stack(DIRT, 3);
        inventory.click(Slot::Grid(26), &mut held, LEFT);
        assert_eq!(held, None);
        assert_eq!(inventory.get(Slot::Grid(26)), stack(DIRT, 3).as_ref());
        inventory.click(Slot::Hotbar(8), &mut held, LEFT);
        assert_eq!(inventory.get(Slot::Hotbar(8)), None, "nothing was held");
        inventory.click(Slot::Grid(26), &mut held, RIGHT);
        assert_eq!(held, stack(DIRT, 2), "half of 3, the larger half");
        inventory.click(Slot::Hotbar(8), &mut held, LEFT);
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
            inventory.click(slot, &mut held, button);
            assert_eq!(
                count(&inventory, &held),
                start,
                "after {button:?} on {slot:?}"
            );
        }
    }

    #[test]
    fn other_buttons_change_nothing() {
        assert_eq!(
            after(stack(DIRT, 3), stack(SAND, 5), MouseButton::Middle),
            (stack(DIRT, 3), stack(SAND, 5))
        );
    }

    const PLANKS: &str = "wanderlands:planks";

    /// `inventory` with planks in the left column of its crafting grid,
    /// `count` in each of the two slots: the pattern of sticks
    /// (`game-mechanics/RECIPES.md`, Recipes: grids and counts: P / P, 4).
    fn with_sticks_pattern(mut inventory: Inventory, count: u32) -> Inventory {
        for slot in [0, 2] {
            inventory.click(Slot::Craft(slot), &mut stack(PLANKS, count), LEFT);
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
        inventory.click(Slot::Output, &mut None, RIGHT);
        assert_eq!(items_of(&inventory, STICK_ID), 4);
        let left = stack(PLANKS, 2);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
    }

    #[test]
    fn with_no_room_for_any_of_the_output_nothing_is_made() {
        // game-mechanics/RECIPES.md, Recipes: grids.
        let mut inventory = with_sticks_pattern(full_but_first(stack(SAND, STACK_LIMIT)), 1);
        inventory.click(Slot::Output, &mut None, RIGHT);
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
        inventory.click(Slot::Output, &mut None, RIGHT);
        assert_eq!(items_of(&inventory, STICK_ID), STACK_LIMIT);
        assert_eq!(inventory.get(Slot::Output), stack(STICK_ID, 2).as_ref());
        let left = stack(PLANKS, 1);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
    }

    #[test]
    fn a_click_on_left_over_output_only_takes_it_and_crafts_nothing() {
        // game-mechanics/RECIPES.md, Recipes: grids.
        let first = stack(STICK_ID, STACK_LIMIT - 2);
        let mut inventory = with_sticks_pattern(full_but_first(first), 2);
        inventory.click(Slot::Output, &mut None, RIGHT);
        // Room again: the full stack of sticks goes onto the pointer.
        let mut held = None;
        inventory.click(Slot::Hotbar(0), &mut held, LEFT);
        inventory.click(Slot::Output, &mut None, RIGHT);
        assert_eq!(items_of(&inventory, STICK_ID), 2, "the 2 left over");
        let left = stack(PLANKS, 1);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
    }

    #[test]
    fn a_click_on_the_output_leaves_the_stack_on_the_pointer() {
        // specification/ITEMS.md, The inventory screen: the pointer keeps
        // its stack.
        let mut inventory = with_sticks_pattern(Inventory::default(), 1);
        let mut held = stack(DIRT, 5);
        inventory.click(Slot::Output, &mut held, RIGHT);
        assert_eq!(held, stack(DIRT, 5));
        assert_eq!(items_of(&inventory, STICK_ID), 4, "the output was taken");
    }

    #[test]
    fn any_mouse_button_but_the_left_one_takes_the_output_into_the_inventory() {
        // game-mechanics/RECIPES.md, Recipes: grids.
        let mut inventory = with_sticks_pattern(Inventory::default(), 1);
        inventory.click(Slot::Output, &mut None, MouseButton::Middle);
        assert_eq!(items_of(&inventory, STICK_ID), 4);
    }

    #[test]
    fn a_crafted_stack_never_goes_above_the_stack_limit() {
        // game-mechanics/MISC.md, Stacking and inventory: 64.
        let first = stack(STICK_ID, STACK_LIMIT - 2);
        let mut inventory = with_sticks_pattern(full_but_first(first), 1);
        // Room for the output in an emptied slot beside the near-full stack.
        inventory.click(Slot::Grid(0), &mut None, LEFT);
        inventory.click(Slot::Output, &mut None, RIGHT);
        let stacks = inventory.hotbar().iter().chain(inventory.grid().iter());
        let sticks: Vec<u32> = stacks
            .flatten()
            .filter(|s| s.id == STICK_ID)
            .map(|s| s.count)
            .collect();
        assert_eq!(sticks.iter().sum::<u32>(), STACK_LIMIT + 2);
        assert!(
            sticks.iter().all(|&count| count <= STACK_LIMIT),
            "{sticks:?}"
        );
    }

    #[test]
    fn putting_items_into_the_crafting_grid_shows_what_they_make() {
        // specification/RECIPES.md, Crafting: the output slot shows what the
        // grid makes before the player takes it.
        let inventory = with_sticks_pattern(Inventory::default(), 1);
        assert_eq!(inventory.get(Slot::Output), stack(STICK_ID, 4).as_ref());
    }

    #[test]
    fn a_left_click_on_the_output_puts_the_whole_output_on_the_pointer() {
        // specification/ITEMS.md, The inventory screen: a left click on the
        // output slot takes the whole output onto the pointer, as on any
        // other slot, and makes one craft.
        let mut inventory = with_sticks_pattern(Inventory::default(), 3);
        let mut held = None;
        inventory.click(Slot::Output, &mut held, LEFT);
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
    fn a_left_click_on_the_output_adds_it_to_the_same_kind_on_the_pointer() {
        let mut inventory = with_sticks_pattern(Inventory::default(), 3);
        let mut held = stack(STICK_ID, 10);
        inventory.click(Slot::Output, &mut held, LEFT);
        assert_eq!(held, stack(STICK_ID, 14));
        let left = stack(PLANKS, 2);
        assert_eq!(pattern_slots(&inventory), (left.as_ref(), left.as_ref()));
    }

    #[test]
    fn a_left_click_on_the_output_with_another_kind_on_the_pointer_changes_nothing() {
        let mut inventory = with_sticks_pattern(Inventory::default(), 3);
        let before = inventory.clone();
        let mut held = stack(DIRT, 5);
        inventory.click(Slot::Output, &mut held, LEFT);
        assert_eq!(held, stack(DIRT, 5));
        assert_eq!(inventory, before);
    }

    #[test]
    fn a_left_click_on_the_output_with_no_room_on_the_pointer_changes_nothing() {
        // The stack limit, game-mechanics/MISC.md: the pointer cannot take
        // the whole output, so nothing is made.
        let mut inventory = with_sticks_pattern(Inventory::default(), 3);
        let before = inventory.clone();
        let mut held = stack(STICK_ID, STACK_LIMIT - 2);
        inventory.click(Slot::Output, &mut held, LEFT);
        assert_eq!(held, stack(STICK_ID, STACK_LIMIT - 2));
        assert_eq!(inventory, before);
    }

    #[test]
    fn a_left_click_on_left_over_output_takes_it_onto_the_pointer_and_crafts_nothing() {
        // specification/RECIPES.md, Crafting: a take from output left in the
        // output slot crafts nothing.
        let first = stack(STICK_ID, STACK_LIMIT - 2);
        let mut inventory = with_sticks_pattern(full_but_first(first), 2);
        inventory.click(Slot::Output, &mut None, RIGHT);
        let mut held = None;
        inventory.click(Slot::Output, &mut held, LEFT);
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

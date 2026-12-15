//! Moving items with the mouse on the inventory screen
//! (`specification/ITEMS.md`, The inventory screen; `game-mechanics/MISC.md`,
//! Stacking and inventory).
//!
//! The player takes items from a slot onto the pointer and places them in
//! another slot. The left mouse button takes or puts a whole stack, the
//! right mouse button takes half a stack, the pointer getting the larger
//! half, or puts one item. Placing the stack on the pointer on a slot of
//! another kind swaps the two; placing it on a slot of the same kind merges
//! them up to the stack limit, and what does not fit stays on the pointer.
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
        }
    }

    /// A click of `button` on the slot `slot`, with `held` on the pointer.
    /// Other buttons than the left and the right one, and a slot beyond the
    /// last, change nothing.
    pub fn click(&mut self, slot: Slot, held: &mut Option<ItemStack>, button: MouseButton) {
        if let Some(slot) = self.slot_mut(slot) {
            click_slot(slot, held, button);
        }
    }
}

/// A click of `button` on a slot that holds `slot`, with `held` on the
/// pointer.
fn click_slot(slot: &mut Option<ItemStack>, held: &mut Option<ItemStack>, button: MouseButton) {
    match button {
        MouseButton::Left => match (slot.as_mut(), held.as_mut()) {
            // Taking a whole stack, putting a whole stack into an empty
            // slot, and swapping two stacks of different kinds.
            (Some(lying), Some(carried)) if lying.id == carried.id => {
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
                *held = Some(ItemStack::new(&lying.id, taken));
                if lying.count == 0 {
                    *slot = None;
                }
            }
            (None, Some(carried)) => {
                *slot = Some(ItemStack::new(&carried.id, 1));
                carried.count -= 1;
                if carried.count == 0 {
                    *held = None;
                }
            }
            (Some(lying), Some(carried)) if lying.id == carried.id && lying.count < STACK_LIMIT => {
                lying.count += 1;
                carried.count -= 1;
                if carried.count == 0 {
                    *held = None;
                }
            }
            // Another kind: the two swap, as with the left button.
            (Some(lying), Some(carried)) if lying.id != carried.id => std::mem::swap(slot, held),
            // A full stack of the same kind takes no more.
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}

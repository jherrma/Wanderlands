//! A stack of items.

use crate::blocks::state::BlockStates;

/// A number of items of one kind, by the kind's full id, and the states of
/// the kind, such as the tree type of planks (`specification/ITEMS.md`, What
/// an item is). Items of one kind with different states are different items:
/// they look different and do not stack together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    pub id: String,
    pub count: u32,
    pub states: BlockStates,
}

impl ItemStack {
    /// `count` items of the kind `id`, with no states.
    pub fn new(id: &str, count: u32) -> Self {
        ItemStack {
            id: id.to_owned(),
            count,
            states: BlockStates::new(),
        }
    }

    /// `count` items of the item that stands for the block `block`, with no states
    /// (`game-mechanics/BLOCKS.md`, Ids). An id that is no block id is kept as it is.
    pub fn of_block(block: &str, count: u32) -> Self {
        match crate::ids::item_of_block(block) {
            Some(item) => ItemStack::new(&item, count),
            None => ItemStack::new(block, count),
        }
    }

    /// The same items in the states `states`.
    pub fn with_states(self, states: BlockStates) -> Self {
        ItemStack { states, ..self }
    }

    /// `count` items of the same kind in the same states as these.
    pub fn of_count(&self, count: u32) -> Self {
        ItemStack {
            count,
            ..self.clone()
        }
    }

    /// The most items of this kind and state one slot holds: the stack limit, or one for a kind
    /// that does not stack, such as a bucket of water (`game-mechanics/MISC.md`, Stacking and
    /// inventory).
    pub fn limit(&self) -> u32 {
        crate::scripting::content::active().stack_limit(&self.id)
    }

    /// Whether these items and `other` join into one stack: items of the
    /// same kind and the same state (`specification/ITEMS.md`, Inventory and
    /// stacking).
    pub fn stacks_with(&self, other: &ItemStack) -> bool {
        self.id == other.id && self.states == other.states
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const PLANKS: &str = "wanderlands:item:planks";

    fn planks(tree: &str, count: u32) -> ItemStack {
        let states = crate::blocks::state::tree_states(tree);
        ItemStack::new(PLANKS, count).with_states(states)
    }

    // specification/ITEMS.md, Inventory and stacking: items of the same kind
    // and the same state join into one stack, whatever their counts.
    #[test]
    fn items_of_one_kind_in_one_state_stack_together() {
        assert!(planks("oak", 3).stacks_with(&planks("oak", 60)));
    }

    // specification/ITEMS.md, What an item is: items of one kind with
    // different states do not stack together.
    #[test]
    fn items_of_one_kind_in_different_states_do_not_stack() {
        assert!(!planks("oak", 3).stacks_with(&planks("birch", 3)));
    }

    // Items of different kinds never stack, even with no states.
    #[test]
    fn items_of_different_kinds_do_not_stack() {
        let dirt = ItemStack::new("wanderlands:item:dirt", 1);
        assert!(!dirt.stacks_with(&ItemStack::new("wanderlands:item:sand", 1)));
    }

    // A part of a stack is the same item: same kind, same state.
    #[test]
    fn a_part_of_a_stack_keeps_its_kind_and_state() {
        assert_eq!(planks("pine", 10).of_count(4), planks("pine", 4));
    }
}

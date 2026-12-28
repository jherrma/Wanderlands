//! A stack of items.

use crate::blocks::state::BlockStates;
use crate::inventory::STACK_LIMIT;
use crate::items::tools::uses_of;

/// A number of items of one kind, by the kind's full id, and the states of
/// the kind, such as the tree type of planks (`specification/ITEMS.md`, What
/// an item is). Items of one kind with different states are different items:
/// they look different and do not stack together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    pub id: String,
    pub count: u32,
    pub states: BlockStates,
    /// How many uses the tool or sword has behind it; 0 for a new one and for
    /// every other item (`specification/TOOLS-AND-WEAPONS.md`, Wear).
    pub wear: u32,
}

impl ItemStack {
    /// `count` items of the kind `id`, with no states.
    pub fn new(id: &str, count: u32) -> Self {
        ItemStack {
            id: id.to_owned(),
            count,
            states: BlockStates::new(),
            wear: 0,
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

    /// The same items with `wear` uses behind them.
    pub fn with_wear(self, wear: u32) -> Self {
        ItemStack { wear, ..self }
    }

    /// The share of its uses a worn tool or sword has left, from 0 to 1;
    /// `None` for one that is not worn and for every other item.
    pub fn uses_left(&self) -> Option<f32> {
        let uses = uses_of(&self.id)?;
        (self.wear > 0).then(|| uses.saturating_sub(self.wear) as f32 / uses as f32)
    }

    /// The stack as a slot may hold it, whatever a save says: `None` for one of
    /// 0 items, and at most [`STACK_LIMIT`] items.
    pub fn fit(self) -> Option<Self> {
        let count = self.count.min(STACK_LIMIT);
        (count > 0).then_some(ItemStack { count, ..self })
    }

    /// `count` items of the same kind in the same states as these.
    pub fn of_count(&self, count: u32) -> Self {
        ItemStack {
            count,
            ..self.clone()
        }
    }

    /// The most items of this kind and state one slot holds: the stack limit, or one for a kind
    /// that does not stack, such as a bucket of water, a tool or a sword
    /// (`game-mechanics/MISC.md`, Stacking and inventory), and for every worn item.
    pub fn limit(&self) -> u32 {
        if self.wear > 0 {
            return 1;
        }
        crate::scripting::content::active().stack_limit(&self.id)
    }

    /// Whether these items and `other` join into one stack: items of the
    /// same kind and the same state (`specification/ITEMS.md`, Inventory and
    /// stacking). An item that does not stack joins no other.
    pub fn stacks_with(&self, other: &ItemStack) -> bool {
        self.id == other.id && self.states == other.states && self.limit() > 1 && other.limit() > 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    // specification/ITEMS.md, Inventory and stacking: the tools and the swords
    // never stack, neither new nor worn ones.
    #[test]
    fn a_tool_or_sword_stacks_with_no_other() {
        for kind in [
            "wood_hoe",
            "stone_axe",
            "iron_pickaxe",
            "gold_shovel",
            "diamond_sword",
            "scissors",
            "lighter",
            "fishing_rod",
        ] {
            let new = ItemStack::new(&format!("wanderlands:item:{kind}"), 1);
            let worn = new.clone().with_wear(5);
            assert_eq!(new.limit(), 1, "{kind}");
            assert!(!new.stacks_with(&new), "{kind}, both new");
            assert!(!new.stacks_with(&worn), "{kind}, one worn");
            assert!(!worn.stacks_with(&worn), "{kind}, both worn");
        }
    }
}

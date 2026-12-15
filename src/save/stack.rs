//! The JSON form of an item stack, shared by the inventory in the metadata
//! and by the items and furnaces of a chunk: the item's full id, the count
//! and the item's states, such as the tree type of planks
//! (`specification/ITEMS.md`). A stack with no states writes none, and a
//! stack saved without states reads back with none.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::blocks::state::BlockStates;
use crate::ids::is_valid_id;
use crate::items::stack::ItemStack;

/// The JSON form of one item stack.
#[derive(Serialize, Deserialize)]
pub(super) struct StackJson {
    id: String,
    count: u32,
    /// Missing in a stack with no states.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    states: BTreeMap<String, String>,
}

impl StackJson {
    /// The JSON form of `stack`.
    pub(super) fn of(stack: &ItemStack) -> Self {
        StackJson {
            id: stack.id.clone(),
            count: stack.count,
            states: stack
                .states
                .iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        }
    }

    /// The stack, or `None` when its id or one of its states breaks the
    /// rules of ids and states (`AGENTS.md`, Block and item ids;
    /// `game-mechanics/BLOCKS.md`, Blocks: ids and states). An id that is
    /// valid but not present is kept.
    pub(super) fn stack(self) -> Option<ItemStack> {
        if !is_valid_id(&self.id) {
            return None;
        }
        let states = self
            .states
            .iter()
            .try_fold(BlockStates::new(), |states, (name, value)| {
                states.with(name, value)
            })
            .ok()?;
        Some(ItemStack::new(&self.id, self.count).with_states(states))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn read(json: &str) -> Option<ItemStack> {
        serde_json::from_str::<StackJson>(json)
            .ok()
            .and_then(StackJson::stack)
    }

    // specification/ITEMS.md, What an item is: the tree type of planks is a
    // state of the item, kept when the world is saved and opened again.
    #[test]
    fn a_stack_reads_back_with_its_states() {
        let birch = crate::blocks::state::tree_states("birch");
        let stack = ItemStack::new("wanderlands:planks", 12).with_states(birch);
        let json = serde_json::to_string(&StackJson::of(&stack)).unwrap_or_default();
        assert_eq!(read(&json), Some(stack));
    }

    // A save written before items had states names none; its items read
    // back with none.
    #[test]
    fn a_stack_saved_without_states_reads_back_with_none() {
        assert_eq!(
            read(r#"{"id": "wanderlands:dirt", "count": 3}"#),
            Some(ItemStack::new("wanderlands:dirt", 3))
        );
    }

    // A stack whose state breaks the rules of states
    // (game-mechanics/BLOCKS.md, Blocks: ids and states) is damaged and not
    // read, as a stack with a bad id is not (AGENTS.md rule 28: never a
    // crash).
    #[test]
    fn a_stack_with_a_bad_state_is_not_read() {
        for states in [
            r#"{"Tree Type": "birch"}"#,
            r#"{"tree_type": "Birch!"}"#,
            r#"{"tree_type": ""}"#,
        ] {
            let json = format!(r#"{{"id": "wanderlands:planks", "count": 1, "states": {states}}}"#);
            assert_eq!(read(&json), None, "{states}");
        }
    }
}

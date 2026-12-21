//! The tree types and their state values.

use crate::blocks::state::{BlockStates, TREE_TYPE};

/// The four tree types of the MVP (`specification/BLOCKS.md`, Trees).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeType {
    Oak,
    Birch,
    Beech,
    Pine,
}

impl TreeType {
    pub const ALL: [TreeType; 4] = [
        TreeType::Oak,
        TreeType::Birch,
        TreeType::Beech,
        TreeType::Pine,
    ];

    /// The value of the tree-type state, as saves and messages store it.
    pub fn state_value(self) -> &'static str {
        match self {
            TreeType::Oak => "oak",
            TreeType::Birch => "birch",
            TreeType::Beech => "beech",
            TreeType::Pine => "pine",
        }
    }

    /// The tree type for a stored state value; `None` for an unknown value.
    pub fn from_state_value(value: &str) -> Option<TreeType> {
        TreeType::ALL
            .into_iter()
            .find(|tree| tree.state_value() == value)
    }
}

/// The tree type of a block or item in the states `states`: its tree-type
/// state, or oak where it is given none, since oak is the default tree type
/// (`specification/BLOCKS.md`, Trees: Oak). `None` for a tree-type value the
/// game does not know.
pub fn tree_of(states: &BlockStates) -> Option<TreeType> {
    match states.get(TREE_TYPE) {
        None => Some(TreeType::Oak),
        Some(value) => TreeType::from_state_value(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tree_type_has_its_own_state_value() {
        let values: std::collections::HashSet<_> =
            TreeType::ALL.iter().map(|t| t.state_value()).collect();
        assert_eq!(values.len(), 4);
        for value in values {
            assert!(!value.is_empty());
        }
    }
}

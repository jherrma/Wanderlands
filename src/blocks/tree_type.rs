//! The tree types and their state values.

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

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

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

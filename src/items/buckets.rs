//! The wood bucket and the iron bucket (issue #714; `specification/ITEMS.md`,
//! Containers): each is one item when empty and another when it holds a
//! fluid. The wood bucket holds water only; the iron bucket holds water or
//! lava.
//!
//! What using one does is in `data/scripts/core/using.lua`; here are the ids of the items. Which
//! empty bucket a filled one leaves when a recipe takes its fluid is in the item definitions
//! (`data/scripts/core/items.lua`).

/// The id of the empty wood bucket.
pub const WOOD_BUCKET_ID: &str = "wanderlands:item:wood_bucket";
/// The id of the empty iron bucket.
pub const IRON_BUCKET_ID: &str = "wanderlands:item:iron_bucket";
/// The id of the wood bucket of water.
pub const WOOD_WATER_BUCKET_ID: &str = "wanderlands:item:wood_water_bucket";
/// The id of the iron bucket of water.
pub const IRON_WATER_BUCKET_ID: &str = "wanderlands:item:iron_water_bucket";
/// The id of the iron bucket of lava.
pub const IRON_LAVA_BUCKET_ID: &str = "wanderlands:item:iron_lava_bucket";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripting::content::core;

    #[test]
    fn a_bucket_of_water_leaves_the_empty_bucket_of_its_own_material() {
        // specification/ITEMS.md, Containers; issue #209. The item definitions say what a
        // recipe that uses an item up leaves of it.
        let left_after_recipe = |id: &str| core().emptied(id);
        assert_eq!(
            left_after_recipe(WOOD_WATER_BUCKET_ID),
            Some(WOOD_BUCKET_ID)
        );
        assert_eq!(
            left_after_recipe(IRON_WATER_BUCKET_ID),
            Some(IRON_BUCKET_ID)
        );
        assert_eq!(left_after_recipe(WOOD_BUCKET_ID), None);
        assert_eq!(left_after_recipe("wanderlands:item:iron_lava_bucket"), None);
        assert_eq!(left_after_recipe("wanderlands:item:wheat"), None);
    }
}

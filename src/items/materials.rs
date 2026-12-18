//! Materials that no recipe makes and no block drops (issue #713;
//! `specification/ITEMS.md`, Materials): string, which the archer drops;
//! the snowball, which snow and the snow block give to a shovel; and the
//! arrow, which the archer shoots and the player can pick up. Item ids are
//! open in the game spec; these are proposed.

/// The id of string, a crafting material for the fishing rod.
pub const STRING_ID: &str = "wanderlands:string";
/// The id of the snowball, which is crafted into the snow block.
pub const SNOWBALL_ID: &str = "wanderlands:snowball";
/// The id of the arrow. The player has no bow, so it has no use yet.
pub const ARROW_ID: &str = "wanderlands:arrow";

/// Every material of this module.
pub const MATERIALS: &[&str] = &[STRING_ID, SNOWBALL_ID, ARROW_ID];

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::kinds::furnace::burn_ticks;
    use crate::ids::is_valid_id;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn string_the_snowball_and_the_arrow_are_materials_with_valid_ids() {
        // specification/ITEMS.md, Materials.
        for id in [STRING_ID, SNOWBALL_ID, ARROW_ID] {
            assert!(MATERIALS.contains(&id), "{id} is missing");
            assert!(is_valid_id(id), "{id}");
        }
    }

    #[test]
    fn none_of_them_burns_as_fuel() {
        // specification/ITEMS.md, Snowball: not a fuel;
        // game-mechanics/FURNACE.md, Fuel names neither string nor the arrow.
        for id in MATERIALS {
            assert_eq!(burn_ticks(id), None, "{id}");
        }
    }
}

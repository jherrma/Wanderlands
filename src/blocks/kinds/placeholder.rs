//! The placeholder block: what stands in a place whose block a damaged save
//! lost (`specification/WORLD.md`, Saves: a damaged save opens with the
//! damaged parts shown as placeholders).
//!
//! No spec names its id yet; `wanderlands:placeholder` is the implementer's
//! choice, asked on issue #478. It has no texture of its own, so it shows
//! the placeholder texture, the one with the word "placeholder" on it.

/// The id of the placeholder block.
pub const PLACEHOLDER_ID: &str = "wanderlands:placeholder";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::face_texture;
    use crate::blocks::def::Face;
    use crate::ids::is_valid_id;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn the_placeholder_id_is_a_valid_base_game_id() {
        assert!(is_valid_id(PLACEHOLDER_ID));
        assert!(PLACEHOLDER_ID.starts_with("wanderlands:"));
    }

    // specification/WORLD.md, Saves: damaged parts are shown as placeholders.
    // A kind without a texture of its own shows the placeholder texture.
    #[test]
    fn the_placeholder_block_shows_the_placeholder_texture() {
        for face in [Face::Top, Face::Bottom, Face::Side] {
            assert_eq!(face_texture(PLACEHOLDER_ID, face), None, "{face:?}");
        }
    }
}

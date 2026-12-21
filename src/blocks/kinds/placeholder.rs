//! The placeholder block: what stands in a place whose block a damaged save
//! lost (`specification/WORLD.md`, Saves: a damaged save opens with the
//! damaged parts shown as placeholders).
//!
//! No spec names its id yet; `wanderlands:block:placeholder` is the implementer's
//! choice, asked on issue #478. It has no texture of its own, so it shows
//! the placeholder texture, the one with the word "placeholder" on it.

/// The id of the placeholder block.
pub const PLACEHOLDER_ID: &str = "wanderlands:block:placeholder";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::face_texture;
    use crate::blocks::def::Face;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    // specification/WORLD.md, Saves: damaged parts are shown as placeholders.
    // A kind without a texture of its own shows the placeholder texture.
    #[test]
    fn the_placeholder_block_shows_the_placeholder_texture() {
        for face in [Face::Top, Face::Bottom, Face::Side] {
            assert_eq!(face_texture(PLACEHOLDER_ID, face), None, "{face:?}");
        }
    }
}

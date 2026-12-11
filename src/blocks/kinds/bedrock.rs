//! Bedrock (issue #132): the bottom layer of the world. It cannot be broken,
//! by hand or with any tool, in survival or in creative mode, and the player
//! cannot place it. It is solid.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Breaking
//! rules, The MVP block kinds), `game-mechanics/BLOCKS.md` (Ids, properties,
//! drops and tools) and `game-mechanics/BREAKING-TIMES.md` (Breaking times).
//! Where bedrock is made is world generation (issue #63).

#![allow(
    dead_code,
    reason = "breaking, placing and world generation are not written yet"
)]

/// The block kind bedrock and its properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedrockDef {
    /// The full id, `namespace:name` (`AGENTS.md`, Block and item ids).
    pub id: &'static str,
    /// Breaking it can finish. For bedrock it never does: by hand, with any
    /// tool, in survival and in creative mode, it stays. It has no breaking
    /// time and no drop.
    pub breakable: bool,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// The player and creatures stand on it and cannot pass through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// The logical name of its face texture, the same on every face, for the
    /// asset lookup.
    pub texture: &'static str,
}

/// Bedrock (`game-mechanics/BLOCKS.md`, row Bedrock of each table).
pub const BEDROCK: BedrockDef = BedrockDef {
    id: "wanderlands:bedrock",
    breakable: false,
    placeable: false,
    solid: true,
    opaque: true,
    light: 0,
    texture: "wanderlands:block/bedrock",
};

#[cfg(test)]
#[expect(
    clippy::assertions_on_constants,
    reason = "bedrock is one constant; these tests hold its values to the game spec"
)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::ids::is_valid_id;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn bedrock_has_a_valid_id_under_the_base_namespace() {
        assert_eq!(BEDROCK.id, "wanderlands:bedrock");
        assert!(is_valid_id(BEDROCK.id));
    }

    #[test]
    fn bedrock_never_breaks_by_hand_or_with_any_tool_in_either_game_mode() {
        // There is no breaking time for bedrock, so whatever is held and
        // whichever the game mode, breaking never finishes.
        assert!(!BEDROCK.breakable);
    }

    #[test]
    fn the_player_cannot_place_bedrock() {
        assert!(!BEDROCK.placeable);
    }

    #[test]
    fn bedrock_shows_its_own_texture_on_every_face() {
        // Issue #138: bedrock has one look on all faces, found by the logical
        // name `namespace:block/name`.
        use crate::blocks::breaking::face_texture;
        use crate::blocks::def::Face;
        for face in [Face::Top, Face::Bottom, Face::Side] {
            assert_eq!(
                face_texture(BEDROCK.id, face).as_deref(),
                Some("wanderlands:block/bedrock"),
                "{face:?}"
            );
        }
    }

    #[test]
    fn bedrock_is_solid_and_opaque_and_gives_no_light() {
        assert!(BEDROCK.solid);
        assert!(BEDROCK.opaque);
        assert_eq!(BEDROCK.light, 0);
    }
}

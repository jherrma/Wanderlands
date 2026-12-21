//! The cloud block (issue #485): the plain white block the clouds of the sky
//! are made of. It is drawn as a full block, but nothing bumps into it, the
//! player cannot break, place or use it, and it lies only in the sky's cloud
//! layer, never among the world's blocks.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Sky),
//! `specification/WORLD.md` (Sky and clouds) and `game-mechanics/BLOCKS.md`
//! (Ids, properties). Where the clouds lie and how they move is
//! `crate::render::clouds`.

/// The block kind cloud and its properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudDef {
    /// The full id, `namespace:name` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// Breaking it can finish. A cloud is never broken.
    pub breakable: bool,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// The player and creatures stand on it and cannot pass through it.
    pub solid: bool,
    /// The logical name of its face texture, the same on every face, for the
    /// asset lookup.
    pub texture: &'static str,
}

/// The cloud block (`game-mechanics/BLOCKS.md`, row Cloud of each table).
pub const CLOUD: CloudDef = CloudDef {
    id: "wanderlands:cloud",
    breakable: false,
    placeable: false,
    solid: false,
    texture: "wanderlands:block/cloud",
};

#[cfg(test)]
#[expect(
    clippy::assertions_on_constants,
    reason = "the cloud is one constant; these tests hold its values to the game spec"
)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::breaking::{break_time, drop, face_texture, is_placeable};
    use crate::blocks::def::Face;
    use crate::ids::is_valid_id;
    use crate::modes::GameMode;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn the_cloud_has_a_valid_id_under_the_base_namespace() {
        assert_eq!(CLOUD.id, "wanderlands:cloud");
        assert!(is_valid_id(CLOUD.id));
    }

    #[test]
    fn the_cloud_is_never_broken_and_drops_nothing() {
        assert!(!CLOUD.breakable);
        for mode in [GameMode::Survival, GameMode::Creative] {
            assert_eq!(break_time(CLOUD.id, None, mode), None, "{mode:?}");
        }
        assert_eq!(drop(CLOUD.id, None), None);
    }

    #[test]
    fn the_player_cannot_place_a_cloud() {
        assert!(!CLOUD.placeable);
        assert!(!is_placeable(CLOUD.id));
    }

    #[test]
    fn the_cloud_is_not_solid() {
        assert!(!CLOUD.solid);
    }

    #[test]
    fn the_cloud_shows_its_own_texture_on_every_face() {
        for face in [Face::Top, Face::Bottom, Face::Side] {
            assert_eq!(
                face_texture(CLOUD.id, face).as_deref(),
                Some(CLOUD.texture),
                "{face:?}"
            );
        }
    }
}

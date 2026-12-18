//! The torch block (issue #221): a small block set on the top or a side of a
//! solid block. It is passable and cannot be replaced; light passes through
//! it. It breaks at once, by hand and with every tool in both game modes,
//! and gives one torch. Water destroys it into a torch item, and a falling
//! block that lands on it breaks into its drop while the torch stays.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Torch),
//! `game-mechanics/BLOCKS.md` (Ids, properties, drops and tools) and
//! `game-mechanics/BREAKING-TIMES.md` (row "Grass, sapling, torch"). The side
//! a torch is set on is a state of the block (`game-mechanics/BLOCKS.md`,
//! Blocks: ids and states). What the torch lights is issue #219.

use std::time::Duration;

use bevy::math::IVec3;

use crate::blocks::kinds::stairs::Facing;
use crate::items::tools::Tool;
use crate::modes::GameMode;

/// The id of the torch block and of the torch item, which share it
/// (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const ID: &str = "wanderlands:torch";

/// The logical name of the torch block's picture, for the asset lookup.
pub const TEXTURE: &str = "wanderlands:block/torch";

/// Whether the player can place the torch (`game-mechanics/BLOCKS.md`,
/// Blocks: properties, column Placeable).
pub const PLACEABLE: bool = true;

/// The value of the facing state of a torch that stands on top of the block
/// below it.
const UP: &str = "up";

/// How long breaking a torch takes: no time, in both game modes, with the
/// hand and with every tool (`game-mechanics/BREAKING-TIMES.md`, row "Grass,
/// sapling, torch": hardness 0, at once).
pub fn break_time(_tool: Option<Tool>, _mode: GameMode) -> Duration {
    Duration::ZERO
}

/// What breaking a torch gives, whatever breaks it: one torch
/// (`game-mechanics/BLOCKS.md`, Blocks: drops and tools).
pub fn drops() -> (&'static str, u32) {
    (ID, 1)
}

/// Where a torch is set: on top of a block or on one of its four sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mount {
    /// On top of the block below it.
    Top,
    /// On the side of a block; the torch lies in the direction of the
    /// facing from that block.
    Side(Facing),
}

impl Mount {
    /// The mount of a torch placed through `face`, the direction from the
    /// block it is set on to the torch. A torch is set on the top or a side
    /// of a block, never under it, so the downward face and anything that
    /// is not a direction along an axis give `None`.
    pub fn from_face(face: IVec3) -> Option<Mount> {
        match face {
            IVec3::Y => Some(Mount::Top),
            IVec3::NEG_Z => Some(Mount::Side(Facing::North)),
            IVec3::X => Some(Mount::Side(Facing::East)),
            IVec3::Z => Some(Mount::Side(Facing::South)),
            IVec3::NEG_X => Some(Mount::Side(Facing::West)),
            _ => None,
        }
    }

    /// The value of the facing state that stores this mount.
    pub fn state_value(self) -> &'static str {
        match self {
            Mount::Top => UP,
            Mount::Side(facing) => facing.state_value(),
        }
    }

    /// The mount a facing state value stores; `None` for an unknown value.
    pub fn from_state_value(value: &str) -> Option<Mount> {
        if value == UP {
            return Some(Mount::Top);
        }
        Facing::from_state_value(value).map(Mount::Side)
    }

    /// The direction from the block the torch is set on to the torch.
    pub fn face(self) -> IVec3 {
        match self {
            Mount::Top => IVec3::Y,
            Mount::Side(Facing::North) => IVec3::NEG_Z,
            Mount::Side(Facing::East) => IVec3::X,
            Mount::Side(Facing::South) => IVec3::Z,
            Mount::Side(Facing::West) => IVec3::NEG_X,
        }
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::breaking::{break_time, drop, face_texture, is_placeable};
    use crate::blocks::def::Face;
    use crate::blocks::family::is_see_through;
    use crate::fire::is_flammable;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, ToolClass};
    use crate::player::ground::Collision;
    use crate::world::block_kinds::collision_of;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const CLASSES: [ToolClass; 6] = [
        ToolClass::Pickaxe,
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    /// Every breaker: the hand and each tool class in each material.
    fn every_breaker() -> Vec<Option<Tool>> {
        let tools = CLASSES.into_iter().flat_map(|class| {
            MATERIALS
                .into_iter()
                .map(move |material| Tool { class, material })
        });
        std::iter::once(None).chain(tools.map(Some)).collect()
    }

    #[test]
    fn the_torch_has_a_valid_id_under_the_base_namespace() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states: torch, `torch`.
        assert_eq!(ID, "wanderlands:torch");
        assert!(is_valid_id(ID));
        assert!(ID.starts_with(&format!("{BASE_NAMESPACE}:")));
    }

    #[test]
    fn a_torch_breaks_at_once_with_the_hand_and_every_tool_in_both_modes() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass, sapling, torch": at
        // once with anything.
        for tool in every_breaker() {
            for mode in [GameMode::Survival, GameMode::Creative] {
                assert_eq!(
                    break_time(ID, tool, mode),
                    Some(Duration::ZERO),
                    "{tool:?} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn a_broken_torch_gives_one_torch_whatever_breaks_it() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools: a torch gives
        // itself, needs no tool.
        for tool in every_breaker() {
            assert_eq!(drop(ID, tool), Some((ID, 1)), "{tool:?}");
        }
    }

    #[test]
    fn the_player_can_place_a_torch() {
        // game-mechanics/BLOCKS.md, Blocks: properties, column Placeable.
        assert!(is_placeable(ID));
    }

    #[test]
    fn a_torch_shows_its_own_picture_on_every_face() {
        for face in [Face::Top, Face::Bottom, Face::Side] {
            assert_eq!(
                face_texture(ID, face).as_deref(),
                Some("wanderlands:block/torch"),
                "{face:?}"
            );
        }
    }

    #[test]
    fn a_torch_is_passable() {
        // game-mechanics/BLOCKS.md, Blocks: properties: passable.
        assert_eq!(collision_of(ID), Collision::Passable);
    }

    #[test]
    fn a_torch_is_seen_through() {
        // game-mechanics/BLOCKS.md, Blocks: properties, column Transparent:
        // yes for the torch.
        assert!(is_see_through(ID));
    }

    #[test]
    fn a_torch_does_not_burn() {
        // specification/FIRE.md, Which blocks burn: only wooden blocks do.
        assert!(!is_flammable(ID));
    }

    #[test]
    fn a_torch_is_set_on_the_top_or_a_side_but_never_under_a_block() {
        // specification/BLOCKS.md, Torch: set on the top or a side of a
        // block. North is -Z and east is +X, as for stairs.
        assert_eq!(Mount::from_face(IVec3::Y), Some(Mount::Top));
        assert_eq!(
            Mount::from_face(IVec3::NEG_Z),
            Some(Mount::Side(Facing::North))
        );
        assert_eq!(Mount::from_face(IVec3::X), Some(Mount::Side(Facing::East)));
        assert_eq!(Mount::from_face(IVec3::Z), Some(Mount::Side(Facing::South)));
        assert_eq!(
            Mount::from_face(IVec3::NEG_X),
            Some(Mount::Side(Facing::West))
        );
        assert_eq!(Mount::from_face(IVec3::NEG_Y), None);
    }

    #[test]
    fn a_mount_is_stored_as_a_facing_value_and_read_back() {
        for face in [IVec3::Y, IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X] {
            let mount = Mount::from_face(face);
            assert_eq!(mount.map(Mount::face), Some(face), "{face}");
            let value = mount.map(Mount::state_value);
            assert_eq!(value.and_then(Mount::from_state_value), mount, "{face}");
        }
        assert_eq!(Mount::Top.state_value(), "up");
        assert_eq!(Mount::from_state_value("down"), None);
    }
}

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
//! Blocks: ids and states). Its shape is a thin stick, upright on top of a
//! block or with its foot against the side of one and leaning away from it;
//! the block highlight follows that shape, and the torch breaks with the
//! block it is set on, also when that block is sand or gravel that starts to
//! fall (`game-mechanics/BLOCKS.md`, Blocks: shapes; issues #797 and #804).
//! What the torch lights is issue #219.

use std::time::Duration;

use bevy::math::{IVec3, Vec3};

use crate::blocks::access::BlockAccess;
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::state::{BlockStates, FACING};
use crate::items::stack::ItemStack;
use crate::items::tools::Tool;
use crate::modes::GameMode;

/// The id of the torch block and of the torch item, which share it
/// (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const ID: &str = "wanderlands:block:torch";
/// The id of the torch item (`game-mechanics/BLOCKS.md`, Ids).
pub const ITEM_ID: &str = "wanderlands:item:torch";

/// The logical name of the torch block's picture, for the asset lookup.
pub const TEXTURE: &str = "wanderlands:block/torch";

/// Whether the player can place the torch (`game-mechanics/BLOCKS.md`,
/// Blocks: properties, column Placeable).
pub const PLACEABLE: bool = true;

/// The value of the facing state of a torch that stands on top of the block
/// below it.
const UP: &str = "up";

/// How wide and deep the torch's stick is, in blocks
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes; proposed value).
pub const WIDTH: f32 = 1.0 / 8.0;

/// How high the torch is, from the bottom of its square, in blocks
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes; proposed value).
pub const HEIGHT: f32 = 7.0 / 8.0;

/// How much further from the block it is set on the top of a torch on a
/// side is than its foot, in blocks (`game-mechanics/BLOCKS.md`, Blocks:
/// shapes; proposed value).
pub const LEAN: f32 = 1.0 / 4.0;

/// How long breaking a torch takes: no time, in both game modes, with the
/// hand and with every tool (`game-mechanics/BREAKING-TIMES.md`, row "Grass,
/// sapling, torch": hardness 0, at once).
pub fn break_time(_tool: Option<Tool>, _mode: GameMode) -> Duration {
    Duration::ZERO
}

/// What breaking a torch gives, whatever breaks it: one torch
/// (`game-mechanics/BLOCKS.md`, Blocks: drops and tools).
pub fn drops() -> (&'static str, u32) {
    (ITEM_ID, 1)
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

/// The mount of a torch in the states `states`. A torch whose facing is
/// missing, in a world that keeps no states, stands on top of the block
/// below it; `None` for an unknown facing value.
pub fn mount_of(states: &BlockStates) -> Option<Mount> {
    match states.get(FACING) {
        Some(value) => Mount::from_state_value(value),
        None => Some(Mount::Top),
    }
}

/// Where the middle of the foot of a torch with `mount` is, and how far its
/// top is moved across from it, from the lowest corner of its square
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes). A torch on top of a block
/// stands upright in the middle of its square; a torch on a side stands
/// with its foot against that block and leans away from it.
pub fn foot_and_lean(mount: Mount) -> (Vec3, Vec3) {
    let middle = Vec3::new(0.5, 0.0, 0.5);
    match mount {
        Mount::Top => (middle, Vec3::ZERO),
        Mount::Side(_) => {
            // From the block the torch is set on towards the torch.
            let away = mount.face().as_vec3();
            (middle - away * (0.5 - WIDTH / 2.0), away * LEAN)
        }
    }
}

/// The eight corners of the torch's shape in the square `pos`, as the
/// corner `unit` (each axis 0 or 1) of a unit cube maps to them: a thin
/// stick, upright or leaning (see [`foot_and_lean`]).
pub fn shape_corner(pos: IVec3, mount: Mount, unit: IVec3) -> Vec3 {
    let (foot, lean) = foot_and_lean(mount);
    let across = |bit: i32| (bit as f32 - 0.5) * WIDTH;
    let up = unit.y as f32;
    pos.as_vec3() + foot + Vec3::new(across(unit.x), up * HEIGHT, across(unit.z)) + lean * up
}

/// The places of the torches set on the block at `support`: on its top or
/// on one of its four sides, each facing away from it
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes: a torch needs the block it
/// is set on).
pub fn set_on(world: &(impl BlockAccess + ?Sized), support: IVec3) -> Vec<IVec3> {
    let mounts = std::iter::once(Mount::Top).chain(Facing::ALL.map(Mount::Side));
    mounts
        .filter_map(|mount| {
            let place = support.checked_add(mount.face())?;
            (world.block_id(place) == Some(ID)
                && mount_of(&world.block_states(place)) == Some(mount))
            .then_some(place)
        })
        .collect()
}

/// Breaks every torch set on the block at `support` (see [`set_on`]) when
/// that block is taken away other than by the player, as sand or gravel
/// that starts to fall: each torch gives its drop where it stood, as if the
/// player had broken it (`game-mechanics/BLOCKS.md`, Blocks: shapes). Call
/// it once the block at `support` is gone. Returns the places of the
/// torches broken.
pub fn break_set_on(world: &mut (impl BlockAccess + ?Sized), support: IVec3) -> Vec<IVec3> {
    let mut broken = set_on(&*world, support);
    broken.retain(|&place| {
        if !world.remove_block(place) {
            return false;
        }
        let (item, count) = drops();
        world.drop_item(place, ItemStack::new(item, count));
        true
    });
    broken
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::breaking::{break_time, drop};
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
            assert_eq!(drop(ID, tool), Some((ITEM_ID, 1)), "{tool:?}");
        }
    }

    #[test]
    fn a_torch_is_passable() {
        // game-mechanics/BLOCKS.md, Blocks: properties: passable.
        assert_eq!(collision_of(ID), Collision::Passable);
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
    fn a_torch_on_a_side_touches_its_block_and_leans_away_from_it() {
        // specification/BLOCKS.md, Torch: the foot of a torch on a side
        // touches the block it is set on, and its top leans away from it;
        // game-mechanics/BLOCKS.md, Blocks: shapes (proposed values): the
        // top is 1/4 block further from the block than the foot.
        let pos = IVec3::new(4, 10, -3);
        for facing in Facing::ALL {
            let mount = Mount::Side(facing);
            let away = mount.face();
            let support = pos - away;
            // The face of the supporting block that the torch is set on.
            let face_plane =
                (support.as_vec3() + Vec3::splat(0.5) + away.as_vec3() * 0.5).dot(away.as_vec3());
            let distance =
                |unit: IVec3| shape_corner(pos, mount, unit).dot(away.as_vec3()) - face_plane;
            let foot = [0, 1].map(|a| [0, 1].map(|c| distance(IVec3::new(a, 0, c))));
            let nearest_foot = foot.into_iter().flatten().fold(f32::MAX, f32::min);
            assert!(
                nearest_foot.abs() < 1.0e-5,
                "{facing:?}: the foot touches, {nearest_foot}"
            );
            let top = [0, 1].map(|a| [0, 1].map(|c| distance(IVec3::new(a, 1, c))));
            let nearest_top = top.into_iter().flatten().fold(f32::MAX, f32::min);
            assert!(
                (nearest_top - nearest_foot - 0.25).abs() < 1.0e-5,
                "{facing:?}: the top leans 1/4 block away, {nearest_top}"
            );
        }
    }

    #[test]
    fn a_torch_on_the_ground_stands_upright_in_the_centre_of_the_blocks_top_face() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: the middle of its foot is
        // above the middle of the top face of the block below, and its top
        // is straight above its foot.
        let pos = IVec3::new(4, 10, -3);
        let centre = (pos - IVec3::Y).as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let middle = |y: i32| {
            let corners =
                [0, 1].map(|x| [0, 1].map(|z| shape_corner(pos, Mount::Top, IVec3::new(x, y, z))));
            corners
                .into_iter()
                .flatten()
                .fold(Vec3::ZERO, |sum, c| sum + c)
                / 4.0
        };
        assert!(
            (middle(0) - centre).length() < 1.0e-5,
            "the foot stands in the centre of the face: {}",
            middle(0)
        );
        let top = middle(1);
        assert!(
            (top.x - centre.x).abs() < 1.0e-5 && (top.z - centre.z).abs() < 1.0e-5,
            "the top is straight above the foot: {top}"
        );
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

//! The chest as a block (issue #1003): its id, properties, breaking times,
//! drop, box and look.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Chest),
//! `game-mechanics/BLOCKS.md` (ids and states, properties, drops and tools)
//! and `game-mechanics/BREAKING-TIMES.md` (Breaking times). Its screen, the
//! items it holds and the large chest are not written yet, so using a chest
//! opens nothing and every chest is a single one.

use bevy::math::{IVec3, Vec3};

use crate::blocks::def::{BlockDef, SideAndBottom};
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::state::{BlockStates, FACING};
use crate::blocks::times;
use crate::items::tools::ToolClass;

/// The full id of the chest (`game-mechanics/BLOCKS.md`, Blocks: ids and
/// states).
pub const CHEST_ID: &str = "wanderlands:block:chest";

/// The logical name of the texture of the chest's front, with its latch.
pub const FRONT_TEXTURE: &str = "wanderlands:block/chest_front";
/// The logical name of the texture of the chest's other upright faces.
pub const SIDE_TEXTURE: &str = "wanderlands:block/chest_side";
/// The logical name of the texture of the chest's lid, seen from above.
pub const TOP_TEXTURE: &str = "wanderlands:block/chest_top";
/// The logical name of the texture of the chest's underside: oak planks.
pub const BOTTOM_TEXTURE: &str = "wanderlands:block/oak_planks";

/// The chest. Its breaking times follow from its hardness.
pub const CHEST: BlockDef = BlockDef {
    id: CHEST_ID,
    // game-mechanics/BLOCKS.md, Blocks: properties.
    solid: true,
    opaque: true,
    placeable: true,
    light: 0,
    falls: false,
    // Itself, to the hand and every tool; an axe is only faster
    // (game-mechanics/BLOCKS.md, Blocks: drops and tools).
    drop: CHEST_ID,
    faster_with: ToolClass::Axe,
    hardness: times::HARDNESS_2_5,
    texture: Some(TOP_TEXTURE),
    faces: Some(SideAndBottom {
        side: SIDE_TEXTURE,
        bottom: BOTTOM_TEXTURE,
    }),
};

/// The box a chest fills, from its lowest corner to its highest, counted from
/// the lowest corner of its square in blocks: 14/16 wide and deep, in the
/// middle of the square, and 14/16 high (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, Chest).
pub const BOX: (Vec3, Vec3) = (
    Vec3::new(1.0 / 16.0, 0.0, 1.0 / 16.0),
    Vec3::new(15.0 / 16.0, 14.0 / 16.0, 15.0 / 16.0),
);

/// The states of a chest placed by a player whose view turns by `yaw`
/// (`player::Body::yaw`): its front faces the player who placed it
/// (`specification/BLOCKS.md`, Chest).
pub fn placed_states(yaw: f32) -> BlockStates {
    let facing = Facing::toward_player(yaw);
    BlockStates::new()
        .with(FACING, facing.state_value())
        .unwrap_or_default()
}

/// The side the front of a chest in the states `states` is on. A chest with
/// no facing or one the game does not know shows its front to the north, as a
/// furnace does (`furnace::facing`).
pub fn facing(states: &BlockStates) -> Facing {
    states
        .get(FACING)
        .and_then(Facing::from_state_value)
        .unwrap_or(Facing::North)
}

/// The logical name of the texture of the face of a chest in the states
/// `states` whose outward direction is `normal`.
pub fn face_texture(states: &BlockStates, normal: IVec3) -> &'static str {
    if normal == IVec3::Y {
        TOP_TEXTURE
    } else if normal == IVec3::NEG_Y {
        BOTTOM_TEXTURE
    } else if normal == facing(states).normal() {
        FRONT_TEXTURE
    } else {
        SIDE_TEXTURE
    }
}

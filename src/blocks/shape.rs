//! The shape of each block within its square (`specification/BLOCKS.md`, Shape
//! and collision; `game-mechanics/BLOCKS.md`, Blocks: shapes). The block
//! highlight goes around it (`specification/CONTROLS.md`, Block highlight and
//! crosshair; issue #937): a block kind gives its shape here, and the
//! highlight needs nothing else to follow it.

use bevy::math::{IVec3, Vec3};

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::block_face_texture;
use crate::blocks::def::Face;
use crate::blocks::family::{Family, family};
use crate::blocks::kinds::door::{self, Door};
use crate::blocks::kinds::snow;
use crate::blocks::kinds::torch::{self, Mount};
use crate::blocks::state::BlockStates;

/// The shape of a block. Places are counted from the lowest corner of the
/// block's square, in blocks.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// It fills its whole square.
    Full,
    /// These boxes together, each from its lowest corner to its highest. They
    /// may touch or overlap, and reach into the square beside, as a door's
    /// panel does.
    Boxes(Vec<(Vec3, Vec3)>),
    /// The torch's thin stick, set as the mount says
    /// ([`torch::shape_corner`]).
    Stick(Mount),
    /// The picture with this logical name on two upright faces that cross in
    /// the middle of the square; only its drawn parts are the shape.
    Crossed(String),
}

/// The shape of a block of the kind `id` in the states `states`, on its own.
pub fn shape_in(id: &str, states: &BlockStates) -> Shape {
    // Every family is named, so that a new one has to say its shape.
    match family(id) {
        Family::Plant(_) | Family::Sapling => {
            block_face_texture(id, states, Face::Side).map_or(Shape::Full, Shape::Crossed)
        }
        Family::Torch => torch::mount_of(states).map_or(Shape::Full, Shape::Stick),
        Family::Door => Shape::Boxes(vec![Door::from_states(states).panel()]),
        Family::Snow => {
            let height = snow::height(snow::layers(states));
            Shape::Boxes(vec![(Vec3::ZERO, Vec3::new(1.0, height, 1.0))])
        }
        // Drawn as full blocks so far: the game spec does not give all of
        // their shapes yet (how wide a fence is, how deep a stair's step).
        Family::Fence(_) | Family::Bed | Family::WoodenStairs | Family::StoneStairs => Shape::Full,
        Family::Table(_)
        | Family::Stone(_)
        | Family::Furnace
        | Family::Glass
        | Family::SnowBlock
        | Family::Wood(_)
        | Family::Leaves
        | Family::Bedrock
        | Family::Cloud
        | Family::Water
        | Family::Lava
        | Family::Fire
        | Family::Air
        | Family::Other => Shape::Full,
    }
}

/// The shape of the block at `pos`: as [`shape_in`], and a door's panel over
/// both of the door's blocks, whichever of them is at `pos`.
pub fn shape_at(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Shape {
    if let Some((low, high)) = door::panel_at(world, pos) {
        let square = pos.as_vec3();
        return Shape::Boxes(vec![(low - square, high - square)]);
    }
    world
        .block_id(pos)
        .map_or(Shape::Full, |id| shape_in(id, &world.block_states(pos)))
}

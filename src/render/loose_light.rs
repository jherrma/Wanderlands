//! The light on what is drawn and belongs to no chunk: falling blocks, lying
//! items, arrows and creatures show the light of the place they are in, all over, as the
//! blocks around them do (`game-mechanics/LIGHT.md`, Light sources). It is
//! handed to the lighting step of blocks (`super::block_light`) as the tag of
//! their meshes.

use bevy::mesh::MeshTag;
use bevy::prelude::*;

use super::chunk_light::Lit;
use super::flat_world::{DrawnChunks, DrawnWorld, pack_light};

/// How many places one frame works out the light of from the blocks around
/// them: far from the players the light of the drawn chunks is not kept. The
/// other blocks wait for a later frame.
const WORKED_OUT_IN_FRAME: usize = 2;

/// A drawn block or creature that belongs to no chunk; the meshes under its
/// entity are its own.
#[derive(Component)]
pub(super) struct LooseBlock {
    /// Where its middle is, seen from its entity's place.
    middle: Vec3,
    /// The place whose light it shows, and the number for the light around
    /// the chunk there when it was given.
    shown: Option<(IVec3, u64)>,
}

impl LooseBlock {
    /// A block whose middle is `middle` away from its entity's place.
    pub(super) fn with_middle(middle: Vec3) -> Self {
        Self {
            middle,
            shown: None,
        }
    }
}

/// The light `lit` as the tag of a mesh: as [`pack_light`] gives it to the
/// corners of a face, the first number in the lower half. 0, which every other
/// mesh has, is the open with no light from blocks.
fn tag_of(lit: Lit) -> MeshTag {
    let [blocks, lost] = pack_light(lit);
    MeshTag::new(u32::from(blocks) | u32::from(lost) << 16)
}

/// Gives each loose block the light of the place its middle is in, when it
/// comes to another place or the light around it changed.
pub(super) fn light_loose_blocks<W: DrawnWorld>(
    mut commands: Commands,
    world: Res<W>,
    drawn: Res<DrawnChunks<W>>,
    mut blocks: Query<(Entity, &Transform, &mut LooseBlock)>,
    children: Query<&Children>,
) {
    let mut worked_out = 0;
    for (entity, transform, mut block) in &mut blocks {
        let pos = (transform.translation + block.middle).floor().as_ivec3();
        let Some((mark, kept)) = drawn.light_in(pos) else {
            continue;
        };
        if block.shown == Some((pos, mark)) {
            continue;
        }
        let lit = match kept {
            Some(lit) => lit,
            None if worked_out < WORKED_OUT_IN_FRAME => {
                worked_out += 1;
                Lit::in_place(&*world, pos)
            }
            None => continue,
        };
        block.shown = Some((pos, mark));
        for mesh in children.iter_descendants(entity) {
            commands.entity(mesh).insert(tag_of(lit));
        }
    }
}

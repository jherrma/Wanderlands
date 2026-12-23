//! The light on what is drawn and belongs to no chunk: falling blocks, lying
//! items, arrows and creatures show the light of the place they are in, all over, as the
//! blocks around them do (`game-mechanics/LIGHT.md`, Light sources). It is
//! handed to the lighting step of blocks (`super::block_light`) as the tag of
//! their meshes.

use bevy::mesh::MeshTag;
use bevy::prelude::*;

use super::chunk_light::Lit;
use super::flat_world::{DrawnChunks, DrawnWorld, pack_light};
use super::held_light::HeldLight;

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
    /// The light it shows.
    shown: Option<ShownLight>,
}

/// The light a loose block was given.
#[derive(Clone, Copy)]
struct ShownLight {
    /// The place whose light it is.
    pos: IVec3,
    /// The number for the light around the chunk there.
    mark: u64,
    /// The light there without that of a torch in hand.
    lit: Lit,
    /// The light there of the torch in the player's hand.
    in_hand: Lit,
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
/// comes to another place or the light around it changed, that of a torch in the
/// player's hand too.
pub(super) fn light_loose_blocks<W: DrawnWorld>(
    mut commands: Commands,
    world: Res<W>,
    drawn: Res<DrawnChunks<W>>,
    held: Res<HeldLight>,
    mut blocks: Query<(Entity, &Transform, &mut LooseBlock)>,
    children: Query<&Children>,
) {
    let mut worked_out = 0;
    for (entity, transform, mut block) in &mut blocks {
        let pos = (transform.translation + block.middle).floor().as_ivec3();
        let Some((mark, kept)) = drawn.light_in(pos) else {
            continue;
        };
        let in_hand = held.at(pos);
        let before = block.shown.filter(|at| (at.pos, at.mark) == (pos, mark));
        if before.is_some_and(|shown| shown.in_hand == in_hand) {
            continue;
        }
        let lit = match (before, kept) {
            (Some(shown), _) => shown.lit,
            (None, Some(lit)) => lit,
            (None, None) if worked_out < WORKED_OUT_IN_FRAME => {
                worked_out += 1;
                Lit::in_place(&*world, pos)
            }
            (None, None) => continue,
        };
        block.shown = Some(ShownLight {
            pos,
            mark,
            lit,
            in_hand,
        });
        for mesh in children.iter_descendants(entity) {
            commands.entity(mesh).insert(tag_of(lit.or(in_hand)));
        }
    }
}

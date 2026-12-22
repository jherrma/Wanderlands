//! Where the two upright faces stand that a plant or a torch is drawn with
//! (`game-mechanics/BLOCKS.md`, Blocks: plants): they cross in the middle of
//! the block's square. The drawn world and the block highlight of plants both
//! take them from here, so the highlight lies on the blades.

use bevy::prelude::*;

use super::shading::place_hash;

/// How far in from the edges of its square a plant's crossed faces stand.
const PLANT_INSET: f32 = 0.15;

/// How far a plant may be moved off the middle of its square along x and
/// along z, chosen from its place, so a meadow does not stand in rows.
const PLANT_SHIFT: f32 = 0.1;

/// The corners of the two faces that cross in the middle of the square of
/// `pos`, moved by `offset`. Each point is moved across by `shear` for each
/// block it stands above the bottom of the square, so the faces lean. The
/// corners of a face are, in this order, at the lower right, the upper
/// right, the upper left and the lower left of its picture.
pub fn crossed_faces(pos: IVec3, offset: Vec3, shear: Vec3) -> [[Vec3; 4]; 2] {
    let (low, high) = (PLANT_INSET, 1.0 - PLANT_INSET);
    let base = pos.as_vec3() + offset;
    // Each face from one foot corner to the opposite one.
    [((low, low), (high, high)), ((low, high), (high, low))].map(|(from, to)| {
        [
            Vec3::new(to.0, 0.0, to.1),
            Vec3::new(to.0, 1.0, to.1),
            Vec3::new(from.0, 1.0, from.1),
            Vec3::new(from.0, 0.0, from.1),
        ]
        .map(|corner| base + corner + shear * (offset.y + corner.y))
    })
}

/// The corners of the two faces of the plant at `pos`, as [`crossed_faces`]
/// gives them: moved a little off the middle of its square.
pub fn plant_faces(pos: IVec3) -> [[Vec3; 4]; 2] {
    let hash = place_hash(pos);
    let shift = |bits: u32| (f32::from((bits & 0xF) as u8) / 15.0 - 0.5) * 2.0 * PLANT_SHIFT;
    let offset = Vec3::new(shift(hash), 0.0, shift(hash >> 4));
    crossed_faces(pos, offset, Vec3::ZERO)
}

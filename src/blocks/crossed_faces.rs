//! Where the two upright faces stand that a plant or a torch is drawn with
//! (`game-mechanics/BLOCKS.md`, Blocks: plants): they cross in the middle of
//! the block's square. The drawn world, the line of pointing and the block
//! highlight of plants all take them from here, so the blades that are seen are
//! those pointed at.

use bevy::prelude::*;

use crate::faces::place_hash;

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

/// Where the line from `eye` along `way` meets `face`, with its corners as
/// [`crossed_faces`] gives them, or the plane the face lies in beside it: how
/// far along, of which `way` is 1, and the place on the picture, from (0, 0) at
/// its upper left to (1, 1) at its lower right. `None` if it does not meet it
/// ahead.
pub fn meets_face(face: [Vec3; 4], eye: Vec3, way: Vec3) -> Option<(f32, Vec2)> {
    let [_, upper_right, upper_left, lower_left] = face;
    let (across, down) = (upper_right - upper_left, lower_left - upper_left);
    let normal = across.cross(down);
    let met = (upper_left - eye).dot(normal) / way.dot(normal);
    if !met.is_finite() || met <= 0.0 {
        return None;
    }
    let point = eye + way * met - upper_left;
    let at = Vec2::new(
        point.dot(across) / across.length_squared(),
        point.dot(down) / down.length_squared(),
    );
    Some((met, at))
}

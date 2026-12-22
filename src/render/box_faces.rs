//! The faces of a block built of boxes: a fence, a fence gate, stairs, a bed
//! or a chest (`game-mechanics/BLOCKS.md`, Blocks: shapes;
//! [`crate::blocks::shape::boxes_at`]).

use bevy::math::{IVec3, Vec3};

use super::flat_world::CUBE_FACES;

/// One face of a box.
pub(super) struct BoxFace {
    /// Its place in [`CUBE_FACES`], which gives its direction.
    pub(super) face: usize,
    /// Its outward direction.
    pub(super) normal: IVec3,
    /// Its corners in the order of [`CUBE_FACES`], from the lowest corner of
    /// the block's square, in blocks.
    pub(super) corners: [Vec3; 4],
    /// The texture coordinates of its corners.
    pub(super) uvs: [[f32; 2]; 4],
    /// Whether it lies on the side of the square it faces, where the block
    /// beside may cover it.
    pub(super) on_edge: bool,
}

/// Whether `boxes`, those of one block, which do not overlap, fill the whole
/// side `side` of its square: as stairs do below and at their back.
pub(super) fn closes_side(boxes: &[(Vec3, Vec3)], side: IVec3) -> bool {
    let towards = side.as_vec3();
    let filled: f32 = boxes
        .iter()
        .filter(|(low, high)| {
            let edge = if side.min_element() < 0 { low } else { high };
            edge.dot(towards) == side.max_element() as f32
        })
        .map(|(low, high)| {
            let size = (*high - *low) * (1 - side.abs()).as_vec3() + towards.abs();
            size.element_product()
        })
        .sum();
    filled >= 1.0
}

/// The faces of `boxes`, but for those another of the boxes covers whole.
/// Each shows the part of the texture that a full block shows at its place,
/// so the texture keeps its size and runs on from box to box; on the upright
/// faces the picture is `picture_height` blocks high.
pub(super) fn box_faces(boxes: &[(Vec3, Vec3)], picture_height: f32) -> Vec<BoxFace> {
    let mut faces = Vec::new();
    for &(low, high) in boxes {
        for (face, (normal, square)) in CUBE_FACES.into_iter().enumerate() {
            let square = square.map(Vec3::from_array);
            let corners = square.map(|corner| low + corner * (high - low));
            let axis = usize::from(normal.x == 0) + usize::from(normal.x == 0 && normal.y == 0);
            let plane = corners[0][axis];
            let covers = |&(from, to): &(Vec3, Vec3)| {
                let in_front = if normal[axis] > 0 {
                    from[axis] <= plane && to[axis] > plane
                } else {
                    from[axis] < plane && to[axis] >= plane
                };
                in_front
                    && (0..3)
                        .filter(|i| *i != axis)
                        .all(|i| from[i] <= low[i] && to[i] >= high[i])
            };
            if boxes.iter().any(covers) {
                continue;
            }
            // As `FACE_UVS` lays the texture on a whole face: u falls from
            // the first corner to the fourth, v from the first to the second.
            let (across, up) = (square[3] - square[0], square[1] - square[0]);
            let tall = if normal.y == 0 { picture_height } else { 1.0 };
            let uvs = corners.map(|corner| {
                let from = corner - square[0];
                [1.0 - from.dot(across), 1.0 - from.dot(up) / tall]
            });
            faces.push(BoxFace {
                face,
                normal,
                corners,
                uvs,
                on_edge: plane == square[0][axis],
            });
        }
    }
    faces
}

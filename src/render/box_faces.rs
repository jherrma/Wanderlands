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

impl BoxFace {
    /// Whether the space just before the face is open to `side`, one of the
    /// four directions along the face: none of `boxes`, those of its block,
    /// closes it off along the whole edge of the face there.
    pub(super) fn opens_to(&self, side: IVec3, boxes: &[(Vec3, Vec3)]) -> bool {
        const THIN: f32 = 1.0 / 64.0;
        let mut low = self.corners.into_iter().fold(Vec3::INFINITY, Vec3::min);
        let mut high = self.corners.into_iter().fold(Vec3::NEG_INFINITY, Vec3::max);
        // A thin bar before the face, along its edge on that side.
        for axis in 0..3 {
            match self.normal[axis] {
                1 => high[axis] += THIN,
                -1 => low[axis] -= THIN,
                _ => {}
            }
            match side[axis] {
                1 => low[axis] = high[axis] - THIN,
                -1 => high[axis] = low[axis] + THIN,
                _ => {}
            }
        }
        !boxes
            .iter()
            .any(|(from, to)| from.cmple(low).all() && to.cmpge(high).all())
    }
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

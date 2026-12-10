//! The block highlight: the block that the centre of the screen points at,
//! within the reach for blocks, gets a small black border, drawn only on the
//! faces of the block that the player can see (`specification/CONTROLS.md`,
//! Block highlight and crosshair; issue #44). No border is drawn when no block
//! is in reach.
//!
//! The reach for blocks is data in `game-mechanics/PLAYER.md` (Reach). The
//! game has no game modes yet, so the survival value is used.

use bevy::prelude::*;

use crate::AppState;
use crate::player::Body;
use crate::world::ShownWorld;

/// The reach for blocks in survival mode, in blocks, measured from the eyes
/// (`game-mechanics/PLAYER.md`, Reach).
pub const BLOCK_REACH: f32 = 4.5;
/// The colour of the border (`specification/CONTROLS.md`: black).
pub const BORDER_COLOUR: Color = Color::BLACK;
/// How far the border sits outside the block's faces, in blocks, so the faces
/// do not cover it. Template value: the spec gives no number; this is far
/// below anything a player sees.
const BORDER_GAP: f32 = 0.002;

/// The six directions out of a block, one for each face.
const FACES: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

pub struct BlockHighlightPlugin;

impl Plugin for BlockHighlightPlugin {
    fn build(&self, app: &mut App) {
        // After `Update`, where the camera is placed for this frame.
        app.add_systems(
            PostUpdate,
            draw_highlight.run_if(in_state(AppState::InGame)),
        );
    }
}

fn draw_highlight(
    shown: Res<ShownWorld>,
    players: Query<&Transform, With<Body>>,
    mut gizmos: Gizmos,
) {
    for transform in &players {
        let edges = highlight_edges(transform.translation, *transform.forward(), |pos| {
            shown.is_solid(pos)
        });
        for (start, end) in edges {
            gizmos.line(start, end, BORDER_COLOUR);
        }
    }
}

/// The lines of the border for a player whose eyes are at `eye` and who looks
/// along `direction`: the edges of the faces they can see of the block they
/// point at, each just outside the block. Empty when no block is in reach.
pub fn highlight_edges(
    eye: Vec3,
    direction: Vec3,
    solid: impl Fn(IVec3) -> bool,
) -> Vec<(Vec3, Vec3)> {
    let Some(block) = pointed_block(eye, direction, BLOCK_REACH, &solid) else {
        return Vec::new();
    };
    let centre = block.as_vec3() + Vec3::splat(0.5);
    let outside = |corner: IVec3| {
        let corner = corner.as_vec3();
        corner + (corner - centre).signum() * BORDER_GAP
    };
    border_edges(block, eye, &solid)
        .into_iter()
        .map(|(start, end)| (outside(start), outside(end)))
        .collect()
}

/// The first solid block that a line from `eye` along `direction` enters
/// within `reach` blocks, or `None`.
pub fn pointed_block(
    eye: Vec3,
    direction: Vec3,
    reach: f32,
    solid: impl Fn(IVec3) -> bool,
) -> Option<IVec3> {
    // Walks the blocks the line passes through in order, one face crossing at
    // a time (Amanatides and Woo, "A Fast Voxel Traversal Algorithm for Ray
    // Tracing", 1987).
    let direction = direction.normalize_or_zero();
    if direction == Vec3::ZERO || !eye.is_finite() || !reach.is_finite() {
        return None;
    }
    let mut block = eye.floor().as_ivec3();
    let step = direction.signum().as_ivec3();
    let mut next_crossing = Vec3::ZERO;
    let mut crossing_gap = Vec3::ZERO;
    for axis in 0..3 {
        if direction[axis] == 0.0 {
            next_crossing[axis] = f32::INFINITY;
            crossing_gap[axis] = f32::INFINITY;
        } else {
            let boundary = if direction[axis] > 0.0 {
                block[axis] as f32 + 1.0
            } else {
                block[axis] as f32
            };
            next_crossing[axis] = (boundary - eye[axis]) / direction[axis];
            crossing_gap[axis] = 1.0 / direction[axis].abs();
        }
    }
    // A line of length `reach` crosses at most `reach + 1` faces along each
    // axis. The bound also ends the walk if rounding far from the origin
    // keeps the distance from growing.
    let most_blocks = (reach.max(0.0) as usize)
        .saturating_add(2)
        .saturating_mul(3);
    let mut distance = 0.0;
    for _ in 0..most_blocks {
        if distance > reach {
            return None;
        }
        if solid(block) {
            return Some(block);
        }
        let axis = if next_crossing.x <= next_crossing.y && next_crossing.x <= next_crossing.z {
            0
        } else if next_crossing.y <= next_crossing.z {
            1
        } else {
            2
        };
        distance = next_crossing[axis];
        next_crossing[axis] += crossing_gap[axis];
        block[axis] = block[axis].saturating_add(step[axis]);
    }
    None
}

/// Whether the player at `eye` can see the face of `block` that looks along
/// `face`: the eye is on the outer side of the face, and no solid block
/// covers it.
pub fn face_is_visible(
    block: IVec3,
    face: IVec3,
    eye: Vec3,
    solid: impl Fn(IVec3) -> bool,
) -> bool {
    let towards_eye = if face.x + face.y + face.z > 0 {
        // The face is the block's far side along its axis.
        (eye - (block + face).as_vec3()).dot(face.as_vec3()) > 0.0
    } else {
        (eye - block.as_vec3()).dot(face.as_vec3()) > 0.0
    };
    towards_eye && !solid(block + face)
}

/// The edges of the faces of `block` that the player at `eye` can see, by
/// block corners. An edge shared by two seen faces appears once.
pub fn border_edges(block: IVec3, eye: Vec3, solid: impl Fn(IVec3) -> bool) -> Vec<(IVec3, IVec3)> {
    let mut edges: Vec<(IVec3, IVec3)> = Vec::new();
    for face in FACES {
        if !face_is_visible(block, face, eye, &solid) {
            continue;
        }
        for edge in face_corners_edges(face) {
            let edge = (block + edge.0, block + edge.1);
            if !edges.contains(&edge) {
                edges.push(edge);
            }
        }
    }
    edges
}

/// The four edges of one face of the block at the origin, each as a pair of
/// corners with the smaller corner first.
fn face_corners_edges(face: IVec3) -> [(IVec3, IVec3); 4] {
    // The face's own axis, fixed at 0 or 1, and the two axes it spans.
    let axis = face.abs();
    let level = if face.max_element() > 0 {
        axis
    } else {
        IVec3::ZERO
    };
    let (u, v) = if axis == IVec3::X {
        (IVec3::Y, IVec3::Z)
    } else if axis == IVec3::Y {
        (IVec3::X, IVec3::Z)
    } else {
        (IVec3::X, IVec3::Y)
    };
    [
        (level, level + u),
        (level, level + v),
        (level + u, level + u + v),
        (level + v, level + u + v),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Ground: every block at level 0 or below.
    fn ground(pos: IVec3) -> bool {
        pos.y <= 0
    }

    /// One block on its own at the origin.
    fn lone_block(pos: IVec3) -> bool {
        pos == IVec3::ZERO
    }

    /// The four edges of one face of `block`, as unordered corner pairs.
    fn face_edges(block: IVec3, face: IVec3) -> Vec<(IVec3, IVec3)> {
        let mut edges = Vec::new();
        for a in 0..2 {
            for b in 0..2 {
                for c in 0..2 {
                    let corner = IVec3::new(a, b, c);
                    for step in [IVec3::X, IVec3::Y, IVec3::Z] {
                        let other = corner + step;
                        if other.max_element() > 1 {
                            continue;
                        }
                        let on_face = |p: IVec3| {
                            let along = p.dot(face.abs());
                            if face.max_element() > 0 {
                                along == 1
                            } else {
                                along == 0
                            }
                        };
                        if on_face(corner) && on_face(other) {
                            edges.push(sorted(block + corner, block + other));
                        }
                    }
                }
            }
        }
        edges
    }

    fn sorted(a: IVec3, b: IVec3) -> (IVec3, IVec3) {
        if a.to_array() <= b.to_array() {
            (a, b)
        } else {
            (b, a)
        }
    }

    fn edge_set(edges: Vec<(IVec3, IVec3)>) -> Vec<(IVec3, IVec3)> {
        let mut edges: Vec<_> = edges.into_iter().map(|(a, b)| sorted(a, b)).collect();
        edges.sort_by_key(|(a, b)| (a.to_array(), b.to_array()));
        edges
    }

    #[test]
    fn looking_down_points_at_the_ground_below() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        assert_eq!(
            pointed_block(eye, Vec3::NEG_Y, BLOCK_REACH, ground),
            Some(IVec3::ZERO)
        );
    }

    #[test]
    fn the_nearest_block_on_the_line_is_pointed_at() {
        let eye = Vec3::new(0.5, 0.5, 4.0);
        let wall = |pos: IVec3| pos.z <= 1;
        assert_eq!(
            pointed_block(eye, Vec3::NEG_Z, BLOCK_REACH, wall),
            Some(IVec3::new(0, 0, 1)),
            "the first block entered, not one behind it"
        );
    }

    #[test]
    fn a_block_just_within_reach_is_pointed_at() {
        // The block's face is 4.4 blocks from the eye; the reach for blocks
        // is 4.5 (game-mechanics/PLAYER.md).
        let eye = Vec3::new(0.5, 0.5, 4.4);
        assert_eq!(
            pointed_block(eye, Vec3::NEG_Z, BLOCK_REACH, lone_block),
            Some(IVec3::ZERO)
        );
    }

    #[test]
    fn a_block_beyond_reach_is_not_pointed_at() {
        // The block's face is 4.6 blocks from the eye, beyond the reach of 4.5.
        let eye = Vec3::new(0.5, 0.5, 5.6);
        assert_eq!(
            pointed_block(eye, Vec3::NEG_Z, BLOCK_REACH, lone_block),
            None
        );
    }

    #[test]
    fn looking_away_from_every_block_points_at_nothing() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        assert_eq!(pointed_block(eye, Vec3::Y, BLOCK_REACH, ground), None);
    }

    #[test]
    fn no_border_is_drawn_when_no_block_is_in_reach() {
        let eye = Vec3::new(0.5, 0.5, 5.6);
        assert!(highlight_edges(eye, Vec3::NEG_Z, lone_block).is_empty());
        assert!(highlight_edges(eye, Vec3::Y, ground).is_empty());
    }

    #[test]
    fn a_border_is_drawn_around_the_block_in_reach() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        let edges = highlight_edges(eye, Vec3::NEG_Y, ground);
        assert_eq!(edges.len(), 4, "the four edges of the top face");
        for (start, end) in edges {
            for point in [start, end] {
                assert!(
                    (point.y - 1.0).abs() < 0.01,
                    "the border lies on the top face of the ground block, got {point}"
                );
                assert!(
                    point.x.abs() < 0.01 || (point.x - 1.0).abs() < 0.01,
                    "the border runs along the block's edges, got {point}"
                );
            }
        }
    }

    #[test]
    fn faces_turned_away_from_the_player_are_not_bordered() {
        // The eye is above, in front of and to the right of a lone block.
        let eye = Vec3::new(2.0, 2.0, 2.0);
        for (face, seen) in [
            (IVec3::X, true),
            (IVec3::Y, true),
            (IVec3::Z, true),
            (IVec3::NEG_X, false),
            (IVec3::NEG_Y, false),
            (IVec3::NEG_Z, false),
        ] {
            assert_eq!(
                face_is_visible(IVec3::ZERO, face, eye, lone_block),
                seen,
                "face {face}"
            );
        }
    }

    #[test]
    fn faces_covered_by_a_neighbour_are_not_bordered() {
        // A ground block seen from above and to the side: only its top face
        // shows, its sides are covered by the ground around it.
        let eye = Vec3::new(3.0, 2.0, 3.0);
        for face in FACES {
            assert_eq!(
                face_is_visible(IVec3::ZERO, face, eye, ground),
                face == IVec3::Y,
                "face {face}"
            );
        }
    }

    #[test]
    fn the_border_follows_the_edges_of_the_seen_faces_once_each() {
        let eye = Vec3::new(2.0, 2.0, 0.5);
        // Seen: the top face and the +X face; the eye is level with the
        // block's depth, so neither Z face is seen.
        let mut expected = face_edges(IVec3::ZERO, IVec3::Y);
        expected.extend(face_edges(IVec3::ZERO, IVec3::X));
        expected = edge_set(expected);
        expected.dedup();
        assert_eq!(
            edge_set(border_edges(IVec3::ZERO, eye, lone_block)),
            expected
        );
    }

    #[test]
    fn an_eye_far_from_the_origin_points_at_nothing_without_hanging() {
        let solid = |_: IVec3| false;
        for eye in [
            Vec3::splat(1.0e30),
            Vec3::splat(-1.0e30),
            Vec3::splat(f32::NAN),
        ] {
            assert_eq!(pointed_block(eye, Vec3::ONE, BLOCK_REACH, solid), None);
        }
        assert_eq!(
            pointed_block(Vec3::ZERO, Vec3::ZERO, BLOCK_REACH, solid),
            None
        );
    }

    #[test]
    fn the_border_is_black() {
        assert_eq!(BORDER_COLOUR, Color::BLACK);
    }

    /// A slow reference for `pointed_block`: walk the line in tiny steps and
    /// return the first solid block passed.
    fn pointed_block_by_small_steps(
        eye: Vec3,
        direction: Vec3,
        reach: f32,
        solid: impl Fn(IVec3) -> bool,
    ) -> Option<IVec3> {
        let direction = direction.normalize();
        let steps = (reach / 1.0e-4) as u32;
        (0..=steps)
            .map(|step| {
                (eye + direction * (step as f32 * 1.0e-4))
                    .floor()
                    .as_ivec3()
            })
            .find(|pos| solid(*pos))
    }

    #[test]
    fn pointing_agrees_with_walking_the_line_in_small_steps() {
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1u64 << 24) as f32
        };
        // Scattered blocks: about one place in five is solid.
        let scattered = |pos: IVec3| {
            let hash = (pos.x.wrapping_mul(73_856_093)
                ^ pos.y.wrapping_mul(19_349_663)
                ^ pos.z.wrapping_mul(83_492_791))
            .rem_euclid(5);
            hash == 0
        };
        for _ in 0..200 {
            let eye = Vec3::new(next() * 8.0 - 4.0, next() * 8.0 - 4.0, next() * 8.0 - 4.0);
            if scattered(eye.floor().as_ivec3()) {
                continue;
            }
            let direction = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5);
            if direction.length() < 0.1 {
                continue;
            }
            assert_eq!(
                pointed_block(eye, direction, BLOCK_REACH, scattered),
                pointed_block_by_small_steps(eye, direction, BLOCK_REACH, scattered),
                "eye {eye}, direction {direction}"
            );
        }
    }
}

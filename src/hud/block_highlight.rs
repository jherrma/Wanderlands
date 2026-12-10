//! The block highlight: the block the player points at gets a small black
//! border, drawn only on the faces of the block that the player can see
//! (`specification/CONTROLS.md`, Block highlight and crosshair; issue #44).
//! A creature the player points at gets the same border around its box
//! (`specification/MOBS.md`, Pointing at a creature; issue #46). No border is
//! drawn when nothing is pointed at.
//!
//! What is pointed at comes from the shared pointing result, [`PointedAt`] in
//! `src/player/pointing.rs`. The reach for blocks and the reach for hitting
//! are the ones used there (`game-mechanics/PLAYER.md`, Reach); this module
//! has no reach of its own.

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::creatures::body::{CreatureBody, CreatureBox};
use crate::faces::FACES;
use crate::player::ground::Ground;
use crate::player::movement::Body;
use crate::player::pointing::{Pointed, PointedAt};

/// The colour of the border (`specification/CONTROLS.md`: black).
pub const BORDER_COLOUR: Color = Color::BLACK;
/// How far the border sits outside the block's faces, in blocks, so the faces
/// do not cover it. Template value: the spec gives no number; this is far
/// below anything a player sees.
const BORDER_GAP: f32 = 0.002;

/// Draws the highlight in the world `G`, whose blocks hide the faces they
/// cover. The world area adds it for the world it shows.
pub struct BlockHighlightPlugin<G>(PhantomData<fn() -> G>);

impl<G> Default for BlockHighlightPlugin<G> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<G: Ground> Plugin for BlockHighlightPlugin<G> {
    fn build(&self, app: &mut App) {
        // After `Update`, where the camera is placed and the pointing result
        // is updated for this frame.
        app.add_systems(
            PostUpdate,
            draw_highlight::<G>.run_if(in_state(AppState::InGame)),
        );
    }
}

fn draw_highlight<G: Ground>(
    pointed: Res<PointedAt>,
    shown: Res<G>,
    players: Query<&Transform, With<Body>>,
    creatures: Query<&CreatureBody>,
    mut gizmos: Gizmos,
) {
    let creature_box = |creature: &Entity| {
        creatures
            .get(*creature)
            .ok()
            .map(|body| body.creature_box())
    };
    for transform in &players {
        let lines = highlight_lines(
            &pointed.0,
            transform.translation,
            |pos| shown.is_solid(pos),
            creature_box,
        );
        for (start, end) in lines {
            gizmos.line(start, end, BORDER_COLOUR);
        }
    }
}

/// The border lines to draw for what the player points at, seen from `eye`:
/// the border of the block or of the creature's box, or none when nothing is
/// pointed at. `creature_box` gives the box of a creature, or `None` for a
/// creature that is no longer there.
fn highlight_lines<T>(
    pointed: &Pointed<T>,
    eye: Vec3,
    solid: impl Fn(IVec3) -> bool,
    creature_box: impl Fn(&T) -> Option<CreatureBox>,
) -> Vec<(Vec3, Vec3)> {
    match pointed {
        Pointed::Block(block) => border_lines(*block, eye, solid),
        Pointed::Creature(creature) => creature_box(creature)
            .map(|area| creature_border_lines(area, eye))
            .unwrap_or_default(),
        Pointed::Nothing => Vec::new(),
    }
}

/// The lines of the border of `block` for a player whose eyes are at `eye`:
/// the edges of the faces of the block they can see, each just outside the
/// block.
pub fn border_lines(block: IVec3, eye: Vec3, solid: impl Fn(IVec3) -> bool) -> Vec<(Vec3, Vec3)> {
    let (min, max) = block_corners(block);
    outline(min, max, eye, |face| !solid(block + face))
}

/// The lines of the border of a creature's box for a player whose eyes are
/// at `eye`: the edges of the faces of the box they can see, each just
/// outside the box. No block covers a face of a creature's box.
pub fn creature_border_lines(area: CreatureBox, eye: Vec3) -> Vec<(Vec3, Vec3)> {
    outline(area.min, area.max, eye, |_| true)
}

/// The lowest and the highest corner of `block`.
fn block_corners(block: IVec3) -> (Vec3, Vec3) {
    let min = block.as_vec3();
    (min, min + Vec3::ONE)
}

/// The edges of the seen faces of the box from `min` to `max`, each moved
/// just outside the box.
fn outline(
    min: Vec3,
    max: Vec3,
    eye: Vec3,
    uncovered: impl Fn(IVec3) -> bool,
) -> Vec<(Vec3, Vec3)> {
    let centre = (min + max) / 2.0;
    let outside = |corner: Vec3| corner + (corner - centre).signum() * BORDER_GAP;
    seen_edges(min, max, eye, uncovered)
        .into_iter()
        .map(|(start, end)| (outside(start), outside(end)))
        .collect()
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
    let (min, max) = block_corners(block);
    face_is_seen(min, max, face, eye, |face| !solid(block + face))
}

/// Whether the player at `eye` can see the face that looks along `face` of
/// the box from `min` to `max`: the eye is on the outer side of the face,
/// and `uncovered` says nothing covers it.
fn face_is_seen(
    min: Vec3,
    max: Vec3,
    face: IVec3,
    eye: Vec3,
    uncovered: impl Fn(IVec3) -> bool,
) -> bool {
    // The face is the box's far side along its axis, or its near side.
    let plane = if face.x + face.y + face.z > 0 {
        max
    } else {
        min
    };
    let towards_eye = (eye - plane).dot(face.as_vec3()) > 0.0;
    towards_eye && uncovered(face)
}

/// The edges of the faces of `block` that the player at `eye` can see, by
/// block corners. An edge shared by two seen faces appears once.
pub fn border_edges(block: IVec3, eye: Vec3, solid: impl Fn(IVec3) -> bool) -> Vec<(IVec3, IVec3)> {
    let (min, max) = block_corners(block);
    seen_edges(min, max, eye, |face| !solid(block + face))
        .into_iter()
        .map(|(start, end)| (start.as_ivec3(), end.as_ivec3()))
        .collect()
}

/// The edges of the faces of the box from `min` to `max` that the player at
/// `eye` can see. An edge shared by two seen faces appears once.
fn seen_edges(
    min: Vec3,
    max: Vec3,
    eye: Vec3,
    uncovered: impl Fn(IVec3) -> bool,
) -> Vec<(Vec3, Vec3)> {
    let size = max - min;
    let corner = |unit: IVec3| min + unit.as_vec3() * size;
    let mut edges: Vec<(Vec3, Vec3)> = Vec::new();
    for face in FACES {
        if !face_is_seen(min, max, face, eye, &uncovered) {
            continue;
        }
        for (start, end) in face_corners_edges(face) {
            let edge = (corner(start), corner(end));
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
    use crate::modes::GameMode;
    use crate::player::pointing::{Sight, point};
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

    /// No creature is there.
    fn no_creature(_: &u32) -> Option<CreatureBox> {
        None
    }

    /// A creature's box east of `eye`, level with it, its near face
    /// `distance` blocks away.
    fn creature_east_of(eye: Vec3, distance: f32) -> CreatureBox {
        CreatureBox {
            min: eye + Vec3::new(distance, -0.5, -0.45),
            max: eye + Vec3::new(distance + 0.9, 0.4, 0.45),
        }
    }

    #[test]
    fn nothing_is_drawn_when_nothing_is_pointed_at() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        assert!(highlight_lines(&Pointed::<u32>::Nothing, eye, ground, no_creature).is_empty());
    }

    #[test]
    fn the_pointed_block_is_drawn_with_its_border() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        assert_eq!(
            highlight_lines(
                &Pointed::<u32>::Block(IVec3::ZERO),
                eye,
                ground,
                no_creature
            ),
            border_lines(IVec3::ZERO, eye, ground)
        );
        assert!(
            !border_lines(IVec3::ZERO, eye, ground).is_empty(),
            "the top face of the ground block is seen from above"
        );
    }

    #[test]
    fn the_pointed_creature_is_drawn_with_the_border_of_its_box() {
        // The same small highlight as a block (specification/CONTROLS.md).
        let eye = Vec3::new(0.5, 2.62, 0.5);
        let area = creature_east_of(eye, 2.0);
        let lines = highlight_lines(&Pointed::Creature(7_u32), eye, ground, |_| Some(area));
        assert_eq!(lines, creature_border_lines(area, eye));
        assert!(!lines.is_empty(), "the creature's west face is seen");
        let centre = (area.min + area.max) / 2.0;
        let half = (area.max - area.min) / 2.0;
        for (start, end) in lines {
            for point in [start, end] {
                assert!(
                    ((point - centre).abs() - (half + Vec3::splat(BORDER_GAP)))
                        .abs()
                        .max_element()
                        < 1.0e-4,
                    "corner {point} is BORDER_GAP outside a corner of the creature's box"
                );
            }
        }
    }

    #[test]
    fn the_creature_border_is_only_on_the_faces_the_player_sees() {
        // Level with the box and in front of its west face, within its depth:
        // only the west face is seen.
        let eye = Vec3::new(0.5, 2.62, 0.5);
        let area = creature_east_of(eye, 2.0);
        let lines = creature_border_lines(area, eye);
        assert_eq!(lines.len(), 4, "the four edges of the west face");
        for (start, end) in lines {
            for point in [start, end] {
                assert!(
                    (point.x - area.min.x).abs() < 0.01,
                    "the border lies on the west face, got {point}"
                );
            }
        }
    }

    #[test]
    fn a_creature_that_is_no_longer_there_gets_no_border() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        assert!(highlight_lines(&Pointed::Creature(7_u32), eye, ground, no_creature).is_empty());
    }

    /// The highlight for a creature `distance` blocks east of the eyes, level
    /// with them, as the pointing rule finds it in survival mode.
    fn survival_highlight_of_creature_at(distance: f32) -> Vec<(Vec3, Vec3)> {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        let area = creature_east_of(eye, distance);
        let pointed = point(
            eye,
            Vec3::X,
            GameMode::Survival,
            |_| Sight::Empty,
            [(7_u32, area)],
        );
        highlight_lines(&pointed, eye, ground, |_| Some(area))
    }

    #[test]
    fn a_creature_within_the_reach_for_hitting_is_highlighted() {
        // The reach for hitting in survival mode is 3 blocks
        // (game-mechanics/PLAYER.md, Reach).
        assert!(!survival_highlight_of_creature_at(2.5).is_empty());
    }

    #[test]
    fn in_survival_a_creature_4_blocks_away_is_not_highlighted() {
        assert!(survival_highlight_of_creature_at(4.0).is_empty());
    }

    #[test]
    fn a_border_is_drawn_around_the_pointed_block() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        let lines = border_lines(IVec3::ZERO, eye, ground);
        assert_eq!(lines.len(), 4, "the four edges of the top face");
        for (start, end) in lines {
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
    fn the_border_sits_just_outside_the_block() {
        // Each corner of the border is moved away from the block's centre by
        // BORDER_GAP on every axis, so the block's faces do not cover it.
        let block = IVec3::new(3, -2, 5);
        let eye = Vec3::new(6.0, 1.0, 8.0);
        let centre = block.as_vec3() + Vec3::splat(0.5);
        let lines = border_lines(block, eye, lone_at(block));
        assert!(!lines.is_empty(), "three faces are seen");
        for (start, end) in lines {
            for point in [start, end] {
                let from_centre = (point - centre).abs();
                assert!(
                    (from_centre - Vec3::splat(0.5 + BORDER_GAP))
                        .abs()
                        .max_element()
                        < 1.0e-4,
                    "corner {point} is BORDER_GAP outside the block on every axis"
                );
            }
        }
    }

    #[test]
    fn the_border_lines_follow_the_edges_of_the_seen_faces() {
        let eye = Vec3::new(2.0, 2.0, 0.5);
        let mut expected = face_edges(IVec3::ZERO, IVec3::Y);
        expected.extend(face_edges(IVec3::ZERO, IVec3::X));
        expected = edge_set(expected);
        expected.dedup();
        let lines: Vec<(IVec3, IVec3)> = border_lines(IVec3::ZERO, eye, lone_block)
            .into_iter()
            .map(|(a, b)| (a.round().as_ivec3(), b.round().as_ivec3()))
            .collect();
        assert_eq!(edge_set(lines), expected);
    }

    #[test]
    fn an_eye_that_is_not_a_number_gets_no_border() {
        let eye = Vec3::splat(f32::NAN);
        assert!(border_lines(IVec3::ZERO, eye, lone_block).is_empty());
    }

    /// One block on its own at `block`.
    fn lone_at(block: IVec3) -> impl Fn(IVec3) -> bool {
        move |pos| pos == block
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
    fn the_border_is_black() {
        assert_eq!(BORDER_COLOUR, Color::BLACK);
    }
}

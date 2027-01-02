//! The outline of the creature the player points at: one line close around the
//! creature as it is seen, and none through it (`specification/CONTROLS.md`,
//! Block highlight and crosshair; issue #1417).
//!
//! A creature is drawn as parts that move, each made of pieces, mostly boxes.
//! On screen a piece is as large as the hull of its corners. The outline is what
//! of the borders of all these hulls lies in no other one, so it bends in
//! between the legs and around the head. The wash lies on the drawn faces
//! themselves.

use std::collections::BTreeMap;

use bevy::math::Affine3A;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use super::block_highlight::{Edge, Face, NEAREST, View};

/// The most pieces a part is told apart into. A part of an asset pack may have
/// more; it counts as one piece, as the outline is made anew for every frame.
const MOST_PIECES: usize = 64;
/// How far outside its piece a line is asked for other pieces, in interface
/// units: where two pieces touch, there is no line between them.
const BESIDE: f32 = 0.5;

/// A piece of a part of a creature: faces that hang together.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Piece {
    triangles: Vec<[Vec3; 3]>,
}

/// The pieces `mesh` is made of; none if it is no mesh of triangles.
pub(super) fn pieces(mesh: &Mesh) -> Vec<Piece> {
    let positions = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|positions| positions.as_float3());
    let (Some(positions), PrimitiveTopology::TriangleList) = (positions, mesh.primitive_topology())
    else {
        return Vec::new();
    };
    let corners: Vec<usize> = match mesh.indices() {
        Some(indices) => indices.iter().collect(),
        None => (0..positions.len()).collect(),
    };
    // Each corner leads to another one of its piece, or to itself.
    let mut leads: Vec<usize> = (0..positions.len()).collect();
    let mut places: BTreeMap<[u32; 3], usize> = BTreeMap::new();
    for (at, place) in positions.iter().enumerate() {
        // Adding 0 makes the two zeros one.
        let place = place.map(|along| (along + 0.0).to_bits());
        leads[at] = *places.entry(place).or_insert(at);
    }
    let triangles = corners.as_chunks::<3>().0;
    for triangle in triangles {
        let first = end_of(&mut leads, triangle[0]);
        for &corner in &triangle[1..] {
            let other = end_of(&mut leads, corner);
            leads[other] = first;
        }
    }
    let mut pieces: BTreeMap<usize, Piece> = BTreeMap::new();
    for triangle in triangles {
        let piece = end_of(&mut leads, triangle[0]);
        let triangle = triangle.map(|corner| Vec3::from(positions[corner]));
        pieces.entry(piece).or_default().triangles.push(triangle);
    }
    let pieces: Vec<Piece> = pieces.into_values().collect();
    if pieces.len() <= MOST_PIECES {
        return pieces;
    }
    let triangles = pieces.into_iter().flat_map(|piece| piece.triangles);
    vec![Piece {
        triangles: triangles.collect(),
    }]
}

/// The corner that all corners of the piece of `corner` lead to.
fn end_of(leads: &mut [usize], mut corner: usize) -> usize {
    while leads[corner] != corner {
        leads[corner] = leads[leads[corner]];
        corner = leads[corner];
    }
    corner
}

/// A point of a border: where it is on screen, and in the world.
#[derive(Debug, Clone, Copy)]
struct Point {
    seen: Vec2,
    at: Vec3,
    depth: f32,
}

/// The highlight of a creature made of `pieces`, each with where it is, for a
/// player who looks as `view` says: the seen faces, which get the wash, and the
/// edges around them all.
pub(super) fn creature_outline<'a>(
    pieces: impl IntoIterator<Item = (Affine3A, &'a Piece)>,
    view: View,
) -> (Vec<Face>, Vec<Edge>) {
    let (right, up) = view.forward.any_orthonormal_pair();
    let point = |at: Vec3| {
        let way = at - view.eye;
        let depth = way.dot(view.forward);
        let seen = Vec2::new(way.dot(right), way.dot(up)) / depth;
        Point { seen, at, depth }
    };
    let mut faces = Vec::new();
    let mut hulls: Vec<Vec<Point>> = Vec::new();
    for (place, piece) in pieces {
        let mut corners = Vec::new();
        for triangle in &piece.triangles {
            let [a, b, c] = triangle.map(|corner| place.transform_point3(corner));
            if (b - a).cross(c - a).dot(view.eye - a) > 0.0 {
                faces.push([a, b, c, c]);
            }
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let (near, far) = (point(from), point(to));
                if near.depth > NEAREST {
                    corners.push(near);
                }
                // What lies behind the eye is cut off.
                if (near.depth > NEAREST) != (far.depth > NEAREST) {
                    let share = (NEAREST - near.depth) / (far.depth - near.depth);
                    corners.push(point(from.lerp(to, share)));
                }
            }
        }
        corners.retain(|corner| corner.seen.is_finite());
        hulls.extend(hull(corners));
    }
    let mut edges = Vec::new();
    for (own, border) in hulls.iter().enumerate() {
        let middle = border.iter().map(|point| point.seen).sum::<Vec2>() / border.len() as f32;
        let inside = view.eye + view.forward + right * middle.x + up * middle.y;
        for (index, &start) in border.iter().enumerate() {
            let end = border[(index + 1) % border.len()];
            let way = end.seen - start.seen;
            // The border runs against the clock, so outside is to its right.
            let out = Vec2::new(way.y, -way.x).normalize_or_zero() * BESIDE * view.unit;
            let others = hulls.iter().enumerate().filter(|(other, _)| *other != own);
            let mut covered: Vec<(f32, f32)> = others
                .filter_map(|(_, other)| covers(other, start.seen + out, way))
                .collect();
            covered.sort_by(|a, b| a.0.total_cmp(&b.0));
            covered.push((1.0, 1.0));
            let mut open = 0.0;
            for (from, to) in covered {
                if (from - open) * way.length() > BESIDE * view.unit {
                    edges.push(Edge {
                        start: between(start, end, open),
                        end: between(start, end, from),
                        inside: Some(inside),
                    });
                }
                open = to.max(open);
            }
        }
    }
    (faces, edges)
}

/// The point of the line from `start` to `end` that is seen `share` of the way
/// between them.
fn between(start: Point, end: Point, share: f32) -> Vec3 {
    // What is farther away looks shorter.
    let near = share * start.depth;
    start
        .at
        .lerp(end.at, near / (near + (1.0 - share) * end.depth))
}

/// The smallest hull around `points` as they are seen, its corners against the
/// clock; `None` if they all lie on one line.
fn hull(mut points: Vec<Point>) -> Option<Vec<Point>> {
    points.sort_by(|a, b| (a.seen.x.total_cmp(&b.seen.x)).then(a.seen.y.total_cmp(&b.seen.y)));
    points.dedup_by(|a, b| a.seen == b.seen);
    let half = |points: &mut dyn Iterator<Item = &Point>| {
        let mut half: Vec<Point> = Vec::new();
        for &point in points {
            while let [.., before, last] = half[..]
                && (last.seen - before.seen).perp_dot(point.seen - last.seen) <= 0.0
            {
                half.pop();
            }
            half.push(point);
        }
        // The other half starts with it.
        half.pop();
        half
    };
    let mut border = half(&mut points.iter());
    border.extend(half(&mut points.iter().rev()));
    (border.len() > 2).then_some(border)
}

/// From where to where the line from `start` along `way` lies in the hull
/// `border`, as shares of `way`; `None` where it does not.
fn covers(border: &[Point], start: Vec2, way: Vec2) -> Option<(f32, f32)> {
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for (index, corner) in border.iter().enumerate() {
        let side = border[(index + 1) % border.len()].seen - corner.seen;
        let (within, more) = (side.perp_dot(start - corner.seen), side.perp_dot(way));
        if more > 0.0 {
            from = from.max(-within / more);
        } else if more < 0.0 {
            to = to.min(-within / more);
        } else if within < 0.0 {
            return None;
        }
    }
    (from < to).then_some((from, to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::creatures::kinds;

    /// The triangles of the model `name`, as pieces with their places.
    fn model(name: &str) -> Vec<(Affine3A, Piece)> {
        let Some(model) = AssetLookup::default().model(name) else {
            unreachable!("{name}");
        };
        let mut places: Vec<Affine3A> = Vec::new();
        let mut found = Vec::new();
        for part in &model.parts {
            let on = part
                .parent
                .map_or(Affine3A::IDENTITY, |parent| places[parent]);
            let place = on * part.place.compute_affine();
            places.push(place);
            for (mesh, _) in &part.faces {
                found.extend(pieces(mesh).into_iter().map(|piece| (place, piece)));
            }
        }
        found
    }

    /// Whether the line from `eye` along `way` meets one of `triangles`.
    fn meets(triangles: &[[Vec3; 3]], eye: Vec3, way: Vec3) -> bool {
        triangles.iter().any(|[a, b, c]| {
            let sides =
                [(a, b), (b, c), (c, a)].map(|(from, to)| way.dot((*from - eye).cross(*to - eye)));
            sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
        })
    }

    // specification/CONTROLS.md, Block highlight and crosshair: the highlight lies
    // close around the creature as it is seen, never as a box around it with empty
    // room inside. So everywhere along the outline the creature is just inside it and
    // is not just outside it, and no line runs through the creature.
    #[test]
    fn the_outline_of_every_creature_lies_close_around_it_as_it_is_seen() {
        /// How near, in blocks: far less than the width of a line.
        const CLOSE: f32 = 0.001;
        for kind in kinds::all() {
            let pieces = model(kind.grown.model);
            let triangles: Vec<[Vec3; 3]> = pieces
                .iter()
                .flat_map(|(place, piece)| {
                    let at = |corner| place.transform_point3(corner);
                    piece.triangles.iter().map(move |it| it.map(at))
                })
                .collect();
            let middle = Vec3::Y * kind.grown.hit.height / 2.0;
            for from in [Vec3::new(1.7, 0.9, 1.9), Vec3::new(0.3, 0.4, -2.6)] {
                let eye = middle + from;
                let forward = -from.normalize();
                let view = View {
                    eye,
                    forward,
                    unit: 0.002,
                };
                let all = pieces.iter().map(|(place, piece)| (*place, piece));
                let (faces, edges) = creature_outline(all, view);
                assert!(!faces.is_empty() && edges.len() > 3, "{}", kind.id);
                for edge in edges {
                    let at = edge.start.midpoint(edge.end);
                    let along = (edge.end - edge.start).normalize_or_zero();
                    let out = along.cross(at - eye).normalize_or_zero();
                    // Which of the two sides is the outer one is not known here.
                    let meets = |away: f32| meets(&triangles, eye, at + out * away - eye);
                    let on = |side: f32| meets(side * CLOSE);
                    let open = |side: f32| (1..=10).any(|far| !meets(side * CLOSE * far as f32));
                    assert!(
                        (on(-1.0) && open(1.0)) || (on(1.0) && open(-1.0)),
                        "{} from {from}: {at} is no border of it",
                        kind.id
                    );
                }
            }
        }
    }

    #[test]
    fn boxes_that_touch_get_one_outline() {
        let cube = |x: f32| {
            let mesh = Mesh::from(Cuboid::from_length(1.0));
            (Affine3A::from_translation(Vec3::X * x), pieces(&mesh))
        };
        let boxes = [cube(0.0), cube(1.0)];
        let view = View {
            eye: Vec3::new(0.5, 0.0, 5.0),
            forward: Vec3::NEG_Z,
            unit: 0.002,
        };
        let all = (boxes.iter()).flat_map(|(place, pieces)| pieces.iter().map(|it| (*place, it)));
        let (_, edges) = creature_outline(all, view);
        for Edge { start, end, .. } in edges {
            let between_them = (start.x - 0.5).abs() < 0.01 && (end.x - 0.5).abs() < 0.01;
            assert!(!between_them, "a line from {start} to {end}");
        }
    }

    #[test]
    fn a_creature_behind_the_eye_or_beside_it_gets_no_wrong_outline() {
        let mesh = Mesh::from(Cuboid::from_length(1.0));
        let pieces = pieces(&mesh);
        for (at, drawn) in [(Vec3::Z * 3.0, false), (Vec3::ZERO, true)] {
            let view = View {
                eye: at + Vec3::new(0.6, 0.0, 0.0) * f32::from(u8::from(drawn)),
                forward: Vec3::new(-0.6, 0.0, -0.8) * if drawn { 1.0 } else { -1.0 },
                unit: 0.002,
            };
            let all = pieces.iter().map(|piece| (Affine3A::IDENTITY, piece));
            let (_, edges) = creature_outline(all, view);
            assert_eq!(!edges.is_empty(), drawn, "from {at}");
            let ends = edges.iter().flat_map(|edge| [edge.start, edge.end]);
            for end in ends {
                assert!(end.is_finite() && (end - view.eye).dot(view.forward) >= NEAREST * 0.99);
            }
        }
    }
}

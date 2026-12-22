//! The shapes the block highlight follows where a block is not a full cube
//! (`specification/CONTROLS.md`, Block highlight and crosshair; issue #937):
//! boxes, and the two crossed pictures of a plant.
//!
//! The blades of a plant are the parts of its picture that are not clear, on
//! the two faces that cross in its square ([`crossed_faces`]). The picture
//! comes from the asset lookup, so the highlight fits the plants of an asset
//! pack too. The outline goes around both faces together, as the player sees
//! them: where one face's blades lie before or behind the other's, no line
//! runs through them.
//!
//! [`crossed_faces`]: crate::render::crossed_faces

use bevy::prelude::*;

use crate::faces::FACES;

use super::block_highlight::{Edge, Face, face_corners};

/// How opaque a pixel of a plant's picture must be to be drawn, as the
/// plant's material has it.
const DRAWN_ALPHA: f32 = 0.5;
/// The most cells along a side of the picture that the outline follows. A
/// finer picture, as an asset pack may have, is followed this finely: the
/// outline is made anew for every frame.
const MOST_CELLS: u32 = 64;
/// How far to both sides of a line the other face is asked for blades, as a
/// share of its width: a line on the border of two of its cells lies within
/// its blades only when both cells are drawn.
const BESIDE: f32 = 0.001;

/// How far in front of a face the square is looked up that may cover it, in
/// blocks: less than any gap between a shape and the edge of its square.
const IN_FRONT: f32 = 0.001;

/// Which cells of a plant's picture show the plant.
pub(super) struct Blades {
    /// How many cells the picture has across and down.
    size: IVec2,
    /// Whether each cell is drawn, row by row from the top left.
    drawn: Vec<bool>,
}

impl Blades {
    /// The blades of `picture`. A pixel whose colour cannot be read counts
    /// as drawn.
    pub(super) fn of(picture: &Image) -> Self {
        let pixels = picture.size();
        let size = pixels.min(UVec2::splat(MOST_CELLS));
        let drawn = (0..size.y)
            .flat_map(|row| (0..size.x).map(move |column| UVec2::new(column, row)))
            .map(|cell| {
                // The pixel in the middle of the cell.
                let pixel = (cell * 2 + 1) * pixels / (size * 2);
                picture
                    .get_color_at(pixel.x, pixel.y)
                    .map_or(true, |colour| colour.alpha() >= DRAWN_ALPHA)
            })
            .collect();
        Self {
            size: size.as_ivec2(),
            drawn,
        }
    }

    /// A picture that shows the plant everywhere.
    pub(super) fn whole() -> Self {
        Self {
            size: IVec2::ONE,
            drawn: vec![true],
        }
    }

    fn drawn(&self, column: i32, row: i32) -> bool {
        (0..self.size.x).contains(&column)
            && (0..self.size.y).contains(&row)
            && self.drawn[(row * self.size.x + column) as usize]
    }

    /// Whether the picture shows the plant at `at`, from (0, 0) at its upper
    /// left to (1, 1) at its lower right.
    fn drawn_at(&self, at: Vec2) -> bool {
        let cell = (at * self.size.as_vec2()).floor().as_ivec2();
        self.drawn(cell.x, cell.y)
    }
}

/// The highlight of the plant that shows `blades` on both of its crossed
/// `faces`, for a player whose eyes are at `eye`: the pieces of its faces
/// that get the wash, and the edges around it.
pub(super) fn blades_outline(
    faces: [Face; 2],
    blades: &Blades,
    eye: Vec3,
) -> (Vec<Face>, Vec<Edge>) {
    let (mut washed, mut edges) = (Vec::new(), Vec::new());
    let size = blades.size;
    let cells = size.as_vec2();
    for (face, other) in [(faces[0], faces[1]), (faces[1], faces[0])] {
        let place = |column: f32, row: f32| on_face(face, Vec2::new(column, row) / cells);
        let seen = |start: Vec3, end: Vec3| !behind_or_before(other, blades, eye, start, end);
        for row in 0..size.y {
            let top = row as f32;
            for (from, to, _) in runs(size.x, |column| blades.drawn(column, row).then_some(())) {
                washed.push(
                    [(from, top), (to, top), (to, top + 1.0), (from, top + 1.0)]
                        .map(|(column, row)| place(column, row)),
                );
            }
        }
        for row in 0..=size.y {
            let line = row as f32;
            let side = |column: i32| {
                let at = column as f32;
                border(blades.drawn(column, row - 1), blades.drawn(column, row))
                    .filter(|_| seen(place(at, line), place(at + 1.0, line)))
            };
            edges.extend(runs(size.x, side).into_iter().map(|(from, to, side)| Edge {
                start: place(from, line),
                end: place(to, line),
                inside: Some(place((from + to) / 2.0, line + side)),
            }));
        }
        for column in 0..=size.x {
            let line = column as f32;
            let side = |row: i32| {
                let at = row as f32;
                border(blades.drawn(column - 1, row), blades.drawn(column, row))
                    .filter(|_| seen(place(line, at), place(line, at + 1.0)))
            };
            edges.extend(runs(size.y, side).into_iter().map(|(from, to, side)| Edge {
                start: place(line, from),
                end: place(line, to),
                inside: Some(place(line + side, (from + to) / 2.0)),
            }));
        }
    }
    (washed, edges)
}

/// The way from the line between two cells to the middle of the drawn one,
/// in cells; `None` when the line is no border of the blades.
fn border(before: bool, after: bool) -> Option<f32> {
    match (before, after) {
        (true, false) => Some(-0.5),
        (false, true) => Some(0.5),
        _ => None,
    }
}

/// The runs of neighbouring cells, out of `count`, to which `value` gives
/// the same value: where each starts and ends, and the value. Cells with no
/// value are in no run.
fn runs<T: PartialEq>(count: i32, value: impl Fn(i32) -> Option<T>) -> Vec<(f32, f32, T)> {
    let mut runs: Vec<(f32, f32, T)> = Vec::new();
    for cell in 0..count {
        let Some(value) = value(cell) else {
            continue;
        };
        let start = cell as f32;
        match runs.last_mut() {
            Some((_, end, last)) if *end == start && *last == value => *end = start + 1.0,
            _ => runs.push((start, start + 1.0, value)),
        }
    }
    runs
}

/// The point of `face` that shows its picture at `at`, from (0, 0) at the
/// picture's upper left to (1, 1) at its lower right.
fn on_face(face: Face, at: Vec2) -> Vec3 {
    let [_, upper_right, upper_left, lower_left] = face;
    upper_left + (upper_right - upper_left) * at.x + (lower_left - upper_left) * at.y
}

/// Whether the middle of the line from `start` to `end`, seen from `eye`,
/// lies before or behind the `blades` on `face`.
fn behind_or_before(face: Face, blades: &Blades, eye: Vec3, start: Vec3, end: Vec3) -> bool {
    let [_, upper_right, upper_left, lower_left] = face;
    let (across, down) = (upper_right - upper_left, lower_left - upper_left);
    let normal = across.cross(down);
    let way = start.midpoint(end) - eye;
    // How far along the way, of which the line is 1, the face is met.
    let met = (upper_left - eye).dot(normal) / way.dot(normal);
    if !met.is_finite() || met <= 0.0 {
        return false;
    }
    let point = eye + way * met - upper_left;
    let at = Vec2::new(
        point.dot(across) / across.length_squared(),
        point.dot(down) / down.length_squared(),
    );
    [-BESIDE, BESIDE]
        .into_iter()
        .all(|beside| blades.drawn_at(at + Vec2::X * beside))
}

/// The faces of the `boxes` together that a player whose eyes are at `eye` can
/// see: what is inside one of them is no face, so boxes that touch or overlap
/// are one shape. The faces are cut where any box starts or ends and where the
/// next square starts, and left out where the square in front of them is one
/// that `covers` them.
pub(super) fn boxes_faces(
    boxes: &[(Vec3, Vec3)],
    eye: Vec3,
    covers: impl Fn(IVec3) -> bool,
) -> Vec<Face> {
    let cuts = [0, 1, 2].map(|axis| {
        let mut cuts: Vec<f32> = boxes
            .iter()
            .flat_map(|(low, high)| {
                let squares = low[axis].ceil() as i32..=high[axis].floor() as i32;
                [low[axis], high[axis]]
                    .into_iter()
                    .chain(squares.map(|square| square as f32))
            })
            .collect();
        cuts.sort_by(f32::total_cmp);
        cuts.dedup();
        cuts
    });
    let corner = |at: IVec3| {
        let along = |axis: usize| {
            let cut = usize::try_from(at[axis]).ok()?;
            cuts[axis].get(cut).copied()
        };
        Some(Vec3::new(along(0)?, along(1)?, along(2)?))
    };
    // Whether the cell between the cuts `cell` and the next ones is filled.
    let filled = |cell: IVec3| {
        corner(cell)
            .zip(corner(cell + IVec3::ONE))
            .is_some_and(|(from, to)| {
                let middle = from.midpoint(to);
                boxes
                    .iter()
                    .any(|(low, high)| middle.cmpgt(*low).all() && middle.cmplt(*high).all())
            })
    };
    let [wide, high, deep] = [0, 1, 2].map(|axis| cuts[axis].len() as i32);
    let mut faces = Vec::new();
    for x in 0..wide {
        for y in 0..high {
            for z in 0..deep {
                let cell = IVec3::new(x, y, z);
                if !filled(cell) {
                    continue;
                }
                for out in FACES {
                    let [Some(a), Some(b), Some(c), Some(d)] =
                        face_corners(out).map(|at| corner(cell + at))
                    else {
                        continue;
                    };
                    let seen = !filled(cell + out) && (eye - a).dot(out.as_vec3()) > 0.0;
                    let in_front = a.midpoint(c) + out.as_vec3() * IN_FRONT;
                    if seen && !covers(in_front.floor().as_ivec3()) {
                        faces.push([a, b, c, d]);
                    }
                }
            }
        }
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::crossed_faces::plant_faces;

    #[test]
    fn a_plant_is_outlined_around_its_blades_only() {
        // specification/CONTROLS.md, Block highlight and crosshair: the
        // outline goes around the shape of the plant, not around its square.
        // One blade, a quarter of the picture wide and half of it high.
        let blades = Blades {
            size: IVec2::new(4, 4),
            drawn: (0..16).map(|cell| cell % 4 == 0 && cell >= 8).collect(),
        };
        let faces = plant_faces(IVec3::ZERO);
        let eye = Vec3::new(0.4, 1.6, 3.0);
        let (washed, edges) = blades_outline(faces, &blades, eye);
        assert!(!washed.is_empty(), "the blade gets the wash");
        let ends = edges.iter().flat_map(|edge| [edge.start, edge.end]);
        let points: Vec<Vec3> = ends.chain(washed.into_iter().flatten()).collect();
        for foot in faces.map(|face| face[3]) {
            assert!(
                points.iter().any(|point| point.distance(foot) < 1.0e-4),
                "the blade on each face is outlined from its foot at {foot}"
            );
        }
        for point in points {
            let from_foot = faces.map(|face| (point - face[3]).with_y(0.0).length());
            let quarter = (faces[0][0] - faces[0][3]).length() / 4.0;
            assert!(
                point.y <= 0.5 + 1.0e-4
                    && from_foot.into_iter().any(|away| away <= quarter + 1.0e-4),
                "the outline stays at the blade, got {point}"
            );
        }
    }

    #[test]
    fn no_line_runs_through_the_blades_of_a_plants_other_face() {
        // specification/CONTROLS.md: the outline goes around the shape. Seen
        // from the south, the northern sides of both faces lie behind the
        // other face; only the southern sides are the plant's border.
        let faces = plant_faces(IVec3::ZERO);
        let middle = (faces[0][0] + faces[0][3]) / 2.0;
        let eye = middle + Vec3::new(0.0, 0.5, 3.0);
        let (_, edges) = blades_outline(faces, &Blades::whole(), eye);
        let upright: Vec<&Edge> = edges
            .iter()
            .filter(|edge| (edge.start - edge.end).with_y(0.0).length() < 1.0e-4)
            .collect();
        assert_eq!(upright.len(), 2, "the left and the right border");
        for edge in upright {
            assert!(edge.start.z > middle.z, "{edge:?} is the near side");
        }
    }

    #[test]
    fn boxes_that_touch_are_one_shape_with_no_seam() {
        // specification/CONTROLS.md: a block that does not fill its square is
        // outlined by its own shape, those added later too: here a step made
        // of a lower half and a half as deep on top of it.
        let boxes = [
            (Vec3::ZERO, Vec3::new(1.0, 0.5, 1.0)),
            (Vec3::new(0.0, 0.5, 0.0), Vec3::new(1.0, 1.0, 0.5)),
        ];
        let eye = Vec3::new(3.0, 2.0, 3.0);
        let faces = boxes_faces(&boxes, eye, |_| false);
        let lines = super::super::block_highlight::edges(&faces);
        let has = |a: Vec3, b: Vec3| {
            let middle = a.midpoint(b);
            lines.iter().any(|edge| {
                let (from, to) = (edge.start.min(edge.end), edge.start.max(edge.end));
                middle.cmpge(from).all() && middle.cmple(to).all()
            })
        };
        let at = Vec3::new;
        assert!(has(at(0.0, 1.0, 0.5), at(1.0, 1.0, 0.5)), "the upper edge");
        assert!(has(at(0.0, 0.5, 1.0), at(1.0, 0.5, 1.0)), "the lower edge");
        assert!(has(at(0.0, 0.5, 0.5), at(1.0, 0.5, 0.5)), "the inner edge");
        assert!(
            !has(at(1.0, 0.5, 0.0), at(1.0, 0.5, 0.5)),
            "no line where the boxes meet on the flat side"
        );
        let covered = boxes_faces(&boxes, eye, |square| square == IVec3::X);
        assert!(
            covered
                .iter()
                .all(|face| face.iter().any(|corner| corner.x < 1.0)),
            "a full block beside it hides the side it touches"
        );
    }
}

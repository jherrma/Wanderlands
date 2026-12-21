//! How bright the faces of blocks are drawn in play
//! (`specification/WORLD.md`, Shading of blocks; `game-mechanics/LIGHT.md`,
//! Face shading): each face by the direction it faces, and, with the corner
//! shading setting on, darker towards corners where blocks crowd around it.
//!
//! The brightness is given to each corner of a face as its colour, which
//! the material multiplies with the face's texture and light.
//!
//! In play the tops of grass blocks also vary from block to block
//! (issue #574): each shows its texture turned or mirrored in one of eight
//! ways and a slightly different shade of green, both chosen from the
//! block's place alone, so a meadow shows no repeating grid.

use bevy::prelude::*;

/// How the faces of a drawn world are shaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shading {
    /// Each face has the brightness of the direction it faces.
    pub faces: bool,
    /// The corners of faces are darker where blocks crowd around them.
    pub corners: bool,
    /// Crowns of leaves are drawn as solid faces: leaves hide the leaves
    /// beside them, and their texture shows no gaps. Far from the player a
    /// gap is smaller than a pixel (issue #721).
    pub solid_leaves: bool,
}

impl Shading {
    /// No shading: every face is drawn as its texture and light show it.
    pub const NONE: Self = Self {
        faces: false,
        corners: false,
        solid_leaves: false,
    };

    /// The shading of play: faces by direction, and the corners as the
    /// player's corner shading setting says.
    pub fn in_play(corners: bool) -> Self {
        Self {
            faces: true,
            corners,
            solid_leaves: false,
        }
    }

    /// This shading, with crowns of leaves drawn solid or not.
    pub fn with_solid_leaves(self, solid_leaves: bool) -> Self {
        Self {
            solid_leaves,
            ..self
        }
    }
}

/// The brightness of the top of a block (`game-mechanics/LIGHT.md`, Face
/// shading).
const TOP: f32 = 1.0;
/// The brightness of the faces towards north and south (negative and
/// positive z).
const NORTH_SOUTH: f32 = 0.8;
/// The brightness of the faces towards east and west (positive and
/// negative x).
const EAST_WEST: f32 = 0.6;
/// The brightness of the bottom of a block.
const BOTTOM: f32 = 0.5;

/// The brightness of a face whose outward direction is `normal`.
pub fn face_brightness(normal: IVec3) -> f32 {
    match (normal.x, normal.y, normal.z) {
        (_, 1, _) => TOP,
        (_, -1, _) => BOTTOM,
        (0, _, _) => NORTH_SOUTH,
        _ => EAST_WEST,
    }
}

/// How bright a face corner is for the blocks around it, from the darkest,
/// 0, to the open corner, [`OPEN_CORNER`]: the corner where both blocks
/// beside it in front of the face are there is the darkest, whatever lies
/// diagonally; otherwise each of the three blocks around it darkens it by
/// one step.
pub fn corner_level(side_a: bool, side_b: bool, diagonal: bool) -> u8 {
    if side_a && side_b {
        return 0;
    }
    OPEN_CORNER - u8::from(side_a) - u8::from(side_b) - u8::from(diagonal)
}

/// The level of a corner with no block around it.
pub const OPEN_CORNER: u8 = 3;

/// The brightness of a corner at each level, darkest first
/// (`game-mechanics/LIGHT.md`, Face shading). An open corner keeps the
/// face's brightness.
const CORNER_BRIGHTNESS: [f32; 4] = [0.5, 0.65, 0.8, 1.0];

/// The brightness of a corner of `level` (see [`corner_level`]).
pub fn corner_brightness(level: u8) -> f32 {
    CORNER_BRIGHTNESS[usize::from(level.min(OPEN_CORNER))]
}

/// The order in which the two triangles of a face with corners 0 to 3
/// (counter-clockwise seen from outside) are drawn, each a list of corner
/// numbers. A face whose corners have the brightness `levels` is cut along
/// the diagonal whose two corners are brighter together, so that one dark
/// corner darkens only its own corner of the face and not a band across
/// it. When both diagonals are equal it is cut from corner 0 to 2.
pub fn quad_order(levels: [u8; 4]) -> [u32; 6] {
    let [a, b, c, d] = levels.map(u32::from);
    if b + d > a + c {
        [1, 2, 3, 1, 3, 0]
    } else {
        [0, 1, 2, 0, 2, 3]
    }
}

/// A number mixed from a block's place, the same for the same place on
/// every target: integer arithmetic only, no generator and no clock.
pub fn place_hash(pos: IVec3) -> u32 {
    let mut h = (pos.x as u32).wrapping_mul(0x8DA6_B343)
        ^ (pos.y as u32).wrapping_mul(0xD816_3841)
        ^ (pos.z as u32).wrapping_mul(0xCB1A_B31F);
    // Mix the bits (a common integer finaliser), so that neighbouring
    // places give unrelated numbers.
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    h
}

/// The number of ways a grass top can be turned: four quarter turns, each
/// as it is or mirrored (`game-mechanics/LIGHT.md`, Face shading).
pub const GRASS_TURNS: u8 = 8;

/// Which of the [`GRASS_TURNS`] ways the grass top at `pos` is turned.
pub fn grass_turn(pos: IVec3) -> u8 {
    (place_hash(pos) % u32::from(GRASS_TURNS)) as u8
}

/// The texture coordinates `uvs` of a face's four corners, turned `turn`
/// quarter turns, and mirrored left to right when `turn` is 4 or more.
pub fn turned_uvs(uvs: [[f32; 2]; 4], turn: u8) -> [[f32; 2]; 4] {
    let quarter = usize::from(turn % 4);
    let turned: [[f32; 2]; 4] = std::array::from_fn(|corner| uvs[(corner + quarter) % 4]);
    if turn % GRASS_TURNS >= 4 {
        turned.map(|[u, v]| [1.0 - u, v])
    } else {
        turned
    }
}

/// How much darker the darkest grass top is than the brightest, as a share
/// of its brightness (`game-mechanics/LIGHT.md`, Face shading).
const GRASS_SHADE: f32 = 0.1;

/// The colour the grass top at `pos` is multiplied with: a little darker,
/// and so a little deeper green, by an amount chosen from its place. Red
/// and blue drop by up to [`GRASS_SHADE`], green by half as much.
pub fn grass_tint(pos: IVec3) -> [f32; 3] {
    let share = ((place_hash(pos) >> 8) & 0xFF) as f32 / 255.0;
    let darker = GRASS_SHADE * share;
    [1.0 - darker, 1.0 - darker / 2.0, 1.0 - darker]
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];

    /// The texture coordinates of an unturned face.
    const UVS: [[f32; 2]; 4] = [[1., 1.], [1., 0.], [0., 0.], [0., 1.]];

    #[test]
    fn a_turned_grass_top_still_shows_the_whole_texture() {
        let corners = |uvs: [[f32; 2]; 4]| {
            let mut all: Vec<(u32, u32)> = uvs
                .iter()
                .map(|[u, v]| (u.to_bits(), v.to_bits()))
                .collect();
            all.sort_unstable();
            all
        };
        for turn in 0..GRASS_TURNS {
            assert_eq!(corners(turned_uvs(UVS, turn)), corners(UVS), "turn {turn}");
        }
        assert_eq!(
            turned_uvs(UVS, 0),
            UVS,
            "the first way is the texture as it is"
        );
    }

    #[test]
    fn the_top_is_the_brightest_face_and_the_bottom_the_darkest() {
        // game-mechanics/LIGHT.md, Face shading.
        for side in SIDES {
            assert!(face_brightness(IVec3::Y) > face_brightness(side), "{side}");
            assert!(
                face_brightness(side) > face_brightness(IVec3::NEG_Y),
                "{side}"
            );
        }
    }

    #[test]
    fn north_and_south_are_brighter_than_east_and_west() {
        // game-mechanics/LIGHT.md, Face shading: north is negative z, east
        // positive x.
        assert_eq!(face_brightness(IVec3::Z), face_brightness(IVec3::NEG_Z));
        assert_eq!(face_brightness(IVec3::X), face_brightness(IVec3::NEG_X));
        assert!(face_brightness(IVec3::Z) > face_brightness(IVec3::X));
    }

    #[test]
    fn each_block_around_a_corner_makes_it_darker() {
        let all = [false, true];
        for a in all {
            for b in all {
                for d in all {
                    let here = corner_brightness(corner_level(a, b, d));
                    for (more, what) in [
                        ((true, b, d), "side a"),
                        ((a, true, d), "side b"),
                        ((a, b, true), "diagonal"),
                    ] {
                        if more == (a, b, d) {
                            continue;
                        }
                        let darker = corner_brightness(corner_level(more.0, more.1, more.2));
                        assert!(
                            darker < here || (a && b),
                            "adding the {what} to {a} {b} {d} darkens the corner"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_dark_corner_is_kept_off_the_diagonal_that_cuts_the_face() {
        // One dark corner: the cut runs between the two corners beside it,
        // so the dark stays in its own triangle.
        for dark in 0..4 {
            let mut levels = [OPEN_CORNER; 4];
            levels[dark] = 1;
            let order = quad_order(levels);
            let in_both =
                order[..3].contains(&(dark as u32)) && order[3..].contains(&(dark as u32));
            assert!(!in_both, "corner {dark} lies on the cut: {order:?}");
        }
    }

    #[test]
    fn both_cuts_draw_every_corner_and_keep_the_face_turned_outward() {
        // Each triangle goes round counter-clockwise like the face, so the
        // face stays visible from outside.
        let corners = [
            Vec3::new(0., 0., 0.),
            Vec3::new(1., 0., 0.),
            Vec3::new(1., 1., 0.),
            Vec3::new(0., 1., 0.),
        ];
        let outward = Vec3::Z;
        for levels in [[3, 3, 3, 3], [0, 3, 3, 3], [3, 0, 3, 3]] {
            let order = quad_order(levels);
            let used: std::collections::BTreeSet<u32> = order.iter().copied().collect();
            assert_eq!(used.len(), 4, "{order:?}");
            for triangle in order.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| corners[triangle[i] as usize]);
                assert!((b - a).cross(c - a).dot(outward) > 0.0, "{order:?}");
            }
        }
    }
}

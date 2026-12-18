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
    let [x, y, z, first, second] = PLACE_MIX;
    let mut h = (pos.x as u32).wrapping_mul(x)
        ^ (pos.y as u32).wrapping_mul(y)
        ^ (pos.z as u32).wrapping_mul(z);
    // Mix the bits (a common integer finaliser), so that neighbouring
    // places give unrelated numbers.
    h ^= h >> 16;
    h = h.wrapping_mul(first);
    h ^= h >> 15;
    h = h.wrapping_mul(second);
    h ^= h >> 16;
    h
}

/// The numbers [`place_hash`] mixes a place with: one for each of x, y and
/// z, then the two of the finaliser. The lighting step of blocks mixes a
/// place with the same numbers ([`place_hash_shader`]).
const PLACE_MIX: [u32; 5] = [
    0x8DA6_B343,
    0xD816_3841,
    0xCB1A_B31F,
    0x7FEB_352D,
    0x846C_A68B,
];

/// [`place_hash`], [`grass_turn`] and [`grass_tint`] in the engine's shader
/// language, made from the same numbers, so a grass top worked out where
/// it is drawn (issue #724) varies exactly as it did when its corners
/// carried its turn and tint: functions `place_hash`, `grass_turn` and
/// `grass_tint` of a block's place.
pub fn place_hash_shader() -> String {
    let [x, y, z, first, second] = PLACE_MIX;
    format!(
        r#"
fn place_hash(pos: vec3<i32>) -> u32 {{
    var h = (bitcast<u32>(pos.x) * {x}u) ^ (bitcast<u32>(pos.y) * {y}u) ^ (bitcast<u32>(pos.z) * {z}u);
    h = h ^ (h >> 16u);
    h = h * {first}u;
    h = h ^ (h >> 15u);
    h = h * {second}u;
    h = h ^ (h >> 16u);
    return h;
}}

fn grass_turn(pos: vec3<i32>) -> u32 {{
    return place_hash(pos) % {turns}u;
}}

fn grass_tint(pos: vec3<i32>) -> vec3<f32> {{
    let share = f32((place_hash(pos) >> 8u) & 255u) / 255.0;
    let darker = {shade:?} * share;
    return vec3<f32>(1.0 - darker, 1.0 - darker / 2.0, 1.0 - darker);
}}
"#,
        turns = GRASS_TURNS,
        shade = GRASS_SHADE,
    )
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
    fn the_lighting_step_mixes_a_place_with_the_same_numbers() {
        // Issue #724: grass tops are turned and tinted where they are
        // drawn, by the same place hash as here, so a meadow keeps its look.
        let source = place_hash_shader();
        for number in PLACE_MIX {
            assert!(source.contains(&format!("{number}u")), "{number}");
        }
        assert!(source.contains(&format!("% {GRASS_TURNS}u")), "the turns");
        assert!(
            source.contains(&format!("{GRASS_SHADE:?} * share")),
            "the shade"
        );
    }

    #[test]
    fn every_way_of_turning_a_grass_top_is_different() {
        let turned: std::collections::BTreeSet<Vec<u32>> = (0..GRASS_TURNS)
            .map(|turn| {
                turned_uvs(UVS, turn)
                    .iter()
                    .flatten()
                    .map(|f| f.to_bits())
                    .collect()
            })
            .collect();
        assert_eq!(turned.len(), usize::from(GRASS_TURNS));
    }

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

    /// The places of a square meadow, `side` blocks on a side, at level 64.
    fn meadow(side: i32) -> impl Iterator<Item = IVec3> {
        (0..side).flat_map(move |x| (0..side).map(move |z| IVec3::new(x, 64, z)))
    }

    #[test]
    fn the_same_place_is_always_turned_and_shaded_the_same_way() {
        for pos in meadow(8).chain([IVec3::new(-30_000, 5, 29_999)]) {
            assert_eq!(grass_turn(pos), grass_turn(pos));
            assert_eq!(grass_tint(pos), grass_tint(pos));
        }
    }

    #[test]
    fn a_meadow_shows_every_way_of_turning_and_neighbours_rarely_match() {
        let side = 32;
        let mut seen = std::collections::BTreeSet::new();
        let (mut same, mut pairs) = (0, 0);
        for pos in meadow(side) {
            seen.insert(grass_turn(pos));
            for next in [pos + IVec3::X, pos + IVec3::Z] {
                if next.x < side && next.z < side {
                    pairs += 1;
                    same += usize::from(grass_turn(next) == grass_turn(pos));
                }
            }
        }
        assert_eq!(seen.len(), usize::from(GRASS_TURNS), "{seen:?}");
        // With eight ways chosen at random, about one neighbour in eight
        // matches; a grid or a stripe would match far more often.
        assert!(same * 4 < pairs, "{same} of {pairs} neighbours match");
    }

    #[test]
    fn the_shade_of_grass_tops_varies_only_a_little() {
        let tints: Vec<[f32; 3]> = meadow(16).map(grass_tint).collect();
        for tint in &tints {
            for channel in tint {
                assert!((0.85..=1.0).contains(channel), "{tint:?}");
            }
            assert!(
                tint[1] >= tint[0],
                "deeper green, not another colour: {tint:?}"
            );
        }
        let distinct: std::collections::BTreeSet<u32> =
            tints.iter().map(|tint| tint[0].to_bits()).collect();
        assert!(distinct.len() > tints.len() / 4, "the shades differ");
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
    fn the_top_keeps_its_full_brightness() {
        assert_eq!(face_brightness(IVec3::Y), 1.0);
    }

    #[test]
    fn an_open_corner_keeps_the_brightness_of_its_face() {
        assert_eq!(corner_brightness(corner_level(false, false, false)), 1.0);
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
    fn a_corner_between_two_side_blocks_is_the_darkest_whatever_lies_diagonally() {
        let darkest = corner_brightness(corner_level(true, true, true));
        assert_eq!(corner_brightness(corner_level(true, true, false)), darkest);
        for (a, b, d) in [(true, false, true), (false, true, true)] {
            assert!(corner_brightness(corner_level(a, b, d)) > darkest);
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

//! The example world behind the main menu: a fixed piece of terrain with
//! trees, a few loose blocks and a little water, made from a fixed seed
//! (`specification/MENUS.md`, The main menu).
//!
//! It is one continuous piece of land, wide enough that the camera of the
//! main menu never sees where it ends (`crate::render::example_view`): the
//! land reaches further from the camera than its haze lets the eye see.
//!
//! Like the rest of world making it draws its randomness only from the seed's
//! named streams and uses whole numbers only, so every player sees the same
//! example on every platform, the web build included.
//!
//! The shapes here (the hills, the pond, the trees) are the example's own and
//! not the world generation of a real world, which the game spec describes
//! separately (`specification/WORLD.md`).

use bevy::math::IVec3;

use crate::blocks::breaking::WATER_ID;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::tree_type::TreeType;

use super::seed::{SeedStream, WorldSeed};

/// The fixed seed of the example world. Placeholder value: the spec asks for
/// a fixed seed, not for a particular one.
pub const EXAMPLE_SEED: WorldSeed = WorldSeed::chosen(0x0057_414e_4445_524c);

/// The example covers columns 0 to `EXAMPLE_WIDTH - 1` in both directions.
/// Placeholder: the spec says "small"; this is 15 chunks of 16, the least
/// that keeps the land's end out of the menu camera's sight.
pub const EXAMPLE_WIDTH: i32 = 240;

/// The lowest level the example holds. The camera looks at the example from
/// above and never sees its sides, so the ground below this is never seen:
/// it is one level below the floor of the pond.
pub const EXAMPLE_BOTTOM_LEVEL: i32 = 61;
const BOTTOM_LEVEL: i32 = EXAMPLE_BOTTOM_LEVEL;
/// The lowest level of the land around the pond, and the top of the water:
/// the usual surface height, level 64 (`game-mechanics/WORLD.md`, World height).
const WATER_LEVEL: i32 = 64;
/// The land rises up to this many levels above the water.
const HILL_HEIGHT: u64 = 5;
/// Columns between two height points; the land between is blended.
const HILL_SPACING: i32 = 8;
/// Dirt layers under the top block, above the stone.
const DIRT_DEPTH: i32 = 3;
/// The pond: the squared radius of its water and of its flat shore.
const POND_RADIUS_SQ: i32 = 20;
const SHORE_RADIUS_SQ: i32 = 34;
/// The squared radius of the deeper middle of the pond.
const POND_DEEP_RADIUS_SQ: i32 = 6;
/// The pond lies within this many columns of the middle of the example,
/// where the camera looks.
const POND_FROM_MIDDLE: i32 = 8;
/// How many places are tried for trees and for loose blocks: 14 and 4 for
/// every 48 by 48 columns.
const TREE_TRIES: u32 = 14 * (EXAMPLE_WIDTH * EXAMPLE_WIDTH / (48 * 48)) as u32;
const LOOSE_BLOCK_TRIES: u32 = 4 * (EXAMPLE_WIDTH * EXAMPLE_WIDTH / (48 * 48)) as u32;
/// Trees keep at least this many columns from each other and from the edge.
const TREE_GAP: i32 = 5;
const EDGE_GAP: i32 = 3;

/// A block of the example world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExampleBlock {
    Grass,
    Dirt,
    Stone,
    Cobblestone,
    Water,
    Log(TreeType),
    Leaves(TreeType),
}

impl ExampleBlock {
    /// The block's full id (`game-mechanics/BLOCKS.md`, Ids). Logs and leaves
    /// carry their tree type as a state beside the id.
    pub fn id(self) -> &'static str {
        match self {
            ExampleBlock::Grass => GRASS_BLOCK_ID,
            ExampleBlock::Dirt => "wanderlands:dirt",
            ExampleBlock::Stone => STONE_ID,
            ExampleBlock::Cobblestone => COBBLESTONE_ID,
            ExampleBlock::Water => WATER_ID,
            ExampleBlock::Log(_) => WoodKind::Log.id(),
            ExampleBlock::Leaves(_) => leaves::ID,
        }
    }
}

/// A whole number from 0 to `below - 1`, from a stream.
fn draw(stream: &mut SeedStream, below: u64) -> u64 {
    stream.next_u64() % below.max(1)
}

/// A column inside the example, `gap` columns away from every edge.
fn draw_column(stream: &mut SeedStream, gap: i32) -> (i32, i32) {
    let span = (EXAMPLE_WIDTH - 2 * gap).max(1) as u64;
    let x = gap + draw(stream, span) as i32;
    let z = gap + draw(stream, span) as i32;
    (x, z)
}

/// The height of the top block of every column, row by row (z, then x).
struct Land {
    heights: Vec<i32>,
    pond: (i32, i32),
}

impl Land {
    fn index(x: i32, z: i32) -> Option<usize> {
        let inside = (0..EXAMPLE_WIDTH).contains(&x) && (0..EXAMPLE_WIDTH).contains(&z);
        inside.then(|| (z * EXAMPLE_WIDTH + x) as usize)
    }

    fn height(&self, x: i32, z: i32) -> Option<i32> {
        Self::index(x, z).and_then(|i| self.heights.get(i).copied())
    }

    /// The squared distance of a column from the middle of the pond.
    fn pond_distance_sq(&self, x: i32, z: i32) -> i32 {
        let (px, pz) = self.pond;
        (x - px).pow(2) + (z - pz).pow(2)
    }

    fn is_pond(&self, x: i32, z: i32) -> bool {
        self.pond_distance_sq(x, z) <= POND_RADIUS_SQ
    }
}

/// Gentle hills: random heights on a coarse grid, blended between the grid
/// points, then a pond with a flat shore pressed into them.
fn make_land(seed: WorldSeed) -> Land {
    let mut hills = seed.stream("example_hills");
    let points = EXAMPLE_WIDTH / HILL_SPACING + 1;
    let grid: Vec<i32> = (0..points * points)
        .map(|_| draw(&mut hills, HILL_HEIGHT + 1) as i32)
        .collect();
    let point = |gx: i32, gz: i32| {
        grid.get((gz.min(points - 1) * points + gx.min(points - 1)) as usize)
            .copied()
            .unwrap_or(0)
    };
    let mut pond_stream = seed.stream("example_pond");
    let pond = draw_column(&mut pond_stream, EXAMPLE_WIDTH / 2 - POND_FROM_MIDDLE);

    let mut land = Land {
        heights: Vec::with_capacity((EXAMPLE_WIDTH * EXAMPLE_WIDTH) as usize),
        pond,
    };
    for z in 0..EXAMPLE_WIDTH {
        for x in 0..EXAMPLE_WIDTH {
            let (gx, fx) = (x / HILL_SPACING, x % HILL_SPACING);
            let (gz, fz) = (z / HILL_SPACING, z % HILL_SPACING);
            let s = HILL_SPACING;
            let blended = point(gx, gz) * (s - fx) * (s - fz)
                + point(gx + 1, gz) * fx * (s - fz)
                + point(gx, gz + 1) * (s - fx) * fz
                + point(gx + 1, gz + 1) * fx * fz;
            let mut height = WATER_LEVEL + blended / (s * s);
            let distance = land.pond_distance_sq(x, z);
            if distance <= POND_DEEP_RADIUS_SQ {
                height = WATER_LEVEL - 2;
            } else if distance <= POND_RADIUS_SQ {
                height = WATER_LEVEL - 1;
            } else if distance <= SHORE_RADIUS_SQ {
                height = WATER_LEVEL;
            }
            land.heights.push(height);
        }
    }
    land
}

/// The ground of every column, and the water of the pond.
fn put_ground(land: &Land, put: &mut impl FnMut(IVec3, ExampleBlock)) {
    for z in 0..EXAMPLE_WIDTH {
        for x in 0..EXAMPLE_WIDTH {
            let Some(top) = land.height(x, z) else {
                continue;
            };
            let under_water = top < WATER_LEVEL;
            for y in BOTTOM_LEVEL..=top {
                let block = if y == top && !under_water {
                    ExampleBlock::Grass
                } else if y > top - 1 - DIRT_DEPTH {
                    ExampleBlock::Dirt
                } else {
                    ExampleBlock::Stone
                };
                put(IVec3::new(x, y, z), block);
            }
            for y in top + 1..=WATER_LEVEL {
                put(IVec3::new(x, y, z), ExampleBlock::Water);
            }
        }
    }
}

/// One tree: a trunk of logs with a crown of leaves of its tree type.
fn put_tree(
    stream: &mut SeedStream,
    land: &Land,
    foot: IVec3,
    tree: TreeType,
    put: &mut impl FnMut(IVec3, ExampleBlock),
) {
    let trunk = 4 + draw(stream, 3) as i32;
    let top = foot.y + trunk - 1;
    // The crown first: the trunk is put after it and replaces it.
    for y in top - 2..=top + 1 {
        let radius: i32 = if y < top { 2 } else { 1 };
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let corner = dx.abs() == radius && dz.abs() == radius;
                // The two wide layers lose their corners; the top layer is a cross.
                if corner && (radius == 2 || y > top) {
                    continue;
                }
                // Leaves grow in the air only: on a slope the crown never
                // takes the place of the land beside the tree, which would
                // leave a hole in it.
                let (x, z) = (foot.x + dx, foot.z + dz);
                if land.height(x, z).is_none_or(|ground| y <= ground) {
                    continue;
                }
                put(IVec3::new(x, y, z), ExampleBlock::Leaves(tree));
            }
        }
    }
    for y in foot.y..=top {
        put(IVec3::new(foot.x, y, foot.z), ExampleBlock::Log(tree));
    }
}

/// Trees on the grass, away from the pond, the edges and each other.
fn put_trees(seed: WorldSeed, land: &Land, put: &mut impl FnMut(IVec3, ExampleBlock)) {
    let mut stream = seed.stream("example_trees");
    let mut planted: Vec<(i32, i32)> = Vec::new();
    for _ in 0..TREE_TRIES {
        let (x, z) = draw_column(&mut stream, EDGE_GAP);
        let tree = TreeType::ALL
            .get(draw(&mut stream, TreeType::ALL.len() as u64) as usize)
            .copied()
            .unwrap_or(TreeType::Oak);
        let crowded = planted
            .iter()
            .any(|&(px, pz)| (px - x).abs() < TREE_GAP && (pz - z).abs() < TREE_GAP);
        if crowded || land.pond_distance_sq(x, z) <= SHORE_RADIUS_SQ {
            continue;
        }
        let Some(height) = land.height(x, z) else {
            continue;
        };
        planted.push((x, z));
        put_tree(&mut stream, land, IVec3::new(x, height + 1, z), tree, put);
    }
}

/// A few loose stones lying on the land.
fn put_loose_blocks(seed: WorldSeed, land: &Land, put: &mut impl FnMut(IVec3, ExampleBlock)) {
    let mut stream = seed.stream("example_loose_blocks");
    for _ in 0..LOOSE_BLOCK_TRIES {
        let (x, z) = draw_column(&mut stream, EDGE_GAP);
        let block = if draw(&mut stream, 2) == 0 {
            ExampleBlock::Cobblestone
        } else {
            ExampleBlock::Stone
        };
        if land.is_pond(x, z) {
            continue;
        }
        let Some(height) = land.height(x, z) else {
            continue;
        };
        put(IVec3::new(x, height + 1, z), block);
    }
}

/// Makes the example world and hands each block to `put` with its place. A
/// later block at the same place replaces an earlier one; a place never
/// handed to `put` is air. It always makes the same blocks.
pub fn example_world(mut put: impl FnMut(IVec3, ExampleBlock)) {
    let land = make_land(EXAMPLE_SEED);
    put_ground(&land, &mut put);
    put_loose_blocks(EXAMPLE_SEED, &land, &mut put);
    put_trees(EXAMPLE_SEED, &land, &mut put);
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The example world as a map of its blocks, later blocks replacing
    /// earlier ones.
    fn blocks() -> HashMap<IVec3, ExampleBlock> {
        let mut blocks = HashMap::new();
        example_world(|pos, block| {
            blocks.insert(pos, block);
        });
        blocks
    }

    fn count(
        blocks: &HashMap<IVec3, ExampleBlock>,
        wanted: impl Fn(ExampleBlock) -> bool,
    ) -> usize {
        blocks.values().filter(|block| wanted(**block)).count()
    }

    #[test]
    fn the_example_world_is_always_the_same() {
        // MENUS.md: "It is always the same". Nothing but the fixed seed goes in.
        assert_eq!(blocks(), blocks());
    }

    #[test]
    fn the_example_world_has_trees() {
        let blocks = blocks();
        assert!(
            count(&blocks, |b| matches!(b, ExampleBlock::Log(_))) > 0,
            "logs"
        );
        assert!(
            count(&blocks, |b| matches!(b, ExampleBlock::Leaves(_))) > 0,
            "leaves"
        );
    }

    #[test]
    fn the_example_world_has_a_little_water() {
        let blocks = blocks();
        let water = count(&blocks, |b| b == ExampleBlock::Water);
        assert!(water > 0, "some water");
        assert!(
            water < blocks.len() / 10,
            "only a little water: {water} of {} blocks",
            blocks.len()
        );
    }

    #[test]
    fn the_example_world_has_a_few_loose_blocks_on_the_land() {
        let blocks = blocks();
        let loose = blocks
            .iter()
            .filter(|(pos, block)| {
                matches!(block, ExampleBlock::Cobblestone | ExampleBlock::Stone)
                    && !blocks.contains_key(&(**pos + IVec3::Y))
            })
            .count();
        assert!(loose > 0, "a few blocks lie on the land");
    }

    #[test]
    fn the_example_world_is_small() {
        // MENUS.md: "a small, fixed piece of terrain".
        for pos in blocks().keys() {
            assert!(
                (0..EXAMPLE_WIDTH).contains(&pos.x) && (0..EXAMPLE_WIDTH).contains(&pos.z),
                "{pos} lies outside the example's square"
            );
            assert!(
                pos.y >= EXAMPLE_BOTTOM_LEVEL,
                "{pos} lies below the example"
            );
        }
    }

    #[test]
    fn the_land_is_continuous_with_no_gap_and_no_cliff() {
        // Every column of the square holds land, chunk borders included,
        // and next to each other two columns differ by a step at most, so
        // the terrain reads as one piece with no edge inside it. Only the
        // bank of the pond, which is pressed into the hills, may be higher.
        let blocks = blocks();
        let middle = EXAMPLE_WIDTH / 2;
        let by_the_pond = |x: i32, z: i32| {
            let reach = POND_FROM_MIDDLE + 8;
            (x - middle).abs() <= reach && (z - middle).abs() <= reach
        };
        let ground = |x: i32, z: i32| {
            (EXAMPLE_BOTTOM_LEVEL..EXAMPLE_BOTTOM_LEVEL + 32)
                .rev()
                .find(|&y| {
                    matches!(
                        blocks.get(&IVec3::new(x, y, z)),
                        Some(ExampleBlock::Grass | ExampleBlock::Dirt)
                    )
                })
        };
        for z in 0..EXAMPLE_WIDTH {
            for x in 0..EXAMPLE_WIDTH {
                let here = ground(x, z);
                assert!(here.is_some(), "column {x}, {z} holds no land");
                assert!(
                    blocks.contains_key(&IVec3::new(x, EXAMPLE_BOTTOM_LEVEL, z)),
                    "column {x}, {z} does not reach the bottom"
                );
                for (nx, nz) in [(x + 1, z), (x, z + 1)] {
                    if nx >= EXAMPLE_WIDTH || nz >= EXAMPLE_WIDTH || by_the_pond(x, z) {
                        continue;
                    }
                    let (Some(a), Some(b)) = (here, ground(nx, nz)) else {
                        continue;
                    };
                    assert!(
                        (a - b).abs() <= 1,
                        "a cliff between {x}, {z} ({a}) and {nx}, {nz} ({b})"
                    );
                }
            }
        }
    }

    #[test]
    fn the_pond_lies_in_the_middle_where_the_camera_looks() {
        let blocks = blocks();
        let middle = EXAMPLE_WIDTH / 2;
        let reach = POND_FROM_MIDDLE + 8;
        for (pos, block) in &blocks {
            if *block == ExampleBlock::Water {
                assert!(
                    (pos.x - middle).abs() <= reach && (pos.z - middle).abs() <= reach,
                    "water at {pos} is far from the middle"
                );
            }
        }
    }

    #[test]
    fn trees_stand_all_over_the_land_not_only_in_its_middle() {
        // One piece of land to the horizon: every ninth of the square has
        // trees.
        let blocks = blocks();
        let third = EXAMPLE_WIDTH / 3;
        for part_z in 0..3 {
            for part_x in 0..3 {
                let logs = blocks
                    .iter()
                    .filter(|(pos, block)| {
                        matches!(block, ExampleBlock::Log(_))
                            && pos.x / third == part_x
                            && pos.z / third == part_z
                    })
                    .count();
                assert!(logs > 0, "no tree in part {part_x}, {part_z}");
            }
        }
    }

    #[test]
    fn water_never_floats_over_air() {
        let blocks = blocks();
        for (pos, block) in &blocks {
            if *block == ExampleBlock::Water {
                assert!(
                    blocks.contains_key(&(*pos - IVec3::Y)),
                    "water at {pos} has a floor"
                );
            }
        }
    }
}

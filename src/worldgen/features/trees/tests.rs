use std::collections::{BTreeMap, HashMap};

use super::*;
use crate::blocks::kinds::sapling::{SAPLING_ID, TreeSite, grow_tree, is_replaceable_id};
use crate::worldgen::generate::{Generated, generate_blocks};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The lowest level (`game-mechanics/WORLD.md`, World height).
const LEVEL_0: i32 = 0;

fn chunk_columns(chunk: IVec2) -> Vec<IVec2> {
    (0..16)
        .flat_map(|z| (0..16).map(move |x| chunk * 16 + IVec2::new(x, z)))
        .collect()
}

/// The blocks world generation makes for the given columns, the last block
/// at each place winning.
fn generated(seed: WorldSeed, columns: &[IVec2]) -> HashMap<IVec3, Generated> {
    let mut blocks = HashMap::new();
    generate_blocks(seed, columns, LEVEL_0, |pos, block| {
        blocks.insert(pos, block);
    });
    blocks
}

/// The tree blocks among `blocks`.
fn tree_parts(blocks: &HashMap<IVec3, Generated>) -> BTreeMap<(i32, i32, i32), Generated> {
    blocks
        .iter()
        .filter(|(_, block)| block.tree.is_some())
        .map(|(pos, block)| ((pos.x, pos.y, pos.z), *block))
        .collect()
}

/// Every `step`-th cell of a square of `side` cells around the origin.
fn sample_cells(side: i32, step: i32) -> Vec<IVec2> {
    (-side / 2..side / 2)
        .step_by(step as usize)
        .flat_map(|z| {
            (-side / 2..side / 2)
                .step_by(step as usize)
                .map(move |x| IVec2::new(x, z))
        })
        .collect()
}

/// For each biome: how many cells were looked at whose spot lies in it, and
/// how many of them grew a tree, with the trees themselves.
struct Census {
    cells: BTreeMap<Biome, usize>,
    trees: BTreeMap<Biome, Vec<PlacedTree>>,
}

fn census(seed: WorldSeed, cells: &[IVec2]) -> Census {
    let terrain = Terrain::new(seed);
    let mut grove = Grove::new(seed, &terrain, cells);
    let mut census = Census {
        cells: BTreeMap::new(),
        trees: BTreeMap::new(),
    };
    for &cell in cells {
        let (_, biome) = grove.spot(cell);
        *census.cells.entry(biome).or_default() += 1;
        if let Some(tree) = grove.tree_in(cell) {
            census.trees.entry(biome).or_default().push(tree);
        }
    }
    census
}

impl Census {
    fn trees_in(&self, biome: Biome) -> &[PlacedTree] {
        self.trees.get(&biome).map_or(&[], Vec::as_slice)
    }

    fn cells_in(&self, biome: Biome) -> usize {
        self.cells.get(&biome).copied().unwrap_or(0)
    }
}

// Issue #67: each tree type has four shapes that vary in trunk height and
// crown size.
#[test]
fn each_tree_type_has_four_shapes_of_different_trunk_and_crown() {
    for tree in TreeType::ALL {
        let all = shapes(tree);
        assert_eq!(all.len(), 4, "{tree:?}");
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b, "{tree:?}: two shapes are the same");
            }
        }
        let trunks: std::collections::BTreeSet<i32> = all.iter().map(|s| s.trunk).collect();
        let crowns: std::collections::BTreeSet<i32> = all.iter().map(|s| s.crown).collect();
        assert!(trunks.len() > 1, "{tree:?}: trunk heights vary");
        assert!(crowns.len() > 1, "{tree:?}: crown sizes vary");
        for shape in all {
            let blocks = tree_blocks(tree, shape);
            let logs = blocks.iter().filter(|(_, p)| *p == Part::Log).count();
            assert_eq!(
                logs as i32,
                shape.trunk * trunk_columns(shape).len() as i32,
                "{tree:?} {shape:?}: trunk height"
            );
            // How far the leaves reach out from the nearest trunk column.
            let reach = blocks
                .iter()
                .filter(|(_, p)| *p == Part::Leaves)
                .map(|(pos, _)| {
                    trunk_columns(shape)
                        .iter()
                        .map(|c| (pos.x - c.x).abs().max((pos.z - c.y).abs()))
                        .min()
                        .unwrap_or(0)
                })
                .max();
            assert_eq!(reach, Some(shape.crown), "{tree:?} {shape:?}: crown size");
        }
    }
}

// A tree's trunk stands on its foot, with leaves above it, and no two blocks
// of one tree share a place.
#[test]
fn a_tree_is_a_trunk_from_the_ground_up_under_its_crown() {
    for tree in TreeType::ALL {
        for shape in shapes(tree) {
            let blocks = tree_blocks(tree, shape);
            let logs: Vec<IVec3> = blocks
                .iter()
                .filter(|(_, p)| *p == Part::Log)
                .map(|(pos, _)| *pos)
                .collect();
            let expected: Vec<IVec3> = (0..shape.trunk)
                .flat_map(|y| {
                    trunk_columns(shape)
                        .iter()
                        .map(move |c| IVec3::new(c.x, y, c.y))
                })
                .collect();
            assert_eq!(logs, expected, "{tree:?} {shape:?}");
            let places: std::collections::HashSet<IVec3> =
                blocks.iter().map(|(pos, _)| *pos).collect();
            assert_eq!(
                places.len(),
                blocks.len(),
                "{tree:?} {shape:?}: one block a place"
            );
            assert!(
                places.contains(&IVec3::new(0, shape.trunk, 0)),
                "{tree:?} {shape:?}: leaves above the trunk"
            );
        }
    }
}

// specification/BIOMES.md, How biomes are placed: the same seed gives the
// same biomes in the same places, and the same trees.
#[test]
fn the_same_seed_gives_the_same_biomes_and_trees() {
    let cells = sample_cells(256, 3);
    let a = census(WorldSeed::chosen(404), &cells);
    let b = census(WorldSeed::chosen(404), &cells);
    assert_eq!(a.cells, b.cells, "biomes");
    assert_eq!(a.trees, b.trees, "trees");
    let chunk = IVec2::new(5, -2);
    let columns = chunk_columns(chunk);
    let seed = WorldSeed::chosen(404);
    assert_eq!(
        tree_parts(&generated(seed, &columns)),
        tree_parts(&generated(seed, &columns))
    );
}

// game-mechanics/BIOMES.md, Trees per biome; issue #67: no trees in the
// desert, the ocean or on the shore, and trees stand on grass block or dirt.
#[test]
fn no_tree_grows_in_the_desert_the_ocean_or_on_the_shore() {
    assert_eq!(cell_chance(Biome::Desert, 70).0, 0);
    assert_eq!(cell_chance(Biome::Ocean, 50).0, 0);
    let seed = WorldSeed::chosen(77);
    let terrain = Terrain::new(seed);
    let census = census(seed, &sample_cells(1024, 8));
    for biome in [Biome::Desert, Biome::Ocean] {
        assert!(census.cells_in(biome) > 0, "{biome:?} is among the sample");
        assert!(census.trees_in(biome).is_empty(), "{biome:?} has trees");
    }
    for trees in census.trees.values() {
        for tree in trees {
            let column = IVec2::new(tree.foot.x, tree.foot.z);
            let land = terrain.column(column);
            let (top, _) = terrain.surface_blocks(column, land);
            assert!(GROUND_IDS.contains(&top), "{column}: stands on {top}");
            assert!(land.is_dry(), "{column}: under water");
        }
    }
}

// Issue #67: trees stand on grass block or dirt, as world generation makes
// the blocks.
#[test]
fn every_generated_trunk_stands_on_grass_block_or_dirt() {
    let seed = WorldSeed::chosen(9);
    let terrain = Terrain::new(seed);
    let cells = sample_cells(256, 5);
    let mut grove = Grove::new(seed, &terrain, &cells);
    let chunks: Vec<IVec2> = cells
        .iter()
        .filter_map(|&cell| grove.tree_in(cell))
        .map(|tree| IVec2::new(tree.foot.x, tree.foot.z).div_euclid(IVec2::splat(16)))
        .take(3)
        .collect();
    assert!(!chunks.is_empty(), "trees grow near the origin");
    let mut feet = 0;
    for chunk in chunks {
        let blocks = generated(seed, &chunk_columns(chunk));
        for (pos, block) in &blocks {
            let below = blocks.get(&(*pos - IVec3::Y));
            if block.id == Part::Log.id() && below.is_none_or(|b| b.id != Part::Log.id()) {
                feet += 1;
                let ground = below.map(|b| b.id);
                assert!(
                    ground.is_some_and(|id| GROUND_IDS.contains(&id)),
                    "{pos}: trunk on {ground:?}"
                );
            }
        }
    }
    assert!(feet > 0, "the chunks of those trees hold trunks");
}

// specification/BIOMES.md, Tree types, with issue #67: the conifer forest
// grows pine only, and pine grows only in the conifer forest and on the
// mountains; oak, birch and beech grow in the plains and the forest.
#[test]
fn each_biome_grows_only_its_own_tree_types() {
    let census = census(WorldSeed::chosen(3), &sample_cells(1024, 8));
    let allowed = |biome: Biome| -> &[TreeType] {
        match biome {
            Biome::Plains | Biome::Forest => &[TreeType::Oak, TreeType::Birch, TreeType::Beech],
            Biome::ConiferForest | Biome::Mountains => &[TreeType::Pine],
            Biome::Desert | Biome::Ocean => &[],
        }
    };
    for (biome, trees) in &census.trees {
        for tree in trees {
            assert!(
                allowed(*biome).contains(&tree.tree),
                "{:?} in {biome:?}",
                tree.tree
            );
        }
    }
    let conifer = census.trees_in(Biome::ConiferForest);
    assert!(!conifer.is_empty(), "the sample has conifer forest trees");
    for biome in [Biome::Plains, Biome::Forest] {
        for tree in [TreeType::Oak, TreeType::Birch, TreeType::Beech] {
            assert!(
                census.trees_in(biome).iter().any(|t| t.tree == tree),
                "{tree:?} grows in {biome:?}"
            );
        }
    }
}

// Issue #67: the forest has more trees than the plains.
#[test]
fn the_forest_has_more_trees_than_the_plains() {
    let census = census(WorldSeed::chosen(11), &sample_cells(1024, 8));
    let rate =
        |biome: Biome| census.trees_in(biome).len() as f64 / census.cells_in(biome).max(1) as f64;
    assert!(census.cells_in(Biome::Forest) > 100, "enough forest");
    assert!(census.cells_in(Biome::Plains) > 100, "enough plains");
    assert!(
        rate(Biome::Forest) > 4.0 * rate(Biome::Plains),
        "forest {} per cell, plains {} per cell",
        rate(Biome::Forest),
        rate(Biome::Plains)
    );
}

// Issue #67 and game-mechanics/BIOMES.md, Trees per biome: mountain trees
// thin out with height and stop at the tree line.
#[test]
fn the_chance_of_a_mountain_tree_falls_with_height_and_stops_at_the_tree_line() {
    let chance = |y: i32| {
        let (n, d) = cell_chance(Biome::Mountains, y);
        n as f64 / d as f64
    };
    for y in 60..200 {
        assert!(chance(y + 1) <= chance(y), "level {y}");
    }
    assert!(chance(MOUNTAIN_THIN_FROM) > 0.0);
    assert!(
        chance(MOUNTAIN_TREE_LINE - 1) > 0.0,
        "trees right below the line"
    );
    assert!(chance(MOUNTAIN_THIN_FROM) > chance(MOUNTAIN_TREE_LINE - 8));
    assert_eq!(chance(MOUNTAIN_TREE_LINE), 0.0);
}

#[test]
fn mountain_trees_grow_fewer_higher_up_and_none_above_the_tree_line() {
    let seed = WorldSeed::chosen(2024);
    let terrain = Terrain::new(seed);
    let cells = sample_cells(4096, 12);
    let mut grove = Grove::new(seed, &terrain, &cells);
    // Spots of the mountains by height band, and trees in them: low slopes
    // up to the thinning, the thinning band, and above the tree line.
    let mut spots = [0usize; 3];
    let mut trees = [0usize; 3];
    for &cell in &cells {
        let (column, biome) = grove.spot(cell);
        if biome != Biome::Mountains {
            continue;
        }
        let land = terrain.column(column);
        if !GROUND_IDS.contains(&terrain.surface_blocks(column, land).0) && land.surface < 112 {
            continue;
        }
        let band = if land.surface <= MOUNTAIN_THIN_FROM {
            0
        } else if land.surface < MOUNTAIN_TREE_LINE {
            1
        } else {
            2
        };
        spots[band] += 1;
        trees[band] += usize::from(grove.tree_in(cell).is_some());
    }
    assert!(
        spots.iter().all(|&s| s > 50),
        "enough mountain spots: {spots:?}"
    );
    assert_eq!(trees[2], 0, "no tree at or above the tree line");
    let rate = |band: usize| trees[band] as f64 / spots[band] as f64;
    assert!(rate(0) > rate(1), "{trees:?} of {spots:?}");
    assert!(
        trees[1] > 0,
        "trees on the slopes below the line: {trees:?}"
    );
}

/// A world of blocks for a sapling to grow in.
struct Patch(HashMap<IVec3, &'static str>);

impl TreeSite for Patch {
    type Block = &'static str;

    fn block_at(&self, pos: IVec3) -> Option<&'static str> {
        Some(self.0.get(&pos).copied().unwrap_or("wanderlands:air"))
    }

    fn put(&mut self, pos: IVec3, block: &'static str) -> bool {
        self.0.insert(pos, block);
        true
    }
}

// specification/BIOMES.md, Tree types; issue #67: a sapling planted outside
// its home biome still grows. A pine sapling planted on the grass of the
// plains and an oak sapling in the conifer forest each grow into a whole tree
// of their own type.
#[test]
fn a_sapling_planted_outside_its_home_biome_grows() {
    let seed = WorldSeed::chosen(5);
    let terrain = Terrain::new(seed);
    let find = |biome: Biome| {
        sample_cells(2048, 3)
            .into_iter()
            .map(|c| c * CELL)
            .find(|&column| {
                let land = terrain.column(column);
                land.biome == biome && terrain.surface_blocks(column, land).0 == GRASS_BLOCK_ID
            })
    };
    for (biome, tree) in [
        (Biome::Plains, TreeType::Pine),
        (Biome::ConiferForest, TreeType::Oak),
        (Biome::Mountains, TreeType::Beech),
    ] {
        let column = find(biome);
        assert!(column.is_some(), "no grass of {biome:?} in the sample");
        let Some(column) = column else {
            return;
        };
        let blocks = generated(seed, &chunk_columns(column.div_euclid(IVec2::splat(16))));
        let surface = terrain.column(column).surface;
        let at = IVec3::new(column.x, surface + 1, column.y);
        let mut patch = Patch(blocks.iter().map(|(pos, b)| (*pos, b.id)).collect());
        patch.0.insert(at, SAPLING_ID);
        // Clear the air above, in case world generation grew a tree there.
        for (offset, _) in sapling_tree(tree, 3) {
            if offset != IVec3::ZERO {
                patch.0.remove(&(at + offset));
            }
        }
        let shape: Vec<(IVec3, &'static str)> = sapling_tree(tree, 3)
            .into_iter()
            .map(|(offset, part)| (offset, part.id()))
            .collect();
        let filled = grow_tree(&mut patch, at, &shape, is_replaceable_id);
        assert_eq!(filled, shape.len(), "{tree:?} in {biome:?} grows whole");
        assert_eq!(
            patch.0.get(&at),
            Some(&Part::Log.id()),
            "the sapling became the trunk"
        );
    }
}

// Every draw gives one of the four shapes of the sapling's own type.
#[test]
fn a_sapling_grows_one_of_the_four_shapes_of_its_type() {
    for tree in TreeType::ALL {
        for draw in 0..16 {
            let grown = sapling_tree(tree, draw);
            assert!(
                shapes(tree).iter().any(|&s| tree_blocks(tree, s) == grown),
                "{tree:?} draw {draw}"
            );
        }
    }
}

/// A tree of `seed` near the origin whose blocks reach into more than one
/// chunk, with the chunks it reaches.
fn border_tree(seed: WorldSeed) -> Option<(PlacedTree, Vec<IVec2>)> {
    let terrain = Terrain::new(seed);
    let cells = sample_cells(512, 1);
    let mut grove = Grove::new(seed, &terrain, &cells);
    cells.into_iter().find_map(|cell| {
        let tree = grove.tree_in(cell)?;
        let mut chunks: Vec<IVec2> = tree_blocks(tree.tree, tree.shape)
            .iter()
            .map(|(offset, _)| {
                let pos = tree.foot + *offset;
                IVec2::new(pos.x, pos.z).div_euclid(IVec2::splat(16))
            })
            .collect();
        chunks.sort_by_key(|c| (c.x, c.y));
        chunks.dedup();
        (chunks.len() > 1).then_some((tree, chunks))
    })
}

// A tree crossing a chunk border comes out the same whichever chunk makes
// it: made chunk by chunk, its blocks are the blocks made for all its chunks
// together, and the tree is whole.
#[test]
fn a_tree_crossing_a_chunk_border_is_the_same_from_every_chunk() {
    let seed = WorldSeed::chosen(64);
    let found = border_tree(seed);
    assert!(
        found.is_some(),
        "a tree crosses a chunk border near the origin"
    );
    let Some((tree, chunks)) = found else {
        return;
    };
    let mut alone: BTreeMap<(i32, i32, i32), Generated> = BTreeMap::new();
    for &chunk in &chunks {
        alone.extend(tree_parts(&generated(seed, &chunk_columns(chunk))));
    }
    let all: Vec<IVec2> = chunks.iter().flat_map(|&c| chunk_columns(c)).collect();
    let together = tree_parts(&generated(seed, &all));
    assert_eq!(alone, together);
    let logs = tree_blocks(tree.tree, tree.shape)
        .into_iter()
        .filter(|(_, p)| *p == Part::Log)
        .map(|(offset, _)| tree.foot + offset);
    for pos in logs {
        assert_eq!(
            together.get(&(pos.x, pos.y, pos.z)).map(|b| (b.id, b.tree)),
            Some((Part::Log.id(), Some(tree.tree))),
            "{pos}: the trunk is whole"
        );
    }
}

// The trees of a chunk are the same however many threads make chunks at
// once (AGENTS.md rule 27).
#[test]
#[cfg_attr(
    target_arch = "wasm32",
    ignore = "starts threads, which the web version cannot start"
)]
fn the_trees_are_the_same_on_any_number_of_threads() {
    let seed = WorldSeed::chosen(0x0123_4567_89ab_cdef);
    let chunks: Vec<IVec2> = (0..4).map(|i| IVec2::new(i * 3 - 5, 2 - i)).collect();
    let alone: Vec<_> = chunks
        .iter()
        .map(|&c| tree_parts(&generated(seed, &chunk_columns(c))))
        .collect();
    let on_threads: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = chunks
            .iter()
            .map(|&c| scope.spawn(move || tree_parts(&generated(seed, &chunk_columns(c)))))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });
    assert_eq!(alone, on_threads);
}

/// A square of 64 by 64 columns (16 chunks) of which at least nine in ten
/// spots are of `biome`, searched on a coarse grid around the origin. For a
/// biome with trees the spots must also be ground a tree can stand on, so
/// that a strip of shore does not stand for the biome.
fn area_of(seed: WorldSeed, biome: Biome) -> Option<IVec2> {
    let terrain = Terrain::new(seed);
    let wooded = biome_trees(biome).quarters_per_chunk > 0;
    let fits = |column: IVec2| {
        let land = terrain.column(column);
        land.biome == biome
            && (!wooded
                || (land.is_dry() && GROUND_IDS.contains(&terrain.surface_blocks(column, land).0)))
    };
    (0..96).find_map(|ring| {
        (-ring..=ring)
            .flat_map(|x| (-ring..=ring).map(move |z| IVec2::new(x, z)))
            .filter(|c| c.x.abs().max(c.y.abs()) == ring)
            .map(|c| c * 64)
            .find(|corner| {
                let hits = (0..8)
                    .flat_map(|x| (0..8).map(move |z| *corner + IVec2::new(x * 8 + 4, z * 8 + 4)))
                    .filter(|&c| fits(c))
                    .count();
                hits >= 58
            })
    })
}

// The headless check: generates a 32 by 32 area (4 chunks, a corner of the
// area found for the biome) of each biome, counts the trees whose trunk
// stands in it and prints them per biome, beside the numbers of
// game-mechanics/BIOMES.md, Trees per biome. Run with
// `cargo test tree_counts_per_biome -- --nocapture` to see the table.
#[test]
fn tree_counts_per_biome() {
    let seed = WorldSeed::chosen(2024);
    let mut lines = Vec::new();
    let mut per_chunk = BTreeMap::new();
    for biome in Biome::ALL {
        let Some(corner) = area_of(seed, biome) else {
            lines.push(format!("{:<15} no 64x64 area found", biome.label()));
            continue;
        };
        let columns: Vec<IVec2> = (0..32)
            .flat_map(|z| (0..32).map(move |x| corner + IVec2::new(x, z)))
            .collect();
        let blocks = generated(seed, &columns);
        let terrain = Terrain::new(seed);
        // Columns of the biome a tree could stand on, in chunks of 256.
        let ground = columns
            .iter()
            .filter(|&&c| {
                let land = terrain.column(c);
                land.biome == biome
                    && land.is_dry()
                    && GROUND_IDS.contains(&terrain.surface_blocks(c, land).0)
            })
            .count();
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let (mut total, mut elsewhere) = (0, 0);
        for (pos, block) in &blocks {
            let below = blocks.get(&(*pos - IVec3::Y)).map(|b| b.id);
            if block.id != Part::Log.id() || below == Some(Part::Log.id()) {
                continue;
            }
            if terrain.biome(IVec2::new(pos.x, pos.z)) != biome {
                elsewhere += 1;
                continue;
            }
            total += 1;
            let tree = block.tree.map_or("?", TreeType::state_value);
            *counts.entry(tree).or_default() += 1;
        }
        let rule = biome_trees(biome);
        let rate = total as f64 * 256.0 / ground.max(1) as f64;
        per_chunk.insert(biome, if ground == 0 { 0.0 } else { rate });
        lines.push(format!(
            "{:<15} at {:>5},{:>5}: {:>4} trees on {:>4} ground columns, {:>5.2} per chunk of ground (spec {:>4.2}), {:>3} in other biomes {:?}",
            biome.label(),
            corner.x,
            corner.y,
            total,
            ground,
            per_chunk.get(&biome).copied().unwrap_or(0.0),
            f64::from(rule.quarters_per_chunk) / 4.0,
            elsewhere,
            counts
        ));
    }
    println!("Trees per 32x32 area (4 chunks), seed 2024:");
    for line in &lines {
        println!("  {line}");
    }
    for biome in [Biome::Desert, Biome::Ocean] {
        if let Some(&rate) = per_chunk.get(&biome) {
            assert_eq!(rate, 0.0, "{biome:?}");
        }
    }
    if let (Some(forest), Some(plains)) =
        (per_chunk.get(&Biome::Forest), per_chunk.get(&Biome::Plains))
    {
        assert!(forest > plains, "forest {forest}, plains {plains}");
    }
}

// Issue #521 and game-mechanics/BIOMES.md, Tree shapes: no crown is a thin
// column; every crown reaches at least two blocks out from its trunk.
#[test]
fn every_crown_reaches_at_least_two_blocks_out_from_its_trunk() {
    for tree in TreeType::ALL {
        for shape in shapes(tree) {
            assert!(shape.crown >= 2, "{tree:?} {shape:?}: crown too thin");
        }
    }
}

// Issue #521 and game-mechanics/BIOMES.md, Tree shapes: the largest shape of
// the oak, the beech and the pine stands on a trunk two logs wide and two
// deep; the birch, a slim tree (specification/BLOCKS.md), stays one log wide.
#[test]
fn the_largest_oak_beech_and_pine_have_a_trunk_two_by_two() {
    for tree in TreeType::ALL {
        let all = shapes(tree);
        for (i, shape) in all.iter().enumerate() {
            let thick = i == all.len() - 1 && tree != TreeType::Birch;
            let columns: std::collections::BTreeSet<(i32, i32)> = tree_blocks(tree, *shape)
                .iter()
                .filter(|(_, p)| *p == Part::Log)
                .map(|(pos, _)| (pos.x, pos.z))
                .collect();
            let expected: std::collections::BTreeSet<(i32, i32)> = if thick {
                [(0, 0), (1, 0), (0, 1), (1, 1)].into()
            } else {
                [(0, 0)].into()
            };
            assert_eq!(columns, expected, "{tree:?} shape {i}");
        }
    }
}

// specification/BLOCKS.md, Leaves, with game-mechanics/MISC.md, Connection
// distance: a grown tree keeps all its leaves, so every leaves block of every
// shape is connected to a log of its own tree.
#[test]
fn every_leaves_block_of_a_tree_is_connected_to_its_trunk() {
    for tree in TreeType::ALL {
        for shape in shapes(tree) {
            let blocks: HashMap<IVec3, Part> = tree_blocks(tree, shape).into_iter().collect();
            let at = |pos: IVec3| match blocks.get(&pos) {
                Some(Part::Log) => leaves::Holds::Log,
                Some(Part::Leaves) => leaves::Holds::Leaves,
                None => leaves::Holds::Other,
            };
            for (pos, part) in &blocks {
                if *part == Part::Leaves {
                    assert!(
                        leaves::connected_to_log(*pos, leaves::CONNECTION_DISTANCE, at),
                        "{tree:?} {shape:?}: leaves at {pos} would decay"
                    );
                }
            }
        }
    }
}

// specification/BIOMES.md, Forest: many trees close together, so the sky is
// partly hidden by leaves; game-mechanics/BIOMES.md, Trees per biome, sets
// the goal that leaves cover at least three quarters of the forest's ground.
#[test]
fn leaves_cover_at_least_three_quarters_of_the_forest_ground() {
    let seed = WorldSeed::chosen(2024);
    let corner = area_of(seed, Biome::Forest);
    assert!(corner.is_some(), "a forest near the origin");
    let Some(corner) = corner else {
        return;
    };
    let columns: Vec<IVec2> = (0..64)
        .flat_map(|z| (0..64).map(move |x| corner + IVec2::new(x, z)))
        .collect();
    let blocks = generated(seed, &columns);
    let terrain = Terrain::new(seed);
    let covered: std::collections::HashSet<IVec2> = blocks
        .iter()
        .filter(|(_, block)| block.id == Part::Leaves.id())
        .map(|(pos, _)| IVec2::new(pos.x, pos.z))
        .collect();
    let ground: Vec<IVec2> = columns
        .iter()
        .copied()
        .filter(|&c| {
            let land = terrain.column(c);
            land.biome == Biome::Forest
                && land.is_dry()
                && GROUND_IDS.contains(&terrain.surface_blocks(c, land).0)
        })
        .collect();
    assert!(
        ground.len() > 1000,
        "enough forest ground: {}",
        ground.len()
    );
    let under = ground.iter().filter(|c| covered.contains(c)).count();
    assert!(
        under * 4 >= ground.len() * 3,
        "leaves over {under} of {} forest ground columns",
        ground.len()
    );
}

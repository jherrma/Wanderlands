use std::collections::{BTreeMap, HashMap};

use super::*;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::sapling::{SAPLING_ID, TreeSite, grow_tree};
use crate::blocks::place::gives_way_to_trees;
use crate::scripting::leaf_decay::DecayScript;
use crate::worldgen::generate::{Generated, generate_blocks};

/// The lowest level (`game-mechanics/WORLD.md`, World height).
const LEVEL_0: i32 = 0;

/// The levels at and above which no tree grows in the mountains
/// (`game-mechanics/BIOMES.md`, Trees per biome), and from which they thin out.
const MOUNTAIN_TREE_LINE: i32 = 112;
const MOUNTAIN_THIN_FROM: i32 = 80;

/// The game's rules of trees.
#[expect(
    clippy::expect_used,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]
fn rules() -> &'static TreeRules {
    let rules = world_rules().trees.as_ref();
    rules.expect("the script of the trees loads")
}

fn shapes(tree: TreeType) -> [Shape; SHAPES] {
    rules().shapes(tree)
}

fn tree_blocks(tree: TreeType, shape: Shape) -> Vec<(IVec3, Part)> {
    super::tree_blocks(rules(), tree, shape)
}

fn grown_tree(tree: TreeType, shape: Shape, roll: u64) -> Vec<(IVec3, Part)> {
    super::grown_tree(rules(), tree, shape, roll)
}

fn share_at_height(biome: Biome, surface: i32) -> f64 {
    rules().of(biome).share_at_height(surface)
}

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

/// The columns of every `step`-th patch of four by four columns of a square
/// of `side` columns around the origin.
fn sample_columns(side: i32, step: i32) -> Vec<IVec2> {
    let corners = || (-side / 2..side / 2).step_by(4 * step as usize);
    corners()
        .flat_map(|z| corners().map(move |x| IVec2::new(x, z)))
        .flat_map(|corner| (0..16).map(move |i| corner + IVec2::new(i % 4, i / 4)))
        .collect()
}

/// A world with a wide forest around the column `FOREST`, found by looking.
const FOREST_SEED: u64 = 1;
const FOREST: IVec2 = IVec2::new(1504, -224);

/// The columns of a square of `side` columns in that forest.
fn forest_columns(side: i32) -> Vec<IVec2> {
    (-side / 2..side / 2)
        .flat_map(|x| (-side / 2..side / 2).map(move |z| FOREST + IVec2::new(x, z)))
        .collect()
}

/// For each biome: how many columns were looked at that lie in it, and the
/// trees that stand on them.
struct Census {
    columns: BTreeMap<Biome, usize>,
    trees: BTreeMap<Biome, Vec<PlacedTree>>,
}

fn census(seed: WorldSeed, columns: &[IVec2]) -> Census {
    let terrain = Terrain::new(seed);
    let mut caves = Caves::new(&terrain);
    let mut grove = Grove::new(rules(), &terrain, &mut caves);
    let mut census = Census {
        columns: BTreeMap::new(),
        trees: BTreeMap::new(),
    };
    for &column in columns {
        let biome = terrain.column(column).biome;
        *census.columns.entry(biome).or_default() += 1;
        if let Some(tree) = grove.tree_at(column) {
            census.trees.entry(biome).or_default().push(tree);
        }
    }
    census
}

impl Census {
    fn trees_in(&self, biome: Biome) -> &[PlacedTree] {
        self.trees.get(&biome).map_or(&[], Vec::as_slice)
    }

    fn columns_in(&self, biome: Biome) -> usize {
        self.columns.get(&biome).copied().unwrap_or(0)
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
    let columns = sample_columns(1024, 16);
    let a = census(WorldSeed::chosen(404), &columns);
    let b = census(WorldSeed::chosen(404), &columns);
    assert_eq!(a.columns, b.columns, "biomes");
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
    let seed = WorldSeed::chosen(77);
    let terrain = Terrain::new(seed);
    let census = census(seed, &sample_columns(4096, 32));
    for biome in [Biome::Desert, Biome::Ocean] {
        assert!(
            census.columns_in(biome) > 0,
            "{biome:?} is among the sample"
        );
        assert!(census.trees_in(biome).is_empty(), "{biome:?} has trees");
    }
    for trees in census.trees.values() {
        for tree in trees {
            let column = IVec2::new(tree.foot.x, tree.foot.z);
            let land = terrain.column(column);
            let (top, _) = terrain.surface_blocks(column, land);
            assert!(rules().ground.contains(&top), "{column}: stands on {top}");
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
    let columns = sample_columns(1024, 16);
    let mut caves = Caves::new(&terrain);
    let mut grove = Grove::new(rules(), &terrain, &mut caves);
    let chunks: Vec<IVec2> = columns
        .iter()
        .filter_map(|&column| grove.tree_at(column))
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
                    ground.is_some_and(|id| rules().ground.contains(&id)),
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
    let census = census(WorldSeed::chosen(3), &sample_columns(4096, 32));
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
    let census = census(WorldSeed::chosen(11), &sample_columns(4096, 32));
    let rate =
        |biome: Biome| census.trees_in(biome).len() as f64 / census.columns_in(biome).max(1) as f64;
    assert!(census.columns_in(Biome::Forest) > 100, "enough forest");
    assert!(census.columns_in(Biome::Plains) > 100, "enough plains");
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
    let chance = |y: i32| share_at_height(Biome::Mountains, y);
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

/// A world of blocks for a sapling to grow in.
struct Patch(HashMap<IVec3, &'static str>);

impl TreeSite for Patch {
    type Block = &'static str;

    fn block_at(&self, pos: IVec3) -> Option<&'static str> {
        Some(self.0.get(&pos).copied().unwrap_or("wanderlands:block:air"))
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
        sample_columns(8192, 16).into_iter().find(|&column| {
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
        let filled = grow_tree(&mut patch, at, &shape, gives_way_to_trees);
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
            let logs = grown.iter().filter(|(_, p)| *p == Part::Log);
            let logs = logs.count() as i32;
            // The trunk of the shape, one log less or one log more.
            let fits = |s: &Shape| {
                let across = trunk_columns(*s).len() as i32;
                logs % across == 0 && (logs / across - s.trunk).abs() <= 1
            };
            assert!(shapes(tree).iter().any(fits), "{tree:?} draw {draw}");
        }
    }
}

/// A tree of `seed` near the origin whose blocks reach into more than one
/// chunk, with the chunks it reaches.
fn border_tree(seed: WorldSeed) -> Option<(PlacedTree, Vec<IVec2>)> {
    let terrain = Terrain::new(seed);
    let columns = sample_columns(1024, 4);
    let mut caves = Caves::new(&terrain);
    let mut grove = Grove::new(rules(), &terrain, &mut caves);
    columns.into_iter().find_map(|column| {
        let tree = grove.tree_at(column)?;
        let mut chunks: Vec<IVec2> = tree
            .blocks(rules())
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
    let logs = tree
        .blocks(rules())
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

/// Every shape of every tree type as a placed tree, usual and towering, for
/// some rolls each.
fn varied_trees() -> impl Iterator<Item = PlacedTree> {
    TreeType::ALL.into_iter().flat_map(|tree| {
        shapes(tree).into_iter().flat_map(move |shape| {
            (0..32).map(move |roll| PlacedTree {
                foot: IVec3::ZERO,
                tree,
                shape,
                towering: roll >= 24,
                roll,
            })
        })
    })
}

// specification/BLOCKS.md, Leaves, with game-mechanics/MISC.md, Connection
// distance, and game-mechanics/BIOMES.md, Tree shapes: every variation of a
// grown tree keeps all its leaves, so every leaves block is connected to a
// log of its own tree; the crown reaches at least two blocks out, and leaves
// lie on top of the trunk.
#[test]
fn every_variation_of_a_tree_keeps_its_leaves_and_its_crown() {
    let mut decay = DecayScript::default();
    let rule = decay.ready().ok().flatten().map(|(rule, _)| rule.within);
    let within = rule.unwrap_or_default();
    for placed in varied_trees() {
        let blocks: HashMap<IVec3, Part> = placed.blocks(rules()).into_iter().collect();
        let at = |pos: IVec3| match blocks.get(&pos) {
            Some(Part::Log) => leaves::Holds::Log,
            Some(Part::Leaves) => leaves::Holds::Leaves,
            None => leaves::Holds::Other,
        };
        let mut reach = 0;
        let mut top_log = 0;
        for (pos, part) in &blocks {
            match part {
                Part::Leaves => {
                    assert!(
                        leaves::connected_to_log(*pos, within, at),
                        "{placed:?}: leaves at {pos} would decay"
                    );
                    reach = reach.max(-pos.x.min(pos.z));
                }
                Part::Log => top_log = top_log.max(pos.y),
            }
        }
        assert!(reach >= 2, "{placed:?}: crown {reach}");
        for column in trunk_columns(placed.shape) {
            let above = IVec3::new(column.x, top_log + 1, column.y);
            assert_eq!(blocks.get(&above), Some(&Part::Leaves), "{placed:?}");
        }
    }
}

// specification/BIOMES.md, Tree types: two trees of one type rarely look the
// same, even when they are of one shape.
#[test]
fn trees_of_one_shape_rarely_look_the_same() {
    for tree in TreeType::ALL {
        for shape in shapes(tree) {
            let looks: std::collections::BTreeSet<Vec<(i32, i32, i32, bool)>> = (0..32)
                .map(|roll| {
                    let mut blocks: Vec<_> = grown_tree(tree, shape, roll)
                        .into_iter()
                        .map(|(pos, part)| (pos.x, pos.y, pos.z, part == Part::Log))
                        .collect();
                    blocks.sort_unstable();
                    blocks
                })
                .collect();
            assert!(looks.len() >= 30, "{tree:?} {shape:?}: {}", looks.len());
        }
    }
}

// game-mechanics/BIOMES.md, Tree shapes: about 1 forest tree in 32 is
// towering, its trunk 3 logs longer than that of shape 4; there are none
// elsewhere.
#[test]
fn a_few_forest_trees_tower_over_the_others() {
    let census = census(WorldSeed::chosen(FOREST_SEED), &forest_columns(192));
    let mut forest = [0, 0];
    for (biome, trees) in &census.trees {
        for tree in trees {
            if tree.towering {
                assert!(
                    matches!(biome, Biome::Forest | Biome::ConiferForest),
                    "{biome:?}"
                );
                let logs = tree
                    .blocks(rules())
                    .iter()
                    .filter(|(_, p)| *p == Part::Log)
                    .count();
                let largest = shapes(tree.tree)[3];
                assert_eq!(
                    logs as i32 / trunk_columns(tree.shape).len() as i32,
                    largest.trunk + 3
                );
            }
            if matches!(biome, Biome::Forest | Biome::ConiferForest) {
                forest[usize::from(tree.towering)] += 1;
            }
        }
    }
    let [usual, towering] = forest;
    assert!(usual + towering > 500, "enough forest trees: {forest:?}");
    let share = 32.0 * f64::from(towering) / f64::from(usual + towering);
    assert!((0.4..=1.8).contains(&share), "{share} in 32 are towering");
}

// specification/BIOMES.md, Tree types: trees stand irregularly, with no rows,
// lanes or repeating spacing. So for every spacing the feet are spread over
// all its lines, none of them empty or crowded.
#[test]
fn trees_stand_in_no_rows_and_leave_no_lanes() {
    let census = census(WorldSeed::chosen(FOREST_SEED), &forest_columns(160));
    let feet: Vec<IVec3> = census.trees.values().flatten().map(|t| t.foot).collect();
    assert!(feet.len() > 500, "enough trees: {}", feet.len());
    for spacing in 2..=8 {
        for along_z in [false, true] {
            let mut lines = vec![0usize; spacing as usize];
            for foot in &feet {
                let at = if along_z { foot.z } else { foot.x };
                lines[at.rem_euclid(spacing) as usize] += 1;
            }
            let even = feet.len() / spacing as usize;
            for count in &lines {
                assert!(
                    (even / 2..=even * 2).contains(count),
                    "every {spacing}: {lines:?}"
                );
            }
        }
    }
}

// game-mechanics/BIOMES.md, Trees per biome: seen from above, leaves cover
// about two thirds of the forest's ground, clearings included;
// specification/BIOMES.md, Forest: it has dense parts, thin parts and
// clearings.
#[test]
fn leaves_cover_about_two_thirds_of_a_forest_with_dense_parts_and_clearings() {
    // Every second chunk each way of the forest, 288 blocks wide.
    let terrain = Terrain::new(WorldSeed::chosen(FOREST_SEED));
    let mut caves = Caves::new(&terrain);
    let mut covers = Vec::new();
    for i in 0..81 {
        let chunk = FOREST / 16 + (IVec2::new(i % 9, i / 9) - 4) * 2;
        let columns = chunk_columns(chunk);
        // On dry forest ground only, not on a lake.
        if !columns.iter().all(|&column| {
            let land = terrain.column(column);
            land.biome == Biome::Forest
                && land.is_dry()
                && terrain.surface_blocks(column, land).0 == GRASS_BLOCK_ID
        }) {
            continue;
        }
        let mut covered = std::collections::HashSet::new();
        write_trees(&terrain, &mut caves, &columns, |pos, id, _| {
            if id == Part::Leaves.id() {
                covered.insert(IVec2::new(pos.x, pos.z));
            }
        });
        covers.push(covered.len() as f64 / 256.0);
    }
    assert!(covers.len() >= 40, "enough forest: {}", covers.len());
    let mean = covers.iter().sum::<f64>() / covers.len() as f64;
    assert!((0.56..=0.77).contains(&mean), "leaves cover {mean}");
    assert!(covers.iter().any(|&c| c > 0.9), "dense parts: {covers:?}");
    assert!(covers.iter().any(|&c| c < 0.25), "clearings: {covers:?}");
}

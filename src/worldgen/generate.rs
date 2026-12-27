//! Making the blocks of a world from its seed, one step after another
//! (`game-mechanics/WORLD-GENERATION.md`, Generation steps, Feature order):
//! the land with its biomes, seas and surface blocks, then the caves and
//! ravines carved out of it, then the ore veins and pockets in the stone that
//! is left, then the grass, high grass and flowers, then the trees, which
//! take the place of a plant where they reach, and last the floor.
//!
//! The floor is the last step, and no step runs after it, so no step can
//! remove the bedrock floor: caves and ravines run before it
//! (`specification/WORLD.md`, Bedrock, Caves and ravines).

use std::cell::Cell;

use bevy::math::{IVec2, IVec3};
use bevy::platform::collections::HashSet;

use crate::blocks::tree_type::TreeType;
use crate::scripting::content::{core, world_rules};
use crate::scripting::world_rules::WorldRules;

use super::caves::{Caves, write_caves};
use super::features::ores::{Ores, write_ores};
use super::features::plants::write_plants;
use super::features::trees::write_trees;
use super::floor::write_floor;
use super::seed::WorldSeed;
use super::terrain::{Terrain, write_terrain};
use super::tuning::Tuning;

/// One step of making the blocks of a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The land, the sea and rivers up to sea level, and the surface blocks
    /// of each biome.
    Terrain,
    /// Caves and ravines carved out of the land, with lava at the bottom.
    Caves,
    /// Ore veins and the pockets of dirt and gravel, in the stone.
    Ores,
    /// Grass, high grass and flowers on the grass blocks, by biome.
    Plants,
    /// Trees on the grass, by biome.
    Trees,
    /// Bedrock at the lowest level of every column.
    Floor,
}

/// The steps, in the order they run. The floor stays last.
const STEPS: [Step; 6] = [
    Step::Terrain,
    Step::Caves,
    Step::Ores,
    Step::Plants,
    Step::Trees,
    Step::Floor,
];

/// One block that world generation makes: its id, and for a log or leaves
/// its tree type, which is a state of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generated {
    pub id: &'static str,
    pub tree: Option<TreeType>,
}

/// The blocks [`generate_tuned`] makes with the default tuning, the world of
/// the game spec: what the tests of world generation look at.
#[cfg(test)]
pub fn generate_blocks(
    seed: WorldSeed,
    columns: &[IVec2],
    lowest_level: i32,
    put: impl FnMut(IVec3, Generated),
) {
    generate_tuned(seed, &Tuning::default(), columns, lowest_level, put);
}

/// Makes the blocks of the given columns of a world, step by step, with the
/// inputs of world generation set by `tuning`, and hands each block to `put`
/// as its place and its block, with the tree type of every log and leaves
/// block. A later block at the same place replaces an earlier one. A column
/// is (x, z) in blocks; `lowest_level` is the world's lowest level. Only
/// places in the given columns are handed to `put`, and a place that is not
/// handed to it is left as it is. The default tuning makes the world of the
/// game spec.
pub fn generate_tuned(
    seed: WorldSeed,
    tuning: &Tuning,
    columns: &[IVec2],
    lowest_level: i32,
    put: impl FnMut(IVec3, Generated),
) {
    generate_by(world_rules(), seed, tuning, columns, lowest_level, put);
}

/// Like [`generate_tuned`], by the rules `rules`.
fn generate_by(
    rules: &'static WorldRules,
    seed: WorldSeed,
    tuning: &Tuning,
    columns: &[IVec2],
    lowest_level: i32,
    mut put: impl FnMut(IVec3, Generated),
) {
    let plain = |id| Generated { id, tree: None };
    // The land, the caves and the veins are worked out once and used by every
    // step. The veins are the base game's alone, whichever mods are on
    // (`specification/WORLD.md`, Seeds and generation).
    let (terrain, mut caves, mut ores) = match KEPT.take() {
        Some(kept) if kept.0.is_of(seed, *tuning) && std::ptr::eq(kept.0.rules(), rules) => kept,
        _ => {
            let terrain = Terrain::made_by(rules, seed, *tuning);
            let caves = Caves::new(&terrain);
            let ores = Ores::new(seed, core().veins());
            (terrain, caves, ores)
        }
    };
    let mut carved = HashSet::default();
    for step in STEPS {
        match step {
            Step::Terrain => write_terrain(&terrain, columns, |pos, id| put(pos, plain(id))),
            Step::Caves => {
                write_caves(&terrain, &mut caves, columns, |pos, id| {
                    carved.insert(pos);
                    put(pos, plain(id));
                });
            }
            Step::Ores => write_ores(&terrain, &mut ores, &carved, columns, |pos, id| {
                put(pos, plain(id));
            }),
            Step::Plants => {
                write_plants(&terrain, &mut caves, columns, |pos, id| put(pos, plain(id)));
            }
            Step::Trees => write_trees(&terrain, &mut caves, columns, |pos, id, tree| {
                put(
                    pos,
                    Generated {
                        id,
                        tree: Some(tree),
                    },
                );
            }),
            Step::Floor => write_floor(seed, columns, lowest_level, |pos, id| put(pos, plain(id))),
        }
    }
    KEPT.set(Some((terrain, caves, ores)));
}

thread_local! {
    /// The land, caves and veins this thread made blocks of last. Rivers,
    /// lakes and the land near a chunk border are worked out for one chunk and
    /// asked for again by the next, so keeping them saves time. It holds only
    /// what follows from the rules, the seed and the tuning, so it changes no
    /// block.
    static KEPT: Cell<Option<(Terrain, Caves, Ores)>> = const { Cell::new(None) };
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::assets::built_in::{BuiltIn, WorldScripts};
    use crate::blocks::def::GRASS_BLOCK_ID;
    use crate::scripting::tests::memory_of;

    /// The bedrock id (`game-mechanics/BLOCKS.md`, Ids).
    const BEDROCK_ID: &str = "wanderlands:block:bedrock";
    /// The lowest level (`game-mechanics/WORLD.md`, World height).
    const LEVEL_0: i32 = 0;

    /// The columns of one chunk of 16 by 16 blocks (`game-mechanics/WORLD.md`,
    /// Chunks), at chunk (-1, 2).
    fn chunk_columns() -> Vec<IVec2> {
        (-16..0)
            .flat_map(|x| (32..48).map(move |z| IVec2::new(x, z)))
            .collect()
    }

    // AGENTS.md rule 27: the same seed gives the same blocks, the trees and
    // caves among them, whether chunks are made one after another or on
    // several threads at once.
    #[test]
    fn the_same_seed_gives_the_same_blocks_on_any_number_of_threads() {
        let seed = WorldSeed::chosen(0x5eed);
        let chunks: Vec<IVec2> = (0..4).map(|i| IVec2::new(i * 5 - 9, 3 - 2 * i)).collect();
        let make = |chunk: IVec2| {
            let columns: Vec<IVec2> = (0..16)
                .flat_map(|z| (0..16).map(move |x| chunk * 16 + IVec2::new(x, z)))
                .collect();
            let mut blocks = std::collections::BTreeMap::new();
            generate_blocks(seed, &columns, LEVEL_0, |pos, block| {
                blocks.insert((pos.x, pos.y, pos.z), block);
            });
            blocks
        };
        let alone: Vec<_> = chunks.iter().map(|&c| make(c)).collect();
        for threads in [2, 4] {
            let made: Vec<_> = std::thread::scope(|scope| {
                let handles: Vec<_> = chunks
                    .chunks(chunks.len() / threads)
                    .map(|part| {
                        scope.spawn(move || part.iter().map(|&c| make(c)).collect::<Vec<_>>())
                    })
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|h| h.join().unwrap_or_default())
                    .collect()
            });
            assert!(made == alone, "{threads} threads");
        }
    }

    /// The blocks of a few chunks as `scripts` make them, the last one at each
    /// place, and how many of the scripts failed.
    fn made_with(scripts: &WorldScripts) -> (BTreeMap<[i32; 3], Generated>, usize) {
        let is_block = |id: &str| core().block_data(id).is_some();
        let (rules, errors) = WorldRules::ask(&memory_of(64), scripts, &is_block);
        let rules: &'static WorldRules = Box::leak(Box::new(rules));
        let mut blocks = BTreeMap::new();
        for chunk in [IVec2::new(94, -14), IVec2::new(95, -14), IVec2::new(0, 0)] {
            let columns: Vec<IVec2> = (0..256)
                .map(|i| chunk * 16 + IVec2::new(i % 16, i / 16))
                .collect();
            let (seed, tuning) = (WorldSeed::chosen(1), Tuning::default());
            generate_by(rules, seed, &tuning, &columns, LEVEL_0, |pos, block| {
                blocks.insert(pos.to_array(), block);
            });
        }
        (blocks, errors.len())
    }

    // AGENTS.md rule 28: a script that fails never stops the game. World
    // generation goes on without what that script is about.
    #[test]
    fn land_is_made_without_what_a_broken_script_is_about() {
        const BROKEN: (&str, &str) = ("broken", "error('broken')");
        let whole = BuiltIn::WORLD_SCRIPTS;
        let has_tree = |blocks: &BTreeMap<_, Generated>| blocks.values().any(|b| b.tree.is_some());
        let has = |blocks: &BTreeMap<_, Generated>, id| blocks.values().any(|b| b.id == id);
        const GRASS_ID: &str = "wanderlands:block:grass";
        let (blocks, failed) = made_with(&whole);
        assert_eq!(failed, 0);
        assert!(has_tree(&blocks) && has(&blocks, GRASS_ID), "a forest");

        let (without, failed) = made_with(&WorldScripts {
            trees: BROKEN,
            ..whole
        });
        assert_eq!(failed, 1);
        assert!(!has_tree(&without) && has(&without, GRASS_ID), "no trees");
        let (without, _) = made_with(&WorldScripts {
            plants: BROKEN,
            ..whole
        });
        assert!(has_tree(&without) && !has(&without, GRASS_ID), "no grass");
        for scripts in [
            WorldScripts {
                waters: BROKEN,
                ..whole
            },
            WorldScripts {
                caves: BROKEN,
                ..whole
            },
        ] {
            let (without, failed) = made_with(&scripts);
            assert_eq!(failed, 1);
            assert!(has(&without, GRASS_BLOCK_ID), "there is land");
        }
        let (flat, failed) = made_with(&WorldScripts {
            land: BROKEN,
            waters: BROKEN,
            caves: BROKEN,
            plants: BROKEN,
            trees: BROKEN,
        });
        assert_eq!(failed, 5);
        let grass: Vec<i32> = (flat.iter())
            .filter(|(_, block)| block.id == GRASS_BLOCK_ID)
            .map(|(pos, _)| pos[1])
            .collect();
        assert_eq!(grass.len(), 3 * 256, "grass on every column");
        assert!(grass.iter().all(|level| level == &grass[0]), "flat land");
    }

    // A number of a script decides what is made: with grass on all places of
    // the forest there is more of it than before.
    #[test]
    fn a_number_changed_in_a_script_changes_the_land() {
        let mut scripts = BuiltIn::WORLD_SCRIPTS;
        let (name, source) = scripts.plants;
        let more = source.replace("forest = { grass = 1 }", "forest = { grass = 8 }");
        assert_ne!(more, source);
        scripts.plants = (name, String::leak(more));
        let count = |scripts: &WorldScripts| {
            let (blocks, _) = made_with(scripts);
            let grass = |block: &&Generated| block.id == "wanderlands:block:grass";
            blocks.values().filter(grass).count()
        };
        assert!(count(&scripts) > 2 * count(&BuiltIn::WORLD_SCRIPTS));
    }

    // Acceptance: caves and ravines never remove the bedrock floor. They are
    // not made yet; the rule that keeps the floor is that bedrock is written
    // after every other step, so the last block written at level 0 of every
    // column is bedrock and nothing is written there after it.
    #[test]
    fn the_generator_writes_bedrock_after_every_other_step() {
        assert_eq!(
            STEPS.last(),
            Some(&Step::Floor),
            "the floor is the last step"
        );
        let columns = chunk_columns();
        for value in [0, 7, u64::MAX] {
            let mut written: Vec<(IVec3, &str)> = Vec::new();
            generate_blocks(WorldSeed::chosen(value), &columns, LEVEL_0, |pos, block| {
                written.push((pos, block.id));
            });
            for column in &columns {
                let floor = IVec3::new(column.x, LEVEL_0, column.y);
                let last = written.iter().rev().find(|(pos, _)| *pos == floor);
                assert_eq!(
                    last,
                    Some(&(floor, BEDROCK_ID)),
                    "seed {value}: the last block written at {floor} is bedrock"
                );
            }
        }
    }
}

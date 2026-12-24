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
use crate::scripting::content::core;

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
    mut put: impl FnMut(IVec3, Generated),
) {
    let plain = |id| Generated { id, tree: None };
    // The land, the caves and the veins are worked out once and used by every
    // step. The veins are the base game's alone, whichever mods are on
    // (`specification/WORLD.md`, Seeds and generation).
    let (terrain, mut caves, mut ores) = match KEPT.take() {
        Some(kept) if kept.0.is_of(seed, *tuning) => kept,
        _ => {
            let terrain = Terrain::tuned(seed, *tuning);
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
    /// what follows from the seed and the tuning, so it changes no block.
    static KEPT: Cell<Option<(Terrain, Caves, Ores)>> = const { Cell::new(None) };
}

#[cfg(test)]
mod tests {
    use super::*;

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

//! Making the blocks of a world from its seed, one step after another.
//!
//! The floor is the last step, and no step runs after it, so no step can
//! remove the bedrock floor: caves and ravines, once they are made, run
//! before it (`specification/WORLD.md`, Bedrock, Caves and ravines).

use bevy::math::{IVec2, IVec3};

use super::floor::write_floor;
use super::seed::WorldSeed;
use super::terrain::write_terrain;

/// One step of making the blocks of a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The land, the sea and rivers up to sea level, and the surface blocks.
    Terrain,
    /// Bedrock at the lowest level of every column.
    Floor,
}

/// The steps, in the order they run. The floor stays last.
const STEPS: [Step; 2] = [Step::Terrain, Step::Floor];

/// Makes the blocks of the given columns of a world, step by step, and hands
/// each block to `put` as its place and block id. A later block at the same
/// place replaces an earlier one. A column is (x, z) in blocks;
/// `lowest_level` is the world's lowest level. A place that is not handed to
/// `put` is left as it is.
pub fn generate(
    seed: WorldSeed,
    columns: &[IVec2],
    lowest_level: i32,
    mut put: impl FnMut(IVec3, &'static str),
) {
    for step in STEPS {
        match step {
            Step::Terrain => write_terrain(seed, columns, &mut put),
            Step::Floor => write_floor(seed, columns, lowest_level, &mut put),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The bedrock id (`game-mechanics/BLOCKS.md`, Ids).
    const BEDROCK_ID: &str = "wanderlands:bedrock";
    /// The lowest level (`game-mechanics/WORLD.md`, World height).
    const LEVEL_0: i32 = 0;

    /// The columns of one chunk of 16 by 16 blocks (`game-mechanics/WORLD.md`,
    /// Chunks), at chunk (-1, 2).
    fn chunk_columns() -> Vec<IVec2> {
        (-16..0)
            .flat_map(|x| (32..48).map(move |z| IVec2::new(x, z)))
            .collect()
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
            generate(WorldSeed::chosen(value), &columns, LEVEL_0, |pos, id| {
                written.push((pos, id));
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

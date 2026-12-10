//! The floor of the world: the bottom layer of every column is bedrock
//! (`specification/WORLD.md`, Bedrock; `game-mechanics/WORLD.md`, World
//! height: bedrock is at level 0, the lowest level).
//!
//! The floor uses no random numbers: every column of every seed has bedrock
//! at its lowest level, so the floor is the same on every platform for the
//! same seed. Only the lowest level is decided here; every other level is
//! left to the other steps of world making.

use bevy::math::{IVec2, IVec3};

use crate::blocks::kinds::bedrock::BEDROCK;

use super::seed::WorldSeed;

/// The id of the block at the lowest level of a column of a world: bedrock,
/// for every column of every seed.
pub fn floor_block(_seed: WorldSeed, _column: IVec2) -> &'static str {
    BEDROCK.id
}

/// Writes the floor of the given columns of a world: hands `put` the place at
/// `lowest_level` of each column, with the floor block's id. Nothing else is
/// written. A column is (x, z) in blocks; `lowest_level` is the world's
/// lowest level.
pub fn write_floor(
    seed: WorldSeed,
    columns: &[IVec2],
    lowest_level: i32,
    mut put: impl FnMut(IVec3, &'static str),
) {
    for &column in columns {
        put(
            IVec3::new(column.x, lowest_level, column.y),
            floor_block(seed, column),
        );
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

    /// Seeds spread over the whole range, the ends included.
    const SAMPLE_SEEDS: [u64; 6] = [0, 1, 42, 0x0123_4567_89ab_cdef, u64::MAX - 1, u64::MAX];

    /// Columns near the origin, across chunk borders, far away and at the
    /// ends of the coordinate range.
    fn sample_columns() -> Vec<IVec2> {
        let coords = [
            i32::MIN,
            -1_000_000,
            -17,
            -16,
            -1,
            0,
            1,
            15,
            16,
            999,
            i32::MAX,
        ];
        coords
            .iter()
            .flat_map(|&x| coords.iter().map(move |&z| IVec2::new(x, z)))
            .collect()
    }

    // Acceptance: every column has bedrock at level 0, for every seed.
    #[test]
    fn every_column_of_every_seed_has_bedrock_at_its_floor() {
        for value in SAMPLE_SEEDS {
            let seed = WorldSeed::chosen(value);
            for column in sample_columns() {
                assert_eq!(
                    floor_block(seed, column),
                    BEDROCK_ID,
                    "seed {value}, column {column}"
                );
            }
        }
    }

    // Differential check against a plain reference (rule 53): the floor of
    // a set of columns is one bedrock block at level 0 in each column, and
    // nothing else.
    #[test]
    fn writing_the_floor_puts_bedrock_at_level_0_of_each_column_and_nothing_else() {
        let columns = sample_columns();
        for value in SAMPLE_SEEDS {
            let mut written = Vec::new();
            write_floor(WorldSeed::chosen(value), &columns, LEVEL_0, |pos, id| {
                written.push((pos, id));
            });
            let reference: Vec<(IVec3, &str)> = columns
                .iter()
                .map(|c| (IVec3::new(c.x, LEVEL_0, c.y), BEDROCK_ID))
                .collect();
            assert_eq!(written, reference, "seed {value}");
        }
    }

    // Acceptance: the same seed gives the same floor on every platform. The
    // floor reads no random stream, so it does not depend on the seed at
    // all; a floor written on other threads is the same.
    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "starts threads, which the web version cannot start"
    )]
    fn the_same_seed_gives_the_same_floor_on_any_thread() {
        let columns = sample_columns();
        let floor = |value: u64| {
            let mut written = Vec::new();
            write_floor(WorldSeed::chosen(value), &columns, LEVEL_0, |pos, id| {
                written.push((pos, id));
            });
            written
        };
        let alone: Vec<_> = SAMPLE_SEEDS.iter().map(|&v| floor(v)).collect();
        let on_threads: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = SAMPLE_SEEDS
                .iter()
                .map(|&v| scope.spawn(move || floor(v)))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_default())
                .collect()
        });
        assert_eq!(alone, on_threads);
    }
}

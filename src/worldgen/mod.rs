//! World generation: the world seed and the blocks made from it.

#[cfg(test)]
mod block_draws;
pub mod example;
pub mod floor;
pub mod generate;
pub mod noise;
pub mod seed;
pub mod terrain;

pub use example::{EXAMPLE_BOTTOM_LEVEL, EXAMPLE_WIDTH, ExampleBlock, example_world};
pub use floor::{floor_block, write_floor};
pub use generate::generate;
pub use seed::{RandomSeedError, SeedStream, WorldSeed};
pub use terrain::{SEA_LEVEL, spawn_column};

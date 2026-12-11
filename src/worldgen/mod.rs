//! World generation: the world seed and the blocks made from it.

#[cfg(test)]
mod block_draws;
pub mod example;
pub mod floor;
pub mod generate;
pub mod seed;

pub use example::{EXAMPLE_WIDTH, ExampleBlock, example_world};
pub use floor::{floor_block, write_floor};
pub use generate::generate;
pub use seed::{RandomSeedError, SeedStream, WorldSeed};

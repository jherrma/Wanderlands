//! World generation: the world seed and, later, the terrain made from it.

#[cfg(test)]
mod block_draws;
pub mod seed;

pub use seed::{RandomSeedError, SeedStream, WorldSeed};

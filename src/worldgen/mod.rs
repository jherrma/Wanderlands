//! World generation: the world seed and, later, the terrain made from it.

pub mod seed;

pub use seed::{RandomSeedError, SeedStream, WorldSeed};

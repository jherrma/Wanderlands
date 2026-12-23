//! What creatures need of the world they live in. The world area implements
//! it for the world it shows.

use bevy::prelude::*;

use crate::blocks::access::BlockAccess;
use crate::inventory::drops::ItemWorld;
use crate::light::place::PlaceLight;
use crate::player::ground::Ground;
use crate::worldgen::{Tuning, WorldSeed};

/// The world creatures live in, and leave their drops in.
pub trait CreatureWorld: Ground + BlockAccess + ItemWorld {
    /// Whether the chunk that holds the column of `pos` is made now. Nothing
    /// is known of the blocks of any other.
    fn is_loaded(&self, pos: IVec3) -> bool;
    /// The made chunks whose neighbours are all made too, so that the blocks
    /// and the light everywhere in them are known, nearest to a player first.
    fn settled_chunks(&self) -> Vec<IVec2>;
    /// The lowest level of the world.
    fn lowest(&self) -> i32;
    /// A level at or above the highest block of the column (x, z).
    fn highest_in(&self, column: IVec2) -> i32;
    /// The light at `pos`, apart from the time of day.
    fn light_at(&self, pos: IVec3) -> PlaceLight;
    /// What the land is made from, which tells the biome of every column.
    fn land(&self) -> (WorldSeed, Tuning);
}

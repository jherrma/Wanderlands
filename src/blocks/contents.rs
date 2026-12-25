//! What the furnaces and chests of the made chunks hold. It goes with their
//! chunk: as a chunk is unloaded, what it held is taken out, and put back when
//! the chunk is made again ([`BlockContents::take_chunk`]).

use std::collections::{HashMap, HashSet};

use bevy::math::{IVec2, IVec3};
use bevy::prelude::Resource;

use super::kinds::chest::{CHEST_SLOTS, Chest, ChestPlaces};
use super::kinds::furnace::Furnace;
use crate::items::stack::ItemStack;
use crate::world::block_world::{BlockWorld, HIGHEST_LEVEL, LOWEST_LEVEL};

/// What the furnaces and chests of one chunk hold, each with its place in the
/// world.
#[derive(Debug, Clone, Default)]
pub struct ChunkContents {
    pub furnaces: Vec<(IVec3, Furnace)>,
    pub chests: Vec<(IVec3, Chest)>,
}

impl ChunkContents {
    /// Whether it has neither a furnace nor a chest.
    pub fn is_empty(&self) -> bool {
        self.furnaces.is_empty() && self.chests.is_empty()
    }
}

/// What the furnaces and chests of the made chunks hold.
#[derive(Resource, Debug, Default)]
pub struct BlockContents {
    chunks: HashMap<IVec2, ChunkContents>,
}

/// The chunk that holds `place`; `None` for a place outside the world.
fn chunk_with(place: IVec3) -> Option<IVec2> {
    let chunk = BlockWorld::chunk_of(place);
    let inside = (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&place.y);
    BlockWorld::chunk_corner(chunk)
        .filter(|_| inside)
        .map(|_| chunk)
}

/// The one of `held` at `place`, to change; a new one when there is none yet.
fn at_mut<T: Default>(held: &mut Vec<(IVec3, T)>, place: IVec3) -> Option<&mut T> {
    let index = match held.iter().position(|(at, _)| *at == place) {
        Some(index) => index,
        None => {
            held.push((place, T::default()));
            held.len() - 1
        }
    };
    held.get_mut(index).map(|(_, it)| it)
}

/// Takes the one of `held` at `place` out.
fn take_at<T>(held: &mut Vec<(IVec3, T)>, place: IVec3) -> Option<T> {
    let index = held.iter().position(|(at, _)| *at == place)?;
    Some(held.remove(index).1)
}

impl BlockContents {
    /// The furnace at `place` in a made chunk, if it holds or held something.
    pub fn furnace(&self, place: IVec3) -> Option<&Furnace> {
        let furnaces = &self.chunks.get(&chunk_with(place)?)?.furnaces;
        furnaces
            .iter()
            .find(|(at, _)| *at == place)
            .map(|(_, it)| it)
    }

    /// The furnace at `place` in a made chunk, to change; an empty, cold
    /// one when none is known there yet. `None` for a place outside the
    /// world's height.
    pub fn furnace_mut(&mut self, place: IVec3) -> Option<&mut Furnace> {
        let chunk = self.chunks.entry(chunk_with(place)?).or_default();
        at_mut(&mut chunk.furnaces, place)
    }

    /// Takes the furnace at `place` out: the furnace block there is gone.
    pub fn take_furnace(&mut self, place: IVec3) -> Option<Furnace> {
        take_at(
            &mut self.chunks.get_mut(&chunk_with(place)?)?.furnaces,
            place,
        )
    }

    /// The chest at `place` in a made chunk, if it holds or held something. A
    /// chest that was never clicked in has none; one without an entry is empty.
    pub fn chest(&self, place: IVec3) -> Option<&Chest> {
        let chests = &self.chunks.get(&chunk_with(place)?)?.chests;
        chests.iter().find(|(at, _)| *at == place).map(|(_, it)| it)
    }

    /// The chest at `place` in a made chunk, to change; an empty one when none
    /// is known there yet. `None` for a place outside the world's height.
    pub fn chest_mut(&mut self, place: IVec3) -> Option<&mut Chest> {
        let chunk = self.chunks.entry(chunk_with(place)?).or_default();
        at_mut(&mut chunk.chests, place)
    }

    /// What the slot `slot` of the chest at `places` holds, counted over both
    /// halves of a large one, the upper rows first.
    pub fn chest_slot(&self, places: ChestPlaces, slot: usize) -> Option<&ItemStack> {
        let place = places.iter().nth(slot / CHEST_SLOTS)?;
        self.chest(place)?.slots.get(slot % CHEST_SLOTS)?.as_ref()
    }

    /// Changes the slots of the chest at `places` with `change`, which gets
    /// those of both halves of a large one, the upper rows first. Does nothing
    /// for a place outside the world's height.
    pub fn change_chest(
        &mut self,
        places: ChestPlaces,
        change: impl FnOnce(&mut [Option<ItemStack>]),
    ) {
        let mut slots = Vec::with_capacity(places.slots());
        for place in places.iter() {
            // The halves of a large chest are at one height, so either both
            // have slots or neither has.
            let Some(chest) = self.chest_mut(place) else {
                return;
            };
            slots.extend(std::mem::take(&mut chest.slots));
        }
        change(&mut slots);
        let mut slots = slots.into_iter();
        for place in places.iter() {
            if let Some(chest) = self.chest_mut(place) {
                for (slot, stack) in chest.slots.iter_mut().zip(slots.by_ref()) {
                    *slot = stack;
                }
            }
        }
    }

    /// Takes the chest at `place` out: the chest block there is gone.
    pub fn take_chest(&mut self, place: IVec3) -> Option<Chest> {
        take_at(&mut self.chunks.get_mut(&chunk_with(place)?)?.chests, place)
    }

    /// Every furnace in the made chunks, with its place in the world.
    pub fn furnaces_mut(&mut self) -> impl Iterator<Item = (IVec3, &mut Furnace)> {
        (self.chunks.values_mut())
            .flat_map(|chunk| chunk.furnaces.iter_mut())
            .map(|(place, furnace)| (*place, furnace))
    }

    /// What the furnaces and chests of `chunk` hold, if it has any that hold or
    /// held something.
    pub fn chunk(&self, chunk: IVec2) -> Option<&ChunkContents> {
        self.chunks.get(&chunk)
    }

    /// Takes out what the furnaces and chests of `chunk` hold.
    pub fn take_chunk(&mut self, chunk: IVec2) -> ChunkContents {
        self.chunks.remove(&chunk).unwrap_or_default()
    }

    /// Puts back what the furnaces and chests of `chunk` hold.
    pub fn put_chunk(&mut self, chunk: IVec2, contents: ChunkContents) {
        self.chunks.insert(chunk, contents);
    }

    /// Forgets what the furnaces and chests hold of every chunk that is not in
    /// `chunks`.
    pub fn keep_only(&mut self, chunks: &HashSet<IVec2>) {
        self.chunks.retain(|chunk, _| chunks.contains(chunk));
    }
}

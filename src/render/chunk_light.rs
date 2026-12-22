//! The light on the faces of one chunk, from blocks (issue #219) and from the
//! sky (issue #189): worked out when the chunk is drawn, from the blocks of the
//! chunk and of every block around it near enough for light to reach a face of
//! the chunk from there (`crate::light`). The light from the sky is the one by
//! day: how it shows at another time is worked out as the faces are lit
//! (`super::block_light`), so no chunk is drawn again as the day goes on.

use std::sync::Arc;

use bevy::prelude::*;

use crate::light::place::{REACH, read_places};
use crate::light::{BRIGHTEST, BlockLight, LightPlace};
use crate::worldgen::seed::SplitMix64;

use super::flat_world::{CHUNK_SIDE, DrawnWorld};

/// How many blocks beyond each side of a chunk its faces look: one.
const FACES_AROUND: i32 = 1;

/// The lowest and the highest place of the box `around` blocks around `chunk`
/// of `world`, up to one level above the highest block of every chunk it
/// touches: from there up lies only air. `None` where the box would leave the
/// range of block coordinates.
pub(super) fn box_around(
    world: &impl DrawnWorld,
    chunk: IVec2,
    around: i32,
) -> Option<(IVec3, IVec3)> {
    let corner = chunk.checked_mul(IVec2::splat(CHUNK_SIDE))?;
    let low = corner.checked_sub(IVec2::splat(around))?;
    let high = corner.checked_add(IVec2::splat(CHUNK_SIDE - 1 + around))?;
    let first = low.div_euclid(IVec2::splat(CHUNK_SIDE));
    let last = high.div_euclid(IVec2::splat(CHUNK_SIDE));
    let top = (first.y..=last.y)
        .flat_map(|z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
        .map(|chunk| world.chunk_highest(chunk))
        .max()?
        .checked_add(1)?;
    let lowest = world.lowest_level().max(0);
    (top >= lowest).then_some((
        IVec3::new(low.x, lowest, low.y),
        IVec3::new(high.x, top, high.y),
    ))
}

/// Whether `pos` lies in `chunk` or at most `around` blocks beside it, at any
/// height.
pub(super) fn lies_around(chunk: IVec2, pos: IVec3, around: i32) -> bool {
    let side = i64::from(CHUNK_SIDE);
    let at = pos.as_i64vec3().xz() - chunk.as_i64vec2() * side;
    let around = i64::from(around);
    at.min_element() >= -around && at.max_element() < side + around
}

/// Whether the light on the faces of `chunk` is worked out from the block at
/// `pos`, among others.
pub(super) fn looks_at(chunk: IVec2, pos: IVec3) -> bool {
    lies_around(chunk, pos, FACES_AROUND + REACH)
}

/// Whether the light kept around `chunk` holds the place `pos`
/// ([`ChunkLight::of`]).
pub(super) fn keeps(chunk: IVec2, pos: IVec3) -> bool {
    lies_around(chunk, pos, FACES_AROUND + 1)
}

/// A number for the place `pos`: a set of places is told from another by the
/// numbers of its places taken together, so a place can be added to it or
/// taken away without looking at the others.
pub(super) fn place_mark(pos: IVec3) -> u64 {
    let place = u64::from(pos.x as u32) | u64::from(pos.z as u32) << 32;
    let level = SplitMix64(u64::from(pos.y as u32)).next_u64();
    SplitMix64(place ^ level).next_u64()
}

/// The light at one place a face looks at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Lit {
    /// The light level from blocks.
    pub(super) blocks: u8,
    /// How many levels the light from the sky by day is below the one in the
    /// open: 0 in the open.
    pub(super) lost: u8,
}

impl Lit {
    /// The brighter of the two lights, each part for itself.
    pub(super) fn or(self, other: Self) -> Self {
        Self {
            blocks: self.blocks.max(other.blocks),
            lost: self.lost.min(other.lost),
        }
    }
}

/// The light around one chunk.
#[derive(Clone)]
pub(super) struct ChunkLight {
    /// The light from blocks; `None` where no block near enough gives light.
    blocks: Option<BlockLight>,
    /// The light from the sky by day.
    sky: BlockLight,
    /// A number for the light at every place the faces of the chunk look
    /// at: two drawings of a chunk with the same number light its faces
    /// alike.
    mark: u64,
}

impl ChunkLight {
    /// The light at the places the faces of `chunk` of `world` look at. `None`
    /// where the box would leave the range of block coordinates.
    pub(super) fn of(world: &impl DrawnWorld, chunk: IVec2) -> Option<Self> {
        let (min, max) = box_around(world, chunk, FACES_AROUND + REACH)?;
        let size = max - min + IVec3::ONE;
        let places = read_places(world, min, max);
        // Kept with one block more on every side than the faces look at, for
        // [`BlockLight::levels_after`].
        let beyond = IVec3::new(REACH - 1, 0, REACH - 1);
        let kept = |light: BlockLight| light.within(min + beyond, max - beyond);
        let blocks = if places.iter().any(|place| place.gives > 0) {
            Some(kept(BlockLight::spread(min, size, &places)?))
        } else {
            None
        };
        let mut light = Self {
            blocks,
            sky: kept(BlockLight::from_sky(min, size, &places)?),
            mark: 0,
        };
        // The light from blocks goes on above the box, where only air lies:
        // it counts too, so that the height of the box does not.
        let top = max.y + if light.blocks.is_some() { REACH } else { 0 };
        for y in min.y..=top {
            for z in min.z + REACH..=max.z - REACH {
                for x in min.x + REACH..=max.x - REACH {
                    light.mark ^= light.mark_at(IVec3::new(x, y, z));
                }
            }
        }
        Some(light)
    }

    /// The light after the blocks at `places` of `world`, in `chunk` or beside
    /// its edge, changed and no others, and whether it is as before at every
    /// other place the faces of `chunk` look at.
    pub(super) fn after(
        mut self: Arc<Self>,
        world: &impl DrawnWorld,
        chunk: IVec2,
        places: &[IVec3],
    ) -> (Option<Arc<Self>>, bool) {
        if let Some(lights) = self.lights_after(world, places) {
            Arc::make_mut(&mut self).take_over(chunk, places, &lights);
            return (Some(self), true);
        }
        let now = Self::of(world, chunk).map(Arc::new);
        let same = now
            .as_ref()
            .is_some_and(|now| now.mark_but(chunk, places) == self.mark_but(chunk, places));
        (now, same)
    }

    /// The light at each of `places` after the blocks there changed and no
    /// others, where the light at every other place, also far from the chunk,
    /// stays as it is; `None` where it changes, or may
    /// ([`BlockLight::levels_after`]).
    pub(super) fn lights_after(
        &self,
        world: &impl DrawnWorld,
        places: &[IVec3],
    ) -> Option<Vec<Lit>> {
        let place = |pos: IVec3| {
            let read = read_places(world, pos, pos);
            read.first().copied().unwrap_or(LightPlace::AIR)
        };
        let blocks = match &self.blocks {
            Some(blocks) => blocks.levels_after(places, place)?,
            None if places.iter().all(|pos| place(*pos).gives == 0) => vec![0; places.len()],
            None => return None,
        };
        let sky = self.sky.levels_after(places, place)?;
        let lit = |(blocks, sky)| Lit {
            blocks,
            lost: BRIGHTEST.saturating_sub(sky),
        };
        Some(blocks.into_iter().zip(sky).map(lit).collect())
    }

    /// Keeps `lights` as the light at `places`, whose blocks changed: those
    /// near enough to `chunk`, the chunk this light is around.
    pub(super) fn take_over(&mut self, chunk: IVec2, places: &[IVec3], lights: &[Lit]) {
        for (&pos, lit) in places.iter().zip(lights) {
            let looked_at = lies_around(chunk, pos, FACES_AROUND);
            if looked_at {
                self.mark ^= self.mark_at(pos);
            }
            if let Some(blocks) = &mut self.blocks {
                blocks.set(pos, lit.blocks);
            }
            self.sky.set(pos, BRIGHTEST.saturating_sub(lit.lost));
            if looked_at {
                self.mark ^= self.mark_at(pos);
            }
        }
    }

    /// The light at `pos`.
    pub(super) fn at(&self, pos: IVec3) -> Lit {
        Lit {
            blocks: self.blocks.as_ref().map_or(0, |light| light.at(pos)),
            lost: BRIGHTEST.saturating_sub(self.sky.at(pos)),
        }
    }

    /// What the light at `pos` adds to the number for the light of the chunk:
    /// nothing in the open without light from blocks, so that the open air
    /// above the box does not count.
    fn mark_at(&self, pos: IVec3) -> u64 {
        let lit = self.at(pos);
        if lit == Lit::default() {
            return 0;
        }
        let levels = u64::from(lit.blocks) | u64::from(lit.lost) << 8;
        SplitMix64(place_mark(pos) ^ levels).next_u64()
    }

    /// The number for the light at every place the faces of `chunk` look at
    /// but `places`.
    fn mark_but(&self, chunk: IVec2, places: &[IVec3]) -> u64 {
        places
            .iter()
            .filter(|pos| lies_around(chunk, **pos, FACES_AROUND))
            .fold(self.mark, |mark, pos| mark ^ self.mark_at(*pos))
    }

    /// A number for the light at every place the faces of the chunk look at
    /// ([`ChunkLight::of`]); 0 where it is not known.
    pub(super) fn mark_of(light: Option<&Self>) -> u64 {
        light.map_or(0, |light| light.mark)
    }
}

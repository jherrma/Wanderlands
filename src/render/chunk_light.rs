//! The light from blocks on the faces of one chunk (issue #219): worked out
//! when the chunk is drawn, from the blocks of the chunk and of every block
//! around it near enough for its light to reach a face of the chunk
//! (`crate::light`).

use bevy::prelude::*;

use crate::light::{BRIGHTEST, BlockLight, Gives, LightPlace, dimming, gives, lets_light_through};

use super::flat_world::{CHUNK_SIDE, DrawnWorld};

/// How many blocks beyond each side of a chunk its faces look: one.
const FACES_AROUND: i32 = 1;

/// How many blocks beyond the places the faces of a chunk look at a block's
/// light can come from: the reach of the brightest light.
const REACH: i32 = BRIGHTEST as i32 - 1;

/// The light from blocks around one chunk.
pub(super) struct ChunkLight {
    light: BlockLight,
    /// A number for the light at every place the faces of the chunk look
    /// at: two drawings of a chunk with the same number light its faces
    /// alike.
    mark: u64,
}

impl ChunkLight {
    /// The light from blocks at the places the faces of `chunk` of `world`
    /// look at. `None` where no block near enough gives light, or where the
    /// box would leave the range of block coordinates.
    pub(super) fn of(world: &impl DrawnWorld, chunk: IVec2) -> Option<Self> {
        let corner = chunk.checked_mul(IVec2::splat(CHUNK_SIDE))?;
        let around = FACES_AROUND + REACH;
        let low = corner.checked_sub(IVec2::splat(around))?;
        let high = corner.checked_add(IVec2::splat(CHUNK_SIDE - 1 + around))?;
        let first = low.div_euclid(IVec2::splat(CHUNK_SIDE));
        let last = high.div_euclid(IVec2::splat(CHUNK_SIDE));
        // Above the highest block of every chunk the box touches lies only
        // air: one level of it carries every light that could pass above.
        let top = (first.y..=last.y)
            .flat_map(|z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
            .map(|chunk| world.chunk_highest(chunk))
            .max()?
            .checked_add(1)?;
        let lowest = world.lowest_level().max(0);
        if top < lowest {
            return None;
        }
        let min = IVec3::new(low.x, lowest, low.y);
        let max = IVec3::new(high.x, top, high.y);
        let size = max - min + IVec3::ONE;
        let (sx, sz) = (size.x as usize, size.z as usize);
        let mut places = Vec::new();
        // The places whose light follows their block's state, asked of the
        // world once the box is read.
        let mut by_state = Vec::new();
        // Neighbouring blocks are mostly of one kind, and the same id is
        // the same text in memory: its kind is asked only where it changes.
        let mut last: Option<(&str, Gives, bool, u8)> = None;
        world.each_cell(min, max, |cell| {
            let Some(id) = cell.id else {
                places.push(LightPlace::AIR);
                return;
            };
            let (gives, passes, dims) = match last {
                Some((known, gives, passes, dims)) if std::ptr::eq(known, id) => {
                    (gives, passes, dims)
                }
                _ => {
                    let found = (gives(id), lets_light_through(id), dimming(id));
                    last = Some((id, found.0, found.1, found.2));
                    found
                }
            };
            let gives = match gives {
                Gives::Nothing => 0,
                Gives::Always(level) => level,
                Gives::ByState => {
                    by_state.push(places.len());
                    0
                }
            };
            places.push(LightPlace {
                gives,
                passes,
                dims,
            });
        });
        let layer = sx * sz;
        for at in by_state {
            let (y, column) = (at / layer, at % layer);
            let pos = min + IVec3::new((column % sx) as i32, y as i32, (column / sx) as i32);
            if let Some(place) = places.get_mut(at) {
                place.gives = world.light_given(pos);
            }
        }
        if places.iter().all(|place| place.gives == 0) {
            return None;
        }
        let light = BlockLight::spread(min, size, &places)?;
        if !light.any() {
            return None;
        }
        // The number of the light at the places the faces look at.
        let mut mark: u64 = 0xcbf2_9ce4_8422_2325;
        let from = corner - IVec2::splat(FACES_AROUND);
        let to = corner + IVec2::splat(CHUNK_SIDE - 1 + FACES_AROUND);
        for y in lowest..=top {
            for z in from.y..=to.y {
                for x in from.x..=to.x {
                    let level = light.at(IVec3::new(x, y, z));
                    mark = (mark ^ u64::from(level)).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        Some(Self { light, mark })
    }

    /// The light from blocks at `pos`.
    pub(super) fn at(&self, pos: IVec3) -> u8 {
        self.light.at(pos)
    }

    /// A number for the light at every place the faces of the chunk look at
    /// ([`ChunkLight::of`]); 0 for a chunk no block lights.
    pub(super) fn mark_of(light: Option<&Self>) -> u64 {
        light.map_or(0, |light| light.mark)
    }
}

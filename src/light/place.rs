//! The light level of one place of a world (`game-mechanics/LIGHT.md`),
//! worked out from the blocks around it when it is asked for, and the reading
//! of a box of a world for working out light in it.

use bevy::prelude::*;

use super::world::LitWorld;
use super::{
    BRIGHTEST, BlockLight, Gives, LightPlace, dimming, gives, lets_light_through, light_level,
    sky_level, torch_light,
};
use crate::blocks::kinds::snow::SNOW_ID;
use crate::world::block_world::CHUNK_WIDTH;

/// How many blocks from a place light can come from: the reach of the
/// brightest light.
pub const REACH: i32 = BRIGHTEST as i32 - 1;

/// The light at one place, apart from the time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceLight {
    /// The light from the sky by day.
    pub sky_by_day: u8,
    /// The light from blocks.
    pub blocks: u8,
}

impl PlaceLight {
    /// The light of the open sky by day, and none from blocks.
    pub const OPEN: Self = Self {
        sky_by_day: BRIGHTEST,
        blocks: 0,
    };
    /// No light at all.
    pub const DARK: Self = Self {
        sky_by_day: 0,
        blocks: 0,
    };

    /// The light at `pos` of `world`. Chunks that are not made count as air,
    /// and below the world's lowest level it is dark. `None` where the box
    /// around the place would leave the range of block coordinates.
    pub fn of(world: &impl LitWorld, pos: IVec3) -> Option<Self> {
        Self::of_all(world, &[pos])?.first().copied()
    }

    /// The light at each of `places`, as [`PlaceLight::of`] gives it, worked
    /// out in one box around them all: for places close together.
    pub fn of_all(world: &impl LitWorld, places: &[IVec3]) -> Option<Vec<Self>> {
        let Some(low) = places.iter().copied().reduce(IVec3::min) else {
            return Some(Vec::new());
        };
        let high = places.iter().copied().fold(low, IVec3::max);
        let min = low.checked_sub(IVec3::splat(REACH))?;
        let max = high.checked_add(IVec3::splat(REACH))?;
        let [first, last] = [min, max].map(|at| at.xz().div_euclid(IVec2::splat(CHUNK_WIDTH)));
        // Above the highest block around lies only air, open to the sky.
        let top = (first.y..=last.y)
            .flat_map(|z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
            .map(|chunk| world.chunk_highest(chunk))
            .max()?
            .checked_add(1)?;
        let min = min.with_y(min.y.max(world.lowest_level()));
        let max = max.with_y(top.max(high.y));
        if high.y < min.y {
            return Some(vec![Self::DARK; places.len()]);
        }
        let size = max - min + IVec3::ONE;
        let blocks = read_places(world, min, max);
        let sky = BlockLight::from_sky(min, size, &blocks)?;
        let blocks = BlockLight::spread(min, size, &blocks)?;
        let light = |&pos: &IVec3| {
            if pos.y < min.y {
                return Self::DARK;
            }
            Self {
                sky_by_day: sky.at(pos),
                blocks: blocks.at(pos),
            }
        };
        Some(places.iter().map(light).collect())
    }

    /// The light level of the place while the open sky has `open_sky`
    /// ([`super::open_sky_level`]).
    pub fn level(self, open_sky: u8) -> u8 {
        light_level(sky_level(self.sky_by_day, open_sky), self.blocks)
    }
}

/// The light of a torch on its own, and the box it was worked out in.
pub struct TorchLight {
    pub light: BlockLight,
    /// The lowest and the highest place of the box.
    pub min: IVec3,
    pub max: IVec3,
    /// What the box holds, as [`read_places`] gives it, but with no block that
    /// gives light except the torch.
    pub places: Vec<LightPlace>,
}

/// The light that a torch at `place` of `world` gives, on its own: without the
/// light of the blocks there and of the sky. It is worked out in a box of
/// `around` blocks on every side, at least [`REACH`]. `None` where the box
/// would leave the range of block coordinates, and below the world's lowest
/// level.
pub fn light_of_torch(world: &impl LitWorld, place: IVec3, around: i32) -> Option<TorchLight> {
    let min = place.checked_sub(IVec3::splat(around))?;
    let min = min.with_y(min.y.max(world.lowest_level()));
    let max = place.checked_add(IVec3::splat(around))?;
    let size = max - min + IVec3::ONE;
    let mut places = read_places(world, min, max);
    for place in &mut places {
        place.gives = 0;
    }
    let at = place - min;
    let index = usize::try_from((at.y * size.z + at.z) * size.x + at.x).ok()?;
    places.get_mut(index)?.gives = torch_light();
    Some(TorchLight {
        light: BlockLight::spread(min, size, &places)?,
        min,
        max,
        places,
    })
}

/// The place whose light a player whose feet are at `feet` stands in: the
/// block the feet are in, or the one above it where light neither passes nor
/// comes from there, as in stairs.
pub fn standing_place(world: &impl LitWorld, feet: Vec3) -> IVec3 {
    let block = feet.floor().as_ivec3();
    let place = block_at(world, block);
    if place.passes || place.gives > 0 {
        block
    } else {
        block.saturating_add(IVec3::Y)
    }
}

/// What working out light needs of every block of the box of `world` from
/// `min` to `max`, both included, x fastest, then z, then y.
pub fn read_places(world: &impl LitWorld, min: IVec3, max: IVec3) -> Vec<LightPlace> {
    let size = max - min + IVec3::ONE;
    let (sx, sz) = (size.x as usize, size.z as usize);
    let mut places = Vec::new();
    // The places whose light follows their block's state, a furnace or snow,
    // asked of the world once the box is read.
    let mut by_state = Vec::new();
    // Neighbouring blocks are mostly of one kind, and the same id is
    // the same text in memory: its kind is asked only where it changes.
    let mut last: Option<(&str, LightPlace, bool)> = None;
    world.each_cell(min, max, |cell| {
        let Some(id) = cell.id else {
            places.push(LightPlace::AIR);
            return;
        };
        let (place, follows_state) = match last {
            Some((known, place, follows_state)) if std::ptr::eq(known, id) => {
                (place, follows_state)
            }
            _ => {
                let gives = gives(id);
                let place = LightPlace {
                    gives: match gives {
                        Gives::Always(level) => level,
                        Gives::Nothing | Gives::WhileLit(_) => 0,
                    },
                    passes: lets_light_through(id),
                    dims: dimming(id),
                };
                let follows_state = matches!(gives, Gives::WhileLit(_)) || id == SNOW_ID;
                last = Some((id, place, follows_state));
                (place, follows_state)
            }
        };
        if follows_state {
            by_state.push(places.len());
        }
        places.push(place);
    });
    let layer = sx * sz;
    for at in by_state {
        let (y, column) = (at / layer, at % layer);
        let pos = min + IVec3::new((column % sx) as i32, y as i32, (column / sx) as i32);
        if let Some(place) = places.get_mut(at) {
            place.gives = world.light_given(pos);
            // Snow as high as a full block lets no light pass
            // (`game-mechanics/LIGHT.md`, Light sources).
            place.passes &= world.top_height(pos) < 1.0;
        }
    }
    places
}

/// What working out light needs of the block at `pos` of `world`.
pub fn block_at(world: &impl LitWorld, pos: IVec3) -> LightPlace {
    let read = read_places(world, pos, pos);
    read.first().copied().unwrap_or(LightPlace::AIR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::LAVA_ID;
    use crate::blocks::kinds::snow::{MOST_LAYERS, layer_states};
    use crate::blocks::kinds::{door, torch};
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// A world with a roof of stone at level 150 over the columns from 8 to 40
    /// in both directions, high above the ground.
    fn roofed() -> MadeWorld {
        let mut world = MadeWorld::new(WorldSeed::chosen(1));
        for x in 0..3 {
            for z in 0..3 {
                world.make_chunk(IVec2::new(x, z));
            }
        }
        for x in 8..=40 {
            for z in 8..=40 {
                let roof = IVec3::new(x, 150, z);
                assert_eq!(world.set_block(roof, "wanderlands:block:stone"), Ok(()));
            }
        }
        world
    }

    #[test]
    fn light_passes_snow_until_it_is_as_high_as_a_full_block() {
        // game-mechanics/LIGHT.md, Light sources: thin snow, of 1 to 7
        // layers, lets light pass with no extra loss, snow of 8 layers none.
        // It lies in the middle of a roof, 17 blocks from the open.
        let mut world = roofed();
        let hole = IVec3::new(24, 150, 24);
        for (layers, level) in [(1, 15), (7, 15), (MOST_LAYERS, 0)] {
            let states = layer_states(layers);
            assert_eq!(world.set_block_with_states(hole, SNOW_ID, &states), Ok(()));
            let below = PlaceLight::of(&world, hole - IVec3::Y);
            let below = below.map(|light| light.sky_by_day);
            assert_eq!(below, Some(level), "below {layers} layers");
        }
    }

    #[test]
    fn a_torch_alone_gives_the_light_of_a_placed_one_and_nothing_else_does() {
        // specification/PLAYER.md, Light in hand: like a placed torch.
        let mut world = roofed();
        let torch = IVec3::new(24, 120, 24);
        for x in 22..=26 {
            for y in 118..=122 {
                let id = if (x, y) == (24, 120) {
                    door::ID
                } else {
                    "wanderlands:block:stone"
                };
                assert_eq!(world.set_block(IVec3::new(x, y, 26), id), Ok(()));
            }
        }
        let lava = torch - IVec3::X * 4;
        assert_eq!(world.set_block(lava, LAVA_ID), Ok(()));
        let alone = light_of_torch(&world, torch, REACH);
        assert_eq!(world.set_block(lava, "wanderlands:block:stone"), Ok(()));
        assert_eq!(world.set_block(torch, torch::ID), Ok(()));
        let around = || {
            (-15..=15).flat_map(|x| {
                (-3..=3).flat_map(move |y| (-3..=15).map(move |z| torch + IVec3::new(x, y, z)))
            })
        };
        let places: Vec<IVec3> = around().collect();
        let placed = PlaceLight::of_all(&world, &places);
        let placed: Option<Vec<u8>> =
            placed.map(|lights| lights.iter().map(|light| light.blocks).collect());
        let alone: Option<Vec<u8>> =
            alone.map(|light| places.iter().map(|pos| light.light.at(*pos)).collect());
        assert!(alone.is_some());
        assert_eq!(alone, placed);
    }

    #[test]
    fn a_roof_far_above_darkens_the_places_under_it_by_their_distance_from_the_open() {
        // game-mechanics/LIGHT.md: sky light drops by 1 for each block it
        // goes sideways under a roof, however high the roof is, and below the
        // world it is dark.
        let world = roofed();
        let sky = |x: i32| {
            let light = PlaceLight::of(&world, IVec3::new(x, 110, 24));
            light.map(|light| light.sky_by_day)
        };
        assert_eq!(sky(7), Some(15), "in the open, beside the roof");
        assert_eq!(sky(8), Some(14), "one block in");
        assert_eq!(sky(21), Some(1), "14 blocks in");
        assert_eq!(sky(22), Some(0), "15 blocks in");
        let below = IVec3::new(7, world.lowest_level() - 1, 24);
        let dark = PlaceLight::DARK;
        assert_eq!(PlaceLight::of(&world, below), Some(dark), "below the world");
        // Asked for together, each place has the light it has alone.
        let places = [
            IVec3::new(8, 110, 24),
            below,
            IVec3::new(21, 118, 20),
            IVec3::new(7, 110, 24),
        ];
        let alone: Option<Vec<_>> = places
            .map(|pos| PlaceLight::of(&world, pos))
            .into_iter()
            .collect();
        assert_eq!(PlaceLight::of_all(&world, &places), alone);
    }
}

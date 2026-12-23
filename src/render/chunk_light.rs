//! The light on the faces of one chunk, from blocks (issue #219) and from the
//! sky (issue #189): worked out when the chunk is drawn, from the blocks of the
//! chunk and of every block around it near enough for light to reach a face of
//! the chunk from there (`crate::light`). The light from the sky is the one by
//! day: how it shows at another time is worked out as the faces are lit
//! (`super::block_light`), so no chunk is drawn again as the day goes on.
//!
//! Some blocks let no light through and still show the faces behind them, as
//! stairs and a chest do: they fill only a part of their place, and the faces
//! around them are lit from past them. A face that looks into such a place
//! shows the brightest light beside the place, on the sides the block does not
//! close off: the back of stairs keeps the light outside a wall from the room
//! on their other side. A face that looks at a side the block closes off shows
//! the light of its own place instead ([`ChunkLight::before`]). That is only how
//! it is drawn; the light levels stay as they are.

use std::sync::Arc;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::blocks::kinds::door;
use crate::faces::FACES;
use crate::light::place::{PlaceLight, REACH, block_at, read_places};
use crate::light::{BRIGHTEST, BlockLight, PlaceLevel};
use crate::worldgen::seed::SplitMix64;

use super::box_faces::closes_side;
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

/// Whether a face that looks into the place `pos` of `world` shows the light
/// beside that place: the block there lets no light through, but the faces
/// behind it stay visible.
fn shows_light_beside(world: &impl DrawnWorld, pos: IVec3) -> bool {
    world.cell(pos).see_through && !block_at(world, pos).passes
}

/// Which sides of the block at `pos` of `world` it leaves open, in the order of
/// [`FACES`]: past them the light beside its place is seen. Snow, which has no
/// boxes, counts as open on every side.
fn open_sides(world: &impl DrawnWorld, pos: IVec3) -> [bool; 6] {
    let boxes = world.block_boxes(pos);
    FACES.map(|side| !closes_side(&boxes, side))
}

/// The places from `low` to `high` of `world` that show the light beside
/// them ([`shows_light_beside`]), each with the sides it shows it from.
/// `passes` tells whether light passes through a place.
fn showing_beside(
    world: &impl DrawnWorld,
    low: IVec3,
    high: IVec3,
    passes: impl Fn(IVec3) -> bool,
) -> HashMap<IVec3, [bool; 6]> {
    let mut showing = HashMap::default();
    let mut places = (low.y..=high.y).flat_map(|y| {
        (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| IVec3::new(x, y, z)))
    });
    world.each_cell(low, high, |cell| {
        if let Some(pos) = places.next()
            && cell.see_through
            && !passes(pos)
        {
            showing.insert(pos, open_sides(world, pos));
        }
    });
    showing
}

/// The six places beside `pos`.
fn beside(pos: IVec3) -> impl Iterator<Item = IVec3> {
    FACES.iter().map(move |face| pos.saturating_add(*face))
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
    /// No light at all.
    pub(super) const DARK: Self = Self {
        blocks: 0,
        lost: BRIGHTEST,
    };

    /// The brighter of the two lights, each part for itself.
    pub(super) fn or(self, other: Self) -> Self {
        Self {
            blocks: self.blocks.max(other.blocks),
            lost: self.lost.min(other.lost),
        }
    }

    /// The light a block that stands in the place `pos` of `world` and belongs
    /// to no chunk shows, worked out from the blocks around the place: as
    /// [`ChunkLight::at`] tells it where the light of the chunk is kept. That
    /// of the open where it is not known.
    pub(super) fn in_place(world: &impl DrawnWorld, pos: IVec3) -> Self {
        let own = |pos| {
            PlaceLight::of(world, pos).map(|light| Self {
                blocks: light.blocks,
                lost: BRIGHTEST.saturating_sub(light.sky_by_day),
            })
        };
        let brighter = |lit: Option<Self>, other: Option<Self>| match (lit, other) {
            (Some(lit), Some(other)) => Some(lit.or(other)),
            (lit, other) => lit.or(other),
        };
        let mut lit = own(pos);
        if shows_light_beside(world, pos) {
            let open = beside(pos).zip(open_sides(world, pos));
            lit = open
                .filter(|(_, open)| *open)
                .map(|(pos, _)| own(pos))
                .fold(lit, brighter);
        }
        lit.unwrap_or_default()
    }

    /// The light the face of the block at `pos` of `world` that looks towards
    /// `normal` shows, as the drawn land lights it (`super::flat_world`): that
    /// of the place in front of it; of the block's own place where a full block
    /// stands there, or one that closes off the side towards it; and the
    /// brighter of the two on a door. From `light`, the light kept around the
    /// block, or worked out from the blocks around where none is kept.
    pub(super) fn on_face(
        world: &impl DrawnWorld,
        pos: IVec3,
        normal: IVec3,
        light: Option<&ChunkLight>,
    ) -> Self {
        let beside = pos.saturating_add(normal);
        let own = || light.map_or_else(|| Self::in_place(world, pos), |light| light.at(pos));
        if world.is_solid(beside) && !world.see_through(beside) {
            return own();
        }
        let front = light.map_or_else(
            || {
                // As `ChunkLight::before`.
                let closed = shows_light_beside(world, beside)
                    && closes_side(&world.block_boxes(beside), -normal);
                Self::in_place(world, if closed { pos } else { beside })
            },
            |light| light.before(pos, normal),
        );
        if world.block_id(pos) == Some(door::ID) {
            front.or(own())
        } else {
            front
        }
    }
}

/// The light at a changed place, as [`ChunkLight::take_over`] keeps it.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChangedLight {
    blocks: PlaceLevel,
    sky: PlaceLevel,
}

impl ChangedLight {
    /// The light as the faces show it.
    fn lit(self) -> Lit {
        Lit {
            blocks: self.blocks.level,
            lost: BRIGHTEST.saturating_sub(self.sky.level),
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
    /// The places that show the light beside them ([`shows_light_beside`]),
    /// as far around the chunk as the light is kept, each with the sides it
    /// shows it from ([`open_sides`]).
    shows_beside: HashMap<IVec3, [bool; 6]>,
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
            shows_beside: showing_beside(world, min + beyond, max - beyond, |pos| {
                let at = pos - min;
                let read = ((at.y * size.z + at.z) * size.x + at.x) as usize;
                places.get(read).is_none_or(|place| place.passes)
            }),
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

    /// The light that a block giving the light level `level` at `place` of
    /// `world` would give, on its own: without the light of the blocks there
    /// and of the sky. `None` where the box around the place would leave the
    /// range of block coordinates, and below the world's lowest level.
    pub(super) fn of_one(world: &impl DrawnWorld, place: IVec3, level: u8) -> Option<Self> {
        let around = IVec3::splat(FACES_AROUND + REACH);
        let min = place.checked_sub(around)?;
        let min = min.with_y(min.y.max(world.lowest_level()));
        let max = place.checked_add(around)?;
        let size = max - min + IVec3::ONE;
        let index = |pos: IVec3| {
            let at = pos - min;
            usize::try_from((at.y * size.z + at.z) * size.x + at.x).ok()
        };
        let mut places = read_places(world, min, max);
        for place in &mut places {
            place.gives = 0;
        }
        places.get_mut(index(place)?)?.gives = level;
        Some(Self {
            blocks: Some(BlockLight::spread(min, size, &places)?),
            sky: BlockLight::spread(min, IVec3::ZERO, &[])?,
            shows_beside: showing_beside(world, min, max, |pos| {
                let read = index(pos).and_then(|index| places.get(index));
                read.is_none_or(|place| place.passes)
            }),
            mark: 0,
        })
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
            Arc::make_mut(&mut self).take_over(world, chunk, places, &lights);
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
    /// ([`BlockLight::levels_after`]), and where another place shows other
    /// light because one of `places` beside it has.
    pub(super) fn lights_after(
        &self,
        world: &impl DrawnWorld,
        places: &[IVec3],
    ) -> Option<Vec<ChangedLight>> {
        let place = |pos: IVec3| block_at(world, pos);
        let blocks = match &self.blocks {
            Some(blocks) => blocks.levels_after(places, place)?,
            None if places.iter().all(|pos| place(*pos).gives == 0) => {
                vec![PlaceLevel::default(); places.len()]
            }
            None => return None,
        };
        let sky = self.sky.levels_after(places, place)?;
        let lights = blocks.into_iter().zip(sky);
        let lights: Vec<_> = lights
            .map(|(blocks, sky)| ChangedLight { blocks, sky })
            .collect();
        let now = |pos: IVec3| {
            let changed = places.iter().position(|place| *place == pos);
            changed.map_or_else(|| self.level(pos), |index| lights[index].lit())
        };
        // Beside the light that is kept both are worked out without it, and
        // then they differ at least where the light shown there does.
        let others_stay = places
            .iter()
            .flat_map(|pos| beside(*pos))
            .filter(|pos| self.shows_beside.contains_key(pos) && !places.contains(pos))
            .all(|pos| self.shown(pos, now) == self.at(pos));
        others_stay.then_some(lights)
    }

    /// Keeps `lights` as the light at `places` of `world`, whose blocks changed:
    /// those near enough to `chunk`, the chunk this light is around.
    pub(super) fn take_over(
        &mut self,
        world: &impl DrawnWorld,
        chunk: IVec2,
        places: &[IVec3],
        lights: &[ChangedLight],
    ) {
        // The number without the changed places, whose light may show in one
        // another.
        self.mark = self.mark_but(chunk, places);
        for (&pos, light) in places.iter().zip(lights) {
            if let Some(blocks) = &mut self.blocks {
                blocks.set(pos, light.blocks);
            }
            self.sky.set(pos, light.sky);
            if keeps(chunk, pos) && shows_light_beside(world, pos) {
                self.shows_beside.insert(pos, open_sides(world, pos));
            } else {
                self.shows_beside.remove(&pos);
            }
        }
        self.mark = self.mark_but(chunk, places);
    }

    /// The light a face that looks into the place `pos` shows: the light there,
    /// or the brightest beside it, on the sides its block leaves open, where
    /// that is what the place shows ([`shows_light_beside`]).
    pub(super) fn at(&self, pos: IVec3) -> Lit {
        self.shown(pos, |pos| self.level(pos))
    }

    /// The light the place `pos` shows ([`ChunkLight::at`]) where the light at
    /// each place is `level`.
    fn shown(&self, pos: IVec3, level: impl Fn(IVec3) -> Lit) -> Lit {
        let own = level(pos);
        let Some(sides) = self.shows_beside.get(&pos) else {
            return own;
        };
        beside(pos)
            .zip(sides)
            .filter(|(_, open)| **open)
            .map(|(pos, _)| level(pos))
            .fold(own, Lit::or)
    }

    /// The light a face of the block at `pos` shows that looks towards `normal`:
    /// that of the place in front of it, or of its own place where the block in
    /// front closes off the side towards it, as stairs above it do.
    pub(super) fn before(&self, pos: IVec3, normal: IVec3) -> Lit {
        let front = pos.saturating_add(normal);
        let closed = self.shows_beside.get(&front).is_some_and(|sides| {
            let mut sides = FACES.iter().zip(sides);
            sides.any(|(side, open)| *side == -normal && !open)
        });
        self.at(if closed { pos } else { front })
    }

    /// The light at `pos` itself.
    fn level(&self, pos: IVec3) -> Lit {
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
    /// but `places`; from that number, the one with `places` again.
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

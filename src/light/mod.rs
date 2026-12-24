//! Light levels: the blocks that give light, the blocks light passes
//! through, how the light of blocks spreads to the places around them (issue
//! #219), and how the light of the sky reaches down and in from the open
//! (issue #189).
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Light,
//! Glass block, Obsidian, Furnace, Torch), `specification/FIRE.md`,
//! `specification/FLUIDS.md` (Lava) and `game-mechanics/LIGHT.md` (Light,
//! Light sources, Sky light and time of day). Light levels run from 0,
//! dark, to 15, the brightest. The light of a block is highest in its own
//! place and drops by 1 for each block of distance, counted along the three
//! axes and added up; it passes only through places that let light through.
//!
//! The light of the sky falls straight down from the open sky through air with
//! no loss. Where it goes sideways or upwards it drops by 1 for each block, and
//! from there on in every direction, straight down as well. Light passing
//! through a wooden door, open or closed, drops by [`DOOR_DIMMING`] more levels
//! than through air, through water or leaves by [`WATER_AND_LEAVES_DIMMING`]
//! and through a bed by [`BED_DIMMING`].
//!
//! Left open by the game spec, and so not here: whether lava, fire and tilled
//! dirt let light pass (`game-mechanics/BLOCKS.md`, Blocks: properties; here
//! they do not), and whether saplings and crops do (the same place, open
//! questions; here they do, as grass and flowers).

use bevy::math::IVec3;

pub mod in_hand;
pub mod place;
pub mod world;

use crate::blocks::family::{Family, family};
use crate::blocks::kinds::furnace;
use crate::blocks::state::BlockStates;
use crate::day_night::DAY_LENGTH_TICKS;
use crate::faces::FACES;

/// The brightest light level (`game-mechanics/LIGHT.md`, Light).
pub const BRIGHTEST: u8 = 15;

/// The light level a torch gives (`game-mechanics/LIGHT.md`, Light sources).
pub const TORCH_LIGHT: u8 = 14;

/// The light level lava gives, still and flowing
/// (`game-mechanics/LIGHT.md`, Light sources).
pub const LAVA_LIGHT: u8 = 15;

/// The light level fire gives (`game-mechanics/LIGHT.md`, Light sources).
pub const FIRE_LIGHT: u8 = 15;

/// How many more levels light drops passing through a wooden door than
/// through air (`game-mechanics/LIGHT.md`, Light).
pub const DOOR_DIMMING: u8 = 4;

/// How many more levels light drops passing through a block of water or of
/// leaves than through air (`game-mechanics/LIGHT.md`, Light sources).
pub const WATER_AND_LEAVES_DIMMING: u8 = 1;

/// How many more levels light drops passing through one of the two squares of
/// a bed than through air (`game-mechanics/LIGHT.md`, Light sources).
pub const BED_DIMMING: u8 = 1;

/// The light level of the open sky by night (`game-mechanics/LIGHT.md`, Sky
/// light and time of day).
pub const NIGHT_SKY_LEVEL: u8 = 4;

/// The tick of the day from which the light of the open sky falls, and how
/// many ticks it takes to fall to [`NIGHT_SKY_LEVEL`]; before the day's end
/// it takes as many to rise again (`game-mechanics/LIGHT.md`, Sky light and
/// time of day).
pub const DUSK_TICK: u32 = 12_000;
pub const TWILIGHT_TICKS: u32 = 2_000;

/// The light level of a place open to the sky at the tick of the day `tick`:
/// [`BRIGHTEST`] by day, [`NIGHT_SKY_LEVEL`] by night, and falling and rising
/// evenly between them. A value between two levels counts as the higher one.
pub fn open_sky_level(tick: u32) -> u8 {
    let lost = u32::from(BRIGHTEST - NIGHT_SKY_LEVEL) * from_day(tick) / TWILIGHT_TICKS;
    // At most the levels between day and night, so it fits.
    BRIGHTEST - lost as u8
}

/// How many ticks the tick of the day `tick` is from full day: since dusk
/// began, or before dawn ends, and by night [`TWILIGHT_TICKS`].
fn from_day(tick: u32) -> u32 {
    let tick = tick % DAY_LENGTH_TICKS;
    tick.saturating_sub(DUSK_TICK)
        .min(DAY_LENGTH_TICKS - tick)
        .min(TWILIGHT_TICKS)
}

/// How much of the day there is in the open at the tick of the day `tick`:
/// from 1 by day, evenly to 0 by night, as the light level of the open sky
/// falls and rises before it is rounded ([`open_sky_level`]).
pub fn day_share(tick: u32) -> f32 {
    1.0 - from_day(tick) as f32 / TWILIGHT_TICKS as f32
}

/// What light a block kind gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gives {
    /// None: light level 0.
    Nothing,
    /// This light level, whatever its state.
    Always(u8),
    /// The light level of its state: the furnace, which gives light only
    /// while it burns.
    ByState,
}

/// What light a block of the kind `id` gives. The torch, the furnace while
/// it burns, lava and fire are the only blocks of the game that give light
/// (`specification/BLOCKS.md`, Light); a kind a feature pack defines gives
/// the light its definition names.
pub fn gives(id: &str) -> Gives {
    match family(id) {
        Family::Torch => Gives::Always(TORCH_LIGHT),
        Family::Lava => Gives::Always(LAVA_LIGHT),
        Family::Fire => Gives::Always(FIRE_LIGHT),
        Family::Furnace => Gives::ByState,
        Family::Table(block) if block.light > 0 => Gives::Always(block.light.min(BRIGHTEST)),
        _ => Gives::Nothing,
    }
}

/// The light level a block of the kind `id` in the states `states` gives.
pub fn given(id: &str, states: &BlockStates) -> u8 {
    match gives(id) {
        Gives::Nothing => 0,
        Gives::Always(level) => level,
        Gives::ByState if id == furnace::FURNACE_ID => furnace::light_of(states),
        Gives::ByState => 0,
    }
}

/// Whether light passes through a place that holds a block of the kind
/// `id`: through the transparent blocks (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, column "Transparent"), the glass block with no loss of light;
/// never through an opaque block, such as obsidian, nor through stairs. Water,
/// leaves, a door and a bed let it pass in part. Snow lets it pass while it is
/// lower than a full block, which its kind does not tell
/// ([`place::block_at`]).
pub fn lets_light_through(id: &str) -> bool {
    match family(id) {
        Family::Air
        | Family::Glass
        | Family::Plant(_)
        | Family::Torch
        | Family::Water
        | Family::Leaves
        | Family::Door
        | Family::Fence(_)
        | Family::Snow
        | Family::Bed => true,
        Family::Table(block) => !block.opaque,
        Family::Stone(block) => !block.opaque,
        _ => false,
    }
}

/// How many more levels light drops passing through a place that holds a
/// block of the kind `id` than through air: [`DOOR_DIMMING`] for a wooden
/// door, open or closed, [`WATER_AND_LEAVES_DIMMING`] for water and leaves,
/// [`BED_DIMMING`] for a bed, and none for every other block light passes.
/// Light from blocks and light from the sky drop alike.
pub fn dimming(id: &str) -> u8 {
    match family(id) {
        Family::Door => DOOR_DIMMING,
        Family::Water | Family::Leaves => WATER_AND_LEAVES_DIMMING,
        Family::Bed => BED_DIMMING,
        _ => 0,
    }
}

/// The light level of a place lit by the sky with `sky` and by blocks with
/// `blocks`: the higher of the two (`specification/BLOCKS.md`, Light).
pub fn light_level(sky: u8, blocks: u8) -> u8 {
    sky.max(blocks).min(BRIGHTEST)
}

/// What the spreading of light needs of one place: the light level its
/// block gives, whether light passes through it, and how many more levels
/// light drops coming into it than into air.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LightPlace {
    pub gives: u8,
    pub passes: bool,
    pub dims: u8,
}

impl LightPlace {
    /// A place of air: it gives no light and lets light through.
    pub const AIR: Self = Self {
        gives: 0,
        passes: true,
        dims: 0,
    };
}

/// The light at one place of a [`BlockLight`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaceLevel {
    /// The light level.
    pub level: u8,
    /// The part of it that came straight down from the open sky, in the same
    /// column, and goes on down without loss; 0 for the light from blocks. It
    /// is kept beside the level because brighter light from the side can hide
    /// it at one place and not at the places below.
    straight: u8,
}

/// The light at every place of a box of the world: from blocks
/// ([`BlockLight::spread`]), or from the sky ([`BlockLight::from_sky`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockLight {
    /// The lowest corner of the box.
    min: IVec3,
    /// The size of the box.
    size: IVec3,
    /// The light of each place, x fastest, then z, then y.
    levels: Vec<PlaceLevel>,
    /// Whether it is the light of the sky, which is open above the box.
    from_sky: bool,
}

/// The most changed places [`BlockLight::levels_after`] looks at: beyond
/// them, working out the light of a whole box anew costs about as much.
const MOST_CHANGED_PLACES: usize = 64;

impl BlockLight {
    /// The light from blocks in the box from `min` of `size` places, whose
    /// places are `places`, x fastest, then z, then y. Light from a block
    /// outside the box is not counted, so a box that is to be right at a
    /// place holds every block within [`BRIGHTEST`] - 1 blocks of it.
    /// `None` when `places` does not fill the box.
    pub fn spread(min: IVec3, size: IVec3, places: &[LightPlace]) -> Option<Self> {
        let sides = sides_of(size, places)?;
        let mut levels = vec![PlaceLevel::default(); places.len()];
        let mut waiting = Waiting::default();
        for (at, place) in places.iter().enumerate() {
            let level = place.gives.min(BRIGHTEST);
            if level > 0 {
                levels[at].level = level;
                waiting[usize::from(level)].push(at);
            }
        }
        spread_on(sides, places, &mut levels, waiting);
        Some(Self {
            min,
            size,
            levels,
            from_sky: false,
        })
    }

    /// The light from the sky by day, when the open sky has [`BRIGHTEST`], in
    /// the box from `min` of `size` places, whose places are `places` as for
    /// [`BlockLight::spread`]. The sky is open above the box, so a box that is
    /// to be right at a place reaches above every block, and [`BRIGHTEST`] - 1
    /// blocks beyond the place on every other side. At another time every
    /// place has as many levels less as the open sky ([`sky_level`]).
    ///
    /// Straight down from the open sky light loses only what the blocks it
    /// passes dim it; from there it goes on in every direction as the light of a
    /// block does. `None` when `places` does not fill the box.
    pub fn from_sky(min: IVec3, size: IVec3, places: &[LightPlace]) -> Option<Self> {
        let sides = sides_of(size, places)?;
        let [sx, _, sz] = sides;
        let layer = sx * sz;
        let mut levels = vec![PlaceLevel::default(); places.len()];
        for column in 0..layer {
            let mut level = BRIGHTEST;
            for at in (column..places.len()).step_by(layer).rev() {
                level = level.saturating_sub(places[at].dims);
                if !places[at].passes || level == 0 {
                    break;
                }
                levels[at] = PlaceLevel {
                    level,
                    straight: level,
                };
            }
        }
        // Straight down is done; only the places beside a darker one have
        // light to give on, and most of the open air has not.
        let mut waiting = Waiting::default();
        for (at, &PlaceLevel { level, .. }) in levels.iter().enumerate() {
            let gives_on = |next: usize| levels[next].level + 1 < level && places[next].passes;
            if level > 1 && beside(sides, at).into_iter().flatten().any(gives_on) {
                waiting[usize::from(level)].push(at);
            }
        }
        spread_on(sides, places, &mut levels, waiting);
        Some(Self {
            min,
            size,
            levels,
            from_sky: true,
        })
    }

    /// The light in the part of the box from `min` to `max`, both included.
    pub fn within(&self, min: IVec3, max: IVec3) -> Self {
        let mut levels = Vec::new();
        for y in min.y..=max.y {
            for z in min.z..=max.z {
                levels.extend((min.x..=max.x).map(|x| self.light(IVec3::new(x, y, z))));
            }
        }
        Self {
            min,
            size: (max - min + IVec3::ONE).max(IVec3::ZERO),
            levels,
            from_sky: self.from_sky,
        }
    }

    /// The light level at `pos`; 0 below the box and beside it. Above the box
    /// lies only air: the light of the sky is at its brightest there, and the
    /// light of blocks goes on upwards from the highest places of the box, which
    /// are to be air as well.
    pub fn at(&self, pos: IVec3) -> u8 {
        self.light(pos).level
    }

    /// The light at `pos`, as [`BlockLight::at`] tells its level.
    fn light(&self, pos: IVec3) -> PlaceLevel {
        let above = pos.y.saturating_sub(self.highest());
        let within = pos.with_y(pos.y.min(self.highest()));
        let Some(light) = self.index(within).and_then(|index| self.levels.get(index)) else {
            return PlaceLevel::default();
        };
        if above <= 0 {
            *light
        } else if self.from_sky {
            PlaceLevel {
                level: BRIGHTEST,
                straight: BRIGHTEST,
            }
        } else {
            let far = u8::try_from(above).unwrap_or(u8::MAX);
            PlaceLevel {
                level: light.level.saturating_sub(far),
                straight: 0,
            }
        }
    }

    /// The highest level of the box.
    fn highest(&self) -> i32 {
        self.min.y + self.size.y - 1
    }

    /// Where `levels` holds the place `pos`; `None` outside the box.
    fn index(&self, pos: IVec3) -> Option<usize> {
        let at = pos.as_i64vec3() - self.min.as_i64vec3();
        let size = self.size.as_i64vec3();
        if at.cmplt(bevy::math::I64Vec3::ZERO).any() || at.cmpge(size).any() {
            return None;
        }
        usize::try_from((at.y * size.z + at.z) * size.x + at.x).ok()
    }

    /// Whether the box reaches over `pos` sideways, at any height.
    fn reaches_over(&self, pos: IVec3) -> bool {
        self.size.y > 0 && self.index(pos.with_y(self.min.y)).is_some()
    }

    /// Keeps `light` as the light at `pos`, whose block changed. A place beside
    /// or below the box is left out.
    pub fn set(&mut self, pos: IVec3, light: PlaceLevel) {
        if !self.reaches_over(pos) {
            return;
        }
        // The highest places of the box stay air ([`BlockLight::at`]).
        while pos.y >= self.highest() {
            let y = self.highest() + 1;
            let [xs, zs] = [self.size.x, self.size.z];
            let layer: Vec<PlaceLevel> = (0..zs)
                .flat_map(|z| (0..xs).map(move |x| IVec3::new(x, 0, z)))
                .map(|at| self.light((self.min + at).with_y(y)))
                .collect();
            self.levels.extend(layer);
            self.size.y += 1;
        }
        if let Some(index) = self.index(pos)
            && let Some(kept) = self.levels.get_mut(index)
        {
            *kept = light;
        }
    }

    /// The light at each of `places` after the blocks there changed and no
    /// others, where the light at every other place stays as it is; `None`
    /// where it changes at another place, or may. `place` tells what the
    /// spreading of light needs of a block now.
    ///
    /// The light at a place follows from the light at the six places beside
    /// it ([`level_from`]), and only one light at all places fits them all,
    /// since light never comes back to a place it left as bright as it was. So
    /// it stays at every other place where, with the new light at `places`, the
    /// light at the places beside them still follows from theirs.
    pub fn levels_after(
        &self,
        places: &[IVec3],
        place: impl Fn(IVec3) -> LightPlace,
    ) -> Option<Vec<PlaceLevel>> {
        let sides = |pos: IVec3| FACES.iter().map(move |face| pos.saturating_add(*face));
        let known = |pos: IVec3| sides(pos).all(|beside| self.reaches_over(beside));
        if places.len() > MOST_CHANGED_PLACES || !places.iter().all(|pos| known(*pos)) {
            return None;
        }
        let blocks: Vec<LightPlace> = places.iter().map(|pos| place(*pos)).collect();
        let mut levels = vec![PlaceLevel::default(); places.len()];
        let level_now = |levels: &[PlaceLevel], pos: IVec3, block: LightPlace| {
            level_from(pos, block, self.from_sky, |beside| {
                let changed = places.iter().position(|place| *place == beside);
                changed.map_or_else(|| self.light(beside), |index| levels[index])
            })
        };
        // Each pass can only make them brighter.
        let mut brighter = true;
        while brighter {
            brighter = false;
            for (index, (pos, block)) in places.iter().zip(&blocks).enumerate() {
                let level = level_now(&levels, *pos, *block);
                if levels[index] != level {
                    levels[index] = level;
                    brighter = true;
                }
            }
        }
        let stays = |beside: IVec3| {
            // Nothing lies below the box. The light beside the box is not
            // known: a place it lights counts as changed.
            beside.y < self.min.y
                || places.contains(&beside)
                || level_now(&levels, beside, place(beside)) == self.light(beside)
        };
        let all_stay = places.iter().flat_map(|pos| sides(*pos)).all(stays);
        all_stay.then_some(levels)
    }
}

/// The light level a place has from the sky while the open sky has `open_sky`
/// ([`open_sky_level`]), where it has `by_day` while the open sky is at its
/// brightest: as many levels less as the open sky, and never below 0.
pub fn sky_level(by_day: u8, open_sky: u8) -> u8 {
    by_day.saturating_sub(BRIGHTEST.saturating_sub(open_sky))
}

/// The light of the place `pos` that holds `block`, from the light of the
/// places beside it, `light`: the light its block gives, unless the light is
/// `from_sky`, the light that comes straight down from the open sky, or the
/// brightest that comes in from one of its six sides. As
/// [`BlockLight::from_sky`] and [`spread_on`] spread it.
fn level_from(
    pos: IVec3,
    block: LightPlace,
    from_sky: bool,
    light: impl Fn(IVec3) -> PlaceLevel,
) -> PlaceLevel {
    let gives = if from_sky {
        0
    } else {
        block.gives.min(BRIGHTEST)
    };
    if !block.passes {
        return PlaceLevel {
            level: gives,
            straight: 0,
        };
    }
    let above = light(pos.saturating_add(IVec3::Y));
    let straight = above.straight.saturating_sub(block.dims);
    let level = FACES
        .iter()
        .map(|face| light(pos.saturating_add(*face)).level)
        .map(|beside| beside.saturating_sub(1 + block.dims))
        .fold(gives.max(straight), u8::max);
    PlaceLevel { level, straight }
}

/// The places still to spread light from, by their light level.
type Waiting = [Vec<usize>; BRIGHTEST as usize + 1];

/// The number of places along x, y and z of a box of `size` that `places`
/// fills; `None` when they do not fill it.
fn sides_of(size: IVec3, places: &[LightPlace]) -> Option<[usize; 3]> {
    let [sx, sy, sz] = [
        usize::try_from(size.x).ok()?,
        usize::try_from(size.y).ok()?,
        usize::try_from(size.z).ok()?,
    ];
    let count = sx.checked_mul(sy)?.checked_mul(sz)?;
    (places.len() == count).then_some([sx, sy, sz])
}

/// The six places beside the place `at` in a box with the sides `sides`,
/// without those outside it.
fn beside([sx, sy, sz]: [usize; 3], at: usize) -> [Option<usize>; 6] {
    let layer = sx * sz;
    let (y, column) = (at / layer, at % layer);
    let (z, x) = (column / sx, column % sx);
    [
        (y > 0).then(|| at - layer),
        (y + 1 < sy).then(|| at + layer),
        (x > 0).then(|| at - 1),
        (x + 1 < sx).then(|| at + 1),
        (z > 0).then(|| at - sx),
        (z + 1 < sz).then(|| at + sx),
    ]
}

/// Spreads the light of the places `waiting` in a box to the places around
/// them, where it is brighter than what `levels` holds there. It drops by 1 for
/// each block, and by what the block there dims it. The brightest places spread
/// first; a place that waits with less than it has by then is skipped.
fn spread_on(
    sides: [usize; 3],
    places: &[LightPlace],
    levels: &mut [PlaceLevel],
    mut waiting: Waiting,
) {
    for level in (1..=BRIGHTEST).rev() {
        while let Some(at) = waiting[usize::from(level)].pop() {
            if levels[at].level != level {
                continue;
            }
            for next in beside(sides, at).into_iter().flatten() {
                if !places[next].passes {
                    continue;
                }
                let reached = level.saturating_sub(1 + places[next].dims);
                if levels[next].level < reached {
                    levels[next].level = reached;
                    waiting[usize::from(reached)].push(next);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::{LAVA_ID, WATER_ID};
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
    use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
    use crate::blocks::kinds::snow::SNOW_ID;
    use crate::blocks::kinds::stairs::Stairs;
    use crate::blocks::kinds::{door, glass, leaves, torch};
    use crate::fire::FIRE_ID;
    use crate::worldgen::seed::SplitMix64;
    use std::collections::HashMap;

    /// The light from blocks in a box at the origin of `size` places,
    /// `places`; dark everywhere where they do not fill it.
    fn spread(size: IVec3, places: &[LightPlace]) -> BlockLight {
        BlockLight::spread(IVec3::ZERO, size, places).unwrap_or(BlockLight {
            min: IVec3::ZERO,
            size: IVec3::ZERO,
            levels: Vec::new(),
            from_sky: false,
        })
    }

    /// A box of 32 by 3 by 3 places of stone with a tunnel of air along x
    /// at y = 1, z = 1, and the block `id` at the start of the tunnel and
    /// the blocks of `along` at their places in it.
    fn tunnel(id: &str, states: &BlockStates, along: &[(i32, &str)]) -> BlockLight {
        let size = IVec3::new(32, 3, 3);
        let mut places = Vec::new();
        for y in 0..size.y {
            for z in 0..size.z {
                for x in 0..size.x {
                    let in_tunnel = y == 1 && z == 1;
                    let block = match along.iter().find(|(at, _)| *at == x) {
                        _ if !in_tunnel => Some("wanderlands:block:stone"),
                        _ if x == 0 => Some(id),
                        Some((_, block)) => Some(*block),
                        None => None,
                    };
                    places.push(block.map_or(LightPlace::AIR, |block| LightPlace {
                        gives: given(block, states),
                        passes: lets_light_through(block),
                        dims: dimming(block),
                    }));
                }
            }
        }
        spread(size, &places)
    }

    /// The light in the tunnel of [`tunnel`], `blocks` from its start.
    fn in_tunnel(light: &BlockLight, blocks: i32) -> u8 {
        light.at(IVec3::new(blocks, 1, 1))
    }

    #[test]
    fn a_torch_in_the_dark_lights_a_place_three_blocks_away_three_levels_below_its_own() {
        // game-mechanics/LIGHT.md, Light sources: a torch gives 14, and
        // block light drops by 1 for each block of distance, counted along
        // the three axes; it reaches 13 blocks and no farther.
        let light = tunnel(torch::ID, &BlockStates::new(), &[]);
        assert_eq!(in_tunnel(&light, 0), 14, "a torch's own place");
        assert_eq!(in_tunnel(&light, 3), 11, "three blocks along the tunnel");
        assert!(
            in_tunnel(&light, 1) > in_tunnel(&light, 3),
            "brighter close by"
        );
        assert_eq!(in_tunnel(&light, 13), 1, "the end of a torch's reach");
        assert_eq!(in_tunnel(&light, 14), 0, "beyond a torch's reach");
        // In the open, a place one along and one up from the torch is 2
        // blocks away, counted along the axes.
        let mut places = vec![LightPlace::AIR; 9];
        places[0].gives = given(torch::ID, &BlockStates::new());
        let open = spread(IVec3::new(3, 3, 1), &places);
        assert_eq!(open.at(IVec3::new(1, 1, 0)), 12, "one along and one up");
    }

    #[test]
    fn lava_and_fire_light_more_than_a_torch_and_a_torch_more_than_a_burning_furnace() {
        // specification/BLOCKS.md, Light; game-mechanics/LIGHT.md, Light
        // sources: lava and fire 15, the torch 14, the burning furnace 13,
        // a cold furnace and every other block nothing.
        let burning = furnace::with_lit(&BlockStates::new(), true);
        let cold = BlockStates::new();
        let at_four = |id: &str, states: &BlockStates| in_tunnel(&tunnel(id, states, &[]), 4);
        let (lava, fire) = (at_four(LAVA_ID, &cold), at_four(FIRE_ID, &cold));
        let torch_light = at_four(torch::ID, &cold);
        let furnace_light = at_four(furnace::FURNACE_ID, &burning);
        assert_eq!(lava, fire, "lava and fire are equally bright");
        assert!(lava > torch_light, "lava lights more than a torch");
        assert!(torch_light > furnace_light, "a torch more than a furnace");
        assert!(furnace_light > 0, "a burning furnace gives light");
        for id in [
            furnace::FURNACE_ID,
            "wanderlands:block:stone",
            glass::ID,
            OBSIDIAN_ID,
            WATER_ID,
        ] {
            assert_eq!(at_four(id, &cold), 0, "{id} gives no light");
        }
    }

    #[test]
    fn light_passes_glass_unchanged_and_not_obsidian() {
        // specification/BLOCKS.md, Glass block and Obsidian: light passes
        // through glass with no loss and is blocked by obsidian.
        let open = tunnel(torch::ID, &BlockStates::new(), &[]);
        let glass = tunnel(torch::ID, &BlockStates::new(), &[(2, glass::ID)]);
        let obsidian = tunnel(torch::ID, &BlockStates::new(), &[(2, OBSIDIAN_ID)]);
        assert_eq!(in_tunnel(&glass, 5), in_tunnel(&open, 5), "behind glass");
        assert_eq!(in_tunnel(&obsidian, 5), 0, "behind obsidian");
    }

    #[test]
    fn light_passing_a_door_drops_four_levels_more_than_through_air() {
        // game-mechanics/LIGHT.md, Light: light passing through a wooden
        // door, open or closed, drops by 4 more levels than through air. The
        // door's states do not change its block kind, so one tunnel shows it.
        let open = tunnel(torch::ID, &BlockStates::new(), &[]);
        let door = tunnel(torch::ID, &BlockStates::new(), &[(2, door::ID)]);
        assert_eq!(in_tunnel(&door, 1), in_tunnel(&open, 1), "before the door");
        for at in [2, 5] {
            assert_eq!(
                in_tunnel(&door, at) + 4,
                in_tunnel(&open, at),
                "{at} blocks from the torch"
            );
        }
    }

    #[test]
    fn light_passing_water_or_leaves_drops_one_level_more_than_through_air() {
        // game-mechanics/LIGHT.md, Light sources: light passing through a
        // block of water or of leaves drops by 1 more level than through air.
        let open = tunnel(torch::ID, &BlockStates::new(), &[]);
        for id in [WATER_ID, leaves::ID] {
            let one = tunnel(torch::ID, &BlockStates::new(), &[(2, id)]);
            let two = tunnel(torch::ID, &BlockStates::new(), &[(2, id), (3, id)]);
            assert_eq!(in_tunnel(&one, 1), in_tunnel(&open, 1), "before {id}");
            assert_eq!(in_tunnel(&one, 5) + 1, in_tunnel(&open, 5), "one {id}");
            assert_eq!(in_tunnel(&two, 5) + 2, in_tunnel(&open, 5), "two {id}");
        }
    }

    #[test]
    fn light_passes_fences_gates_and_snow_as_air_a_bed_with_a_loss_and_stairs_not_at_all() {
        // game-mechanics/LIGHT.md, Light sources: no extra loss through a
        // fence, a fence gate and thin snow, 1 level more through each of the
        // two squares of a bed, and no light through stairs of either kind.
        let open = tunnel(torch::ID, &BlockStates::new(), &[]);
        for (id, more) in [(FENCE_ID, 0), (FENCE_GATE_ID, 0), (SNOW_ID, 0), (BED.id, 1)] {
            let two = tunnel(torch::ID, &BlockStates::new(), &[(2, id), (3, id)]);
            assert_eq!(in_tunnel(&two, 2) + more, in_tunnel(&open, 2), "in {id}");
            let behind = in_tunnel(&two, 5) + 2 * more;
            assert_eq!(behind, in_tunnel(&open, 5), "behind two {id}");
        }
        for id in [Stairs::WOODEN_ID, Stairs::STONE_ID] {
            let stairs = tunnel(torch::ID, &BlockStates::new(), &[(2, id)]);
            assert_eq!(in_tunnel(&stairs, 1), 13, "before {id}");
            assert_eq!(in_tunnel(&stairs, 3), 0, "behind {id}");
        }
    }

    /// The light of the sky by day in a box of 7 by 12 by 7 places at the
    /// origin that holds the blocks `block` gives; dark everywhere where the
    /// box is not filled.
    fn under_the_sky<'a>(block: impl Fn(IVec3) -> Option<&'a str>) -> BlockLight {
        let size = IVec3::new(7, 12, 7);
        let mut places = Vec::new();
        for y in 0..size.y {
            for z in 0..size.z {
                for x in 0..size.x {
                    places.push(block(IVec3::new(x, y, z)).map_or(LightPlace::AIR, |id| {
                        LightPlace {
                            gives: 0,
                            passes: lets_light_through(id),
                            dims: dimming(id),
                        }
                    }));
                }
            }
        }
        BlockLight::from_sky(IVec3::ZERO, size, &places).unwrap_or(BlockLight {
            min: IVec3::ZERO,
            size: IVec3::ZERO,
            levels: Vec::new(),
            from_sky: true,
        })
    }

    #[test]
    fn sky_light_falls_straight_down_and_loses_only_what_it_passes() {
        // game-mechanics/LIGHT.md, Sky light and time of day: 15 in the open
        // by day, straight down with no loss. Each block of leaves or water
        // takes 1 level, a bed too, a door 4, glass, a fence, a gate and thin
        // snow none; the air below them takes no more: below 4 blocks of
        // leaves and 5 of air the level is 11. Stairs let none pass.
        let below = |id: &'static str, blocks: i32| {
            let light = under_the_sky(|at| (at.y > 9 - blocks && at.y <= 9).then_some(id));
            [
                light.at(IVec3::new(3, 9 - blocks, 3)),
                light.at(IVec3::new(3, 0, 3)),
            ]
        };
        assert_eq!(below(glass::ID, 0), [15, 15], "in the open");
        assert_eq!(below(leaves::ID, 4), [11, 11], "below leaves");
        assert_eq!(below(WATER_ID, 6), [9, 9], "below water");
        assert_eq!(below(door::ID, 1), [11, 11], "below a door");
        assert_eq!(below(glass::ID, 3), [15, 15], "below glass");
        assert_eq!(below(BED.id, 1), [14, 14], "below a bed");
        for id in [FENCE_ID, FENCE_GATE_ID, SNOW_ID] {
            assert_eq!(below(id, 1), [15, 15], "below {id}");
        }
        for id in [OBSIDIAN_ID, Stairs::WOODEN_ID, Stairs::STONE_ID] {
            assert_eq!(below(id, 1), [0, 0], "below {id}");
        }
    }

    #[test]
    fn sky_light_loses_a_level_for_each_block_in_under_a_roof() {
        // game-mechanics/LIGHT.md, Sky light and time of day: under a roof
        // the level drops by 1 for each block away from the open sky, by 1
        // more in water; a closed room gets none.
        let stone = "wanderlands:block:stone";
        // A roof of stone over all but the first row along x, at level 6.
        let roof = |at: IVec3| (at.y == 6 && at.x > 0).then_some(stone);
        let light = under_the_sky(roof);
        for (x, level) in [(0, 15), (1, 14), (3, 12), (6, 9)] {
            assert_eq!(light.at(IVec3::new(x, 2, 3)), level, "{x} blocks in");
        }
        let flooded = under_the_sky(|at| {
            let water = (at.y < 6 && at.x == 1).then_some(WATER_ID);
            roof(at).or(water)
        });
        assert_eq!(flooded.at(IVec3::new(1, 2, 3)), 13, "in the water");
        assert_eq!(flooded.at(IVec3::new(3, 2, 3)), 11, "behind the water");
        // A room of air inside walls, floor and roof of stone.
        let closed = under_the_sky(|at| {
            let (low, high) = (IVec3::new(1, 1, 1), IVec3::new(5, 5, 5));
            let inside = at.cmpgt(low).all() && at.cmplt(high).all();
            let walls = at.cmpge(low).all() && at.cmple(high).all();
            (walls && !inside).then_some(stone)
        });
        assert_eq!(closed.at(IVec3::new(3, 3, 3)), 0, "in a closed room");
        assert_eq!(closed.at(IVec3::new(0, 3, 3)), 15, "beside the room");
    }

    #[test]
    fn sky_light_that_came_in_from_the_side_loses_a_level_for_each_block_down_a_shaft() {
        // game-mechanics/LIGHT.md, Sky light and time of day: daylight that
        // came in from the side loses 1 level for each block in every
        // direction, straight down as well.
        // In stone, a way 3 blocks in at level 8, a shaft down from its end
        // to level 1, two blocks on along the floor and 2 up again.
        let light = under_the_sky(|at| {
            let entrance = at.x == 0 && at.y >= 8;
            let way_in = at.z == 3 && at.y == 8 && at.x <= 3;
            let shaft = at.z == 3 && at.x == 3 && (1..8).contains(&at.y);
            // The way up again starts a block farther on, behind stone.
            let floor = at.z == 3 && at.x == 4 && at.y == 1;
            let up_again = at.z == 3 && at.x == 5 && (1..=3).contains(&at.y);
            let air = entrance || way_in || shaft || floor || up_again;
            (!air).then_some("wanderlands:block:stone")
        });
        for (at, level) in [
            (IVec3::new(0, 8, 3), 15),
            (IVec3::new(3, 8, 3), 12),
            (IVec3::new(3, 7, 3), 11),
            (IVec3::new(3, 1, 3), 5),
            (IVec3::new(4, 1, 3), 4),
            (IVec3::new(5, 1, 3), 3),
            (IVec3::new(5, 3, 3), 1),
        ] {
            assert_eq!(light.at(at), level, "at {at}");
        }
    }

    #[test]
    fn light_straight_from_the_sky_goes_on_without_loss_past_brighter_light_from_the_side() {
        // game-mechanics/LIGHT.md, Sky light and time of day: below a door the
        // light straight from the open sky has 11 at every level. A way in
        // from the side, in the open one block away, brings 14 to the shaft
        // below the door, which loses 1 for each block down until 11 is more.
        let light = under_the_sky(|at| {
            let door = at == IVec3::new(3, 9, 3);
            let shaft = at.x == 3 && at.z == 3;
            let open = at.x == 2 && at.z == 3 && at.y >= 8;
            let air = at.y > 9 || (shaft && !door) || open;
            (!air).then_some(if door {
                door::ID
            } else {
                "wanderlands:block:stone"
            })
        });
        let levels = [9, 8, 7, 6, 5, 4, 0].map(|y| light.at(IVec3::new(3, y, 3)));
        assert_eq!(levels, [11, 14, 13, 12, 11, 11, 11]);
    }

    #[test]
    fn light_after_blocks_changed_is_as_worked_out_anew_or_not_told() {
        // What is kept around a chunk follows a change of its blocks: the
        // light at the changed places is the one a whole new working out gives
        // when it stays everywhere else, and it is not told when it does not.
        const SIDE: i32 = 7;
        const LOW: i32 = 5;
        let kinds = [
            LightPlace::AIR,
            LightPlace::AIR,
            LightPlace::default(),
            LightPlace {
                dims: 1,
                ..LightPlace::AIR
            },
            LightPlace {
                dims: 4,
                ..LightPlace::AIR
            },
            LightPlace {
                gives: 14,
                ..LightPlace::AIR
            },
            LightPlace {
                gives: 15,
                ..LightPlace::default()
            },
        ];
        let worked_out = |blocks: &HashMap<IVec3, LightPlace>, high: i32, from_sky: bool| {
            let size = IVec3::new(SIDE, high, SIDE);
            let places: Vec<LightPlace> = (0..high)
                .flat_map(|y| (0..SIDE).flat_map(move |z| (0..SIDE).map(move |x| (x, y, z))))
                .map(|(x, y, z)| blocks.get(&IVec3::new(x, y, z)))
                .map(|block| block.copied().unwrap_or(LightPlace::AIR))
                .collect();
            if from_sky {
                BlockLight::from_sky(IVec3::ZERO, size, &places)
            } else {
                BlockLight::spread(IVec3::ZERO, size, &places)
            }
        };
        let differ = |one: &BlockLight, other: &BlockLight, but: &[IVec3]| {
            (0..LOW + 6)
                .flat_map(|y| (0..SIDE).flat_map(move |z| (0..SIDE).map(move |x| (x, y, z))))
                .map(|(x, y, z)| IVec3::new(x, y, z))
                .find(|pos| !but.contains(pos) && one.light(*pos) != other.light(*pos))
        };
        let mut draws = SplitMix64(189);
        let mut draw = |below: usize| (draws.next_u64() % below as u64) as usize;
        let (mut told, mut not_told) = (0, 0);
        for round in 0..600 {
            let mut blocks = HashMap::new();
            // From nearly open to nearly full of blocks.
            let open = draw(5);
            for y in 0..LOW {
                for z in 0..SIDE {
                    for x in 0..SIDE {
                        if draw(5) >= open {
                            blocks.insert(IVec3::new(x, y, z), kinds[draw(kinds.len() - 2)]);
                        }
                    }
                }
            }
            for _ in 0..draw(3) {
                let at = IVec3::new(draw(7) as i32, draw(5) as i32, draw(7) as i32);
                blocks.insert(at, kinds[kinds.len() - 1 - draw(2)]);
            }
            let from_sky = round % 2 == 0;
            let before = worked_out(&blocks, LOW + 1, from_sky);
            // Up to three places near each other, also above every block.
            let around = IVec3::new(2 + draw(3) as i32, draw(7) as i32, 2 + draw(3) as i32);
            let mut places = vec![around];
            for _ in 0..draw(3) {
                let beside = around + FACES[draw(FACES.len())];
                if beside.y >= 0 && !places.contains(&beside) {
                    places.push(beside);
                }
            }
            for place in &places {
                blocks.insert(*place, kinds[draw(kinds.len())]);
            }
            let anew = worked_out(&blocks, LOW + 6, from_sky);
            let (Some(before), Some(anew)) = (before, anew) else {
                assert_eq!(round, -1, "the places fill the box");
                return;
            };
            let place = |pos: IVec3| blocks.get(&pos).copied().unwrap_or(LightPlace::AIR);
            let Some(levels) = before.levels_after(&places, place) else {
                assert!(differ(&before, &anew, &places).is_some(), "round {round}");
                not_told += 1;
                continue;
            };
            let mut after = before;
            for (place, level) in places.iter().zip(levels) {
                after.set(*place, level);
            }
            assert_eq!(differ(&after, &anew, &[]), None, "round {round}");
            told += 1;
        }
        assert!(told > 100 && not_told > 100, "{told} told, {not_told} not");
    }

    #[test]
    fn the_open_sky_falls_evenly_at_dusk_and_rises_evenly_at_dawn() {
        // game-mechanics/LIGHT.md, Sky light and time of day: 15 by day, 4 by
        // night, evenly from the one to the other from tick 12,000 to 14,000
        // and back from 22,000 to 24,000. A value between two levels counts
        // as the higher one: half way it is 9.5, so 10.
        for (tick, level) in [
            (0, 15),
            (6_000, 15),
            (12_000, 15),
            (12_001, 15),
            (12_500, 13),
            (13_000, 10),
            (13_999, 5),
            (14_000, 4),
            (18_000, 4),
            (22_000, 4),
            (22_001, 5),
            (23_000, 10),
            (23_500, 13),
            (23_999, 15),
            (24_000, 15),
        ] {
            assert_eq!(open_sky_level(tick), level, "at tick {tick}");
        }
    }

    #[test]
    fn at_night_every_place_has_as_much_less_sky_light_as_the_open_sky() {
        // game-mechanics/LIGHT.md, Sky light and time of day, for the open
        // (15 to 4) and 4 blocks in under a roof (11 to 0).
        assert_eq!([15, 11, 5].map(|level| sky_level(level, 15)), [15, 11, 5]);
        assert_eq!([15, 11, 5].map(|level| sky_level(level, 4)), [4, 0, 0]);
    }

    #[test]
    fn a_place_lit_by_the_sky_and_a_torch_has_the_higher_level() {
        // specification/BLOCKS.md, Light.
        assert_eq!(light_level(15, 11), 15);
        assert_eq!(light_level(4, 11), 11);
    }
}

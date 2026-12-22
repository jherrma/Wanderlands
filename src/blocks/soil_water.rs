//! Tilled dirt turns wet and dry (issue #940; `specification/BLOCKS.md`,
//! Tilled dirt; `game-mechanics/CROPS.md`, Crops): wetness spreads outward
//! from the water one block every 8 seconds, and dryness from where the water
//! was at the same pace. Tilled dirt made where water already lies near also
//! turns wet 8 seconds after tilled dirt beside it is wet, if that comes
//! first.
//!
//! Whether tilled dirt is wet is a state of its block. The ticks it has
//! waited to turn are kept by the world beside the block, saved with its
//! chunk, and wait while the chunk, or one the water could lie in, is not
//! loaded. Tilled dirt of a save made before its wetness was saved counts as
//! made when it is loaded.

use std::collections::BTreeMap;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::WATER_ID;
use crate::blocks::kinds::crops::{self, TILLED_DIRT_ID, WETTING_DISTANCE};
use crate::tick::TICKS_PER_SECOND;

/// The ticks wetness and dryness take for each block of distance: 8 seconds
/// (`game-mechanics/CROPS.md`, Crops).
pub const TICKS_PER_BLOCK: u16 = 8 * TICKS_PER_SECOND as u16;

/// How many distances water can wet tilled dirt from: 1 block to
/// [`WETTING_DISTANCE`].
pub const DISTANCES: usize = WETTING_DISTANCE as usize;

/// For each distance, nearest first, whether water lies that far from a
/// tilled dirt.
type WaterNear = [bool; DISTANCES];

/// How far one tilled dirt is on its way to turning wet or dry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SoilWait {
    /// While it is dry: for each distance, nearest first, the ticks water
    /// has lain that far away.
    pub coming: [u16; DISTANCES],
    /// The distance of the nearest water when water last lay near; 0 when
    /// none has.
    pub last: u8,
    /// While it is wet: the ticks since no water lies near.
    pub gone: u16,
    /// While it is dry, for tilled dirt made where water already lay near:
    /// the ticks tilled dirt beside it has been wet. `None` for every other
    /// tilled dirt, which only the water itself wets.
    pub beside: Option<u16>,
}

impl SoilWait {
    /// One tick of a tilled dirt that is `wet` or dry, with the water
    /// `near`, and with wet tilled dirt beside it or not. Returns whether it
    /// is now wet, if that changed.
    fn step(&mut self, wet: bool, near: WaterNear, wet_beside: bool) -> Option<bool> {
        if let Some(nearest) = near.iter().position(|&water| water) {
            self.last = nearest as u8 + 1;
            self.gone = 0;
            if wet {
                self.coming = [0; DISTANCES];
                return None;
            }
            let mut arrived = false;
            for ((ticks, water), blocks) in self.coming.iter_mut().zip(near).zip(1u16..) {
                *ticks = if water { ticks.saturating_add(1) } else { 0 };
                arrived |= *ticks >= blocks * TICKS_PER_BLOCK;
            }
            if let Some(ticks) = &mut self.beside {
                *ticks = if wet_beside {
                    ticks.saturating_add(1)
                } else {
                    0
                };
                arrived |= *ticks >= TICKS_PER_BLOCK;
            }
            if arrived {
                self.coming = [0; DISTANCES];
                self.beside = None;
            }
            return arrived.then_some(true);
        }
        if wet {
            self.gone = self.gone.saturating_add(1);
            // Wet with no water it ever saw, as a damaged save could have
            // it: it dries as from the farthest water.
            let blocks = match self.last {
                0 => WETTING_DISTANCE as u16,
                last => u16::from(last),
            };
            if self.gone < blocks.saturating_mul(TICKS_PER_BLOCK) {
                return None;
            }
        }
        *self = Self::default();
        wet.then_some(false)
    }
}

/// One tilled dirt of a world: its wait, and the water last found near it.
#[derive(Debug, Clone, Default)]
pub struct Soil {
    pub wait: SoilWait,
    /// The water near it, and the stamps of the chunks around it when it was
    /// looked for: it is looked for again only once a stamp has changed.
    seen: Option<([u64; 4], WaterNear)>,
}

/// The tilled dirt of a world by place, as (x, y, z).
pub type Soils = BTreeMap<(i32, i32, i32), Soil>;

/// The world tilled dirt lies in. The code that holds the blocks implements
/// it.
pub trait SoilWorld: BlockAccess {
    /// A number that changes whenever a block of the chunk that holds `pos`
    /// changes; `None` while that chunk is not loaded.
    fn loaded_stamp(&self, pos: IVec3) -> Option<u64>;
    /// Takes every tilled dirt in a loaded chunk out of the world, to be
    /// given back with [`SoilWorld::put_soils`].
    fn take_soils(&mut self) -> Soils;
    /// Gives back what [`SoilWorld::take_soils`] took.
    fn put_soils(&mut self, soils: Soils);
    /// Makes the tilled dirt at `pos` wet or dry.
    fn set_wet(&mut self, pos: IVec3, wet: bool);
}

/// The stamps of the chunks water near the tilled dirt at `soil` can lie in;
/// `None` while one of them is not loaded.
fn stamps_around<W: SoilWorld>(world: &W, soil: IVec3) -> Option<[u64; 4]> {
    let reach = WETTING_DISTANCE;
    let mut stamps = [0; 4];
    for (stamp, (x, z)) in stamps.iter_mut().zip([
        (-reach, -reach),
        (reach, -reach),
        (-reach, reach),
        (reach, reach),
    ]) {
        *stamp = world.loaded_stamp(soil + IVec3::new(x, 0, z))?;
    }
    Some(stamps)
}

/// Whether wet tilled dirt lies beside the tilled dirt at `soil`: at one of
/// its four sides, at the same level (`game-mechanics/CROPS.md`, Crops).
fn is_wet_beside(world: &impl BlockAccess, soil: IVec3) -> bool {
    [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z]
        .into_iter()
        .map(|side| soil + side)
        .any(|at| {
            world.block_id(at) == Some(TILLED_DIRT_ID) && crops::is_wet(&world.block_states(at))
        })
}

/// One tick of the tilled dirt in `world`. Returns whether any turned wet or
/// dry.
pub fn tick<W: SoilWorld>(world: &mut W) -> bool {
    let mut soils = world.take_soils();
    let mut turned = Vec::new();
    for (&place, soil) in &mut soils {
        let pos = IVec3::from(place);
        let Some(stamps) = stamps_around(world, pos) else {
            continue;
        };
        let near = match soil.seen {
            Some((at, near)) if at == stamps => near,
            _ => crops::water_near(pos, |at| world.block_id(at) == Some(WATER_ID)),
        };
        let wet = crops::is_wet(&world.block_states(pos));
        // Never looked at and with no wait from a save: it is just made.
        let new = soil.seen.is_none() && soil.wait == SoilWait::default();
        if new && !wet && near.contains(&true) {
            soil.wait.beside = Some(0);
        }
        soil.seen = Some((stamps, near));
        let wet_beside = soil.wait.beside.is_some() && is_wet_beside(world, pos);
        if let Some(wet) = soil.wait.step(wet, near, wet_beside) {
            turned.push((pos, wet));
        }
    }
    world.put_soils(soils);
    for &(pos, wet) in &turned {
        debug_assert_eq!(world.block_id(pos), Some(TILLED_DIRT_ID));
        world.set_wet(pos, wet);
    }
    !turned.is_empty()
}

/// One tick of the tilled dirt. The world counts as changed only when some
/// turns wet or dry, so it is not drawn again on every tick.
pub(super) fn soak<W: SoilWorld + Resource<Mutability = Mutable>>(mut world: ResMut<W>) {
    if tick(world.bypass_change_detection()) {
        world.set_changed();
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::IVec2;

    use super::*;
    use crate::world::block_world::CHUNK_WIDTH;
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// Where the water of the tests lies, high above the ground, with tilled
    /// dirt to its east.
    const WATER: IVec3 = IVec3::new(4, 151, 8);

    /// 8 seconds at 20 ticks a second (`game-mechanics/CROPS.md`, Crops).
    const EIGHT_SECONDS: u32 = 160;

    fn world() -> MadeWorld {
        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        for x in -1..=1 {
            for z in -1..=1 {
                world.make_chunk(IVec2::new(x, z));
            }
        }
        world
    }

    fn put(world: &mut MadeWorld, pos: IVec3, id: &str) {
        assert_eq!(world.set_block(pos, id), Ok(()), "{id} at {pos}");
    }

    fn wet(world: &MadeWorld, pos: IVec3) -> bool {
        crops::is_wet(MadeWorld::block_states(world, pos))
    }

    fn run(world: &mut MadeWorld, ticks: u32) {
        for _ in 0..ticks {
            tick(world);
        }
    }

    /// The tick, counted from now, in which each of `soils` turns wet or dry
    /// as `to` says; `None` for those that do not in a minute.
    fn turns(world: &mut MadeWorld, soils: &[IVec3], to: bool) -> Vec<Option<u32>> {
        let mut turned = vec![None; soils.len()];
        for ticks in 1..=60 * 20 {
            tick(world);
            for (turned, &soil) in turned.iter_mut().zip(soils) {
                if turned.is_none() && wet(world, soil) == to {
                    *turned = Some(ticks);
                }
            }
        }
        turned
    }

    /// Tilled dirt 1 to 5 blocks from [`WATER`], off to one side as far as
    /// that is no farther, and the ticks each takes to turn.
    fn row(world: &mut MadeWorld) -> (Vec<IVec3>, Vec<Option<u32>>) {
        let soils: Vec<IVec3> = (1..=5)
            .map(|x| WATER + IVec3::new(x, 0, x.min(3)))
            .collect();
        for &soil in &soils {
            put(world, soil, TILLED_DIRT_ID);
        }
        let paces = [1, 2, 3, 4].map(|blocks| Some(blocks * EIGHT_SECONDS));
        (soils, paces.into_iter().chain([None]).collect())
    }

    #[test]
    fn wetness_spreads_from_the_water_one_block_every_8_seconds() {
        // game-mechanics/CROPS.md, Crops.
        let mut world = world();
        let (soils, paces) = row(&mut world);
        run(&mut world, 100);
        put(&mut world, WATER, WATER_ID);
        assert_eq!(turns(&mut world, &soils, true), paces);
    }

    #[test]
    fn tilled_dirt_dries_one_block_every_8_seconds_the_nearest_first() {
        // game-mechanics/CROPS.md, Crops.
        let mut world = world();
        put(&mut world, WATER, WATER_ID);
        let (mut soils, mut paces) = row(&mut world);
        run(&mut world, 4 * EIGHT_SECONDS);
        // The fifth was never wet.
        soils.pop();
        paces.pop();
        assert!(soils.iter().all(|&soil| wet(&world, soil)), "all are wet");
        assert!(BlockAccess::remove_block(&mut world, WATER));
        assert_eq!(turns(&mut world, &soils, false), paces);
    }

    #[test]
    fn water_that_goes_too_soon_leaves_tilled_dirt_dry_and_the_wait_starts_again() {
        // game-mechanics/CROPS.md, Crops: 8 seconds after water comes.
        let mut world = world();
        let soil = WATER + IVec3::X;
        put(&mut world, soil, TILLED_DIRT_ID);
        put(&mut world, WATER, WATER_ID);
        run(&mut world, EIGHT_SECONDS - 1);
        assert!(BlockAccess::remove_block(&mut world, WATER));
        assert_eq!(turns(&mut world, &[soil], true), [None]);
        put(&mut world, WATER, WATER_ID);
        assert_eq!(turns(&mut world, &[soil], true), [Some(EIGHT_SECONDS)]);
    }

    #[test]
    fn water_that_comes_back_in_time_keeps_tilled_dirt_wet() {
        // specification/BLOCKS.md, Tilled dirt: wet while water is near.
        let mut world = world();
        let soil = WATER + IVec3::X;
        put(&mut world, soil, TILLED_DIRT_ID);
        put(&mut world, WATER, WATER_ID);
        run(&mut world, EIGHT_SECONDS);
        assert!(BlockAccess::remove_block(&mut world, WATER));
        run(&mut world, EIGHT_SECONDS - 1);
        put(&mut world, WATER, WATER_ID);
        assert_eq!(turns(&mut world, &[soil], false), [None]);
        assert!(BlockAccess::remove_block(&mut world, WATER));
        assert_eq!(
            turns(&mut world, &[soil], false),
            [Some(EIGHT_SECONDS)],
            "the time without water before does not count"
        );
    }

    #[test]
    fn nearer_water_wets_tilled_dirt_sooner_than_the_water_already_there() {
        // game-mechanics/CROPS.md, Crops: the distance is that to the water.
        let mut world = world();
        let soil = WATER + IVec3::X * 4;
        put(&mut world, soil, TILLED_DIRT_ID);
        put(&mut world, WATER, WATER_ID);
        run(&mut world, 100);
        put(&mut world, soil + IVec3::Z, WATER_ID);
        assert_eq!(turns(&mut world, &[soil], true), [Some(EIGHT_SECONDS)]);
    }

    /// Water at [`WATER`] and wet tilled dirt 1 to 3 blocks east of it.
    fn wet_row() -> MadeWorld {
        let mut world = world();
        put(&mut world, WATER, WATER_ID);
        for x in 1..=3 {
            put(&mut world, WATER + IVec3::X * x, TILLED_DIRT_ID);
        }
        run(&mut world, 3 * EIGHT_SECONDS);
        assert!((1..=3).all(|x| wet(&world, WATER + IVec3::X * x)));
        world
    }

    #[test]
    fn tilled_dirt_made_beside_wet_tilled_dirt_turns_wet_after_8_seconds() {
        // game-mechanics/CROPS.md, Crops: one of the four sideways
        // neighbours counts, a corner does not.
        let mut world = wet_row();
        let beside = WATER + IVec3::X * 4;
        let corner = WATER + IVec3::new(4, 0, -1);
        let no_water = WATER + IVec3::new(5, 0, 0);
        put(&mut world, beside, TILLED_DIRT_ID);
        put(&mut world, no_water, TILLED_DIRT_ID);
        put(&mut world, corner, TILLED_DIRT_ID);
        assert_eq!(
            turns(&mut world, &[beside, corner, no_water], true),
            // The corner turns wet after the one beside it, not with it.
            [Some(EIGHT_SECONDS), Some(2 * EIGHT_SECONDS), None]
        );
    }

    #[test]
    fn new_tilled_dirt_turns_wet_8_seconds_after_the_one_beside_it() {
        // game-mechanics/CROPS.md, Crops: whichever comes first, that or 8
        // seconds for each block of distance.
        let mut world = world();
        put(&mut world, WATER, WATER_ID);
        let near = WATER + IVec3::X;
        put(&mut world, near, TILLED_DIRT_ID);
        run(&mut world, 100);
        let [second, fourth] = [2, 4].map(|x| WATER + IVec3::X * x);
        put(&mut world, second, TILLED_DIRT_ID);
        put(&mut world, fourth, TILLED_DIRT_ID);
        assert_eq!(
            turns(&mut world, &[near, second, fourth], true),
            [
                Some(EIGHT_SECONDS - 100),
                Some(2 * EIGHT_SECONDS - 100),
                Some(4 * EIGHT_SECONDS)
            ]
        );
    }

    #[test]
    fn tilled_dirt_there_before_the_water_keeps_the_pace_of_the_water() {
        // game-mechanics/CROPS.md, Crops: only tilled dirt made near water
        // that is already there takes its wetness from beside it.
        let mut world = wet_row();
        let soil = WATER + IVec3::X * 5;
        put(&mut world, soil - IVec3::X, TILLED_DIRT_ID);
        put(&mut world, soil, TILLED_DIRT_ID);
        run(&mut world, EIGHT_SECONDS);
        assert!(wet(&world, soil - IVec3::X) && !wet(&world, soil));
        put(&mut world, soil + IVec3::X * 3, WATER_ID);
        assert_eq!(turns(&mut world, &[soil], true), [Some(3 * EIGHT_SECONDS)]);
    }

    #[test]
    fn tilled_dirt_stays_wet_while_the_chunk_of_its_water_is_not_loaded() {
        // The water is still there: nothing took it away.
        let mut world = world();
        let water = IVec3::new(CHUNK_WIDTH, 151, 8);
        let soil = water - IVec3::X;
        put(&mut world, soil, TILLED_DIRT_ID);
        put(&mut world, water, WATER_ID);
        run(&mut world, EIGHT_SECONDS);
        assert!(wet(&world, soil));
        world.follow(&[IVec2::ZERO].into_iter().collect());
        assert_eq!(turns(&mut world, &[soil], false), [None]);
    }

    #[test]
    fn a_tilled_dirt_that_turns_wet_wakes_no_fluid() {
        let mut world = world();
        let soil = WATER + IVec3::X;
        put(&mut world, soil, TILLED_DIRT_ID);
        put(&mut world, WATER, WATER_ID);
        world.take_fluid_touched();
        run(&mut world, EIGHT_SECONDS);
        assert!(wet(&world, soil));
        assert!(world.take_fluid_touched().is_empty());
    }
}

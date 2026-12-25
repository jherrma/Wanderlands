//! Tilled dirt turns wet and dry (issue #940; `specification/BLOCKS.md`,
//! Tilled dirt; `game-mechanics/CROPS.md`, Crops). When it turns is said by
//! the script `data/scripts/core/tilled_dirt.lua`; this area finds the water
//! and the wet tilled dirt near each, counts the ticks, and asks the script
//! only when what is near a tilled dirt changes and when its wait is over.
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
use crate::blocks::kinds::crops::{self, TILLED_DIRT_ID};
use crate::blocks::state::BlockStates;
use crate::day_night::PlayTime;
use crate::messages::MessageLog;
use crate::scripting::ScriptError;
use crate::scripting::block_changes::{Around, BlockScript};
use crate::scripting::crops::{SoilFacts, SoilScript};
use crate::scripting::stopped::answer;
use crate::worldgen::WorldSeed;

/// The most distances water can wet tilled dirt from, from 1 block on: a save
/// holds a time for each.
pub const DISTANCES: usize = 4;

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

/// What is near one tilled dirt, and whether it is wet: as long as this stays
/// the same, the ticks run on evenly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Near {
    wet: bool,
    water: WaterNear,
    /// Whether tilled dirt beside it is wet and wets it.
    beside: bool,
}

impl SoilWait {
    /// Sets back the ticks of what is not `near` (any more).
    fn set_back(&mut self, near: Near) {
        let Some(nearest) = near.water.iter().position(|&water| water) else {
            if !near.wet {
                *self = Self::default();
            }
            return;
        };
        self.last = nearest as u8 + 1;
        self.gone = 0;
        for (ticks, water) in self.coming.iter_mut().zip(near.water) {
            if near.wet || !water {
                *ticks = 0;
            }
        }
        if !near.wet && !near.beside {
            self.beside = self.beside.map(|_| 0);
        }
    }

    /// Counts a tick of what is `near`.
    fn count(&mut self, near: Near) {
        let watered = near.water.contains(&true);
        if near.wet {
            if !watered {
                self.gone = self.gone.saturating_add(1);
            }
            return;
        }
        for (ticks, water) in self.coming.iter_mut().zip(near.water) {
            if water {
                *ticks = ticks.saturating_add(1);
            }
        }
        if near.beside {
            self.beside = self.beside.map(|ticks| ticks.saturating_add(1));
        }
    }

    /// Sets back the ticks of a tilled dirt that just turned `wet` or dry.
    fn turned(&mut self, wet: bool) {
        if wet {
            self.coming = [0; DISTANCES];
            self.beside = None;
        } else {
            *self = Self::default();
        }
    }

    /// What the script is told of a tilled dirt with this `near`.
    fn facts(&self, near: Near) -> SoilFacts {
        let watered = near.water.contains(&true);
        SoilFacts {
            wet: near.wet,
            lain: std::array::from_fn(|at| near.water[at].then_some(self.coming[at])),
            gone: (!watered).then_some(self.gone),
            last: (self.last > 0).then_some(self.last),
            beside: self.beside.filter(|_| near.beside),
        }
    }
}

/// One tilled dirt of a world: its wait, and the water last found near it.
#[derive(Debug, Clone, Default)]
pub struct Soil {
    wait: SoilWait,
    /// The water near it, and the stamps of the chunks around it when it was
    /// looked for: it is looked for again only once a stamp has changed.
    seen: Option<([u64; 4], WaterNear)>,
    /// What the script said when it was last asked: in how many ticks it
    /// turns, `None` for never, as long as this is near.
    turns: Option<(Near, Option<u32>)>,
}

impl Soil {
    /// How far it is on its way to turning wet or dry.
    pub fn wait(&self) -> SoilWait {
        self.wait
    }

    /// Puts back how far it is, as a save held it.
    pub fn load_wait(&mut self, wait: SoilWait) {
        self.wait = wait;
        self.turns = None;
    }
}

/// The tilled dirt of a world by place, as (x, y, z).
pub type Soils = BTreeMap<(i32, i32, i32), Soil>;

/// The world tilled dirt lies in. The code that holds the blocks implements
/// it.
pub trait SoilWorld: BlockAccess {
    /// The seed of the world, for the draws of the script.
    fn seed(&self) -> WorldSeed;
    /// A number that changes whenever a block of the chunk that holds `pos`
    /// changes; `None` while that chunk is not loaded.
    fn loaded_stamp(&self, pos: IVec3) -> Option<u64>;
    /// Takes every tilled dirt in a loaded chunk out of the world, to be
    /// given back with [`SoilWorld::put_soils`].
    fn take_soils(&mut self) -> Soils;
    /// Gives back what [`SoilWorld::take_soils`] took.
    fn put_soils(&mut self, soils: Soils);
    /// Gives the tilled dirt at `pos` the states `states`.
    fn set_soil(&mut self, pos: IVec3, states: &BlockStates);
}

/// The stamps of the chunks water near the tilled dirt at `soil` can lie in;
/// `None` while one of them is not loaded.
fn stamps_around<W: SoilWorld>(world: &W, soil: IVec3) -> Option<[u64; 4]> {
    let reach = DISTANCES as i32;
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

/// One tick, the tick `now`, of the tilled dirt in `world`, which turns as
/// `script` says. Returns whether any turned. The error of a script that
/// fails is given once; all tilled dirt then stays as it is.
pub fn tick<W: SoilWorld>(
    world: &mut W,
    script: &mut SoilScript,
    now: u64,
) -> Result<bool, ScriptError> {
    let Some((within, script)) = script.ready()? else {
        return Ok(false);
    };
    let mut soils = world.take_soils();
    let turned = turn(&*world, &mut soils, within, script, now);
    world.put_soils(soils);
    let turned = turned?;
    for (pos, states) in &turned {
        debug_assert_eq!(world.block_id(*pos), Some(TILLED_DIRT_ID));
        world.set_soil(*pos, states);
    }
    Ok(!turned.is_empty())
}

/// Counts a tick of `soils`. Returns those that turn, each with its new
/// states.
fn turn<W: SoilWorld>(
    world: &W,
    soils: &mut Soils,
    within: usize,
    script: &mut BlockScript,
    now: u64,
) -> Result<Vec<(IVec3, BlockStates)>, ScriptError> {
    let around = Around {
        world,
        seed: world.seed(),
        now,
    };
    let mut counted = Vec::with_capacity(soils.len());
    let mut asks = Vec::new();
    for (&place, soil) in soils.iter_mut() {
        let pos = IVec3::from(place);
        let Some(stamps) = stamps_around(world, pos) else {
            continue;
        };
        if let (Some((at, _)), Some((near, _))) = (soil.seen, soil.turns)
            && at == stamps
        {
            // No block near it changed, so everything goes on as before.
            counted.push((pos, near, soil));
            continue;
        }
        let water = match soil.seen {
            Some((at, water)) if at == stamps => water,
            _ => crops::water_near(pos, within, |at| world.block_id(at) == Some(WATER_ID)),
        };
        let wet = crops::is_wet(&world.block_states(pos));
        // Never looked at and with no wait from a save: it is just made.
        let new = soil.seen.is_none() && soil.wait == SoilWait::default();
        if new && !wet && water.contains(&true) {
            soil.wait.beside = Some(0);
        }
        soil.seen = Some((stamps, water));
        let near = Near {
            wet,
            water,
            beside: soil.wait.beside.is_some() && is_wet_beside(world, pos),
        };
        soil.wait.set_back(near);
        if soil.turns.is_none_or(|(then, _)| then != near) {
            soil.turns = None;
            asks.push((counted.len(), pos, soil.wait.facts(near)));
        }
        counted.push((pos, near, soil));
    }
    let asked = asks.iter().map(|&(_, pos, facts)| (pos, facts));
    let Some(waits) = script.waits(around, asked)? else {
        return Ok(Vec::new());
    };
    for (&(at, ..), wait) in asks.iter().zip(waits) {
        let (_, near, soil) = &mut counted[at];
        soil.turns = Some((*near, wait));
    }
    let mut due = Vec::new();
    for (pos, near, soil) in &mut counted {
        soil.wait.count(*near);
        if let Some((_, Some(left))) = &mut soil.turns {
            *left = left.saturating_sub(1);
            if *left == 0 {
                // If it is left over, it is due again in the next tick.
                *left = 1;
                due.push((*pos, *near, &mut **soil));
            }
        }
    }
    let asked = due
        .iter()
        .map(|(pos, near, soil)| (*pos, soil.wait.facts(*near)));
    let Some(answers) = script.becomes(around, asked)? else {
        return Ok(Vec::new());
    };
    let mut turned = Vec::new();
    for ((pos, near, soil), states) in due.into_iter().zip(answers) {
        soil.turns = None;
        let Some(states) = states else {
            continue;
        };
        let wet = crops::is_wet(&states);
        if wet != near.wet {
            soil.wait.turned(wet);
        }
        turned.push((pos, states));
    }
    Ok(turned)
}

/// One tick of the tilled dirt. The world counts as changed only when some
/// turns wet or dry, so it is not drawn again on every tick.
pub(super) fn soak<W: SoilWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut script: ResMut<SoilScript>,
    time: Option<Res<PlayTime>>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let now = time.map_or(0, |time| time.now());
    let ran = tick(world.bypass_change_detection(), &mut script, now);
    if answer(ran.map(Some), &mut messages) == Some(true) {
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
        let mut script = SoilScript::default();
        for now in 0..ticks {
            assert!(tick(world, &mut script, now.into()).is_ok());
        }
    }

    /// The tick, counted from now, in which each of `soils` turns wet or dry
    /// as `to` says; `None` for those that do not in a minute.
    fn turns(world: &mut MadeWorld, soils: &[IVec3], to: bool) -> Vec<Option<u32>> {
        let mut turned = vec![None; soils.len()];
        let mut script = SoilScript::default();
        for ticks in 1..=60 * 20 {
            assert!(tick(world, &mut script, ticks.into()).is_ok());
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
    fn tilled_dirt_stays_as_it_is_and_known_once_its_script_failed() {
        // AGENTS.md rules 28 and 35: the error is given once.
        let mut world = world();
        let soil = WATER + IVec3::X;
        put(&mut world, soil, TILLED_DIRT_ID);
        put(&mut world, WATER, WATER_ID);
        run(&mut world, EIGHT_SECONDS - 1);
        for broken in [
            "function water_within() return 5 end",
            "function water_within() return 4 end function wait() error('no') end",
        ] {
            let mut script = SoilScript::of(("test", broken));
            assert!(tick(&mut world, &mut script, 0).is_err(), "{broken}");
            for now in 1..10 {
                assert_eq!(tick(&mut world, &mut script, now), Ok(false), "{broken}");
            }
            assert!(!wet(&world, soil), "{broken}");
        }
        run(&mut world, 1);
        assert!(wet(&world, soil), "the time it had waited is still there");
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

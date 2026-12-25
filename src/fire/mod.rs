//! Fire: the fire block and which blocks burn (`specification/FIRE.md`,
//! `game-mechanics/FIRE.md`).
//!
//! Every fire in a loaded chunk tries again and again, at random moments; at
//! each try it may grow older or go out, spread to empty places near it and
//! burn down the blocks beside it. When it tries and what comes of it is in
//! the script `data/scripts/core/fire.lua`; this module finds out what is
//! around the fire, draws the random numbers from the world's seed and changes
//! the blocks. A fire waits anew when its chunk is loaded again. Lava starts
//! fires in [`lava`].

mod lava;

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::access::BlockAccess;
use crate::blocks::contents::BlockContents;
use crate::blocks::furnace_work::drop_what_it_held;
use crate::blocks::open_screen::BlockScreen;
use crate::blocks::state::{AGE, BlockStates};
use crate::faces::FACES;
use crate::messages::MessageLog;
use crate::player::breaking::{break_attached_to, places_of, take_whole};
use crate::player::ground::{BlockEditor, Collision};
use crate::scripting::ScriptError;
use crate::scripting::content::active;
use crate::scripting::defs::Flammable;
use crate::scripting::fire::{BeforeTry, FireScript, Reach};
use crate::scripting::stopped::stopped_message;
use crate::world::block_kinds::collision_in;
use crate::worldgen::WorldSeed;

/// The id of fire (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const FIRE_ID: &str = "wanderlands:block:fire";

/// How well the block `id` burns, as the scripts define it; `None` for one
/// that never does (`specification/FIRE.md`, Which blocks burn). The tree type
/// is a state of the wooden kinds, so one id covers every tree type.
fn flammable(id: &str) -> Option<Flammable> {
    active().block_data(id)?.flammable
}

/// Whether the block `id` is flammable.
pub fn is_flammable(id: &str) -> bool {
    flammable(id).is_some()
}

/// The highest spread value of the flammable blocks next to `pos`, on its six
/// sides; `None` without one.
fn spread_beside(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<u32> {
    let beside = FACES.iter().filter_map(|&side| world.block_id(pos + side));
    beside.filter_map(|id| Some(flammable(id)?.spread)).max()
}

/// Whether a block next to `pos`, on one of its six sides, is flammable.
pub fn touches_flammable(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> bool {
    spread_beside(world, pos).is_some()
}

/// The age of a fire that burned longest (`game-mechanics/FIRE.md`, Fire).
pub const OLDEST: u8 = 15;

/// How old a fire of the states `states` is: 0 when they hold no age, or one
/// that no fire has, as a damaged save could (`AGENTS.md` rule 28).
pub fn age(states: &BlockStates) -> u8 {
    states
        .get(AGE)
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|&age| age <= OLDEST)
        .unwrap_or(0)
}

/// The states of a fire that is `age` old.
pub fn age_states(age: u8) -> BlockStates {
    let mut states = BlockStates::new();
    // A number is always a valid state value.
    let _ = states.set(AGE, &age.min(OLDEST).to_string());
    states
}

/// The world fire burns in. The code that holds the blocks implements it.
pub trait FireWorld: BlockEditor {
    /// The seed of the world, for the random numbers.
    fn seed(&self) -> WorldSeed;
    /// Every fire in a loaded chunk, in a fixed order.
    fn fire_places(&self) -> Vec<IVec3>;
    /// Every place in a loaded chunk that holds lava, still or flowing, in any
    /// order. Lava with no flammable block near enough for a fire to start may
    /// be left out.
    fn lava_places(&self) -> Vec<IVec3>;
    /// How many chunks away from the chunk of `pos` the nearest player is, if
    /// there is one.
    fn chunks_to_player(&self, pos: IVec3) -> Option<u32>;
    /// Sets how old the fire at `pos` is. Returns whether it was set.
    fn set_age(&mut self, pos: IVec3, age: u8) -> bool;
}

/// The name of the seeded stream the random numbers are drawn from.
const DRAWS: &str = "fire";

/// How long the fires and the lava still wait until their next try.
#[derive(Resource, Debug, Clone, Default)]
pub struct Fires {
    /// The ticks each fire still waits, by place.
    waits: BTreeMap<(i32, i32, i32), u32>,
    /// The ticks lava still waits; `None` before its first wait.
    lava_wait: Option<u32>,
    /// The ticks run so far, so that each try draws other numbers.
    ticks: u64,
}

/// Gives random numbers from 0 up to 1 for the fire or lava at `pos` at the
/// tick `now`.
fn draws(seed: WorldSeed, pos: IVec3, now: u64) -> impl FnMut() -> f64 {
    // World coordinates lie within 28 bits and heights within 8, so each
    // place has a number of its own.
    let across = |along: i32| u64::from(along as u32 & 0x0FFF_FFFF);
    let place = across(pos.x) << 36 | across(pos.z) << 8 | u64::from(pos.y as u32 & 0xFF);
    let mut stream = seed.stream_for(DRAWS, place, now);
    // The 53 bits an f64 holds exactly.
    move || (stream.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

/// Whether the block at `pos` is solid enough for a fire on it to burn on.
fn carries(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> bool {
    let block = world.block_id(pos);
    block.is_some_and(|id| collision_in(id, &world.block_states(pos)) != Collision::Passable)
}

/// Whether the lighter used on the block at `used_on` starts a fire at `pos`
/// beside it: the place is loaded and empty, and `script` says that fire starts
/// there. The error of a script that fails is given once; the lighter then
/// lights nothing.
pub fn can_be_lit(
    world: &(impl BlockAccess + ?Sized),
    script: &mut FireScript,
    used_on: IVec3,
    pos: IVec3,
) -> Result<bool, ScriptError> {
    if !world.holds(pos) || world.block_id(pos).is_some() {
        return Ok(false);
    }
    let lit = script.lights(
        world.block_id(used_on) == Some(FIRE_ID),
        carries(world, pos - IVec3::Y),
        touches_flammable(world, pos),
    )?;
    Ok(lit == Some(true))
}

/// What fire did to the world in a tick.
#[derive(Debug, Default)]
pub struct Done {
    /// Whether a block changed.
    pub changed: bool,
    /// The places of the blocks that burnt down.
    pub burnt: Vec<IVec3>,
}

/// One tick of every fire in `world` and of the lava that starts fires, as
/// `script` says, noted in `done`. The error of a script that fails is given
/// once; every fire then burns on as it is.
pub fn tick(
    world: &mut impl FireWorld,
    mut contents: Option<&mut BlockContents>,
    fires: &mut Fires,
    script: &mut FireScript,
    done: &mut Done,
) -> Result<(), ScriptError> {
    fires.ticks += 1;
    lava::tick(world, fires, script, done)?;
    let seed = world.seed();
    let places = world.fire_places();
    let burning: BTreeSet<(i32, i32, i32)> = places.iter().map(|&pos| pos.into()).collect();
    fires.waits.retain(|place, _| burning.contains(place));
    for pos in places {
        let left = fires.waits.get(&pos.into()).copied();
        if let Some(left) = left.filter(|&left| left > 1) {
            fires.waits.insert(pos.into(), left - 1);
            continue;
        }
        let mut draw = draws(seed, pos, fires.ticks);
        let Some(wait) = script.wait(draw())? else {
            return Ok(());
        };
        fires.waits.insert(pos.into(), wait);
        // A fire just seen waits first. Nothing is known of a chunk that is
        // not loaded, and burning a block down changes blocks up to 3 away,
        // so a fire that near to one waits for it. A chunk is wider than
        // that, so the four corners stand for all the places between.
        let mut corners = [(-3, -3), (-3, 3), (3, -3), (3, 3)].into_iter();
        if left.is_none()
            || !corners.all(|(x, z)| world.holds(pos + IVec3::new(x, 0, z)))
            || script.burns(world.chunks_to_player(pos))? != Some(true)
        {
            continue;
        }
        let old = age(&world.block_states(pos));
        let tried = script.try_once(BeforeTry {
            age: old,
            fed: touches_flammable(world, pos),
            carried: carries(world, pos - IVec3::Y),
            draw: draw(),
        })?;
        match tried {
            None => return Ok(()),
            Some(None) => done.changed |= world.remove_block(pos),
            Some(Some(age)) => {
                if age != old {
                    done.changed |= world.set_age(pos, age);
                }
                spread(world, script, (pos, age), &mut draw, done)?;
                burn_down(
                    world,
                    contents.as_deref_mut(),
                    script,
                    (pos, fires.ticks),
                    &mut draw,
                    done,
                )?;
            }
        }
    }
    Ok(())
}

/// The fire at `pos`, `age` old, spreads to the empty places it reaches that
/// touch a flammable block, each by chance.
fn spread(
    world: &mut impl FireWorld,
    script: &mut FireScript,
    (pos, age): (IVec3, u8),
    mut draw: impl FnMut() -> f64,
    done: &mut Done,
) -> Result<(), ScriptError> {
    let Some(Reach {
        aside,
        below,
        above,
    }) = script.reach()?
    else {
        return Ok(());
    };
    for up in -below..=above {
        for dz in -aside..=aside {
            for dx in -aside..=aside {
                let place = pos + IVec3::new(dx, up, dz);
                if !world.holds(place) || world.block_id(place).is_some() {
                    continue;
                }
                let Some(spread) = spread_beside(world, place) else {
                    continue;
                };
                if script.catches(age, spread, up, draw())? == Some(true) {
                    done.changed |= world.put_block(place, FIRE_ID);
                }
            }
        }
    }
    Ok(())
}

/// Each flammable block beside the fire at `pos` burns down by chance and
/// leaves air and no drop. What a chest held falls out, and what was attached
/// to the block breaks, which gives its drop as ever; `now` is the tick, for a
/// drop that goes by chance.
fn burn_down(
    world: &mut impl FireWorld,
    mut contents: Option<&mut BlockContents>,
    script: &mut FireScript,
    (pos, now): (IVec3, u64),
    mut draw: impl FnMut() -> f64,
    done: &mut Done,
) -> Result<(), ScriptError> {
    for side in FACES {
        let place = pos + side;
        let Some(id) = world.block_id(place).map(str::to_owned) else {
            continue;
        };
        let Some(Flammable { burn, .. }) = flammable(&id) else {
            continue;
        };
        if script.burns_down(burn, draw())? != Some(true) {
            continue;
        }
        let emptied = places_of(world, place);
        if take_whole(world, place).is_none() {
            continue;
        }
        if let Some(contents) = contents.as_deref_mut() {
            drop_what_it_held(world, contents, place, &id);
        }
        for emptied in emptied {
            break_attached_to(world, emptied, now);
        }
        done.changed = true;
        done.burnt.push(place);
    }
    Ok(())
}

/// Fire in the world `W`. The world area adds it for the world it shows.
pub struct FirePlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for FirePlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: FireWorld + Resource<Mutability = Mutable>> Plugin for FirePlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fires>()
            .init_non_send::<FireScript>()
            .add_systems(FixedUpdate, burn::<W>.run_if(playing))
            .add_systems(OnExit(AppState::InGame), forget);
    }
}

/// One tick of fire. The world counts as changed only when a block did, so it
/// is not drawn again on every tick.
fn burn<W: FireWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut contents: Option<ResMut<BlockContents>>,
    mut fires: ResMut<Fires>,
    mut script: NonSendMut<FireScript>,
    mut screen: BlockScreen,
    messages: Option<ResMut<MessageLog>>,
) {
    let mut done = Done::default();
    let ran = tick(
        world.bypass_change_detection(),
        contents.as_deref_mut(),
        &mut fires,
        &mut script,
        &mut done,
    );
    if done.changed {
        world.set_changed();
    }
    screen.close_if_gone(&done.burnt);
    if let Err(error) = ran {
        error!("{error}");
        if let Some(mut messages) = messages {
            messages.post(stopped_message(&error));
        }
    }
}

/// Forgets the waits of the world the player leaves.
fn forget(mut fires: ResMut<Fires>) {
    *fires = Fires::default();
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app_state::{InGameOverlay, UsedBlock};
    use crate::blocks::kinds::bed::{BED, Bed, Half};
    use crate::blocks::kinds::bedrock::BEDROCK;
    use crate::blocks::kinds::chest::CHEST_ID;
    use crate::blocks::kinds::door;
    use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
    use crate::blocks::kinds::furnace::FURNACE_ID;
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
    use crate::blocks::kinds::sapling::SAPLING_ID;
    use crate::blocks::kinds::stairs::{Facing, Stairs};
    use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
    use crate::blocks::kinds::torch;
    use crate::blocks::kinds::workbench::WORKBENCH_ID;
    use crate::inventory::drops::ItemWorld;
    use crate::items::stack::ItemStack;
    use crate::tick::{TICK, TICKS_PER_SECOND};
    use crate::world::block_world::BlockWorld;
    use crate::world::streaming::MadeWorld;

    /// The most ticks from one try of a fire to its next, 2 seconds
    /// (`specification/FIRE.md`, How fire goes out).
    const LONGEST_WAIT: u32 = 40;

    /// A world with fires that are `age` old at `places` of a floor of stone
    /// high above the land, counted from its corner. The player is in the
    /// floor's chunk.
    pub(super) struct Hearth {
        pub(super) world: MadeWorld,
        corner: IVec3,
        contents: BlockContents,
        fires: Fires,
        pub(super) script: FireScript,
        pub(super) done: Done,
    }

    impl Hearth {
        pub(super) fn with(places: &[IVec3], age: u8) -> Hearth {
            let mut world = MadeWorld::new_world(WorldSeed::chosen(31));
            let chunk = BlockWorld::chunk_of(world.start_feet().floor().as_ivec3());
            let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
            let corner = IVec3::new(corner.x, 200, corner.y);
            world.set_focus(vec![chunk]);
            for &place in places {
                let pos = corner + place;
                assert_eq!(world.set_block(pos - IVec3::Y, STONE_ID), Ok(()));
                let states = age_states(age);
                assert_eq!(world.set_block_with_states(pos, FIRE_ID, &states), Ok(()));
            }
            Hearth {
                world,
                corner,
                contents: BlockContents::default(),
                fires: Fires::default(),
                script: FireScript::default(),
                done: Done::default(),
            }
        }

        pub(super) fn put(&mut self, place: IVec3, id: &str) {
            assert_eq!(self.world.set_block(self.corner + place, id), Ok(()));
        }

        pub(super) fn take(&mut self, place: IVec3) {
            assert!(self.world.remove_block(self.corner + place));
        }

        pub(super) fn run(&mut self, ticks: u32) {
            for _ in 0..ticks {
                let ran = tick(
                    &mut self.world,
                    Some(&mut self.contents),
                    &mut self.fires,
                    &mut self.script,
                    &mut self.done,
                );
                assert!(ran.is_ok(), "{ran:?}");
            }
        }

        /// The ages of the fires that burn.
        fn ages(&self) -> Vec<u8> {
            let places = self.world.fire_places().into_iter();
            places
                .map(|pos| age(self.world.block_states(pos)))
                .collect()
        }

        fn id(&self, place: IVec3) -> Option<&str> {
            self.world.block_id(self.corner + place)
        }

        /// The places of the fires that burn, by coordinates.
        pub(super) fn burning(&self) -> BTreeSet<(i32, i32, i32)> {
            let places = self.world.fire_places().into_iter();
            places.map(|pos| (pos - self.corner).into()).collect()
        }

        /// Burns down every flammable block beside a fire at `place`.
        fn burn_beside(&mut self, place: IVec3) {
            let burnt = burn_down(
                &mut self.world,
                Some(&mut self.contents),
                &mut self.script,
                (self.corner + place, 0),
                || 0.0,
                &mut self.done,
            );
            assert_eq!(burnt, Ok(()));
        }

        /// What lies in the world, by item, with how many of each.
        fn lying(&self) -> BTreeMap<String, u32> {
            let mut lying = BTreeMap::new();
            for item in self.world.lying_items() {
                *lying.entry(item.stack.id.clone()).or_default() += item.stack.count;
            }
            lying
        }

        /// Moves the player so many chunks away.
        fn step_away(&mut self, chunks: i32) {
            let chunk = BlockWorld::chunk_of(self.corner);
            self.world.set_focus(vec![chunk + IVec2::new(chunks, 0)]);
        }
    }

    #[test]
    fn a_fire_with_nothing_to_burn_goes_out_after_about_twenty_seconds() {
        // game-mechanics/FIRE.md, Fire: a try every 30 to 40 ticks, each with
        // 1 chance in 3 to grow older, and a fire older than 3 goes out. So at
        // the soonest it goes out at the 5th try, and on average at the 13th.
        let places: Vec<IVec3> = (0..196)
            .map(|n| IVec3::new(1 + n % 14, 0, 1 + n / 14))
            .collect();
        let mut hearth = Hearth::with(&places, 0);
        hearth.run(5 * 30 - 1);
        let mut burning = hearth.ages().len();
        assert_eq!(burning, places.len(), "none goes out before its 5th try");
        let mut burned = burning * (5 * 30 - 1);
        for _ in 0..3000 {
            hearth.run(1);
            burning = hearth.ages().len();
            burned += burning;
        }
        assert_eq!(burning, 0, "every fire goes out");
        let average = burned / places.len();
        assert!((395..=515).contains(&average), "{average}, about 13 x 35");
    }

    #[test]
    fn a_fire_beside_a_log_grows_old_and_goes_out_without_the_log_or_the_floor() {
        // specification/FIRE.md, How fire goes out.
        let fire = IVec3::new(5, 0, 5);
        let (log, floor) = (fire + IVec3::X, fire - IVec3::Y);
        for gone in [log, floor] {
            let mut hearth = Hearth::with(&[fire], 0);
            // Another log takes the place of one that burnt down.
            for _ in 0..3000 {
                hearth.put(log, "wanderlands:block:log");
                hearth.run(1);
            }
            hearth.put(log, "wanderlands:block:log");
            let pos = hearth.corner + fire;
            let burnt_for = age(hearth.world.block_states(pos));
            assert_eq!(hearth.id(fire), Some(FIRE_ID), "it burns on beside a log");
            assert_eq!(burnt_for, OLDEST);
            hearth.take(gone);
            hearth.run(LONGEST_WAIT);
            assert_eq!(hearth.id(fire), None, "it is out at its next try");
        }
    }

    #[test]
    fn a_fire_stands_still_while_no_player_is_within_eight_chunks() {
        // specification/FIRE.md: fire burns only while a player is within 8
        // chunks. This one would go out at its next try, without a floor.
        let fire = IVec3::new(5, 0, 5);
        let mut hearth = Hearth::with(&[fire], 4);
        hearth.take(fire - IVec3::Y);
        hearth.put(fire + IVec3::X, "wanderlands:block:high_grass");
        hearth.step_away(9);
        hearth.run(10 * LONGEST_WAIT);
        assert_eq!(hearth.ages(), [4], "the player is 9 chunks away");
        assert!(hearth.done.burnt.is_empty(), "nor does it burn the grass");
        hearth.step_away(8);
        hearth.run(LONGEST_WAIT);
        assert!(hearth.ages().is_empty(), "the player is 8 chunks away");
    }

    #[test]
    fn a_fire_near_land_that_is_not_loaded_waits_for_it() {
        // A block that burns down takes with it what is attached to it or is its
        // other half, up to 3 blocks from the fire: a torch on the far square of
        // a bed. The loaded land ends 32 blocks from the corner.
        let fire = IVec3::new(29, 0, 5);
        let mut hearth = Hearth::with(&[fire], 0);
        hearth.put(fire + IVec3::X, "wanderlands:block:high_grass");
        hearth.run(10 * LONGEST_WAIT);
        assert_eq!(hearth.ages(), [0], "nothing is known of the next chunk");
        assert!(hearth.done.burnt.is_empty(), "so the grass stands");
        let next = BlockWorld::chunk_of(hearth.corner) + IVec2::new(2, 0);
        hearth.world.make_chunk(next);
        hearth.run(10 * LONGEST_WAIT);
        assert_eq!(hearth.done.burnt.len(), 1, "with the chunk it burns");
    }

    #[test]
    fn a_fire_reaches_empty_places_beside_what_burns_and_no_others() {
        // game-mechanics/FIRE.md, Fire: 1 block to each side, diagonals
        // included, 1 down and up to 4 up. A tower of logs stands beside the
        // fire and one of stone across from it, both higher and deeper.
        let fire = IVec3::new(5, 0, 5);
        let mut hearth = Hearth::with(&[fire], 0);
        for y in -3..=7 {
            hearth.put(fire + IVec3::new(1, y, 0), "wanderlands:block:log");
            hearth.put(fire + IVec3::new(-1, y, 1), STONE_ID);
        }
        let pos = hearth.corner + fire;
        let spread = spread(
            &mut hearth.world,
            &mut hearth.script,
            (pos, 0),
            || 0.0,
            &mut hearth.done,
        );
        assert_eq!(spread, Ok(()));
        // The places beside the logs within reach; the floor is beneath the
        // fire.
        let above = (0..=4).map(|y| fire + IVec3::new(0, y, 0));
        let round = (-1..=4).flat_map(|y| [-1, 1].map(|z| fire + IVec3::new(1, y, z)));
        let expected: BTreeSet<_> = above.chain(round).map(<(i32, i32, i32)>::from).collect();
        assert_eq!(hearth.burning(), expected);
    }

    #[test]
    fn a_place_catches_by_the_readiest_block_beside_it_its_height_and_the_fires_age() {
        // game-mechanics/FIRE.md, Fire. High grass has the spread value 60 and
        // a log 5. For a new fire (60 + 40) / 30 lets the numbers up to 3 of 0 to
        // 100 through, and (5 + 40) / 30 only those up to 1; two blocks up the
        // numbers go to 200, so the same draw gives 6. For the oldest fire
        // (60 + 40) / 45 lets only those up to 2 through.
        let three_of_a_hundred = || 0.03;
        let fire = IVec3::new(5, 0, 5);
        let caught = |age: u8| {
            let mut hearth = Hearth::with(&[fire], age);
            for y in -1..=4 {
                hearth.put(fire + IVec3::new(1, y, 0), "wanderlands:block:log");
                hearth.put(fire + IVec3::new(0, y, 1), "wanderlands:block:high_grass");
            }
            let pos = hearth.corner + fire;
            let spread = spread(
                &mut hearth.world,
                &mut hearth.script,
                (pos, age),
                three_of_a_hundred,
                &mut hearth.done,
            );
            assert_eq!(spread, Ok(()));
            hearth.burning()
        };
        // Beside the grass, or between it and a log, and not two blocks up.
        let beside = (-1..=1).flat_map(|y| [-1, 1].map(|x| fire + IVec3::new(x, y, 1)));
        let expected: BTreeSet<_> = [fire, fire + IVec3::Y]
            .into_iter()
            .chain(beside)
            .map(<(i32, i32, i32)>::from)
            .collect();
        assert_eq!(caught(0), expected);
        assert_eq!(caught(OLDEST), BTreeSet::from([fire.into()]));
    }

    #[test]
    fn a_wooden_wall_beside_a_fire_burns_down_and_the_fire_goes_out() {
        // specification/FIRE.md: fire spreads step by step, and a block it
        // consumes leaves an empty place and no drop.
        let fire = IVec3::new(5, 0, 4);
        let mut hearth = Hearth::with(&[fire], 0);
        let wall: Vec<IVec3> = (0..5)
            .flat_map(|x| (0..4).map(move |y| IVec3::new(5 + x, y, 5)))
            .collect();
        for &place in &wall {
            hearth.put(place, "wanderlands:block:planks");
        }
        hearth.run(2 * 20);
        assert!(hearth.done.burnt.len() < 3, "not all at once");
        hearth.run(20 * 60 * 20);
        let left = wall.iter().filter(|&&place| hearth.id(place).is_some());
        assert_eq!(left.count(), 0, "the wall is gone");
        assert!(hearth.ages().is_empty(), "and so is every fire");
        assert!(hearth.lying().is_empty(), "with no drop");
    }

    #[test]
    fn a_burnt_chest_drops_what_it_held_and_a_burnt_door_and_torch_are_gone_whole() {
        // specification/FIRE.md, Fire and items, and BLOCKS.md, Wooden door
        // and Torch: the door is one, and no torch is left hanging.
        let fire = IVec3::new(5, 0, 5);
        let mut hearth = Hearth::with(&[fire], 0);
        let (chest, foot, plank) = (fire + IVec3::X, fire - IVec3::X, fire + IVec3::Z);
        hearth.put(chest, CHEST_ID);
        let held = ItemStack::new("wanderlands:item:coal", 3);
        if let Some(chest) = hearth.contents.chest_mut(hearth.corner + chest) {
            chest.slots[0] = Some(held);
        }
        for (place, half) in [(foot, "lower"), (foot + IVec3::Y, "upper")] {
            let mut states = BlockStates::new();
            assert!(states.set("half", half).is_ok());
            let pos = hearth.corner + place;
            let put = hearth.world.set_block_with_states(pos, door::ID, &states);
            assert_eq!(put, Ok(()));
        }
        hearth.put(plank, "wanderlands:block:planks");
        hearth.put(plank + IVec3::Y, torch::ID);
        hearth.burn_beside(fire);
        for place in [chest, foot, foot + IVec3::Y, plank, plank + IVec3::Y] {
            assert_eq!(hearth.id(place), None, "at {place}");
        }
        let expected = [("wanderlands:item:coal", 3), ("wanderlands:item:torch", 1)];
        let expected = expected.map(|(id, count)| (id.to_owned(), count));
        assert_eq!(hearth.lying(), BTreeMap::from(expected));
        assert_eq!(hearth.id(fire), Some(FIRE_ID), "the fire burns on");
    }

    #[test]
    fn a_burnt_bed_is_gone_whole_and_the_torch_on_its_other_square_drops() {
        // specification/FIRE.md: a block fire consumes leaves an empty place
        // and no drop. BLOCKS.md, Bed: it is one block of two squares; Torch:
        // none is left hanging.
        let fire = IVec3::new(5, 0, 5);
        let mut hearth = Hearth::with(&[fire], 0);
        let [near, far, torch] = [1, 2, 3].map(|x| fire + IVec3::X * x);
        let facing = Facing::East;
        let bed = |half| (BED.id, Bed { facing, half }.states());
        let east = BlockStates::new()
            .with("facing", "east")
            .unwrap_or_default();
        for (place, (id, states)) in [
            (near, bed(Half::Near)),
            (far, bed(Half::Far)),
            (torch, (torch::ID, east)),
        ] {
            let pos = hearth.corner + place;
            let put = hearth.world.set_block_with_states(pos, id, &states);
            assert_eq!(put, Ok(()));
        }
        hearth.burn_beside(fire);
        for place in [near, far, torch] {
            assert_eq!(hearth.id(place), None, "at {place}");
        }
        let expected = ("wanderlands:item:torch".to_owned(), 1);
        assert_eq!(hearth.lying(), BTreeMap::from([expected]));
    }

    #[test]
    fn in_play_the_screen_of_a_burnt_workbench_closes_and_the_world_is_drawn_anew() {
        #[derive(Resource, Default)]
        struct Drawn(u32);
        let fire = IVec3::new(5, 0, 5);
        let mut hearth = Hearth::with(&[fire], 0);
        hearth.put(fire + IVec3::X, WORKBENCH_ID);
        let bench = hearth.corner + fire + IVec3::X;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_state::<AppState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(hearth.world)
            .insert_resource(UsedBlock(bench))
            .init_resource::<Drawn>()
            .add_plugins(FirePlugin::<MadeWorld>::default())
            .add_systems(Update, |world: Res<MadeWorld>, mut drawn: ResMut<Drawn>| {
                drawn.0 += u32::from(world.is_changed());
            });
        let mut next = app.world_mut().resource_mut::<NextState<AppState>>();
        next.set(AppState::InGame);
        app.update();
        let mut next = app.world_mut().resource_mut::<NextState<InGameOverlay>>();
        next.set(InGameOverlay::Workbench);
        app.update();
        app.world_mut().resource_mut::<Drawn>().0 = 0;
        let stands = |app: &App| {
            app.world()
                .resource::<MadeWorld>()
                .block_id(bench)
                .is_some()
        };
        let mut updates = 0;
        while stands(&app) && updates < 60 * 20 {
            app.update();
            updates += 1;
        }
        assert!(!stands(&app), "it burnt down within a minute");
        let drawn = app.world().resource::<Drawn>().0;
        assert!((1..updates).contains(&drawn), "{drawn} of {updates}");
        app.update();
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::None);
    }

    #[test]
    fn every_wooden_block_and_plant_of_the_list_is_flammable() {
        // specification/FIRE.md, Which blocks burn.
        for id in [
            "wanderlands:block:log",
            "wanderlands:block:planks",
            leaves::ID,
            SAPLING_ID,
            Stairs::WOODEN_ID,
            FENCE_ID,
            FENCE_GATE_ID,
            // specification/BLOCKS.md, Wooden door: a placed door burns like
            // a fence gate.
            door::ID,
            WORKBENCH_ID,
            CHEST_ID,
            BED.id,
            "wanderlands:block:grass",
            "wanderlands:block:high_grass",
            "wanderlands:block:poppy",
            "wanderlands:block:wheat_crop",
        ] {
            assert!(is_flammable(id), "{id} burns");
        }
    }

    #[test]
    fn blocks_that_are_not_wooden_never_burn() {
        // specification/FIRE.md, Which blocks burn: stone, cobblestone,
        // bedrock, the furnace, stone stairs and obsidian never burn; nor do
        // water, lava or fire itself.
        for id in [
            STONE_ID,
            COBBLESTONE_ID,
            BEDROCK.id,
            FURNACE_ID,
            Stairs::STONE_ID,
            OBSIDIAN_ID,
            "wanderlands:block:dirt",
            "wanderlands:block:sand",
            "wanderlands:fluid:lava",
            FIRE_ID,
        ] {
            assert!(!is_flammable(id), "{id} does not burn");
        }
    }
}

//! Fire: the fire block and which blocks burn (`specification/FIRE.md`,
//! `game-mechanics/FIRE.md`).
//!
//! Every fire in a loaded chunk tries again and again, at random moments; at
//! each try it may grow older or go out. When it tries and what comes of it is
//! in the script `data/scripts/core/fire.lua`; this module finds out what is
//! around the fire, draws the random numbers from the world's seed and changes
//! the blocks. A fire waits anew when its chunk is loaded again. How fire
//! spreads and burns blocks down (issue #225) is not written yet.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::access::BlockAccess;
use crate::blocks::state::{AGE, BlockStates};
use crate::faces::FACES;
use crate::messages::MessageLog;
use crate::player::ground::Collision;
use crate::scripting::ScriptError;
use crate::scripting::content::active;
use crate::scripting::fire::{BeforeTry, FireScript};
use crate::scripting::mods::stopped_message;
use crate::world::block_kinds::collision_in;
use crate::worldgen::WorldSeed;

/// The id of fire (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const FIRE_ID: &str = "wanderlands:block:fire";

/// Whether the block `id` is flammable, as the scripts define it
/// (`specification/FIRE.md`, Which blocks burn). The tree type is a state of
/// the wooden kinds, so one id covers every tree type.
pub fn is_flammable(id: &str) -> bool {
    active().block_data(id).is_some_and(|data| data.flammable)
}

/// Whether a block next to `pos`, on one of its six sides, is flammable.
pub fn touches_flammable(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> bool {
    FACES
        .iter()
        .any(|&side| world.block_id(pos + side).is_some_and(is_flammable))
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
pub trait FireWorld: BlockAccess {
    /// The seed of the world, for the random numbers.
    fn seed(&self) -> WorldSeed;
    /// Every fire in a loaded chunk, in a fixed order.
    fn fire_places(&self) -> Vec<IVec3>;
    /// How many chunks away from the chunk of `pos` the nearest player is, if
    /// there is one.
    fn chunks_to_player(&self, pos: IVec3) -> Option<u32>;
    /// Sets how old the fire at `pos` is. Returns whether it was set.
    fn set_age(&mut self, pos: IVec3, age: u8) -> bool;
}

/// The name of the seeded stream the random numbers are drawn from.
const DRAWS: &str = "fire";

/// The ticks each fire still waits until its next try, by place.
#[derive(Resource, Debug, Clone, Default)]
pub struct Fires {
    waits: BTreeMap<(i32, i32, i32), u32>,
    /// The ticks run so far, so that each try draws other numbers.
    ticks: u64,
}

/// Two random numbers from 0 up to 1 for the fire at `pos` at the tick `now`.
fn draws(seed: WorldSeed, pos: IVec3, now: u64) -> [f64; 2] {
    // World coordinates lie within 28 bits and heights within 8, so each
    // place has a number of its own.
    let across = |along: i32| u64::from(along as u32 & 0x0FFF_FFFF);
    let place = across(pos.x) << 36 | across(pos.z) << 8 | u64::from(pos.y as u32 & 0xFF);
    let mut stream = seed.stream_for(DRAWS, place, now);
    // The 53 bits an f64 holds exactly.
    std::array::from_fn(|_| (stream.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
}

/// Whether the block at `pos` is solid enough for a fire on it to burn on.
fn carries(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> bool {
    let block = world.block_id(pos);
    block.is_some_and(|id| collision_in(id, &world.block_states(pos)) != Collision::Passable)
}

/// One tick of every fire in `world`, as `script` says. Returns whether a
/// block changed. The error of a script that fails is given once; every fire
/// then burns on as it is.
pub fn tick(
    world: &mut impl FireWorld,
    fires: &mut Fires,
    script: &mut FireScript,
) -> Result<bool, ScriptError> {
    let seed = world.seed();
    let places = world.fire_places();
    let burning: BTreeSet<(i32, i32, i32)> = places.iter().map(|&pos| pos.into()).collect();
    fires.waits.retain(|place, _| burning.contains(place));
    fires.ticks += 1;
    let mut changed = false;
    for pos in places {
        let left = fires.waits.get(&pos.into()).copied();
        if let Some(left) = left.filter(|&left| left > 1) {
            fires.waits.insert(pos.into(), left - 1);
            continue;
        }
        let [wait, draw] = draws(seed, pos, fires.ticks);
        let Some(wait) = script.wait(wait)? else {
            return Ok(changed);
        };
        fires.waits.insert(pos.into(), wait);
        // A fire just seen waits first. Nothing is known of a chunk that is
        // not loaded, so a fire beside one waits for it.
        let mut sides = FACES.iter().filter(|side| side.y == 0);
        if left.is_none() || !sides.all(|&side| world.holds(pos + side)) {
            continue;
        }
        let old = age(&world.block_states(pos));
        let tried = script.try_once(BeforeTry {
            age: old,
            fed: touches_flammable(world, pos),
            carried: carries(world, pos - IVec3::Y),
            apart: world.chunks_to_player(pos),
            draw,
        })?;
        changed |= match tried {
            Some(None) => world.remove_block(pos),
            Some(Some(age)) if age != old => world.set_age(pos, age),
            _ => false,
        };
    }
    Ok(changed)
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

/// One tick of fire. The world counts as changed only when a fire grew older
/// or went out, so it is not drawn again on every tick.
fn burn<W: FireWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut fires: ResMut<Fires>,
    mut script: NonSendMut<FireScript>,
    messages: Option<ResMut<MessageLog>>,
) {
    match tick(world.bypass_change_detection(), &mut fires, &mut script) {
        Ok(true) => world.set_changed(),
        Ok(false) => {}
        Err(error) => {
            error!("{error}");
            if let Some(mut messages) = messages {
                messages.post(stopped_message(&error));
            }
        }
    }
}

/// Forgets the waits of the world the player leaves.
fn forget(mut fires: ResMut<Fires>) {
    *fires = Fires::default();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::bedrock::BEDROCK;
    use crate::blocks::kinds::chest::CHEST_ID;
    use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
    use crate::blocks::kinds::furnace::FURNACE_ID;
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
    use crate::blocks::kinds::sapling::SAPLING_ID;
    use crate::blocks::kinds::stairs::Stairs;
    use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
    use crate::blocks::kinds::workbench::WORKBENCH_ID;
    use crate::world::block_world::BlockWorld;
    use crate::world::streaming::MadeWorld;

    /// The most ticks from one try of a fire to its next, 2 seconds
    /// (`specification/FIRE.md`, How fire goes out).
    const LONGEST_WAIT: u32 = 40;

    /// A world with fires that are `age` old at `places` of a floor of stone
    /// high above the land, counted from its corner. The player is in the
    /// floor's chunk.
    struct Hearth {
        world: MadeWorld,
        corner: IVec3,
        fires: Fires,
        script: FireScript,
    }

    impl Hearth {
        fn with(places: &[IVec3], age: u8) -> Hearth {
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
                fires: Fires::default(),
                script: FireScript::default(),
            }
        }

        fn put(&mut self, place: IVec3, id: &str) {
            assert_eq!(self.world.set_block(self.corner + place, id), Ok(()));
        }

        fn take(&mut self, place: IVec3) {
            assert!(self.world.remove_block(self.corner + place));
        }

        fn run(&mut self, ticks: u32) {
            for _ in 0..ticks {
                let ran = tick(&mut self.world, &mut self.fires, &mut self.script);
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
            hearth.put(log, "wanderlands:block:log");
            hearth.run(3000);
            assert_eq!(hearth.ages(), [OLDEST], "it burns on beside the log");
            hearth.take(gone);
            hearth.run(LONGEST_WAIT);
            assert!(hearth.ages().is_empty(), "it is out at its next try");
        }
    }

    #[test]
    fn a_fire_stands_still_while_no_player_is_within_eight_chunks() {
        // specification/FIRE.md: fire burns only while a player is within 8
        // chunks. This one would go out at its next try.
        let mut hearth = Hearth::with(&[IVec3::new(5, 0, 5)], 4);
        hearth.step_away(9);
        hearth.run(10 * LONGEST_WAIT);
        assert_eq!(hearth.ages(), [4], "the player is 9 chunks away");
        hearth.step_away(8);
        hearth.run(LONGEST_WAIT);
        assert!(hearth.ages().is_empty(), "the player is 8 chunks away");
    }

    #[test]
    fn every_wooden_block_is_flammable() {
        // specification/FIRE.md, Which blocks burn: the list of wooden blocks.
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
            crate::blocks::kinds::door::ID,
            WORKBENCH_ID,
            CHEST_ID,
            BED.id,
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

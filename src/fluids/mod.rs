//! Fluids: still and flowing water and lava, how they spread and dry up,
//! what water sweeps away, where lava meets water, and the fires lava
//! starts (`specification/FLUIDS.md`; `game-mechanics/FLUIDS.md`, Water,
//! Lava). Lava hurting the player (#228) and moving in water or lava (#214)
//! are not here.
//!
//! The fluids area does not know which world it works in: the world area
//! implements [`FluidWorld`] for the world it shows and adds
//! [`FluidsPlugin`] for it.

pub mod lava;
mod schedule;
pub mod water;

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::worldgen::seed::SplitMix64;
use lava::{Lava, LavaRules};
use water::Water;

/// The four places beside a place, in a fixed order.
const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];

/// The six places next to a place.
const NEIGHBOURS: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

/// How many rounds of reacting to changes one tick allows at most, so that a
/// world that keeps changing cannot hold up a tick.
const MOST_ROUNDS: usize = 64;

/// Whether the block with the full id `id` is water or lava.
pub fn is_fluid(id: &str) -> bool {
    id == WATER_ID || id == LAVA_ID
}

/// What the fluids need of the world they work in. The world area
/// implements it for the world it shows.
/// Nothing flows to a place the world does not hold.
pub trait FluidWorld: BlockAccess {
    /// The fluid level of the block at `pos`, if it holds a fluid with a
    /// level. A fluid with no level is still.
    fn fluid_level(&self, pos: IVec3) -> Option<u8>;
    /// Puts the block `id` (`None` for air) at `pos`, whatever was there,
    /// with the fluid level `level` (`None` for a block that is not a fluid).
    /// Returns whether the place is part of the world and now holds it.
    fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool;
    /// Every place that holds lava, still or flowing, whether it has a level
    /// or not: lava that world generation made has none. Lava with no
    /// flammable block near enough for a fire to start may be left out.
    fn lava_places(&self) -> Vec<IVec3>;
    /// Whether the part of the world `pos` lies in is loaded. Fluids wait
    /// where it is not.
    fn is_loaded(&self, _pos: IVec3) -> bool {
        true
    }
    /// The places whose block or fluid level changed since the last call,
    /// each once, and forgets them. A freshly made world has no changed
    /// places, so its fluids stay at rest.
    fn take_fluid_changes(&mut self) -> Vec<IVec3>;
}

/// Water and lava in the world `W`. The world area adds it for the world it
/// shows.
pub struct FluidsPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for FluidsPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: FluidWorld + Resource<Mutability = Mutable>> Plugin for FluidsPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lava>()
            .init_resource::<Water>()
            .add_systems(OnEnter(AppState::InGame), rest)
            .add_systems(FixedUpdate, flow::<W>.in_set(FluidsFlow).run_if(playing));
    }
}

/// The system that lets the fluids flow at each game tick.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FluidsFlow;

/// What still spread in the world the player was in before does not spread
/// in the world they enter.
fn rest(mut lava: ResMut<Lava>, mut water: ResMut<Water>) {
    *lava = Lava::default();
    *water = Water::default();
}

/// How far around a place that updates the world must be loaded, in blocks:
/// an update reads and changes the places beside its own, and a change wakes
/// the fluid beside that.
const LOADED_AROUND: i32 = 2;

/// Whether the world is loaded around `pos`, so that the fluid there can
/// update as it would with the whole world loaded. Until then it waits
/// (`specification/FLUIDS.md`, Water and the world).
fn is_loaded_around(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    [-LOADED_AROUND, LOADED_AROUND].iter().all(|&dx| {
        [-LOADED_AROUND, LOADED_AROUND].iter().all(|&dz| {
            world.is_loaded(IVec3::new(
                pos.x.saturating_add(dx),
                pos.y,
                pos.z.saturating_add(dz),
            ))
        })
    })
}

/// A random number that depends only on the tick and the place, the same on
/// every platform: for the fires lava starts and what a swept-away block drops.
fn place_draw(now: u64, pos: IVec3) -> u64 {
    let place = (u64::from(pos.x as u32) << 32 | u64::from(pos.z as u32))
        ^ u64::from(pos.y as u32).rotate_left(17);
    SplitMix64(now.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(place)).next_u64()
}

/// The fluids that still spread in the world, for saving it, for unloading a
/// part of it and for going on after either. Without [`FluidsPlugin`]
/// nothing flows.
#[derive(SystemParam)]
pub struct SpreadingFluids<'w> {
    lava: Option<ResMut<'w, Lava>>,
    water: Option<ResMut<'w, Water>>,
}

impl SpreadingFluids<'_> {
    /// Whether fluids flow in this world.
    pub fn flow(&self) -> bool {
        self.lava.is_some() && self.water.is_some()
    }

    /// Takes out the places `wanted` accepts whose fluid still spreads, with
    /// the ticks left until each updates. `changes` are the places that
    /// changed since the last tick, whose fluids have yet to notice it.
    pub fn take(
        &mut self,
        world: &impl FluidWorld,
        changes: &[IVec3],
        wanted: impl Fn(IVec3) -> bool,
    ) -> Vec<(IVec3, u32)> {
        let (Some(lava), Some(water)) = (self.lava.as_deref_mut(), self.water.as_deref_mut())
        else {
            return Vec::new();
        };
        for pos in schedule::near(changes) {
            // Noticed at the next tick, one pace before the update.
            if lava::is_lava(world, pos) {
                lava.go_on(pos, LavaRules::SURFACE.ticks_per_block + 1);
            } else if water::is_water(world, pos) {
                water.go_on(pos, water::TICKS_PER_BLOCK + 1);
            }
        }
        // A place that no longer holds the fluid it waited with has nothing
        // left to spread.
        let mut taken = lava.take_spreading(&wanted);
        taken.retain(|&(pos, _)| lava::is_lava(world, pos));
        let mut wet = water.take_spreading(&wanted);
        wet.retain(|&(pos, _)| water::is_water(world, pos));
        taken.append(&mut wet);
        taken
    }

    /// Lets each fluid of `spreading` go on once its ticks left are over. A
    /// place that holds no fluid is left out.
    pub fn go_on(&mut self, world: &impl FluidWorld, spreading: &[(IVec3, u32)]) {
        let (Some(lava), Some(water)) = (self.lava.as_deref_mut(), self.water.as_deref_mut())
        else {
            return;
        };
        for &(pos, ticks_left) in spreading {
            if lava::is_lava(world, pos) {
                lava.go_on(pos, ticks_left);
            } else if water::is_water(world, pos) {
                water.go_on(pos, ticks_left);
            }
        }
    }
}

/// One tick of water and lava in the surface world, the only world of the
/// MVP. The world counts as changed only when its blocks change, so it is
/// not drawn again on every tick.
fn flow<W: FluidWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut lava: ResMut<Lava>,
    mut water: ResMut<Water>,
) {
    if tick(
        world.bypass_change_detection(),
        &mut lava,
        &mut water,
        LavaRules::SURFACE,
    ) {
        world.set_changed();
    }
}

/// Hands the places that changed to lava and water, until no change is
/// left. Returns whether a block changed.
fn notice(
    world: &mut (impl FluidWorld + ?Sized),
    lava: &mut Lava,
    water: &mut Water,
    rules: LavaRules,
) -> bool {
    let mut changed = false;
    for _ in 0..MOST_ROUNDS {
        let changes = world.take_fluid_changes();
        if changes.is_empty() {
            break;
        }
        changed |= lava.react(world, &changes, rules);
        water.react(world, &changes);
    }
    changed
}

/// One game tick of water and lava in `world`: the fluids next to changed
/// places wake (lava meets water at once), the water and lava due this tick
/// update, and lava tries to start fires at its interval. Returns whether a
/// block changed.
pub fn tick(
    world: &mut (impl FluidWorld + ?Sized),
    lava: &mut Lava,
    water: &mut Water,
    rules: LavaRules,
) -> bool {
    lava.advance();
    water.advance();
    let mut changed = notice(world, lava, water, rules);
    changed |= lava.run_due(world, rules);
    changed |= water.run_due(world);
    // What changed this tick wakes its fluids now, so the next block follows
    // one pace after this one.
    changed |= notice(world, lava, water, rules);
    if lava.try_fires(world) {
        changed = true;
        notice(world, lava, water, rules);
    }
    changed
}

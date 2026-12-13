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
pub mod water;

use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::playing;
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

/// What the fluids need of the world they work in. The world area
/// implements it for the world it shows.
pub trait FluidWorld {
    /// The full id of the block at `pos`; `None` for air.
    fn block_id(&self, pos: IVec3) -> Option<String>;
    /// Whether `pos` is part of the world. Nothing flows to a place outside
    /// it.
    fn holds(&self, pos: IVec3) -> bool;
    /// The fluid level of the block at `pos`, if it holds a fluid with a
    /// level. A fluid with no level is still.
    fn fluid_level(&self, pos: IVec3) -> Option<u8>;
    /// Puts the block `id` (`None` for air) at `pos`, whatever was there,
    /// with the fluid level `level` (`None` for a block that is not a fluid).
    /// Returns whether the place is part of the world and now holds it.
    fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool;
    /// Every place that holds a fluid with a level.
    fn fluid_places(&self) -> Vec<IVec3>;
    /// The places whose block or fluid level changed since the last call,
    /// each once, and forgets them. A freshly made world has no changed
    /// places, so its fluids stay at rest.
    fn take_fluid_changes(&mut self) -> Vec<IVec3>;
    /// Leaves `count` of the item `item` lying at `pos`, as a block that
    /// water swept away drops it (`specification/FLUIDS.md`, Water sweeps
    /// small blocks away).
    fn drop_item(&mut self, pos: IVec3, item: &str, count: u32);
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
            .add_systems(FixedUpdate, flow::<W>.run_if(playing));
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

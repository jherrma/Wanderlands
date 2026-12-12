//! Fluids: still and flowing lava, how lava spreads and dries up, what it
//! does where it meets water, and the fires it starts
//! (`specification/FLUIDS.md`, Lava; `game-mechanics/FLUIDS.md`, Lava).
//! Water (issue #198), lava hurting the player (#228) and moving in lava
//! (#214) are not here.
//!
//! The fluids area does not know which world it works in: the world area
//! implements [`FluidWorld`] for the world it shows and adds
//! [`FluidsPlugin`] for it.

pub mod lava;

use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::playing;
use lava::{Lava, LavaRules};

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
}

/// Lava in the world `W`. The world area adds it for the world it shows.
pub struct FluidsPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for FluidsPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: FluidWorld + Resource<Mutability = Mutable>> Plugin for FluidsPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lava>()
            .add_systems(FixedUpdate, flow::<W>.run_if(playing));
    }
}

/// One tick of lava in the surface world, the only world of the MVP. The
/// world counts as changed only when its blocks change, so it is not drawn
/// again on every tick.
fn flow<W: FluidWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut lava: ResMut<Lava>,
) {
    if lava::tick(
        world.bypass_change_detection(),
        &mut lava,
        LavaRules::SURFACE,
    ) {
        world.set_changed();
    }
}

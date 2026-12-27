//! What the tests ask of the player at this computer, and give them.

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use super::local::LocalPlayer;

/// What the player at this computer has of `T`.
pub(crate) fn own<T: Component>(app: &App) -> &T {
    let Some(own) = own_if_any(app) else {
        unreachable!("the player at this computer has it");
    };
    own
}

/// [`own`], if there is such a player and they have it.
pub(crate) fn own_if_any<T: Component>(app: &App) -> Option<&T> {
    let world = app.world();
    let mut players = world.try_query_filtered::<&T, With<LocalPlayer>>()?;
    players.single(world).ok()
}

/// [`own`], to be changed.
pub(crate) fn own_mut<T: Component<Mutability = Mutable>>(app: &mut App) -> Mut<'_, T> {
    let world = app.world_mut();
    let mut players = world.query_filtered::<&mut T, With<LocalPlayer>>();
    let Ok(own) = players.single_mut(world) else {
        unreachable!("the player at this computer has it");
    };
    own
}

/// Gives the player at this computer `thing`. Where there is none yet, one who has
/// nothing else stands in for them.
pub(crate) fn give(app: &mut App, thing: impl Bundle) -> Entity {
    let world = app.world_mut();
    let mut players = world.query_filtered::<Entity, With<LocalPlayer>>();
    let player = (players.single(world)).unwrap_or_else(|_| world.spawn(LocalPlayer).id());
    world.entity_mut(player).insert(thing);
    player
}

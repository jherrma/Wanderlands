//! What the tests ask of the player at this computer, and give them.

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use super::local::LocalPlayer;

/// The player at this computer in a test app.
pub(crate) trait OwnPlayer {
    /// Gives them `thing`. Where there is no such player yet, one who has nothing
    /// else stands in for them.
    fn give(&mut self, thing: impl Bundle) -> &mut Self;

    /// What they have of `T`.
    fn own<T: Component>(&self) -> &T;

    /// [`OwnPlayer::own`], if there is such a player and they have it.
    fn own_if_any<T: Component>(&self) -> Option<&T>;

    /// [`OwnPlayer::own`], to be changed.
    fn own_mut<T: Component<Mutability = Mutable>>(&mut self) -> Mut<'_, T>;
}

impl OwnPlayer for App {
    fn give(&mut self, thing: impl Bundle) -> &mut Self {
        let world = self.world_mut();
        let mut players = world.query_filtered::<Entity, With<LocalPlayer>>();
        let player = (players.single(world)).unwrap_or_else(|_| world.spawn(LocalPlayer).id());
        world.entity_mut(player).insert(thing);
        self
    }

    fn own<T: Component>(&self) -> &T {
        let Some(own) = self.own_if_any() else {
            unreachable!("the player at this computer has it");
        };
        own
    }

    fn own_if_any<T: Component>(&self) -> Option<&T> {
        let world = self.world();
        let mut players = world.try_query_filtered::<&T, With<LocalPlayer>>()?;
        players.single(world).ok()
    }

    fn own_mut<T: Component<Mutability = Mutable>>(&mut self) -> Mut<'_, T> {
        let world = self.world_mut();
        let mut players = world.query_filtered::<&mut T, With<LocalPlayer>>();
        let Ok(own) = players.single_mut(world) else {
            unreachable!("the player at this computer has it");
        };
        own
    }
}

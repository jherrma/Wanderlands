//! What the tests ask of the player at this computer, and give them.

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use super::death::{ReturnTo, ReturnToWorld};
use super::local::LocalPlayer;
use super::movement::Body;
use super::screens::OpenScreen;
use crate::modes::{GameMode, WorldMode};

/// The player at this computer in a test app.
pub(crate) trait OwnPlayer {
    /// Gives them `thing`. Where there is no such player yet, one who has nothing
    /// else but the screens they open stands in for them.
    fn give(&mut self, thing: impl Bundle) -> &mut Self;

    /// Who they are.
    fn own_entity(&mut self) -> Entity;

    /// They ask to return to the world after they died.
    fn ask_to_return(&mut self, to: ReturnTo);

    /// Every player plays in `mode`, those who come later too, as in a world made
    /// in it.
    fn play_in(&mut self, mode: GameMode) -> &mut Self;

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
        let player = (players.single(world))
            .unwrap_or_else(|_| world.spawn((LocalPlayer, OpenScreen::default())).id());
        world.entity_mut(player).insert(thing);
        self
    }

    fn own_entity(&mut self) -> Entity {
        let world = self.world_mut();
        let mut players = world.query_filtered::<Entity, With<LocalPlayer>>();
        let Ok(player) = players.single(world) else {
            unreachable!("there is a player at this computer");
        };
        player
    }

    fn ask_to_return(&mut self, to: ReturnTo) {
        let player = self.own_entity();
        self.world_mut().write_message(ReturnToWorld { player, to });
    }

    fn play_in(&mut self, mode: GameMode) -> &mut Self {
        self.insert_resource(WorldMode(mode));
        let world = self.world_mut();
        for mut own in world.query::<&mut GameMode>().iter_mut(world) {
            *own = mode;
        }
        self.add_observer(
            |player: On<Add<Body>>, mode: Res<WorldMode>, mut modes: Query<&mut GameMode>| {
                if let Ok(mut own) = modes.get_mut(player.entity) {
                    *own = mode.0;
                }
            },
        )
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

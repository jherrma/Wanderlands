//! The player at this computer: the pointer the window holds, the mouse and the
//! stick that turn the view, and the camera at the eyes. The rules do without
//! it ([`PlayerPlugin`](super::PlayerPlugin)), so they run without a window.

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::app_state::{AppState, PauseState, player_controls, playing};

use super::cursor::{hold_cursor, hold_cursor_again, release_cursor};
use super::view::{
    MouseCounts, PointerHeld, TurnSpeeds, TurnsView, look_around, look_with_stick, place_camera,
};

/// Marks the player this game belongs to: the one at this computer, whose eyes
/// the picture is drawn from, whose bars and items are on the screen and whose
/// menus are open. A world may hold other players beside them
/// (`specification/MULTIPLAYER.md`, Playing together).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LocalPlayer;

/// What the player at this computer needs in this build: [`LocalPlayerPlugin`],
/// and on macOS the reader of the mouse's own movement with it.
pub struct LocalPlayerPlugins;

impl PluginGroup for LocalPlayerPlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>().add(LocalPlayerPlugin);
        #[cfg(target_os = "macos")]
        let group = group.add(super::mac_mouse::MacMousePlugin);
        group
    }
}

/// Whether `plugins` hold everything [`LocalPlayerPlugins`] adds for this
/// build. Only the game's own test uses it, so the private readers stay
/// private.
#[cfg(test)]
pub(crate) fn has_the_local_player(plugins: &PluginGroupBuilder) -> bool {
    let has = plugins.contains::<LocalPlayerPlugin>();
    #[cfg(target_os = "macos")]
    let has = has && plugins.contains::<super::mac_mouse::MacMousePlugin>();
    has
}

/// Holds the pointer during play, turns the view and sees the world from the
/// player's eyes.
pub struct LocalPlayerPlugin;

impl Plugin for LocalPlayerPlugin {
    fn build(&self, app: &mut App) {
        // The player enters with the camera, in the same step.
        app.register_required_components::<LocalPlayer, Camera3d>()
            .init_resource::<PointerHeld>()
            .init_resource::<TurnSpeeds>()
            .init_resource::<MouseCounts>()
            .add_systems(OnEnter(AppState::InGame), hold_cursor)
            .add_systems(OnExit(AppState::InGame), release_cursor)
            // The in-game menu gives the pointer back for its buttons, and
            // closing it holds the pointer again for play.
            .add_systems(OnEnter(PauseState::Paused), release_cursor)
            .add_systems(OnExit(PauseState::Paused), hold_cursor)
            .add_systems(
                Update,
                (
                    hold_cursor_again.run_if(playing),
                    look_around.in_set(TurnsView).run_if(player_controls),
                    look_with_stick.in_set(TurnsView).run_if(player_controls),
                    place_camera,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

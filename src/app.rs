//! The window and the plugin list, and those of the server: the one file that names every
//! area.

use std::time::Duration;

use bevy::app::{PluginGroupBuilder, ScheduleRunnerPlugin};
use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;

use crate::app_state::{AppState, WINDOW_TITLE};
use crate::rules::RulesPlugins;
use crate::world::streaming::MadeWorld;
use crate::{
    assets, controls, frame_rate, glass, hud, menu, mods, multiplayer, player, render, save,
    server, settings, sound, storage, text, theme,
};

/// Starts the game: opens the window and adds one plugin per area.
pub fn run() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(primary_window()),
                    // The main menu answers it (`menu::main_menu`).
                    close_when_requested: false,
                    ..default()
                })
                .set(log_plugin()),
        )
        .init_state::<AppState>()
        .add_plugins(GamePlugins)
        .run();
}

fn log_plugin() -> LogPlugin {
    LogPlugin {
        // It writes the addresses of other players (AGENTS.md rule 34).
        filter: format!("{DEFAULT_FILTER}quinn_udp=off"),
        ..default()
    }
}

/// How often the server looks for what players have sent. The rules run in ticks of their own.
const SERVER_FRAME: Duration = Duration::from_millis(10);

/// Starts the dedicated server (`specification/SERVER.md`), which needs no window, graphics
/// chip or sound device. Gives how it ended.
pub fn run_server() -> AppExit {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(SERVER_FRAME)))
        .add_plugins((log_plugin(), StatesPlugin, ServerPlugins));
    if let Err(problem) = server::start(&mut app) {
        error!("the server does not start. {problem}");
        return AppExit::error();
    }
    server::stop_when_asked(&app);
    app.run()
}

/// What a server has of the game: the rules, the mods, saving and joining.
pub struct ServerPlugins;

impl PluginGroup for ServerPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(storage::StoragePlugin)
            .add(mods::ModsPlugin)
            .add(save::SavePlugin)
            .add_group(RulesPlugins::<save::ChunkStore>::default())
            .add(multiplayer::MultiplayerPlugin)
    }
}

/// One plugin per area, in the order the game adds them. It is a group so a
/// test can look at what the game starts with, without opening a window.
struct GamePlugins;

impl PluginGroup for GamePlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>()
            .add(storage::StoragePlugin)
            // After the storage: the settings are read from its data folder.
            .add(settings::SettingsPlugin)
            .add(frame_rate::FrameRatePlugin)
            // After the storage and the settings: the mods of a world are read from the data
            // folder and held to the script memory of the settings.
            .add(mods::ModsPlugin)
            .add(hud::messages::MessagesPlugin)
            .add(save::SavePlugin)
            .add(assets::AssetLookupPlugin)
            .add(text::InterfaceFontPlugin)
            // After the settings, which hold the colour scheme.
            .add(theme::ThemePlugin)
            .add(glass::GlassPlugin)
            .add(controls::ControllerPlugin)
            .add(menu::MenuPlugin)
            .add(render::RenderPlugin)
            .add(hud::HudPlugin)
            .add_group(player::local::LocalPlayerPlugins)
            // The save keeps the chunks that are unloaded.
            .add_group(RulesPlugins::<save::ChunkStore>::default())
            .add(multiplayer::MultiplayerPlugin)
            .add(multiplayer::discovery::DiscoveryPlugin)
            .add(sound::SoundPlugin)
            .add(ShownWorldPlugin);
        with_debug_tools(group)
    }
}

/// The made world is what the player sees and hears: its blocks, the cracks of
/// a break, what lies in it, its clouds, the outline of the pointed block, the
/// debug overlay, and the sounds of its blocks and creatures.
struct ShownWorldPlugin;

impl Plugin for ShownWorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            render::flat_world::FlatWorldPlugin::<MadeWorld>::default(),
            hud::block_highlight::BlockHighlightPlugin::<MadeWorld>::default(),
            render::cracks::CracksPlugin::<MadeWorld>::default(),
            sound::BlockSoundsPlugin::<MadeWorld>::default(),
            render::dropped::DroppedLooksPlugin::<MadeWorld>::default(),
            render::clouds::CloudsPlugin::<MadeWorld>::default(),
            sound::CreatureSoundsPlugin::<MadeWorld>::default(),
            hud::debug_overlay::DebugOverlayPlugin::<MadeWorld>::default(),
        ));
    }
}

/// The debug world generation tool, in debug builds only.
#[cfg(debug_assertions)]
fn with_debug_tools(group: PluginGroupBuilder) -> PluginGroupBuilder {
    group.add(crate::debug_worldgen::DebugWorldGenPlugin)
}

/// A release build has no debug tools.
#[cfg(not(debug_assertions))]
fn with_debug_tools(group: PluginGroupBuilder) -> PluginGroupBuilder {
    group
}

/// The smallest size of the window, in logical pixels (`game-mechanics/MISC.md`, Window).
pub const SMALLEST_WINDOW: Vec2 = Vec2::new(854.0, 600.0);

/// The primary window.
fn primary_window() -> Window {
    Window {
        title: WINDOW_TITLE.into(),
        resize_constraints: bevy::window::WindowResizeConstraints {
            min_width: SMALLEST_WINDOW.x,
            min_height: SMALLEST_WINDOW.y,
            ..default()
        },
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_reads_the_players_settings() {
        assert!(GamePlugins.build().contains::<settings::SettingsPlugin>());
    }

    #[test]
    fn the_game_loads_its_mods() {
        assert!(GamePlugins.build().contains::<mods::ModsPlugin>());
    }

    #[test]
    fn the_window_cannot_be_made_smaller_than_854_by_600() {
        // game-mechanics/MISC.md, Window.
        let limits = primary_window().resize_constraints.check_constraints();
        assert_eq!((limits.min_width, limits.min_height), (854.0, 600.0));
    }

    #[test]
    fn the_game_starts_with_the_players_readers_of_the_pointer() {
        assert!(
            player::local::has_the_local_player(&GamePlugins.build()),
            "the game must add `player::local::LocalPlayerPlugins`: without it, macOS reads no mouse counts"
        );
    }
}

//! The window and the plugin list: the one file that names every area.

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::app_state::{AppState, WINDOW_TITLE};
use crate::{
    assets, creatures, day_night, hud, inventory, menu, player, render, save, settings, sound,
    storage, text, world,
};

/// Starts the game: opens the window and adds one plugin per area.
pub fn run() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(primary_window()),
            // Closing the window asks first, as Quit does (`menu`).
            close_when_requested: false,
            ..default()
        }))
        .init_state::<AppState>()
        .add_plugins(GamePlugins)
        .run();
}

/// One plugin per area, in the order the game adds them. It is a group so a
/// test can look at what the game starts with, without opening a window.
struct GamePlugins;

impl PluginGroup for GamePlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>()
            .add(storage::StoragePlugin)
            // After the storage: the mods are read from its data folder, and every area after
            // this one sees the content they add.
            .add(crate::scripting::mods::ScriptingPlugin)
            // After the storage: the settings are read from its data folder.
            .add(settings::SettingsPlugin)
            .add(save::SavePlugin)
            .add(assets::AssetLookupPlugin)
            .add(text::InterfaceFontPlugin)
            .add(day_night::DayNightPlugin)
            .add(menu::MenuPlugin)
            .add(render::RenderPlugin)
            .add(hud::HudPlugin)
            .add(inventory::InventoryPlugin)
            .add_group(player::PlayerPlugins)
            .add(creatures::CreaturesPlugin)
            .add(sound::SoundPlugin)
            .add(world::WorldPlugin);
        with_debug_tools(group)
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

/// The primary window.
fn primary_window() -> Window {
    Window {
        title: WINDOW_TITLE.into(),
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
        assert!(
            GamePlugins
                .build()
                .contains::<crate::scripting::mods::ScriptingPlugin>()
        );
    }

    #[test]
    fn the_game_starts_with_the_players_readers_of_the_pointer() {
        assert!(
            player::has_the_player(&GamePlugins.build()),
            "the game must add `player::PlayerPlugins`: without it, macOS reads no mouse counts"
        );
    }
}

//! The menus.

pub mod buttons;
pub mod main_menu;
pub mod pause_menu;
pub mod settings_page;
pub mod submenu;
pub mod world_list;

use bevy::prelude::*;

/// Adds the menus.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            buttons::MenuButtonsPlugin,
            main_menu::MainMenuPlugin,
            world_list::WorldListPlugin,
            pause_menu::PauseMenuPlugin,
            settings_page::SettingsPagePlugin,
        ));
    }
}

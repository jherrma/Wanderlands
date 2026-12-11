//! The menus.

pub mod main_menu;
pub mod pause_menu;
pub mod submenu;
pub mod world_list;

use bevy::prelude::*;

/// Adds the menus.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            main_menu::MainMenuPlugin,
            world_list::WorldListPlugin,
            pause_menu::PauseMenuPlugin,
        ));
    }
}

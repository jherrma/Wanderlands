//! The menus.

pub mod main_menu;
pub mod pause_menu;

use bevy::prelude::*;

/// Adds the menus.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((main_menu::MainMenuPlugin, pause_menu::PauseMenuPlugin));
    }
}

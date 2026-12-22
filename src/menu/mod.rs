//! The menus.

pub mod buttons;
pub mod death_screen;
pub mod main_menu;
pub mod navigation;
pub mod new_world;
pub mod pause_difficulty;
pub mod pause_menu;
mod scrollbar;
pub mod settings_page;
pub mod slider;
pub mod submenu;
mod switch;
mod text_field;
pub mod world_list;

use bevy::prelude::*;

/// Gives the controls of every menu the look of their state.
pub(crate) struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, scrollbar::show_scrollbars)
            .add_systems(
                PostUpdate,
                (buttons::paint_buttons, switch::paint_sides).before(crate::theme::paint),
            );
    }
}

/// Adds the menus.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            ControlsPlugin,
            main_menu::MainMenuPlugin,
            new_world::NewWorldPlugin,
            world_list::WorldListPlugin,
            pause_menu::PauseMenuPlugin,
            settings_page::SettingsPagePlugin,
            death_screen::DeathScreenPlugin,
        ));
    }
}

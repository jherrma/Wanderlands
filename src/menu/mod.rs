//! The menus.

pub mod buttons;
pub mod death_screen;
mod fit;
pub mod main_menu;
pub mod navigation;
pub mod new_world;
pub mod pause_difficulty;
pub mod pause_menu;
pub mod scene;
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
            scene::ScenePlugin,
            new_world::NewWorldPlugin,
            world_list::WorldListPlugin,
            pause_menu::PauseMenuPlugin,
            settings_page::SettingsPagePlugin,
            death_screen::DeathScreenPlugin,
        ));
    }
}

/// The main menu and the settings in a window of `size` logical pixels on a
/// display scaled by `scale`, laid out by the engine's own layout.
#[cfg(test)]
fn laid_out_menu(scale: f32, size: Vec2, folder: crate::storage::DataFolder) -> App {
    use crate::app_state::AppState;
    use bevy::{
        input::InputPlugin,
        picking::DefaultPickingPlugins,
        render::{camera::CameraPlugin, texture::ManualTextureViews},
        state::app::StatesPlugin,
        text::TextPlugin,
        ui::UiPlugin,
        window::{PrimaryWindow, WindowResolution},
    };
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        AssetPlugin::default(),
        WindowPlugin {
            primary_window: None,
            ..default()
        },
        ImagePlugin::default(),
        CameraPlugin,
        TransformPlugin,
        InputPlugin,
        DefaultPickingPlugins,
        TextPlugin,
        UiPlugin,
    ))
    .init_resource::<crate::assets::lookup::AssetLookup>()
    .init_asset::<bevy::image::TextureAtlasLayout>()
    .init_resource::<ManualTextureViews>()
    .init_state::<AppState>()
    .insert_resource(folder)
    .add_plugins((
        crate::text::font::InterfaceFontPlugin,
        main_menu::MainMenuPlugin,
        settings_page::SettingsPagePlugin,
    ));
    app.world_mut().spawn((
        Window {
            resolution: WindowResolution::new((size.x * scale) as u32, (size.y * scale) as u32)
                .with_scale_factor_override(scale),
            ..default()
        },
        PrimaryWindow,
    ));
    app.world_mut().spawn(Camera2d);
    app.update();
    app
}

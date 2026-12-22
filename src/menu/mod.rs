//! The menus.

pub mod buttons;
pub mod death_screen;
pub(crate) mod fit;
pub mod main_menu;
pub mod navigation;
pub mod new_world;
pub mod pause_difficulty;
pub mod pause_menu;
pub mod scene;
pub(crate) mod scrollbar;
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
                (
                    buttons::paint_buttons,
                    switch::paint_sides,
                    text_field::show_fields.before(bevy::ui::UiSystems::Prepare),
                )
                    .before(crate::theme::paint),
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

/// The main menu and its submenus in a window of `size` logical pixels on a
/// display scaled by `scale`, laid out by the engine's own layout.
#[cfg(test)]
pub(crate) fn laid_out_menu(scale: f32, size: Vec2, folder: crate::storage::DataFolder) -> App {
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
        world_list::WorldListPlugin,
        new_world::NewWorldPlugin,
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

/// Where the first node laid out that has `C` and matches `wanted` lies in
/// the window, in physical pixels, and its height in interface units.
#[cfg(test)]
pub(crate) fn place_of<C: Component>(
    app: &mut App,
    wanted: impl Fn(&C) -> bool,
) -> Option<(Rect, f32)> {
    let mut nodes = app
        .world_mut()
        .query::<(&C, &ComputedNode, &UiGlobalTransform)>();
    nodes
        .iter(app.world())
        .find(|(c, node, _)| wanted(c) && node.size.y > 0.0)
        .map(|(_, node, at)| {
            // As large as it is drawn.
            let size = at.transform_vector2(node.size);
            (
                Rect::from_center_size(at.translation, size),
                size.y * node.inverse_scale_factor,
            )
        })
}

/// Whether `inner` lies in `outer`, but for the rounding to whole pixels.
#[cfg(test)]
pub(crate) fn inside(inner: Rect, outer: Rect) -> bool {
    let outer = outer.inflate(0.5);
    outer.contains(inner.min) && outer.contains(inner.max)
}

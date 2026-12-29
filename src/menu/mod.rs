//! The menus.

pub mod bindings_page;
pub mod buttons;
pub mod death_screen;
pub(crate) mod fit;
pub mod main_menu;
pub mod navigation;
pub mod new_world;
pub(crate) mod on_screen_keyboard;
pub mod pause_difficulty;
pub mod pause_menu;
pub mod pause_network;
pub mod scene;
pub(crate) mod scrollbar;
pub mod servers;
pub mod settings_page;
pub mod slider;
pub mod submenu;
mod switch;
pub(crate) mod text_field;
pub mod world_list;

use bevy::prelude::*;

/// Gives the controls of every menu the look of their state, and text fields
/// their on-screen keyboard.
pub(crate) struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(on_screen_keyboard::OnScreenKeyboardPlugin)
            .add_systems(Update, (scrollbar::show_scrollbars, text_field::show_ends))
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
            servers::ServersPlugin,
            pause_menu::PauseMenuPlugin,
            settings_page::SettingsPagePlugin,
            bindings_page::BindingsPagePlugin,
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
        bindings_page::BindingsPagePlugin,
        world_list::WorldListPlugin,
        servers::ServersPlugin,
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

/// Taps a key as the window sends it, for the engine's own input plugin.
#[cfg(test)]
pub(crate) fn tap_in_window(
    app: &mut App,
    key_code: KeyCode,
    logical_key: bevy::input::keyboard::Key,
) {
    use bevy::input::{ButtonState, keyboard::KeyboardInput};
    for state in [ButtonState::Pressed, ButtonState::Released] {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: logical_key.clone(),
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
    }
    app.update();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::main_menu::MenuScreen;

    #[test]
    fn the_world_list_and_the_settings_are_one_panel_in_one_place() {
        // game-mechanics/INTERFACE.md, Interface: screens: both are 800 by 600.
        let folder = std::env::temp_dir().join("wanderlands-no-worlds");
        let folder = crate::storage::DataFolder::Ready(folder);
        let mut app = laid_out_menu(1.0, Vec2::new(1280.0, 720.0), folder);
        let panels = [MenuScreen::WorldList, MenuScreen::Settings].map(|screen| {
            app.insert_resource(NextState::Pending(screen));
            (0..3).for_each(|_| app.update());
            // The main menu's column lies behind the submenu.
            let mut submenus = app.world_mut().query::<(&submenu::Submenu, &Children)>();
            let panel = submenus
                .iter(app.world())
                .find_map(|(_, held)| held.first());
            let panel = app.world().entity(*panel?);
            let (node, at) = panel
                .get_components::<(&ComputedNode, &UiGlobalTransform)>()
                .ok()?;
            Some(Rect::from_center_size(at.translation, node.size))
        });
        let wanted = Rect::from_center_size(Vec2::new(640.0, 360.0), Vec2::new(800.0, 600.0));
        assert_eq!(panels, [Some(wanted); 2]);
    }
}

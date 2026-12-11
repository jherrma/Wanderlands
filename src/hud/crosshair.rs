//! The crosshair: a small cross at the centre of the screen while the player
//! is in the world (`specification/CONTROLS.md`, Block highlight and
//! crosshair). Menus do not show it.

use bevy::prelude::*;

use crate::app_state::AppState;

/// Length of each bar of the cross, in logical pixels. Template value: the
/// spec says only "small" and gives no size, so this is the smallest size
/// that stays clearly visible.
const BAR_LENGTH: f32 = 10.0;
/// Thickness of each bar of the cross, in logical pixels. Template value, as
/// `BAR_LENGTH`.
const BAR_THICKNESS: f32 = 2.0;
/// Colour of the cross. Template value: the spec gives no colour.
const CROSSHAIR_COLOUR: Color = Color::WHITE;

/// One bar of the crosshair.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrosshairBar {
    Horizontal,
    Vertical,
}

/// The size of a crosshair bar, in logical pixels.
pub fn bar_size(bar: CrosshairBar) -> Vec2 {
    match bar {
        CrosshairBar::Horizontal => Vec2::new(BAR_LENGTH, BAR_THICKNESS),
        CrosshairBar::Vertical => Vec2::new(BAR_THICKNESS, BAR_LENGTH),
    }
}

pub struct CrosshairPlugin;

impl Plugin for CrosshairPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_crosshair);
    }
}

/// Spawns the two bars. Each starts at the middle of the screen and is pulled
/// back by half its own size, so it is centred whatever the window size, the
/// display scaling and the interface scale (`fonts`): no offset is in logical
/// pixels of the window.
fn spawn_crosshair(mut commands: Commands) {
    for bar in [CrosshairBar::Horizontal, CrosshairBar::Vertical] {
        let size = bar_size(bar);
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            bar,
            Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                top: percent(50),
                width: px(size.x),
                height: px(size.y),
                margin: UiRect {
                    left: px(-size.x / 2.0),
                    top: px(-size.y / 2.0),
                    ..default()
                },
                ..default()
            },
            BackgroundColor(CROSSHAIR_COLOUR),
        ));
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::text::font::InterfaceFontPlugin;
    use bevy::{
        input::InputPlugin,
        picking::DefaultPickingPlugins,
        render::{camera::CameraPlugin, texture::ManualTextureViews},
        state::app::StatesPlugin,
        text::TextPlugin,
        ui::UiPlugin,
        window::{PrimaryWindow, WindowResolution},
    };
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const BARS: [CrosshairBar; 2] = [CrosshairBar::Horizontal, CrosshairBar::Vertical];

    /// An app that lays out the world's UI with the engine's own layout, in a
    /// primary window of this physical size and display scaling, with the
    /// interface font plugin that sets the interface scale. No renderer and no
    /// GPU: only the plugins that place the UI.
    fn laid_out_app(physical: UVec2, scale_factor: f32) -> App {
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
        .init_resource::<AssetLookup>()
        .init_asset::<bevy::image::TextureAtlasLayout>()
        .init_resource::<ManualTextureViews>()
        .init_state::<AppState>()
        .add_plugins((InterfaceFontPlugin, CrosshairPlugin));
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(physical.x, physical.y)
                    .with_scale_factor_override(scale_factor),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn(Camera2d);
        app.update();
        enter_world(&mut app);
        app
    }

    #[test]
    fn the_crosshair_is_centred_at_every_window_size_and_display_scaling() {
        // specification/CONTROLS.md: the crosshair is at the centre of the
        // screen, which is the centre of the window's physical size.
        // The last two windows are smaller than the bars at every scaling, so
        // the crosshair is centred even when it does not fit.
        // Each bar must also have been laid out at the display scaling: AGENTS.md
        // (Asset lookup) says the interface scale makes the window's scale
        // factor a whole number, so a bar is its size at scale factor 1 times
        // that whole number of screen pixels per logical pixel. A centred bar
        // is centred at any scaling, so only this proves the scaling arrived.
        let windows = [
            UVec2::new(1920, 1080),
            UVec2::new(1281, 721),
            UVec2::new(3841, 641),
            UVec2::new(7, 5),
            UVec2::new(1, 1),
        ];
        for scale_factor in [1.0_f32, 1.25, 1.49, 1.5, 1.75, 1.9, 2.0, 2.5, 3.0] {
            let whole_factor = scale_factor.round().max(1.0);
            for physical in windows {
                let mut app = laid_out_app(physical, scale_factor);
                let mut bars = app
                    .world_mut()
                    .query::<(&CrosshairBar, &ComputedNode, &UiGlobalTransform)>();
                let bars: Vec<_> = bars.iter(app.world()).collect();
                assert_eq!(bars.len(), 2, "one horizontal and one vertical bar");
                for (bar, node, transform) in bars {
                    let centre = transform.translation;
                    assert!(
                        node.size.x > 0.0 && node.size.y > 0.0,
                        "{bar:?} bar was not laid out in a {physical} window at scale factor {scale_factor}"
                    );
                    assert!(
                        centre.abs_diff_eq(physical.as_vec2() / 2.0, 0.5),
                        "{bar:?} bar centre {centre} is not the centre of a {physical} window at scale factor {scale_factor}"
                    );
                    let expected = bar_size(*bar) * whole_factor;
                    assert!(
                        node.size.abs_diff_eq(expected, 1.0),
                        "{bar:?} bar is {} pixels on screen, expected {expected} (its size at scale factor 1 times {whole_factor}), in a {physical} window at scale factor {scale_factor}",
                        node.size
                    );
                }
            }
        }
    }

    #[test]
    fn the_two_bars_form_a_cross() {
        let horizontal = bar_size(CrosshairBar::Horizontal);
        let vertical = bar_size(CrosshairBar::Vertical);
        assert!(horizontal.x > horizontal.y, "horizontal bar lies flat");
        assert!(vertical.y > vertical.x, "vertical bar stands up");
    }

    #[test]
    fn the_crosshair_is_small() {
        // "Small" (specification/CONTROLS.md) has no number; this only checks
        // the cross never covers a large part of a normal window.
        let screen = Vec2::new(640.0, 480.0);
        for bar in BARS {
            let size = bar_size(bar);
            assert!(
                size.x <= screen.x / 10.0 && size.y <= screen.y / 10.0,
                "{bar:?} bar is not small on a {screen} screen"
            );
        }
    }

    fn crosshair_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(CrosshairPlugin);
        app.update();
        app
    }

    fn enter_world(app: &mut App) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
    }

    fn bar_count(app: &mut App) -> usize {
        app.world_mut()
            .query::<&CrosshairBar>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn the_main_menu_shows_no_crosshair() {
        let mut app = crosshair_app();
        assert_eq!(bar_count(&mut app), 0);
    }

    #[test]
    fn the_world_shows_the_crosshair() {
        let mut app = crosshair_app();
        enter_world(&mut app);
        assert_eq!(
            bar_count(&mut app),
            2,
            "one horizontal and one vertical bar"
        );
    }

    #[test]
    fn leaving_the_world_removes_the_crosshair() {
        let mut app = crosshair_app();
        enter_world(&mut app);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert_eq!(bar_count(&mut app), 0);
    }
}

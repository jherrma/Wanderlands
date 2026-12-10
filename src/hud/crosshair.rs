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
    use crate::text::font::whole_pixel_ui_scale;
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const BARS: [CrosshairBar; 2] = [CrosshairBar::Horizontal, CrosshairBar::Vertical];

    /// Where the middle of a bar is on the screen, in physical pixels, along
    /// one axis, as the UI layout puts it: `start` and `margin` are the node's
    /// offsets, `length` its size, `screen` the window's physical size along
    /// the axis. Layout works in logical pixels, which are `scale` physical
    /// pixels each, where `scale` is the window's scale factor times `UiScale`.
    fn physical_centre(
        start: Val,
        margin: Val,
        length: Val,
        screen: f32,
        scale: f32,
    ) -> Option<f32> {
        let layout_screen = screen / scale;
        let start = match start {
            Val::Percent(percent) => layout_screen * percent / 100.0,
            Val::Px(px) => px,
            _ => return None,
        };
        match (margin, length) {
            (Val::Px(margin), Val::Px(length)) => Some((start + margin + length / 2.0) * scale),
            _ => None,
        }
    }

    #[test]
    fn the_crosshair_is_centred_at_every_window_size_and_display_scaling() {
        let mut app = crosshair_app();
        enter_world(&mut app);
        let mut query = app.world_mut().query::<(&CrosshairBar, &Node)>();
        let bars: Vec<_> = query.iter(app.world()).collect();
        assert_eq!(bars.len(), 2, "one horizontal and one vertical bar");
        let windows = [
            Vec2::new(1.0, 1.0),
            Vec2::new(1920.0, 1080.0),
            Vec2::new(3841.0, 641.0),
        ];
        for scale_factor in [1.0_f32, 1.25, 1.49, 1.5, 1.75, 1.9, 2.0, 2.5, 3.0] {
            // The interface scale `fonts` sets for this display scaling.
            let scale = scale_factor * whole_pixel_ui_scale(scale_factor);
            for physical in windows {
                for (bar, node) in &bars {
                    let x =
                        physical_centre(node.left, node.margin.left, node.width, physical.x, scale);
                    let y =
                        physical_centre(node.top, node.margin.top, node.height, physical.y, scale);
                    let centre = Vec2::new(x.unwrap_or(f32::NAN), y.unwrap_or(f32::NAN));
                    assert!(
                        centre.abs_diff_eq(physical / 2.0, 1e-2),
                        "{bar:?} bar centre {centre} is not the centre of a {physical} window at scale factor {scale_factor}"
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

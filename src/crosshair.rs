//! The crosshair: a small cross at the centre of the screen while the player
//! is in the world (`specification/CONTROLS.md`, Block highlight and
//! crosshair). Menus do not show it.

use bevy::{prelude::*, window::PrimaryWindow};

use crate::AppState;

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

/// Where a crosshair bar sits on a screen of `screen` logical pixels: a
/// rectangle in screen coordinates, origin at the top left.
pub fn bar_rect(bar: CrosshairBar, screen: Vec2) -> Rect {
    let size = match bar {
        CrosshairBar::Horizontal => Vec2::new(BAR_LENGTH, BAR_THICKNESS),
        CrosshairBar::Vertical => Vec2::new(BAR_THICKNESS, BAR_LENGTH),
    };
    Rect::from_center_size(screen / 2.0, size)
}

pub struct CrosshairPlugin;

impl Plugin for CrosshairPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_crosshair)
            .add_systems(Update, place_crosshair.run_if(in_state(AppState::InGame)));
    }
}

fn spawn_crosshair(mut commands: Commands) {
    for bar in [CrosshairBar::Horizontal, CrosshairBar::Vertical] {
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            bar,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            BackgroundColor(CROSSHAIR_COLOUR),
        ));
    }
}

/// Keeps each bar at the centre of the primary window, whatever its size.
fn place_crosshair(
    window: Query<&Window, With<PrimaryWindow>>,
    mut bars: Query<(&CrosshairBar, &mut Node)>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    for (bar, mut node) in &mut bars {
        let rect = bar_rect(*bar, window.size());
        let (left, top) = (px(rect.min.x), px(rect.min.y));
        let (width, height) = (px(rect.width()), px(rect.height()));
        // Write only on a change, so the UI is not laid out again every frame.
        if node.left != left || node.top != top || node.width != width || node.height != height {
            node.left = left;
            node.top = top;
            node.width = width;
            node.height = height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{state::app::StatesPlugin, window::WindowResolution};

    const BARS: [CrosshairBar; 2] = [CrosshairBar::Horizontal, CrosshairBar::Vertical];

    /// Window sizes from tiny to very large, square, wide, tall and odd.
    fn screen_sizes() -> impl Iterator<Item = Vec2> {
        let sides = [1.0, 33.0, 320.0, 641.0, 1280.0, 1920.0, 3841.0];
        sides
            .into_iter()
            .flat_map(move |w| sides.into_iter().map(move |h| Vec2::new(w, h)))
    }

    #[test]
    fn the_crosshair_is_centred_at_every_window_size() {
        for screen in screen_sizes() {
            for bar in BARS {
                let centre = bar_rect(bar, screen).center();
                assert!(
                    centre.abs_diff_eq(screen / 2.0, 1e-3),
                    "{bar:?} bar centre {centre} is not the centre of a {screen} screen"
                );
            }
        }
    }

    #[test]
    fn the_two_bars_form_a_cross() {
        let screen = Vec2::new(1280.0, 720.0);
        let horizontal = bar_rect(CrosshairBar::Horizontal, screen);
        let vertical = bar_rect(CrosshairBar::Vertical, screen);
        assert!(
            horizontal.width() > horizontal.height(),
            "horizontal bar lies flat"
        );
        assert!(
            vertical.height() > vertical.width(),
            "vertical bar stands up"
        );
    }

    #[test]
    fn the_crosshair_is_small_at_every_window_size() {
        // "Small" (specification/CONTROLS.md) has no number; this only checks
        // the cross never covers a large part of a normal window.
        let screen = Vec2::new(640.0, 480.0);
        for bar in BARS {
            let rect = bar_rect(bar, screen);
            assert!(
                rect.width() <= screen.x / 10.0 && rect.height() <= screen.y / 10.0,
                "{bar:?} bar is not small on a {screen} screen"
            );
        }
    }

    fn app_with_window(physical: (u32, u32)) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(CrosshairPlugin);
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(physical.0, physical.1),
                ..default()
            },
            PrimaryWindow,
        ));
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
        let mut app = app_with_window((800, 600));
        assert_eq!(bar_count(&mut app), 0);
    }

    #[test]
    fn the_world_shows_the_crosshair() {
        let mut app = app_with_window((800, 600));
        enter_world(&mut app);
        assert_eq!(
            bar_count(&mut app),
            2,
            "one horizontal and one vertical bar"
        );
    }

    #[test]
    fn leaving_the_world_removes_the_crosshair() {
        let mut app = app_with_window((800, 600));
        enter_world(&mut app);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert_eq!(bar_count(&mut app), 0);
    }

    #[test]
    fn the_crosshair_follows_the_window_centre_after_a_resize() {
        let mut app = app_with_window((800, 600));
        enter_world(&mut app);
        let mut windows = app.world_mut().query::<&mut Window>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.resolution.set(1024.0, 300.0);
        }
        app.update();
        let screen = Vec2::new(1024.0, 300.0);
        assert_eq!(bar_count(&mut app), 2, "the crosshair is shown");
        let mut bars = app.world_mut().query::<(&CrosshairBar, &Node)>();
        for (bar, node) in bars.iter(app.world()) {
            let centre = match (node.left, node.top, node.width, node.height) {
                (Val::Px(left), Val::Px(top), Val::Px(width), Val::Px(height)) => {
                    Some(Vec2::new(left + width / 2.0, top + height / 2.0))
                }
                _ => None,
            };
            assert!(
                centre.is_some_and(|centre| centre.abs_diff_eq(screen / 2.0, 1e-3)),
                "{bar:?} bar centre {centre:?} is not the centre of a {screen} window"
            );
        }
    }
}

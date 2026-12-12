//! The debug overlay: during play, F3 shows and hides a small panel with the
//! current frame rate and the player's x, y and z coordinates
//! (`specification/CONTROLS.md`, Debug overlay; issue #437).
//!
//! The spec leaves open (issue #478) whether a controller button toggles it,
//! whether it keeps its last state, how often the frame rate changes and how
//! the values are rounded. Until the spec answers, the overlay is shown and
//! hidden with F3 only, is hidden whenever a world starts, shows the frame
//! rate measured over about one second, and shows whole numbers: the frame
//! rate rounded to the nearest whole number, and each coordinate rounded down
//! to the block the player's feet are in.
//!
//! The overlay is interface only. It lies over the view, never pauses the
//! game, takes no pointer input, and showing or hiding it changes nothing in
//! the world.

use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::player::movement::Body;
use crate::text::font::interface_text;

/// The key that shows and hides the overlay (`specification/CONTROLS.md`).
pub const TOGGLE_KEY: KeyCode = KeyCode::F3;

/// How long the frame rate is measured before the shown value changes, in
/// seconds of real time. Template value: the spec leaves it open (#478).
const MEASURE_SECONDS: f32 = 1.0;
/// Text size, in multiples of the font's pixel grid. Template value.
const TEXT_SIZE: f32 = 2.0;
/// Distance of the overlay from the top left corner, in logical pixels.
/// Template value.
const MARGIN: f32 = 8.0;
/// Padding around the text, in logical pixels. Template value.
const PADDING: f32 = 4.0;
/// Text colour. Template value: the spec gives no colour.
const TEXT_COLOUR: Color = Color::WHITE;
/// A dark, half see-through panel behind the text, so it stays readable over
/// bright sky and snow. Template value.
const PANEL_COLOUR: Color = Color::srgba(0.0, 0.0, 0.0, 0.5);

/// The overlay's panel. It is spawned hidden with every world.
#[derive(Component, Debug)]
pub struct DebugOverlay;

/// The overlay's text.
#[derive(Component, Debug)]
pub struct DebugOverlayText;

/// Counts frames over real time and gives the frame rate once per
/// measurement period.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct FrameRateMeter {
    frames: u32,
    seconds: f32,
    shown: Option<u32>,
}

impl FrameRateMeter {
    /// Counts one frame that took `seconds`. When the frames counted since
    /// the last change cover at least the measurement period, the shown frame
    /// rate becomes their count divided by their time, rounded to the nearest
    /// whole number, and counting starts again.
    pub fn add_frame(&mut self, seconds: f32) {
        if !seconds.is_finite() || seconds < 0.0 {
            return;
        }
        self.frames = self.frames.saturating_add(1);
        self.seconds += seconds;
        if self.seconds >= MEASURE_SECONDS {
            let rate = (self.frames as f32 / self.seconds).round();
            self.shown = Some(rate as u32);
            self.frames = 0;
            self.seconds = 0.0;
        }
    }

    /// The frame rate to show, in frames per second; `None` until the first
    /// measurement period has passed.
    pub fn frame_rate(&self) -> Option<u32> {
        self.shown
    }
}

/// The coordinates the overlay shows for feet at `feet`, in blocks: each
/// rounded down, which is the block the feet are in. The y coordinate is the
/// player's level (`specification/WORLD.md`).
pub fn shown_coordinates(feet: Vec3) -> IVec3 {
    feet.floor().as_ivec3()
}

/// The overlay's text for a frame rate (none yet measured) and coordinates.
pub fn overlay_text(frame_rate: Option<u32>, at: IVec3) -> String {
    let rate = frame_rate.map_or_else(|| "-".to_owned(), |rate| rate.to_string());
    format!("FPS: {rate}\nX: {}  Y: {}  Z: {}", at.x, at.y, at.z)
}

pub struct DebugOverlayPlugin;

impl Plugin for DebugOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FrameRateMeter>()
            .add_systems(OnEnter(AppState::InGame), spawn_overlay)
            .add_systems(
                Update,
                (
                    toggle_overlay.run_if(playing),
                    (measure_frame_rate, update_text).chain(),
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Spawns the overlay hidden, with a fresh frame rate meter, so every world
/// starts with it hidden.
fn spawn_overlay(mut commands: Commands) {
    commands.insert_resource(FrameRateMeter::default());
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        DebugOverlay,
        Visibility::Hidden,
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left: px(MARGIN),
            top: px(MARGIN),
            padding: UiRect::all(px(PADDING)),
            ..default()
        },
        BackgroundColor(PANEL_COLOUR),
        children![(
            DebugOverlayText,
            Text::new(overlay_text(None, IVec3::ZERO)),
            interface_text(TEXT_SIZE),
            TextColor(TEXT_COLOUR),
            Pickable::IGNORE,
        )],
    ));
}

/// F3 during play switches the overlay between shown and hidden.
fn toggle_overlay(
    keys: Res<ButtonInput<KeyCode>>,
    mut overlays: Query<&mut Visibility, With<DebugOverlay>>,
) {
    if !keys.just_pressed(TOGGLE_KEY) {
        return;
    }
    for mut visibility in &mut overlays {
        *visibility = match *visibility {
            Visibility::Hidden => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
    }
}

/// Counts every frame in real time, which runs on while the game is paused.
fn measure_frame_rate(time: Res<Time<Real>>, mut meter: ResMut<FrameRateMeter>) {
    meter.add_frame(time.delta_secs());
}

/// Writes the frame rate and the player's coordinates into the text while
/// the overlay is shown.
fn update_text(
    meter: Res<FrameRateMeter>,
    players: Query<&Body>,
    overlays: Query<&Visibility, With<DebugOverlay>>,
    mut texts: Query<&mut Text, With<DebugOverlayText>>,
) {
    if overlays
        .iter()
        .all(|visibility| *visibility == Visibility::Hidden)
    {
        return;
    }
    let at = players
        .iter()
        .next()
        .map_or(IVec3::ZERO, |body| shown_coordinates(body.feet));
    let wanted = overlay_text(meter.frame_rate(), at);
    for mut text in &mut texts {
        if text.0 != wanted {
            text.0.clone_from(&wanted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
    use std::time::Duration;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// One frame at 50 frames per second.
    const FRAME: Duration = Duration::from_millis(20);

    /// A test app in a world, with a player standing at `feet`.
    fn app_in_the_world(feet: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_plugins(DebugOverlayPlugin);
        app.world_mut().spawn(Body::at(feet, 0.0));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// Presses a key for one update, as a player tapping it.
    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    /// Whether the overlay is shown: it exists and is not hidden.
    fn overlay_shown(app: &mut App) -> bool {
        let mut overlays = app
            .world_mut()
            .query_filtered::<&Visibility, With<DebugOverlay>>();
        let overlays: Vec<_> = overlays.iter(app.world()).collect();
        assert!(overlays.len() <= 1, "at most one overlay");
        overlays
            .first()
            .is_some_and(|visibility| **visibility != Visibility::Hidden)
    }

    fn shown_text(app: &mut App) -> String {
        let mut texts = app
            .world_mut()
            .query_filtered::<&Text, With<DebugOverlayText>>();
        let texts: Vec<String> = texts.iter(app.world()).map(|text| text.0.clone()).collect();
        assert_eq!(texts.len(), 1, "the overlay has one text");
        texts.concat()
    }

    #[test]
    fn a_world_starts_with_the_overlay_hidden() {
        // Issue #478 leaves the starting state open; hidden is the chosen
        // reading until the spec answers.
        let mut app = app_in_the_world(Vec3::ZERO);
        assert!(!overlay_shown(&mut app));
    }

    #[test]
    fn f3_shows_the_overlay_and_f3_again_hides_it() {
        // specification/CONTROLS.md, Debug overlay: each press switches it.
        let mut app = app_in_the_world(Vec3::ZERO);
        tap(&mut app, TOGGLE_KEY);
        assert!(overlay_shown(&mut app), "the first press shows it");
        tap(&mut app, TOGGLE_KEY);
        assert!(!overlay_shown(&mut app), "the second press hides it");
        tap(&mut app, TOGGLE_KEY);
        assert!(overlay_shown(&mut app), "the third press shows it again");
    }

    #[test]
    fn the_main_menu_has_no_overlay() {
        // specification/CONTROLS.md: F3 works during play.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_plugins(DebugOverlayPlugin);
        app.update();
        tap(&mut app, TOGGLE_KEY);
        assert!(!overlay_shown(&mut app));
    }

    #[test]
    fn leaving_the_world_removes_the_overlay() {
        let mut app = app_in_the_world(Vec3::ZERO);
        tap(&mut app, TOGGLE_KEY);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let mut overlays = app.world_mut().query::<&DebugOverlay>();
        assert_eq!(overlays.iter(app.world()).count(), 0);
    }

    #[test]
    fn the_overlay_shows_the_players_coordinates_as_the_player_moves() {
        // specification/CONTROLS.md: the coordinates follow the player.
        let mut app = app_in_the_world(Vec3::new(3.5, 70.0, -12.5));
        tap(&mut app, TOGGLE_KEY);
        let text = shown_text(&mut app);
        assert_eq!(
            text,
            overlay_text(
                FrameRateMeter::default().frame_rate(),
                shown_coordinates(Vec3::new(3.5, 70.0, -12.5))
            ),
            "the text before a frame rate is measured"
        );
        let moved = Vec3::new(40.2, 65.0, 8.9);
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet = moved;
        }
        app.update();
        let text = shown_text(&mut app);
        for value in ["40", "65", "8"] {
            assert!(
                text.contains(value),
                "{text:?} shows the moved player's coordinate {value}"
            );
        }
    }

    #[test]
    fn the_overlay_shows_the_frame_rate() {
        // 20 ms frames are 50 frames per second.
        let mut app = app_in_the_world(Vec3::ZERO);
        tap(&mut app, TOGGLE_KEY);
        for _ in 0..60 {
            app.update();
        }
        let text = shown_text(&mut app);
        assert!(text.contains("50"), "{text:?} shows 50 frames per second");
    }

    #[test]
    fn showing_the_overlay_changes_nothing_in_the_world_and_does_not_pause() {
        // specification/CONTROLS.md: it does not pause the game and changes
        // nothing in the world.
        let mut app = app_in_the_world(Vec3::new(1.0, 64.0, 1.0));
        let before: Vec<Body> = app
            .world_mut()
            .query::<&Body>()
            .iter(app.world())
            .copied()
            .collect();
        tap(&mut app, TOGGLE_KEY);
        let after: Vec<Body> = app
            .world_mut()
            .query::<&Body>()
            .iter(app.world())
            .copied()
            .collect();
        assert_eq!(before, after);
        assert_eq!(
            *app.world().resource::<State<PauseState>>().get(),
            PauseState::Playing
        );
    }

    #[test]
    fn the_shown_coordinates_are_the_block_the_feet_are_in() {
        // Property against a simple reference: each shown coordinate c is the
        // whole number with c <= x < c + 1, for positive and negative values.
        let mut x = -300.0_f32;
        while x < 300.0 {
            let feet = Vec3::new(x, x * 0.5 + 0.25, -x);
            let shown = shown_coordinates(feet).as_vec3();
            for axis in 0..3 {
                assert!(
                    shown[axis] <= feet[axis] && feet[axis] < shown[axis] + 1.0,
                    "{feet} shows {shown}"
                );
            }
            x += 0.37;
        }
    }

    #[test]
    fn the_text_names_the_frame_rate_and_each_coordinate() {
        let text = overlay_text(Some(144), IVec3::new(-7, 81, 2026));
        for value in ["144", "-7", "81", "2026"] {
            assert!(text.contains(value), "{text:?} contains {value}");
        }
    }

    #[test]
    fn the_meter_gives_the_rate_of_steady_frames() {
        for rate in [1_u32, 24, 30, 60, 144, 240] {
            let mut meter = FrameRateMeter::default();
            for _ in 0..(rate * 3) {
                meter.add_frame(1.0 / rate as f32);
            }
            assert_eq!(meter.frame_rate(), Some(rate), "{rate} frames per second");
        }
    }

    #[test]
    fn the_shown_frame_rate_changes_at_most_once_per_measurement() {
        // The rate is measured over about a second, so a single slow frame
        // does not show at once.
        // One and a half seconds: the second measurement is half done.
        let mut meter = FrameRateMeter::default();
        for _ in 0..90 {
            meter.add_frame(1.0 / 60.0);
        }
        assert_eq!(meter.frame_rate(), Some(60));
        meter.add_frame(0.3);
        assert_eq!(meter.frame_rate(), Some(60), "one slow frame waits");
    }

    #[test]
    fn the_meter_shows_nothing_before_the_first_measurement() {
        let mut meter = FrameRateMeter::default();
        meter.add_frame(0.1);
        assert_eq!(meter.frame_rate(), None);
    }
}

//! The debug overlay: during play, F3 shows and hides two small glass sheets
//! (`specification/CONTROLS.md`, Debug overlay; `specification/INTERFACE.md`,
//! Debug overlay). The left one shows the player's x, y and z coordinates and
//! the direction the player looks in, the right one the frame rate.
//!
//! The spec leaves open (issue #478, `specification/CONTROLS.md`, Open
//! questions) which information about the world the left sheet shows and
//! which other performance numbers the right one, how the direction is
//! written, whether a controller button toggles the overlay, whether it keeps
//! its last state, how often the frame rate changes and how the values are
//! rounded. Until the spec answers, the overlay shows no information about
//! the world, names the nearest of the four directions as the approved mockup
//! does, is shown and hidden with F3 only, is hidden whenever a world starts,
//! shows the frame rate measured over about one second, and shows whole
//! numbers: the frame rate rounded to the nearest whole number, and each
//! coordinate rounded down to the block the player's feet are in.
//!
//! The overlay is interface only. It lies over the view, never pauses the
//! game, takes no pointer input, and showing or hiding it changes nothing in
//! the world.

use bevy::prelude::*;

use super::HudPart;
use crate::app_state::{AppState, playing};
use crate::blocks::kinds::stairs::Facing;
use crate::glass::{GLASS_EDGE, glass_sheet};
use crate::player::movement::Body;
use crate::text::font::debug_text;

/// The key that shows and hides the overlay (`specification/CONTROLS.md`).
pub const TOGGLE_KEY: KeyCode = KeyCode::F3;

/// How long the frame rate is measured before the shown value changes, in
/// seconds of real time. Template value: the spec leaves it open (#478).
const MEASURE_SECONDS: f32 = 1.0;
/// The width of a sheet, and its distance from the corner of the screen
/// (`game-mechanics/INTERFACE.md`, Interface: HUD).
const SHEET_WIDTH: f32 = 250.0;
const MARGIN: f32 = 16.0;
/// The space around the text of a sheet, the glass's edge included, as the
/// approved mockup draws it (`assets-src/ui-mockups/`); no spec gives it.
const PADDING: Vec2 = Vec2::new(12.0, 10.0);

/// The root of the overlay, which holds its two sheets. It is spawned hidden
/// with every world.
#[derive(Component, Debug)]
pub struct DebugOverlay;

/// The text of one of the overlay's sheets.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugOverlayText {
    /// The left sheet: where the player is and looks.
    Player,
    /// The right sheet: the performance numbers.
    Performance,
}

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

/// The nearest of the four directions for a player whose view turns by `yaw`
/// ([`Body::yaw`]).
pub fn shown_direction(yaw: f32) -> &'static str {
    // A stair faces the player who places it, so against the view.
    Facing::toward_player(yaw).opposite().state_value()
}

/// The lines of the left sheet for a player with their feet at `feet`, whose
/// view turns by `yaw`.
pub fn player_text(feet: Vec3, yaw: f32) -> String {
    let at = shown_coordinates(feet);
    let direction = shown_direction(yaw);
    format!(
        "Position   {} / {} / {}\nFacing     {direction}",
        at.x, at.y, at.z
    )
}

/// The lines of the right sheet for a frame rate, none yet measured.
pub fn performance_text(frame_rate: Option<u32>) -> String {
    let rate = frame_rate.map_or_else(|| "-".to_owned(), |rate| rate.to_string());
    format!("{rate} frames per second")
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
    commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            HudPart,
            DebugOverlay,
            Visibility::Hidden,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: px(MARGIN),
                right: px(MARGIN),
                top: px(MARGIN),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Start,
                ..default()
            },
        ))
        .with_children(|overlay| {
            overlay.spawn(sheet(
                DebugOverlayText::Player,
                player_text(Vec3::ZERO, 0.0),
            ));
            overlay.spawn(sheet(DebugOverlayText::Performance, performance_text(None)));
        });
}

/// One of the overlay's sheets, with its first text.
fn sheet(which: DebugOverlayText, text: String) -> impl Bundle {
    (
        Pickable::IGNORE,
        glass_sheet(Node {
            width: px(SHEET_WIDTH),
            padding: UiRect::axes(px(PADDING.x - GLASS_EDGE), px(PADDING.y - GLASS_EDGE)),
            ..default()
        }),
        children![(which, Text::new(text), debug_text(), Pickable::IGNORE)],
    )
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

/// Writes the player's coordinates and direction and the frame rate into the
/// sheets while the overlay is shown.
fn update_text(
    meter: Res<FrameRateMeter>,
    players: Query<&Body>,
    overlays: Query<&Visibility, With<DebugOverlay>>,
    mut texts: Query<(&DebugOverlayText, &mut Text)>,
) {
    if overlays
        .iter()
        .all(|visibility| *visibility == Visibility::Hidden)
    {
        return;
    }
    let (feet, yaw) = players
        .iter()
        .next()
        .map_or((Vec3::ZERO, 0.0), |body| (body.feet, body.yaw));
    for (which, mut text) in &mut texts {
        let wanted = match which {
            DebugOverlayText::Player => player_text(feet, yaw),
            DebugOverlayText::Performance => performance_text(meter.frame_rate()),
        };
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
    use std::time::Duration;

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

    /// The text of the sheet `which`.
    fn shown_text(app: &mut App, which: DebugOverlayText) -> String {
        let mut texts = app.world_mut().query::<(&DebugOverlayText, &Text)>();
        let texts: Vec<String> = texts
            .iter(app.world())
            .filter(|(sheet, _)| **sheet == which)
            .map(|(_, text)| text.0.clone())
            .collect();
        assert_eq!(texts.len(), 1, "one {which:?} sheet");
        texts.concat()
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
    fn the_overlay_shows_the_players_coordinates_as_the_player_moves() {
        // specification/CONTROLS.md: the coordinates follow the player.
        let mut app = app_in_the_world(Vec3::new(3.5, 70.0, -12.5));
        tap(&mut app, TOGGLE_KEY);
        let text = shown_text(&mut app, DebugOverlayText::Player);
        assert!(text.contains("3 / 70 / -13"), "{text:?}");
        let moved = Vec3::new(40.2, 65.0, 8.9);
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet = moved;
        }
        app.update();
        let text = shown_text(&mut app, DebugOverlayText::Player);
        for value in ["40", "65", "8"] {
            assert!(
                text.contains(value),
                "{text:?} shows the moved player's coordinate {value}"
            );
        }
    }

    #[test]
    fn the_overlay_shows_the_direction_the_player_looks_in() {
        // specification/CONTROLS.md, Debug overlay. North is towards negative
        // z, where a player who has not turned looks, and a positive turn is
        // to the left (`Body::yaw`). How the direction is written is open.
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut app = app_in_the_world(Vec3::ZERO);
        tap(&mut app, TOGGLE_KEY);
        for (yaw, direction) in [
            (0.0, "north"),
            (FRAC_PI_2, "west"),
            (PI, "south"),
            (-FRAC_PI_2, "east"),
        ] {
            let mut bodies = app.world_mut().query::<&mut Body>();
            for mut body in bodies.iter_mut(app.world_mut()) {
                body.yaw = yaw;
            }
            app.update();
            let text = shown_text(&mut app, DebugOverlayText::Player);
            assert!(text.contains(direction), "{text:?} shows {direction}");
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
        let text = shown_text(&mut app, DebugOverlayText::Performance);
        assert!(text.contains("50"), "{text:?} shows 50 frames per second");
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
}

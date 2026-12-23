//! The first-person view: the mouse and the right stick of a controller turn it
//! every frame, and the camera is drawn between the last two ticks.
//!
//! One movement of the mouse turns the view equally far on every platform
//! (`specification/PLATFORMS.md`, issue #307): the view turns by the mouse's
//! own movement, in the counts the mouse reports, before the system's pointer
//! acceleration. Windows and Linux report the movement that way. macOS reports
//! the accelerated pointer, so from macOS 14 on the mouse's own counts come from
//! the system's game-controller mouse (`mac_mouse`).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

use super::movement::Body;
use crate::controls::{Controls, DEAD_ZONE};
use crate::settings::Settings;

/// How far the view turns for each count the mouse reports, in radians, at
/// the starting mouse sensitivity. The spec leaves the look speed open
/// (`specification/CONTROLS.md`, open questions); this is our own pick. The
/// player scales it with the mouse sensitivity setting (issue #646).
pub const MOUSE_TURN_PER_COUNT: f32 = 0.003;

/// Where the feet were before the last tick, to draw the camera between ticks.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct PreviousFeet(pub(super) Vec3);

/// Whether the mouse pointer is held in the game right now, so that moving
/// the mouse turns the view. The pointer is held all through play.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerHeld(pub bool);

impl Default for PointerHeld {
    fn default() -> Self {
        Self(true)
    }
}

/// The mouse's own movement in this frame, in counts, where the window's
/// mouse movement is not that: on macOS 14 and later with a mouse connected it
/// is the accelerated pointer. `None` where the window's mouse
/// movement is already the mouse's own.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct MouseCounts(pub Option<Vec2>);

/// One report of a game-controller mouse, which counts y up, in the window's
/// axes, which count y down.
#[cfg(any(test, target_os = "macos"))]
pub(super) fn window_counts(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, -y)
}

/// The counts of a frame: those `counted` since the last frame while a mouse is
/// listened to, none otherwise, so that the window's movement is used.
#[cfg(any(test, target_os = "macos"))]
pub(super) fn counts_of_frame(listening: bool, counted: Vec2) -> MouseCounts {
    MouseCounts(listening.then_some(counted))
}

/// Turns the view by the mouse movement of the frame, scaled by the mouse
/// sensitivity, while the pointer is held: the mouse's own counts where they are read apart from the window
/// ([`MouseCounts`]), otherwise the window's mouse movement. Not in the frame
/// in which the hold begins: the movement of a frame is summed, and the part
/// of it made before the hold began was made with the free pointer.
pub(super) fn look_around(
    motion: Res<AccumulatedMouseMotion>,
    counts: Res<MouseCounts>,
    held: Res<PointerHeld>,
    settings: Option<Res<Settings>>,
    mut players: Query<&mut Body>,
) {
    let delta = counts.0.unwrap_or(motion.delta);
    if !held.0 || held.is_changed() || delta == Vec2::ZERO {
        return;
    }
    // The mouse sensitivity scales the turn; without settings, as at the
    // start.
    let delta = delta * settings.map_or(1.0, |settings| settings.mouse_turn_factor());
    for mut body in &mut players {
        look(&mut body, delta);
    }
}

/// Turns the view by the right stick for the game time of the frame, at the
/// turn speed of the settings; without settings, at the starting one. It needs
/// no hold of the mouse pointer.
pub(super) fn look_with_stick(
    controls: Controls,
    settings: Option<Res<Settings>>,
    time: Res<Time>,
    mut players: Query<&mut Body>,
) {
    let push = stick_turn(controls.look_stick());
    if push == Vec2::ZERO {
        return;
    }
    let settings = settings.map_or_else(Settings::default, |settings| *settings);
    let turned = push * settings.stick_turn_radians() * time.delta_secs();
    for mut body in &mut players {
        // A stick pushed up looks up; `turn` counts down.
        turn(&mut body, Vec2::new(turned.x, -turned.y));
    }
}

/// How fast a stick pushed to `stick` turns the view, as a part of the full
/// turn speed: from nothing at the edge of the dead zone evenly up to 1 at full
/// push, in the direction of the push.
fn stick_turn(stick: Vec2) -> Vec2 {
    let pushed = stick.length();
    if pushed <= DEAD_ZONE {
        return Vec2::ZERO;
    }
    let part = ((pushed - DEAD_ZONE) / (1.0 - DEAD_ZONE)).min(1.0);
    stick / pushed * part
}

pub(super) fn place_camera(
    time: Res<Time<Fixed>>,
    mut players: Query<(&Body, &PreviousFeet, &mut Transform)>,
) {
    let fraction = time.overstep_fraction();
    for (body, previous, mut transform) in &mut players {
        *transform = camera_transform(body, previous.0, fraction);
    }
}

/// Gives the camera of play the field of view the settings ask for
/// (`specification/MENUS.md`, Settings), at once when it changes, from the
/// bottom to the top of the picture. Without settings, the starting value.
/// It changes the camera only when the angle differs.
pub(super) fn follow_field_of_view(
    settings: Option<Res<Settings>>,
    mut cameras: Query<&mut Projection, With<Body>>,
) {
    let wanted = settings.map_or_else(
        || Settings::default().field_of_view_radians(),
        |settings| settings.field_of_view_radians(),
    );
    for mut projection in &mut cameras {
        if let Projection::Perspective(perspective) = &*projection
            && perspective.fov == wanted
        {
            continue;
        }
        if let Projection::Perspective(perspective) = projection.as_mut() {
            perspective.fov = wanted;
        }
    }
}

pub(super) fn camera_transform(body: &Body, previous: Vec3, fraction: f32) -> Transform {
    Transform::from_translation(eye_position(
        previous,
        body.feet,
        fraction,
        body.eye_height(),
    ))
    .with_rotation(Quat::from_euler(EulerRot::YXZ, body.yaw, body.pitch, 0.0))
}

/// Turns the view of `body` by a mouse movement of `delta` counts: right turns
/// right and up looks up (screen coordinates grow to the right and down).
/// Looking up and down stops at straight up and straight down.
pub fn look(body: &mut Body, delta: Vec2) {
    turn(body, delta * MOUSE_TURN_PER_COUNT);
}

/// Turns the view of `body` by `by` radians, x to the right and y down, no
/// further than straight up and straight down.
fn turn(body: &mut Body, by: Vec2) {
    body.yaw = (body.yaw - by.x) % TAU;
    body.pitch = (body.pitch - by.y).clamp(-FRAC_PI_2, FRAC_PI_2);
}

/// Where the camera is drawn: at the eyes, `eye_height` above the feet,
/// between the feet of the last two ticks, `fraction` of the way from
/// `previous` to `current`. Measured from
/// `previous`, so a player who did not move is seen from exactly the same
/// place at every moment between two ticks.
pub fn eye_position(previous: Vec3, current: Vec3, fraction: f32, eye_height: f32) -> Vec3 {
    previous.lerp_monotonic(current, fraction) + Vec3::new(0.0, eye_height, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::movement::EYE_HEIGHT;

    /// Level 64 is the ground's top face.
    const GROUND: f32 = 64.0;

    #[test]
    fn a_game_controller_mouse_report_is_turned_into_the_windows_axes() {
        // Up on the mouse is a positive y for the framework and a negative y
        // for the window.
        assert_eq!(window_counts(3.0, 2.0), Vec2::new(3.0, -2.0));
        assert_eq!(window_counts(-3.0, -2.0), Vec2::new(-3.0, 2.0));
    }

    #[test]
    fn without_a_mouse_listened_to_the_windows_movement_is_used() {
        let counted = Vec2::new(3.0, -2.0);
        assert_eq!(counts_of_frame(false, counted), MouseCounts(None));
        assert_eq!(counts_of_frame(true, counted), MouseCounts(Some(counted)));
    }

    #[test]
    fn the_camera_is_at_the_eyes() {
        let previous = Vec3::new(1.0, GROUND, 1.0);
        let current = Vec3::new(2.0, GROUND, 3.0);
        let up = Vec3::new(0.0, 1.62, 0.0);
        assert_eq!(
            eye_position(previous, current, 0.0, EYE_HEIGHT),
            previous + up
        );
        assert_eq!(
            eye_position(previous, current, 1.0, EYE_HEIGHT),
            current + up
        );
        assert_eq!(
            eye_position(previous, current, 0.5, EYE_HEIGHT),
            Vec3::new(1.5, GROUND, 2.0) + up
        );
    }

    #[test]
    fn a_player_who_did_not_move_is_seen_from_their_eyes_between_ticks() {
        let feet = Vec3::new(24.0, GROUND + 1.0, 24.0);
        let up = Vec3::new(0.0, 1.62, 0.0);
        for step in 0..100_000 {
            let fraction = step as f32 / 100_000.0;
            assert_eq!(
                eye_position(feet, feet, fraction, EYE_HEIGHT),
                feet + up,
                "{fraction} of the way to the next tick"
            );
        }
    }

    /// The direction the camera of `body` looks in.
    fn view(body: &Body) -> Vec3 {
        *camera_transform(body, body.feet, 0.0).forward()
    }

    fn looking_level_along_minus_z() -> Body {
        Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0)
    }

    #[test]
    fn moving_the_mouse_right_or_left_turns_the_view_right_or_left() {
        // Looking along -Z, right is +X.
        let mut body = looking_level_along_minus_z();
        look(&mut body, Vec2::new(50.0, 0.0));
        assert!(view(&body).x > 0.0, "mouse right looks {}", view(&body));
        let mut body = looking_level_along_minus_z();
        look(&mut body, Vec2::new(-50.0, 0.0));
        assert!(view(&body).x < 0.0, "mouse left looks {}", view(&body));
    }

    #[test]
    fn moving_the_mouse_up_or_down_looks_up_or_down() {
        // Screen coordinates grow downwards, so moving the mouse up is a
        // negative y.
        let mut body = looking_level_along_minus_z();
        look(&mut body, Vec2::new(0.0, -50.0));
        assert!(view(&body).y > 0.0, "mouse up looks {}", view(&body));
        let mut body = looking_level_along_minus_z();
        look(&mut body, Vec2::new(0.0, 50.0));
        assert!(view(&body).y < 0.0, "mouse down looks {}", view(&body));
    }

    #[test]
    fn looking_up_and_down_stops_at_straight_up_and_straight_down() {
        for (push, straight) in [(-1.0e6, Vec3::Y), (1.0e6, Vec3::NEG_Y)] {
            let mut body = looking_level_along_minus_z();
            look(&mut body, Vec2::new(0.0, push));
            assert!(
                view(&body).abs_diff_eq(straight, 1.0e-5),
                "pushed past the end, looks {}",
                view(&body)
            );
            // The view does not turn over: moving back by a little leaves the
            // end at once instead of first undoing the push past it.
            look(&mut body, Vec2::new(0.0, -push.signum() * 50.0));
            let back = view(&body).dot(straight);
            assert!(
                back < 1.0 - 1.0e-3 && back > 0.0,
                "after moving back looks {}",
                view(&body)
            );
        }
    }
}

//! The first-person view: the mouse turns it every frame, and the camera is
//! drawn between the last two ticks.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

use super::movement::{Body, EYE_HEIGHT};

/// How far the view turns for each pixel the mouse moves, in radians. The
/// spec leaves the look speed open (`specification/CONTROLS.md`, open
/// questions); this is our own pick until the settings offer one.
pub const MOUSE_TURN_PER_PIXEL: f32 = 0.003;

/// Where the feet were before the last tick, to draw the camera between ticks.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct PreviousFeet(pub(super) Vec3);

/// Whether the mouse pointer is held in the game right now, so that moving
/// the mouse turns the view. A browser lets go of the pointer by itself
/// (Escape, switching tabs) while the window's cursor options still ask for
/// the hold, so on the web [`BrowserPointerPlugin`] reads it from the browser
/// every frame. Elsewhere the pointer is held all through play.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerHeld(pub bool);

impl Default for PointerHeld {
    fn default() -> Self {
        Self(true)
    }
}

/// Keeps [`PointerHeld`] in step with the browser's pointer hold, so the
/// view does not turn while the pointer moves freely over the page.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub(super) struct BrowserPointerPlugin;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
impl Plugin for BrowserPointerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, read_browser_pointer_hold.before(look_around));
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn read_browser_pointer_hold(mut held: ResMut<PointerHeld>) {
    let now = web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| document.pointer_lock_element().is_some());
    held.set_if_neq(PointerHeld(now));
}

/// Turns the view by the mouse movement of the frame while the pointer is
/// held. Not in the frame in which the hold begins: the movement of a frame is
/// summed, and the part of it made before the browser began the hold was made
/// with the free pointer.
pub(super) fn look_around(
    motion: Res<AccumulatedMouseMotion>,
    held: Res<PointerHeld>,
    mut players: Query<&mut Body>,
) {
    if !held.0 || held.is_changed() || motion.delta == Vec2::ZERO {
        return;
    }
    for mut body in &mut players {
        look(&mut body, motion.delta);
    }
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

pub(super) fn camera_transform(body: &Body, previous: Vec3, fraction: f32) -> Transform {
    Transform::from_translation(eye_position(previous, body.feet, fraction))
        .with_rotation(Quat::from_euler(EulerRot::YXZ, body.yaw, body.pitch, 0.0))
}

/// Turns the view of `body` by a mouse movement of `delta` pixels: right turns
/// right and up looks up (screen coordinates grow to the right and down).
/// Looking up and down stops at straight up and straight down.
pub fn look(body: &mut Body, delta: Vec2) {
    body.yaw = (body.yaw - delta.x * MOUSE_TURN_PER_PIXEL) % TAU;
    body.pitch = (body.pitch - delta.y * MOUSE_TURN_PER_PIXEL).clamp(-FRAC_PI_2, FRAC_PI_2);
}

/// Where the camera is drawn: at the eyes, between the feet of the last two
/// ticks, `fraction` of the way from `previous` to `current`. Measured from
/// `previous`, so a player who did not move is seen from exactly the same
/// place at every moment between two ticks.
pub fn eye_position(previous: Vec3, current: Vec3, fraction: f32) -> Vec3 {
    previous.lerp_monotonic(current, fraction) + Vec3::new(0.0, EYE_HEIGHT, 0.0)
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Level 64 is the ground's top face.
    const GROUND: f32 = 64.0;

    #[test]
    fn the_camera_is_at_the_eyes() {
        let previous = Vec3::new(1.0, GROUND, 1.0);
        let current = Vec3::new(2.0, GROUND, 3.0);
        let up = Vec3::new(0.0, 1.62, 0.0);
        assert_eq!(eye_position(previous, current, 0.0), previous + up);
        assert_eq!(eye_position(previous, current, 1.0), current + up);
        assert_eq!(
            eye_position(previous, current, 0.5),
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
                eye_position(feet, feet, fraction),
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

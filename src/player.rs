//! The player's body: its size, walking, falling and collision with blocks
//! (issue #35), and the first-person view that the mouse turns (issue #41).
//!
//! The values come from the game spec: the size from
//! `game-mechanics/CREATURES.md` (Creatures: sizes, standing), the walking
//! speed and eye height from `game-mechanics/PLAYER.md` (Player: movement),
//! gravity and the fastest fall from `game-mechanics/PLAYER.md` (Player: falls,
//! air and drowning). The rules come from `specification/PLAYER.md` and
//! `specification/CONTROLS.md` (Movement): solid blocks stop the player, the
//! player falls when nothing is below, a one-block rise is not stepped up, and
//! holding shift keeps the player from walking off an edge (issue #37).
//!
//! Movement runs in game ticks of 0.05 s, 20 per second
//! (`game-mechanics/BREAKING-TIMES.md`), independent of the frame rate. The
//! camera is drawn between the last two ticks, so it moves smoothly.
//!
//! The mouse turns the view every frame, not in ticks, so turning feels
//! immediate; a tick walks in the direction the view faces at that tick.
//! Looking up and down stops at straight up and straight down. While the
//! player plays, the mouse pointer is hidden and held in the window, so
//! turning never stops at the edge of the screen. A browser can end the hold
//! on its own (Escape, another tab), so a click asks for it again.
//!
//! One movement of the mouse turns the view equally far on every platform
//! (`specification/PLATFORMS.md`, issue #307): the view turns by the mouse's
//! own movement, in the counts the mouse reports, before the system's pointer
//! acceleration. Windows and Linux report the movement that way. macOS reports
//! the accelerated pointer, so from macOS 14 on the mouse's own counts come from
//! the system's game-controller mouse (`mac_mouse`). A browser is asked for the
//! movement without acceleration while it holds the pointer; one that cannot do
//! that reports the pointer's movement.
//!
//! The same input gives the same movement on every platform
//! (`specification/PLATFORMS.md`): a tick uses only addition, subtraction,
//! multiplication, division, square root, rounding, comparison and the next
//! number up or down of `f32`, which IEEE 754 defines to the bit, and sine and
//! cosine from `bevy::math::ops`, which Bevy's `libm` feature makes the same
//! software routine on every target.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::app::PluginGroupBuilder;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::math::ops;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::AppState;
use crate::world::ShownWorld;

#[cfg(target_os = "macos")]
mod mac_mouse;

/// Game ticks per second (one tick is 0.05 s).
pub const TICKS_PER_SECOND: f64 = 20.0;
/// The player's width across the ground, in both directions, in blocks.
pub const WIDTH: f32 = 0.6;
/// The player's height while standing, in blocks.
pub const HEIGHT: f32 = 1.8;
/// The height of the eyes above the feet while standing, in blocks.
pub const EYE_HEIGHT: f32 = 1.62;
/// Walking speed, in blocks per second.
pub const WALK_SPEED: f32 = 4.317;
/// How much the downward speed grows each tick, in blocks per tick.
pub const GRAVITY: f32 = 0.08;
/// The fastest fall, in blocks per tick (78.4 blocks per second).
pub const FASTEST_FALL: f32 = 3.92;
/// How far the view turns for each count the mouse reports, in radians. The
/// spec leaves the look speed open (`specification/CONTROLS.md`, open
/// questions); this is our own pick until the settings offer one.
pub const MOUSE_TURN_PER_COUNT: f32 = 0.003;

/// Half the width: the distance from the centre of the feet to each side.
const HALF_WIDTH: f32 = WIDTH / 2.0;
/// Walking distance in one tick.
const WALK_PER_TICK: f32 = WALK_SPEED / TICKS_PER_SECOND as f32;
/// Faces closer than this count as touching. It absorbs the rounding of
/// placing the player exactly against a block, so a player standing on the
/// ground or pressed to a wall is not taken to be inside it. Far below
/// anything a player sees: a ten-thousandth of a block.
const CONTACT: f32 = 1.0e-4;

/// The player: a body that walks and falls in the shown world, seen from its
/// eyes.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_resource::<PointerHeld>()
            .init_resource::<MouseCounts>()
            .add_systems(OnEnter(AppState::InGame), (spawn_player, hold_cursor))
            .add_systems(OnExit(AppState::InGame), release_cursor)
            .add_systems(FixedUpdate, move_player.run_if(in_state(AppState::InGame)))
            .add_systems(
                Update,
                (hold_cursor_again, look_around, place_camera)
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Where the feet were before the last tick, to draw the camera between ticks.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct PreviousFeet(Vec3);

fn spawn_player(mut commands: Commands, shown: Res<ShownWorld>) {
    let body = Body::at(shown.start_feet(), 0.0);
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Camera3d::default(),
        body,
        PreviousFeet(body.feet),
        camera_transform(&body, body.feet, 0.0),
    ));
}

fn move_player(
    keys: Res<ButtonInput<KeyCode>>,
    shown: Res<ShownWorld>,
    mut players: Query<(&mut Body, &mut PreviousFeet)>,
) {
    let input = move_input(&keys);
    for (mut body, mut previous) in &mut players {
        previous.0 = body.feet;
        tick(&mut body, input, |pos| shown.is_solid(pos));
    }
}

/// Hides the mouse pointer and holds it in the window while the player plays.
fn hold_cursor(mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut cursor in &mut cursors {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

/// Asks for the hold again when the player clicks. A browser ends the hold
/// itself (Escape, switching tabs) while the options still say it is wanted,
/// so nothing would ask again; marking the options changed makes the window
/// apply them once more, and the click gives the browser the user activation
/// it needs to allow it.
fn hold_cursor_again(
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if mouse.get_just_pressed().next().is_none() {
        return;
    }
    for mut cursor in &mut cursors {
        cursor.set_changed();
    }
}

/// Gives the mouse pointer back when the player leaves the world.
fn release_cursor(mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut cursor in &mut cursors {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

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

/// The mouse's own movement in this frame, in counts, where the window's
/// mouse movement is the accelerated pointer instead (macOS 14 and later, with
/// a mouse connected). `None` where the window's mouse movement is already the
/// mouse's own.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct MouseCounts(pub Option<Vec2>);

/// The player's plugins for this build: [`PlayerPlugin`], on the web
/// [`BrowserPointerPlugin`] with it, and on macOS the reader of the mouse's
/// own movement. The game adds this one, and so does the test of the web
/// reader, so both register the same thing.
pub struct PlayerPlugins;

impl PluginGroup for PlayerPlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>().add(PlayerPlugin);
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let group = group.add(BrowserPointerPlugin);
        #[cfg(target_os = "macos")]
        let group = group.add(mac_mouse::MacMousePlugin);
        group
    }
}

/// Keeps [`PointerHeld`] in step with the browser's pointer hold, so the
/// view does not turn while the pointer moves freely over the page.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
struct BrowserPointerPlugin;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
impl Plugin for BrowserPointerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, read_browser_pointer_hold.before(look_around));
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn read_browser_pointer_hold(mut held: ResMut<PointerHeld>) {
    let holder = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.pointer_lock_element());
    if held.set_if_neq(PointerHeld(holder.is_some()))
        && let Some(holder) = holder
    {
        ask_for_unaccelerated_movement(&holder);
    }
}

/// Asks the browser, which has just begun to hold the pointer, to report the
/// mouse's own movement from now on, without the system's pointer
/// acceleration. A browser that cannot do that keeps the hold as it is and
/// reports the pointer's movement.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn ask_for_unaccelerated_movement(holder: &web_sys::Element) {
    use web_sys::js_sys::{Function, Object, Reflect};
    use web_sys::wasm_bindgen::closure::Closure;
    use web_sys::wasm_bindgen::{JsCast, JsValue};

    // `requestPointerLock` with options, which the browser bindings do not
    // offer. Asked again on the holding element, it changes the hold's options.
    let options = Object::new();
    let request = Reflect::get(holder, &JsValue::from_str("requestPointerLock"))
        .ok()
        .and_then(|request| request.dyn_into::<Function>().ok());
    let Some(request) = request else { return };
    if Reflect::set(
        &options,
        &JsValue::from_str("unadjustedMovement"),
        &JsValue::TRUE,
    )
    .is_err()
    {
        return;
    }
    let Ok(answer) = request.call1(holder, &options) else {
        return;
    };
    // A browser that refuses rejects the promise it returned. Handling the
    // rejection keeps it out of the console as an error.
    let catch = Reflect::get(&answer, &JsValue::from_str("catch"))
        .ok()
        .and_then(|catch| catch.dyn_into::<Function>().ok());
    if let Some(catch) = catch {
        let _ = catch.call1(&answer, &Closure::once_into_js(|_: JsValue| {}));
    }
}

/// Turns the view by the mouse movement of the frame while the pointer is
/// held: the mouse's own counts where they are read apart from the window
/// ([`MouseCounts`]), otherwise the window's mouse movement. Not in the frame
/// in which the hold begins: the movement of a frame is summed, and the part
/// of it made before the browser began the hold was made with the free
/// pointer.
fn look_around(
    motion: Res<AccumulatedMouseMotion>,
    counts: Res<MouseCounts>,
    held: Res<PointerHeld>,
    mut players: Query<&mut Body>,
) {
    let delta = counts.0.unwrap_or(motion.delta);
    if !held.0 || held.is_changed() || delta == Vec2::ZERO {
        return;
    }
    for mut body in &mut players {
        look(&mut body, delta);
    }
}

fn place_camera(
    time: Res<Time<Fixed>>,
    mut players: Query<(&Body, &PreviousFeet, &mut Transform)>,
) {
    let fraction = time.overstep_fraction();
    for (body, previous, mut transform) in &mut players {
        *transform = camera_transform(body, previous.0, fraction);
    }
}

fn camera_transform(body: &Body, previous: Vec3, fraction: f32) -> Transform {
    Transform::from_translation(eye_position(previous, body.feet, fraction))
        .with_rotation(Quat::from_euler(EulerRot::YXZ, body.yaw, body.pitch, 0.0))
}

/// Turns the view of `body` by a mouse movement of `delta` pixels: right turns
/// right and up looks up (screen coordinates grow to the right and down).
/// Looking up and down stops at straight up and straight down.
pub fn look(body: &mut Body, delta: Vec2) {
    body.yaw = (body.yaw - delta.x * MOUSE_TURN_PER_COUNT) % TAU;
    body.pitch = (body.pitch - delta.y * MOUSE_TURN_PER_COUNT).clamp(-FRAC_PI_2, FRAC_PI_2);
}

/// The movement keys held during one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MoveInput {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    /// Shift: keep the player from walking off an edge.
    pub keep_footing: bool,
}

/// The player's body.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// The centre of the bottom of the player's box.
    pub feet: Vec3,
    /// Upward speed in blocks per tick; negative while falling.
    pub vertical_speed: f32,
    /// The view's turn about the vertical axis, in radians; 0 looks along -Z
    /// and a positive turn is to the left.
    pub yaw: f32,
    /// The view's tilt up or down, in radians; 0 looks level, a positive tilt
    /// looks up, and it stays between straight down and straight up.
    pub pitch: f32,
}

impl Body {
    /// A body standing still with its feet at `feet`, looking level along
    /// `yaw`.
    pub fn at(feet: Vec3, yaw: f32) -> Self {
        Self {
            feet,
            vertical_speed: 0.0,
            yaw,
            pitch: 0.0,
        }
    }
}

/// Advances `body` by one tick with the keys of `input` held; `solid` says
/// whether the block at a position stops the player.
///
/// Gravity first, then the move: up or down, then along X, then along Z.
/// Moving one axis at a time lets a player who walks into a wall at an angle
/// slide along it. A block in the way stops the move on that axis at the
/// block's face; landing on a block or hitting one overhead ends the vertical
/// speed. Nothing lifts the player onto a higher block. A player on the
/// ground who keeps their footing walks along each axis only as far as some
/// block is still under them, so they stop at an edge and can still walk
/// along it.
pub fn tick(body: &mut Body, input: MoveInput, solid: impl Fn(IVec3) -> bool) {
    body.vertical_speed = (body.vertical_speed - GRAVITY).max(-FASTEST_FALL);
    let walk = walk_step(body.yaw, input);
    let downward = body.vertical_speed < 0.0;
    let stopped = move_along(&mut body.feet, Axis::Y, body.vertical_speed, &solid);
    if stopped {
        body.vertical_speed = 0.0;
    }
    let keep_footing = input.keep_footing && downward && stopped;
    for (axis, distance) in [(Axis::X, walk.x), (Axis::Z, walk.z)] {
        let distance = if keep_footing {
            within_footing(body.feet, axis, distance, &solid)
        } else {
            distance
        };
        move_along(&mut body.feet, axis, distance, &solid);
    }
}

/// The part of a walk of `distance` along the horizontal `axis` after which a
/// solid block is still under some part of the player's feet, for a player
/// standing on the ground at `feet`. The player stops with the feet still a
/// hair over the last block, so they keep standing on it.
fn within_footing(feet: Vec3, axis: Axis, distance: f32, solid: impl Fn(IVec3) -> bool) -> f32 {
    if distance == 0.0 {
        return 0.0;
    }
    let a = axis.index();
    let o = if axis == Axis::X { 2 } else { 0 };
    let below = (feet.y - CONTACT).floor() as i32;
    // The block columns the feet cover across the walk, leaving out blocks
    // they only touch.
    let across = (feet[o] - HALF_WIDTH + CONTACT).floor() as i32
        ..=(feet[o] + HALF_WIDTH - CONTACT).ceil() as i32 - 1;
    let column_is_solid = |column: i32| {
        across.clone().any(|k| {
            let mut pos = IVec3::new(0, below, 0);
            pos[a] = column;
            pos[o] = k;
            solid(pos)
        })
    };
    // Walk the columns ahead, nearest first. A solid column the feet can
    // reach without losing the ground extends how far they can go; the first
    // column out of reach ends the search.
    let x = feet[a];
    let mut reach = x;
    // Far from the world's centre a coordinate is coarser than the hair the
    // stop keeps over the last block, so rounding can carry the feet past its
    // edge. Where the walk ends is checked as the ground check counts it, and
    // pulled back one representable step at a time until the feet are over
    // that block again.
    if distance > 0.0 {
        let first = (x - HALF_WIDTH + CONTACT).floor() as i32;
        let last = (x + distance + HALF_WIDTH).ceil() as i32;
        let mut furthest = None;
        for column in first..=last {
            if column as f32 - HALF_WIDTH + CONTACT > reach {
                break;
            }
            if column_is_solid(column) {
                reach = reach.max((column + 1) as f32 + HALF_WIDTH - 2.0 * CONTACT);
                furthest = Some(column);
            }
        }
        let mut walk = distance.min((reach - x).max(0.0));
        if let Some(column) = furthest {
            let mut to = x + walk;
            while walk > 0.0 && (x + walk - HALF_WIDTH + CONTACT).floor() as i32 > column {
                to = to.next_down();
                walk = (to - x).max(0.0);
            }
        }
        walk
    } else {
        let first = (x + HALF_WIDTH - CONTACT).ceil() as i32 - 1;
        let last = (x + distance - HALF_WIDTH).floor() as i32;
        let mut furthest = None;
        for column in (last..=first).rev() {
            if (column + 1) as f32 + HALF_WIDTH - CONTACT < reach {
                break;
            }
            if column_is_solid(column) {
                reach = reach.min(column as f32 - HALF_WIDTH + 2.0 * CONTACT);
                furthest = Some(column);
            }
        }
        let mut walk = distance.max((reach - x).min(0.0));
        if let Some(column) = furthest {
            let mut to = x + walk;
            while walk < 0.0 && (x + walk + HALF_WIDTH - CONTACT).ceil() as i32 - 1 < column {
                to = to.next_up();
                walk = (to - x).min(0.0);
            }
        }
        walk
    }
}

/// The walk of one tick: walking speed in the direction of the keys, turned
/// with the view. Two keys at once are no faster than one.
fn walk_step(yaw: f32, input: MoveInput) -> Vec3 {
    let ahead = f32::from(u8::from(input.forward)) - f32::from(u8::from(input.back));
    let aside = f32::from(u8::from(input.right)) - f32::from(u8::from(input.left));
    let length = (ahead * ahead + aside * aside).sqrt();
    if length == 0.0 {
        return Vec3::ZERO;
    }
    let ahead = ahead / length * WALK_PER_TICK;
    let aside = aside / length * WALK_PER_TICK;
    // Forward is (-sin, 0, -cos) of the yaw and right is (cos, 0, -sin).
    let (sin, cos) = ops::sin_cos(yaw);
    Vec3::new(-ahead * sin + aside * cos, 0.0, -ahead * cos - aside * sin)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }
}

/// Moves `feet` by `distance` along `axis`, stopping at the face of the first
/// solid block the player's box would enter. Returns whether a block stopped
/// the move.
fn move_along(feet: &mut Vec3, axis: Axis, distance: f32, solid: impl Fn(IVec3) -> bool) -> bool {
    if distance == 0.0 {
        return false;
    }
    // How far the box reaches from the feet, towards lower and higher
    // coordinates.
    let (below, above) = match axis {
        Axis::Y => (0.0, HEIGHT),
        Axis::X | Axis::Z => (HALF_WIDTH, HALF_WIDTH),
    };
    let low = *feet - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH);
    let high = *feet + Vec3::new(HALF_WIDTH, HEIGHT, HALF_WIDTH);
    let a = axis.index();
    // The block columns the box covers across the move, leaving out blocks
    // it only touches.
    let across =
        |i: usize| (low[i] + CONTACT).floor() as i32..=(high[i] - CONTACT).ceil() as i32 - 1;
    let others = [0, 1, 2].map(|i| if i == a { 0..=0 } else { across(i) });
    let layer_is_solid = |layer: i32| {
        others[0].clone().any(|x| {
            others[1].clone().any(|y| {
                others[2].clone().any(|z| {
                    let mut pos = IVec3::new(x, y, z);
                    pos[a] = layer;
                    solid(pos)
                })
            })
        })
    };
    // The layers of blocks the leading face passes, nearest first. A block
    // whose near face is already touching counts.
    if distance > 0.0 {
        let first = (high[a] - CONTACT).ceil() as i32;
        let last = (high[a] + distance).ceil() as i32 - 1;
        for layer in first..=last {
            if layer_is_solid(layer) {
                feet[a] = layer as f32 - above;
                return true;
            }
        }
    } else {
        let first = (low[a] + CONTACT).floor() as i32 - 1;
        let last = (low[a] + distance).floor() as i32;
        for layer in (last..=first).rev() {
            if layer_is_solid(layer) {
                feet[a] = (layer + 1) as f32 + below;
                return true;
            }
        }
    }
    feet[a] += distance;
    false
}

/// The keys of `input` on the keyboard: W, A, S and D, and either shift key.
pub fn move_input(keys: &ButtonInput<KeyCode>) -> MoveInput {
    MoveInput {
        forward: keys.pressed(KeyCode::KeyW),
        back: keys.pressed(KeyCode::KeyS),
        left: keys.pressed(KeyCode::KeyA),
        right: keys.pressed(KeyCode::KeyD),
        keep_footing: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
    }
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
    use bevy::app::Plugins;
    use bevy::input::InputPlugin;
    use bevy::input::mouse::MouseMotion;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    /// Movement is compared with the spec's speeds to this many blocks.
    const NEAR: f32 = 1.0e-3;

    /// Level 64 is the ground's top face: every block below it is solid.
    const GROUND: f32 = 64.0;

    fn ground(pos: IVec3) -> bool {
        pos.y < GROUND as i32
    }

    fn keys(forward: bool, back: bool, left: bool, right: bool) -> MoveInput {
        MoveInput {
            forward,
            back,
            left,
            right,
            keep_footing: false,
        }
    }

    fn with_shift(input: MoveInput) -> MoveInput {
        MoveInput {
            keep_footing: true,
            ..input
        }
    }

    const W: MoveInput = MoveInput {
        forward: true,
        back: false,
        left: false,
        right: false,
        keep_footing: false,
    };
    const S: MoveInput = MoveInput {
        forward: false,
        back: true,
        left: false,
        right: false,
        keep_footing: false,
    };
    const A: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: true,
        right: false,
        keep_footing: false,
    };
    const D: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: false,
        right: true,
        keep_footing: false,
    };

    fn run(body: &mut Body, input: MoveInput, ticks: u32, solid: impl Fn(IVec3) -> bool) {
        for _ in 0..ticks {
            tick(body, input, &solid);
        }
    }

    /// Where the player stands after walking one second on flat ground.
    fn walked_one_second(yaw: f32, input: MoveInput) -> Vec3 {
        let start = Vec3::new(0.5, GROUND, 0.5);
        let mut body = Body::at(start, yaw);
        run(&mut body, input, 20, ground);
        body.feet - start
    }

    fn assert_near(actual: Vec3, expected: Vec3, what: &str) {
        assert!(
            (actual - expected).abs().max_element() < NEAR,
            "{what}: moved {actual}, expected {expected}"
        );
    }

    #[test]
    fn w_a_s_and_d_walk_forward_left_back_and_right_at_walking_speed() {
        // Looking along -Z (yaw 0): forward is -Z, right is +X.
        assert_near(walked_one_second(0.0, W), Vec3::new(0.0, 0.0, -4.317), "W");
        assert_near(walked_one_second(0.0, S), Vec3::new(0.0, 0.0, 4.317), "S");
        assert_near(walked_one_second(0.0, A), Vec3::new(-4.317, 0.0, 0.0), "A");
        assert_near(walked_one_second(0.0, D), Vec3::new(4.317, 0.0, 0.0), "D");
    }

    #[test]
    fn walking_follows_the_view() {
        // Turned a quarter to the left the view looks along -X: forward is -X
        // and right is -Z.
        let yaw = FRAC_PI_2;
        assert_near(walked_one_second(yaw, W), Vec3::new(-4.317, 0.0, 0.0), "W");
        assert_near(walked_one_second(yaw, S), Vec3::new(4.317, 0.0, 0.0), "S");
        assert_near(walked_one_second(yaw, A), Vec3::new(0.0, 0.0, 4.317), "A");
        assert_near(walked_one_second(yaw, D), Vec3::new(0.0, 0.0, -4.317), "D");
    }

    #[test]
    fn two_keys_at_once_walk_no_faster() {
        let moved = walked_one_second(0.0, keys(true, false, true, false));
        assert!(
            (moved.length() - 4.317).abs() < NEAR,
            "W and A together moved {} blocks in a second",
            moved.length()
        );
        assert!(moved.x < 0.0 && moved.z < 0.0, "W and A go forward-left");
    }

    #[test]
    fn opposite_keys_and_no_keys_stand_still() {
        assert_eq!(walked_one_second(0.0, MoveInput::default()), Vec3::ZERO);
        assert_eq!(
            walked_one_second(0.0, keys(true, true, true, true)),
            Vec3::ZERO
        );
    }

    #[test]
    fn with_nothing_below_the_player_falls_ever_faster() {
        let mut body = Body::at(Vec3::new(0.5, 300.0, 0.5), 0.0);
        let mut fallen = 0.0;
        for n in 1..=10 {
            tick(&mut body, MoveInput::default(), |_| false);
            // After n ticks the downward speed is n times the gravity, and
            // the player has fallen the sum of the first n speeds.
            fallen += GRAVITY * n as f32;
            assert!(
                (300.0 - body.feet.y - fallen).abs() < NEAR,
                "after {n} ticks fell {}, expected {fallen}",
                300.0 - body.feet.y
            );
        }
    }

    #[test]
    fn a_fall_never_gets_faster_than_the_fastest_fall() {
        let mut body = Body::at(Vec3::new(0.5, 500.0, 0.5), 0.0);
        let mut fastest = 0.0_f32;
        for _ in 0..80 {
            let before = body.feet.y;
            tick(&mut body, MoveInput::default(), |_| false);
            fastest = fastest.max(before - body.feet.y);
        }
        assert!(
            (fastest - FASTEST_FALL).abs() < NEAR,
            "fastest fall per tick was {fastest}"
        );
    }

    #[test]
    fn the_ground_stops_a_fall_on_its_top_face() {
        let mut body = Body::at(Vec3::new(0.5, GROUND + 7.3, 0.5), 0.0);
        run(&mut body, MoveInput::default(), 40, ground);
        assert_eq!(body.feet.y, GROUND, "the feet rest on the top face");
        assert_eq!(body.vertical_speed, 0.0, "landing stops the fall");
    }

    #[test]
    fn a_block_overhead_stops_the_player_going_up() {
        let ceiling = 70;
        let solid = |pos: IVec3| pos.y < GROUND as i32 || pos.y == ceiling;
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        body.vertical_speed = 1.0;
        let mut highest = body.feet.y;
        for _ in 0..40 {
            tick(&mut body, MoveInput::default(), solid);
            highest = highest.max(body.feet.y);
        }
        let head = highest + HEIGHT;
        assert!(
            head <= ceiling as f32 + CONTACT && head > ceiling as f32 - NEAR,
            "the head stopped at {head}, the ceiling is at {ceiling}"
        );
        assert_eq!(body.feet.y, GROUND, "the player fell back to the ground");
    }

    /// Walks with `input` at yaw 0 towards a wall of blocks that is
    /// `distance` blocks away, and returns where the player's side ended.
    fn walk_into_wall(input: MoveInput, wall: impl Fn(IVec3) -> bool) -> Body {
        let solid = |pos: IVec3| ground(pos) || (pos.y < GROUND as i32 + 3 && wall(pos));
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run(&mut body, input, 40, solid);
        body
    }

    #[test]
    fn solid_blocks_stop_the_player_on_every_side() {
        let body = walk_into_wall(D, |pos| pos.x == 3);
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "right side at {}",
            body.feet.x + HALF_WIDTH
        );
        let body = walk_into_wall(A, |pos| pos.x == -3);
        assert!(
            (body.feet.x - HALF_WIDTH + 2.0).abs() < NEAR,
            "left side at {}",
            body.feet.x - HALF_WIDTH
        );
        let body = walk_into_wall(S, |pos| pos.z == 3);
        assert!(
            (body.feet.z + HALF_WIDTH - 3.0).abs() < NEAR,
            "back at {}",
            body.feet.z + HALF_WIDTH
        );
        let body = walk_into_wall(W, |pos| pos.z == -3);
        assert!(
            (body.feet.z - HALF_WIDTH + 2.0).abs() < NEAR,
            "front at {}",
            body.feet.z - HALF_WIDTH
        );
    }

    #[test]
    fn walking_at_a_wall_slides_along_it() {
        // Forward and right at once, into a wall on the right.
        let body = walk_into_wall(keys(true, false, false, true), |pos| pos.x == 3);
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "the wall stops the move to the right"
        );
        assert!(
            body.feet.z < 0.5 - 3.0,
            "the forward part goes on along the wall, reached z {}",
            body.feet.z
        );
    }

    #[test]
    fn a_one_block_rise_is_not_stepped_up() {
        let rise = |pos: IVec3| pos.x >= 3 && pos.y == GROUND as i32;
        let solid = |pos: IVec3| ground(pos) || rise(pos);
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run(&mut body, D, 40, solid);
        assert_eq!(body.feet.y, GROUND, "the player stays on the lower level");
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "the rise stops the player at its side, reached {}",
            body.feet.x + HALF_WIDTH
        );
    }

    // The checks below use single blocks that touch only part of the body,
    // 0.6 blocks wide and 1.8 tall (game spec, creatures), so that they fail
    // for a body treated as a single point at the feet.

    /// The only block in the world, with its top face at the ground level.
    fn lone_block(pos: IVec3) -> bool {
        pos == IVec3::new(0, GROUND as i32 - 1, 0)
    }

    /// Spots for the feet where a tenth of a block of the feet is over the
    /// lone block, on each side and at two corners, and the centre is over
    /// air.
    const PARTLY_OVER_THE_BLOCK: [(f32, f32); 6] = [
        (1.2, 0.5),
        (-0.2, 0.5),
        (0.5, 1.2),
        (0.5, -0.2),
        (1.2, 1.2),
        (-0.2, -0.2),
    ];

    #[test]
    fn a_block_under_only_part_of_the_feet_holds_the_player_up() {
        for (x, z) in PARTLY_OVER_THE_BLOCK {
            let mut body = Body::at(Vec3::new(x, GROUND + 2.0, z), 0.0);
            run(&mut body, MoveInput::default(), 40, lone_block);
            assert_eq!(
                body.feet.y, GROUND,
                "feet at ({x}, {z}) rest on the block's top face"
            );
        }
    }

    #[test]
    fn a_fall_at_the_fastest_speed_onto_a_single_block_stops_on_it() {
        // Starting heights a hundredth of a block apart, so the last tick
        // before the block ends at every point of the fall's step.
        for (x, z) in PARTLY_OVER_THE_BLOCK {
            for step in 0..400 {
                let start = GROUND + 20.0 + step as f32 / 100.0;
                let mut body = Body::at(Vec3::new(x, start, z), 0.0);
                body.vertical_speed = -FASTEST_FALL;
                run(&mut body, MoveInput::default(), 20, lone_block);
                assert_eq!(
                    body.feet.y, GROUND,
                    "fell from {start} at ({x}, {z}) and stopped on the block's top face"
                );
            }
        }
    }

    #[test]
    fn a_block_overlapping_only_the_edge_of_the_body_stops_a_walk() {
        // Walking right along a lane whose centre is clear; a block on
        // the ground overlaps a tenth of a block of the body's side.
        for z in [1.2, -0.2] {
            let block = |pos: IVec3| pos == IVec3::new(3, GROUND as i32, 0);
            let solid = |pos: IVec3| ground(pos) || block(pos);
            let mut body = Body::at(Vec3::new(0.5, GROUND, z), 0.0);
            run(&mut body, D, 40, solid);
            assert!(
                (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
                "in the lane at z {z} the block stops the right side at its face, reached {}",
                body.feet.x + HALF_WIDTH
            );
        }
    }

    #[test]
    fn a_block_at_head_height_only_stops_a_walk() {
        // Air at foot level, a block one level up, where the upper part of
        // the body is.
        let block = |pos: IVec3| pos == IVec3::new(3, GROUND as i32 + 1, 0);
        let solid = |pos: IVec3| ground(pos) || block(pos);
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run(&mut body, D, 40, solid);
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "the block stops the right side at its face, reached {}",
            body.feet.x + HALF_WIDTH
        );
    }

    #[test]
    fn a_block_above_only_part_of_the_head_stops_a_rise() {
        let ceiling = GROUND as i32 + 4;
        let block = |pos: IVec3| pos == IVec3::new(0, ceiling, 0);
        let solid = |pos: IVec3| ground(pos) || block(pos);
        for (x, z) in PARTLY_OVER_THE_BLOCK {
            let mut body = Body::at(Vec3::new(x, GROUND, z), 0.0);
            body.vertical_speed = 1.0;
            let mut highest = body.feet.y;
            for _ in 0..40 {
                tick(&mut body, MoveInput::default(), solid);
                highest = highest.max(body.feet.y);
            }
            let head = highest + HEIGHT;
            assert!(
                head <= ceiling as f32 + CONTACT && head > ceiling as f32 - NEAR,
                "under ({x}, {z}) the head stopped at {head}, the block's underside is at {ceiling}"
            );
        }
    }

    #[test]
    fn the_keyboard_keys_w_a_s_and_d_are_forward_left_back_and_right() {
        for (key, expected) in [
            (KeyCode::KeyW, W),
            (KeyCode::KeyA, A),
            (KeyCode::KeyS, S),
            (KeyCode::KeyD, D),
        ] {
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(key);
            assert_eq!(move_input(&keys), expected, "{key:?}");
        }
        assert_eq!(
            move_input(&ButtonInput::default()),
            MoveInput::default(),
            "no key held"
        );
    }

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

    /// How much game time each update of a test app lets pass, so that no test
    /// depends on how long it takes to run.
    const UPDATE_STEP: Duration = Duration::from_millis(75);

    /// A test app in the world whose input state the test sets directly.
    fn app_in_the_world() -> App {
        app_in_the_world_with(PlayerPlugin)
    }

    fn app_in_the_world_with<M>(player: impl Plugins<M>) -> App {
        let mut app = App::new();
        app.init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>();
        enter_the_world(app, player)
    }

    /// A test app in the world that, like the game, gets its input from the
    /// mouse and keyboard messages the window sends.
    fn app_in_the_world_with_input_messages() -> App {
        let mut app = App::new();
        app.add_plugins(InputPlugin);
        enter_the_world(app, PlayerPlugin)
    }

    fn enter_the_world<M>(mut app: App, player: impl Plugins<M>) -> App {
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .init_state::<AppState>()
            .init_resource::<ShownWorld>()
            .add_plugins(player);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    fn cursor(app: &mut App) -> CursorOptions {
        let mut cursors = app
            .world_mut()
            .query_filtered::<&CursorOptions, With<PrimaryWindow>>();
        let found: Vec<_> = cursors.iter(app.world()).cloned().collect();
        assert_eq!(found.len(), 1, "one primary window");
        found[0].clone()
    }

    #[test]
    fn the_camera_sits_at_the_players_eye_height() {
        let mut app = app_in_the_world();
        let mut cameras = app
            .world_mut()
            .query_filtered::<(&Body, &Transform), With<Camera3d>>();
        let found: Vec<_> = cameras.iter(app.world()).collect();
        assert_eq!(found.len(), 1, "one player camera in the world");
        let (body, transform) = found[0];
        // 1.62 blocks above the feet while standing (game-mechanics/PLAYER.md,
        // Player: movement).
        assert_eq!(transform.translation, body.feet + Vec3::new(0.0, 1.62, 0.0));
    }

    #[test]
    fn the_mouse_pointer_is_hidden_and_held_while_playing() {
        let mut app = app_in_the_world();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "held");
        assert!(!cursor.visible, "hidden");
    }

    fn player_camera(app: &mut App) -> Transform {
        let mut cameras = app
            .world_mut()
            .query_filtered::<&Transform, With<Camera3d>>();
        let found: Vec<_> = cameras.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player camera in the world");
        found[0]
    }

    #[test]
    fn moving_the_mouse_right_in_the_world_turns_the_camera_right() {
        let mut app = app_in_the_world_with_input_messages();
        let before = player_camera(&mut app);
        app.world_mut().write_message(MouseMotion {
            delta: Vec2::new(50.0, 0.0),
        });
        app.update();
        let after = player_camera(&mut app);
        // The mouse looks around (specification/CONTROLS.md); that moving it
        // right turns the view right is the turning rule's documented
        // behaviour (`look`). The camera now faces partly towards where its
        // right side was.
        assert!(
            after.forward().dot(*before.right()) > 0.0,
            "the camera turned from {} to {}",
            before.forward(),
            after.forward()
        );
    }

    fn player_body(app: &mut App) -> Body {
        let mut bodies = app.world_mut().query_filtered::<&Body, With<Camera3d>>();
        let found: Vec<_> = bodies.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player in the world");
        found[0]
    }

    fn move_the_mouse(app: &mut App, delta: Vec2) {
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = delta;
        app.update();
    }

    #[test]
    fn where_the_mouses_own_movement_is_read_apart_the_view_turns_by_it() {
        let mut app = app_in_the_world();
        let mut expected = player_body(&mut app);
        let counts = Vec2::new(40.0, -10.0);
        // As on macOS: the window reports the pointer, which the system's
        // acceleration moved further than the mouse's own counts.
        app.insert_resource(MouseCounts(Some(counts)));
        move_the_mouse(&mut app, counts * 3.0);
        // One movement turns the view equally far on every platform
        // (specification/PLATFORMS.md, issue #307): by the mouse's own counts,
        // through the turning rule (`look`).
        look(&mut expected, counts);
        let after = player_body(&mut app);
        assert_eq!(
            (after.yaw, after.pitch),
            (expected.yaw, expected.pitch),
            "the view turned by the mouse's own counts, not by the pointer's movement"
        );
    }

    #[test]
    fn the_view_does_not_turn_while_the_pointer_is_not_held() {
        let mut app = app_in_the_world();
        let before = player_camera(&mut app);
        // The browser let go of the pointer (Escape), and the player moves
        // the now free pointer across the page.
        app.insert_resource(PointerHeld(false));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        let after = player_camera(&mut app);
        assert_eq!(after.rotation, before.rotation, "the view did not turn");
    }

    #[test]
    fn once_the_pointer_is_held_again_the_view_turns_from_where_it_was() {
        let mut app = app_in_the_world();
        let let_go = player_body(&mut app);
        app.insert_resource(PointerHeld(false));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        // The frame in which the hold begins sums movement made before it,
        // with the free pointer: it does not turn the view.
        app.insert_resource(PointerHeld(true));
        move_the_mouse(&mut app, Vec2::new(20.0, 0.0));
        move_the_mouse(&mut app, Vec2::new(30.0, 0.0));
        // Only the movement made while the pointer is held turns the view,
        // from the facing the player had when the pointer was let go.
        let mut expected = let_go;
        look(&mut expected, Vec2::new(30.0, 0.0));
        assert_eq!(
            player_camera(&mut app).rotation,
            camera_transform(&expected, expected.feet, 0.0).rotation
        );
    }

    /// In the web version nothing holds the pointer, in a headless browser or
    /// under Node.js, so the reader of the browser's hold must keep the view
    /// from turning.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    #[test]
    fn on_the_web_the_view_does_not_turn_while_the_browser_holds_no_pointer() {
        let mut app = app_in_the_world_with(PlayerPlugins);
        let before = player_camera(&mut app);
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        let after = player_camera(&mut app);
        assert_eq!(after.rotation, before.rotation, "the view did not turn");
    }

    /// Whether the window's cursor options were marked changed in the last
    /// update, which is what makes the window apply them again.
    #[derive(Resource, Default)]
    struct CursorMarked(bool);

    fn note_cursor_marked(
        cursors: Query<Ref<CursorOptions>, With<PrimaryWindow>>,
        mut marked: ResMut<CursorMarked>,
    ) {
        marked.0 = cursors.iter().any(|cursor| cursor.is_changed());
    }

    #[test]
    fn a_click_while_playing_asks_for_the_mouse_pointer_to_be_held_again() {
        let mut app = app_in_the_world();
        app.init_resource::<CursorMarked>()
            .add_systems(Update, note_cursor_marked.after(hold_cursor_again));
        app.update();
        app.update();
        assert!(
            !app.world().resource::<CursorMarked>().0,
            "nothing asks without a click"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(
            app.world().resource::<CursorMarked>().0,
            "the click marks the cursor options changed"
        );
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "still held");
        assert!(!cursor.visible, "still hidden");
    }

    #[test]
    fn the_mouse_pointer_comes_back_after_leaving_the_world() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::None, "free");
        assert!(cursor.visible, "shown");
    }

    /// A platform three blocks wide in both directions, its top at the
    /// ground level, with nothing around it.
    fn platform(pos: IVec3) -> bool {
        pos.y < GROUND as i32 && (0..3).contains(&pos.x) && (0..3).contains(&pos.z)
    }

    #[test]
    fn holding_shift_the_player_stops_at_the_edge_of_a_block() {
        // From the middle of the platform, two seconds towards each edge.
        for (input, edge) in [
            (D, Vec3::new(3.0 + HALF_WIDTH, GROUND, 1.5)),
            (A, Vec3::new(-HALF_WIDTH, GROUND, 1.5)),
            (S, Vec3::new(1.5, GROUND, 3.0 + HALF_WIDTH)),
            (W, Vec3::new(1.5, GROUND, -HALF_WIDTH)),
        ] {
            let mut body = Body::at(Vec3::new(1.5, GROUND, 1.5), 0.0);
            run(&mut body, with_shift(input), 40, platform);
            // The feet stop where their far side is over the platform's edge.
            assert_near(body.feet, edge, "stopped at the edge");
        }
    }

    #[test]
    fn holding_shift_the_player_stops_at_the_edge_far_from_the_centre() {
        // The same platform, 20000 blocks out on each side of the centre
        // along both axes: the stop must hold there as it does near the centre.
        const FAR: i32 = 20_000;
        // Out there a position is stored to 1/512 of a block, so the stop
        // is compared with the edge to a few of those steps.
        const FAR_NEAR: f32 = 1.0e-2;
        for (x0, z0) in [(FAR, FAR), (-FAR - 3, -FAR - 3)] {
            let solid = |pos: IVec3| platform(pos - IVec3::new(x0, 0, z0));
            let (x, z) = (x0 as f32, z0 as f32);
            for (input, edge) in [
                (D, Vec3::new(x + 3.0 + HALF_WIDTH, GROUND, z + 1.5)),
                (A, Vec3::new(x - HALF_WIDTH, GROUND, z + 1.5)),
                (S, Vec3::new(x + 1.5, GROUND, z + 3.0 + HALF_WIDTH)),
                (W, Vec3::new(x + 1.5, GROUND, z - HALF_WIDTH)),
            ] {
                let mut body = Body::at(Vec3::new(x + 1.5, GROUND, z + 1.5), 0.0);
                run(&mut body, with_shift(input), 40, solid);
                assert_eq!(body.feet.y, GROUND, "kept the footing, at {}", body.feet);
                assert!(
                    (body.feet - edge).abs().max_element() < FAR_NEAR,
                    "stopped at {}, expected the edge at {edge}",
                    body.feet
                );
            }
        }
    }

    #[test]
    fn with_shift_released_the_player_walks_off_and_falls() {
        let mut body = Body::at(Vec3::new(1.5, GROUND, 1.5), 0.0);
        run(&mut body, D, 40, platform);
        assert!(body.feet.y < GROUND, "still at {}", body.feet);
        assert!(
            body.feet.x > 3.0 + HALF_WIDTH,
            "walked off, at {}",
            body.feet
        );
    }

    #[test]
    fn holding_shift_the_player_walks_along_an_edge() {
        // A strip three blocks wide along Z; forward and right at once at
        // yaw 0 presses against its right edge while walking along it.
        let strip = |pos: IVec3| pos.y < GROUND as i32 && (0..3).contains(&pos.x);
        let mut body = Body::at(Vec3::new(1.5, GROUND, 0.5), 0.0);
        run(
            &mut body,
            with_shift(keys(true, false, false, true)),
            40,
            strip,
        );
        assert_eq!(body.feet.y, GROUND, "still on the strip");
        assert!(
            (body.feet.x - HALF_WIDTH - 3.0).abs() < NEAR,
            "held at the right edge, at {}",
            body.feet
        );
        assert!(
            body.feet.z < 0.5 - 3.0,
            "went on along the edge, at {}",
            body.feet
        );
    }

    #[test]
    fn shift_does_not_stop_a_player_in_the_air() {
        // Falling past the platform's side with shift held: nothing is under
        // the player, so there is no footing to keep and the walk goes on.
        let mut body = Body::at(Vec3::new(3.0 + HALF_WIDTH + 0.5, GROUND + 5.0, 1.5), 0.0);
        run(&mut body, with_shift(D), 10, platform);
        assert!(
            body.feet.x > 3.0 + HALF_WIDTH + 0.5 + 1.0,
            "walked on in the air, at {}",
            body.feet
        );
    }

    #[test]
    fn either_shift_key_keeps_the_footing() {
        for key in [KeyCode::ShiftLeft, KeyCode::ShiftRight] {
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(key);
            assert!(move_input(&keys).keep_footing, "{key:?}");
        }
        assert!(
            !move_input(&ButtonInput::default()).keep_footing,
            "no shift key held"
        );
    }

    /// The same inputs must give this position on every target. No spec
    /// gives the exact bits of a position after many ticks, so the expected
    /// value is a baseline recorded on Linux and reviewed (rule 57); the test
    /// exists to catch a target that computes anything differently.
    #[test]
    fn the_same_inputs_give_the_same_position_on_every_target() {
        let solid = |pos: IVec3| ground(pos) || (pos.x == 4 && pos.y < GROUND as i32 + 2);
        let mut body = Body::at(Vec3::new(0.5, GROUND + 2.0, 0.5), 0.7);
        let inputs = [
            keys(true, false, false, false),
            keys(true, false, true, false),
            keys(false, false, false, true),
            keys(true, false, false, true),
            keys(false, true, true, false),
        ];
        for n in 0..400_u32 {
            body.yaw += 0.013;
            tick(&mut body, inputs[(n / 17) as usize % inputs.len()], solid);
        }
        let bits = body.feet.to_array().map(f32::to_bits);
        // Feet at (0.63172054, 64, 4.0756536).
        assert_eq!(
            bits,
            [1059174512, 1115684864, 1082289089],
            "feet at {}: this target moves the player differently. No spec gives these \
             exact bits; they are a baseline recorded on Linux and reviewed",
            body.feet
        );
    }

    /// The same as above for a walk with shift held along the edges and
    /// corners of a platform, so that the step that keeps the player on
    /// their footing is replayed too. The expected bits are a baseline
    /// recorded on Linux and reviewed (rule 57); no spec gives them.
    #[test]
    fn holding_shift_at_the_edges_the_same_inputs_give_the_same_position_on_every_target() {
        let mut body = Body::at(Vec3::new(1.5, GROUND, 1.5), 0.7);
        let inputs = [
            with_shift(keys(true, false, false, false)),
            with_shift(keys(true, false, true, false)),
            with_shift(keys(false, false, false, true)),
            with_shift(keys(true, false, false, true)),
            with_shift(keys(false, true, true, false)),
        ];
        let over_platform = |v: f32| (0.0..=3.0).contains(&v);
        let mut out_over_an_edge = false;
        for n in 0..400_u32 {
            body.yaw += 0.013;
            let input = inputs[(n / 17) as usize % inputs.len()];
            tick(&mut body, input, platform);
            assert_eq!(body.feet.y, GROUND, "kept the footing, at {}", body.feet);
            out_over_an_edge |= !over_platform(body.feet.x) || !over_platform(body.feet.z);
        }
        assert!(
            out_over_an_edge,
            "the walk reached an edge and stood out over it"
        );
        let bits = body.feet.to_array().map(f32::to_bits);
        // Feet at (3.2998, 64, 1.1143955).
        assert_eq!(
            bits,
            [1079193580, 1115684864, 1066312835],
            "feet at {}: this target moves the player differently. No spec gives these \
             exact bits; they are a baseline recorded on Linux and reviewed",
            body.feet
        );
    }
}

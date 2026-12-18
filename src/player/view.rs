//! The first-person view: the mouse turns it every frame, and the camera is
//! drawn between the last two ticks.
//!
//! One movement of the mouse turns the view equally far on every platform
//! (`specification/PLATFORMS.md`, issue #307): the view turns by the mouse's
//! own movement, in the counts the mouse reports, before the system's pointer
//! acceleration. Windows and Linux report the movement that way. macOS reports
//! the accelerated pointer, so from macOS 14 on the mouse's own counts come from
//! the system's game-controller mouse (`mac_mouse`). A browser is asked for the
//! movement without acceleration while it holds the pointer; one that cannot do
//! that reports the pointer's movement. The window's movement in a browser
//! other than a Chromium one is the browser's movement times the screen's pixel
//! density, which is taken out again, so that a high-density screen turns the
//! view no further.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
use std::marker::PhantomData;

#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
use bevy::ecs::component::Mutable;

#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
use super::cursor::hold_cursor_again;
use super::movement::Body;
use crate::settings::Settings;

/// How far the view turns for each count the mouse reports, in radians, at
/// the starting mouse sensitivity. The spec leaves the look speed open
/// (`specification/CONTROLS.md`, open questions); this is our own pick. The
/// player scales it with the mouse sensitivity setting (issue #646).
pub const MOUSE_TURN_PER_COUNT: f32 = 0.003;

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

/// The mouse's own movement in this frame, in counts, where the window's
/// mouse movement is not that: on macOS 14 and later with a mouse connected it
/// is the accelerated pointer, in a browser other than a Chromium one it is
/// multiplied by the screen's pixel density. `None` where the window's mouse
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

/// The browser's movement in a frame, from the window's `motion`. Winit takes
/// the browser's movement as physical pixels only in a Chromium browser; in
/// every other it takes it as logical and multiplies it by the screen's pixel
/// density (`scale_factor`, the browser's `devicePixelRatio`). This divides it
/// out again, so the same movement counts the same on every screen.
#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
fn browser_counts(motion: Vec2, scale_factor: f32, chromium: bool) -> Vec2 {
    if chromium {
        motion
    } else {
        motion / scale_factor
    }
}

/// Whether the browser must be asked for movement without acceleration: when
/// it holds the pointer and the hold has just begun, or the window asked for
/// the hold again (a click). Asking for the hold again takes the options back
/// to the default, and nothing but this asks for them once more.
#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
fn asks_for_unaccelerated_movement(holding: bool, began: bool, asked_again: bool) -> bool {
    holding && (began || asked_again)
}

/// What the web version reads from the browser page it runs in, and asks of
/// it: the one boundary between the game and the browser, so that a test can
/// stand in for a browser that holds the pointer. [`WebPage`] is the browser.
#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
pub(super) trait BrowserPage: Resource<Mutability = Mutable> + Default {
    /// Whether the browser holds the mouse pointer in the page.
    fn holds_pointer(&self) -> bool;

    /// The screen's pixel density, the browser's `devicePixelRatio`.
    fn pixel_density(&self) -> f32;

    /// Whether winit takes the browser for a Chromium one.
    fn is_chromium(&self) -> bool;

    /// Asks the browser, which holds the pointer, to report the mouse's own
    /// movement from now on, without the system's pointer acceleration. A
    /// browser that cannot do that keeps the hold as it is and reports the
    /// pointer's movement.
    fn ask_for_unaccelerated_movement(&mut self);
}

/// Keeps [`PointerHeld`] in step with the browser's pointer hold, so the
/// view does not turn while the pointer moves freely over the page, and reads
/// the mouse's movement apart from the window ([`MouseCounts`]). The game
/// reads the browser through [`WebPage`].
#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
pub(super) struct BrowserPointerPlugin<P>(PhantomData<fn() -> P>);

#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
impl<P> Default for BrowserPointerPlugin<P> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
impl<P: BrowserPage> Plugin for BrowserPointerPlugin<P> {
    fn build(&self, app: &mut App) {
        // Before `hold_cursor_again`, so that its request is read in the next
        // frame, after the window has applied it (in `Last`).
        app.init_resource::<P>().add_systems(
            Update,
            (
                read_browser_pointer_hold::<P>.before(hold_cursor_again),
                read_browser_counts::<P>,
            )
                .before(look_around),
        );
    }
}

/// Hands the window's movement, without winit's conversion by the screen's
/// pixel density, to [`MouseCounts`].
#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
pub(super) fn read_browser_counts<P: BrowserPage>(
    page: Res<P>,
    motion: Res<AccumulatedMouseMotion>,
    mut counts: ResMut<MouseCounts>,
    mut chromium: Local<Option<bool>>,
) {
    let chromium = *chromium.get_or_insert_with(|| page.is_chromium());
    counts.set_if_neq(MouseCounts(Some(browser_counts(
        motion.delta,
        page.pixel_density(),
        chromium,
    ))));
}

#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
fn read_browser_pointer_hold<P: BrowserPage>(
    mut page: ResMut<P>,
    mut held: ResMut<PointerHeld>,
    cursors: Query<Ref<CursorOptions>, With<PrimaryWindow>>,
) {
    let holding = page.holds_pointer();
    let began = held.set_if_neq(PointerHeld(holding));
    let asked_again = cursors
        .iter()
        .any(|cursor| cursor.is_changed() && cursor.grab_mode == CursorGrabMode::Locked);
    if asks_for_unaccelerated_movement(holding, began, asked_again) {
        page.ask_for_unaccelerated_movement();
    }
}

/// The browser the web version runs in. Without a browser window (Node.js)
/// it holds no pointer, has a pixel density of 1 and is not a Chromium one.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[derive(Resource, Default)]
pub(super) struct WebPage;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
impl BrowserPage for WebPage {
    fn holds_pointer(&self) -> bool {
        pointer_holder().is_some()
    }

    fn pixel_density(&self) -> f32 {
        web_sys::window().map_or(1.0, |window| window.device_pixel_ratio() as f32)
    }

    fn is_chromium(&self) -> bool {
        web_sys::window().is_some_and(|window| is_chromium(&window))
    }

    fn ask_for_unaccelerated_movement(&mut self) {
        if let Some(holder) = pointer_holder() {
            ask_for_unaccelerated_movement(&holder);
        }
    }
}

/// The element the browser holds the pointer in, if it holds it.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn pointer_holder() -> Option<web_sys::Element> {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.pointer_lock_element())
}

/// Whether winit takes the browser for a Chromium one, by the same check as
/// winit's `engine` (winit 0.30, `platform_impl/web/web_sys/mod.rs`), from what
/// the browser says of itself: the brands of its `navigator.userAgentData`, or
/// `None` where it has no such data, and its user agent.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn is_chromium(window: &web_sys::Window) -> bool {
    takes_navigator_for_chromium(&window.navigator())
}

/// [`is_chromium`] for the `navigator` object, read by property name so that
/// a test can stand in for it with an object of its own.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn takes_navigator_for_chromium(navigator: &web_sys::wasm_bindgen::JsValue) -> bool {
    use web_sys::js_sys::{Array, Reflect};
    use web_sys::wasm_bindgen::{JsCast, JsValue};

    let data = Reflect::get(navigator, &JsValue::from_str("userAgentData"))
        .ok()
        .filter(|data| !data.is_null() && !data.is_undefined());
    let brands = data.map(|data| {
        Reflect::get(&data, &JsValue::from_str("brands"))
            .ok()
            .and_then(|brands| brands.dyn_into::<Array>().ok())
            .map_or_else(Vec::new, |brands| {
                brands
                    .iter()
                    .filter_map(|brand| {
                        Reflect::get(&brand, &JsValue::from_str("brand"))
                            .ok()?
                            .as_string()
                    })
                    .collect()
            })
    });
    let user_agent = Reflect::get(navigator, &JsValue::from_str("userAgent"))
        .ok()
        .and_then(|agent| agent.as_string())
        .unwrap_or_default();
    takes_for_chromium(brands, &user_agent)
}

/// The decision of [`is_chromium`]. Where the browser has no `userAgentData`
/// (`brands` is `None`) its user agent decides: Chromium browsers name
/// `Chrome/` in it. Otherwise the first brand that names an engine decides, and
/// a browser that names none is not a Chromium one.
#[cfg(any(test, all(target_arch = "wasm32", target_os = "unknown")))]
fn takes_for_chromium(brands: Option<Vec<String>>, user_agent: &str) -> bool {
    let Some(brands) = brands else {
        return user_agent.contains("Chrome/");
    };
    let engine = brands
        .iter()
        .find(|brand| matches!(brand.as_str(), "Chromium" | "Gecko" | "WebKit"));
    engine.is_some_and(|engine| engine == "Chromium")
}

/// Asks the browser, which holds the pointer, to report the mouse's own
/// movement from now on, without the system's pointer acceleration. A browser
/// that cannot do that keeps the hold as it is and reports the pointer's
/// movement.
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

/// Turns the view by the mouse movement of the frame, scaled by the mouse
/// sensitivity, while the pointer is held: the mouse's own counts where they are read apart from the window
/// ([`MouseCounts`]), otherwise the window's mouse movement. Not in the frame
/// in which the hold begins: the movement of a frame is summed, and the part
/// of it made before the browser began the hold was made with the free
/// pointer.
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
    body.yaw = (body.yaw - delta.x * MOUSE_TURN_PER_COUNT) % TAU;
    body.pitch = (body.pitch - delta.y * MOUSE_TURN_PER_COUNT).clamp(-FRAC_PI_2, FRAC_PI_2);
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
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::player::movement::EYE_HEIGHT;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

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
    fn the_browser_is_asked_for_unaccelerated_movement_whenever_the_hold_is_asked_for() {
        assert!(
            asks_for_unaccelerated_movement(true, true, false),
            "the hold begins"
        );
        assert!(
            asks_for_unaccelerated_movement(true, false, true),
            "a click asks for the hold again while it is held"
        );
        assert!(
            !asks_for_unaccelerated_movement(true, false, false),
            "nothing changed"
        );
        assert!(
            !asks_for_unaccelerated_movement(false, false, true),
            "no hold to change the options of"
        );
    }

    #[test]
    fn the_same_browser_movement_turns_the_view_equally_far_at_every_pixel_density() {
        // The browser reports `movement` (in CSS pixels for the same hand
        // movement); winit hands a non-Chromium browser's on multiplied by the
        // pixel density, and a Chromium browser's as it is.
        let movement = Vec2::new(12.0, -5.0);
        let turned = |motion: Vec2, scale_factor: f32, chromium: bool| {
            let mut body = Body::at(Vec3::new(0.0, GROUND, 0.0), 0.0);
            look(&mut body, browser_counts(motion, scale_factor, chromium));
            (body.yaw, body.pitch)
        };
        let normal = turned(movement, 1.0, false);
        assert_ne!(normal, turned(Vec2::ZERO, 1.0, false), "the view turns");
        assert_eq!(turned(movement * 2.0, 2.0, false), normal, "high density");
        assert_eq!(
            turned(movement * 1.5, 1.5, false),
            turned(movement, 1.0, false)
        );
        assert_eq!(turned(movement, 2.0, true), turned(movement, 1.0, true));
    }

    #[test]
    fn the_browser_is_taken_for_a_chromium_one_by_its_first_engine_brand() {
        let brands = |brands: &[&str]| Some(brands.iter().map(|b| b.to_string()).collect());
        assert!(
            takes_for_chromium(brands(&["Not A Brand", "Chromium", "Google Chrome"]), ""),
            "Chrome"
        );
        assert!(
            takes_for_chromium(brands(&["Not A Brand", "Chromium", "Microsoft Edge"]), ""),
            "Edge"
        );
        assert!(
            !takes_for_chromium(brands(&["Gecko", "Chromium"]), "Chrome/1"),
            "the first engine brand decides"
        );
        assert!(
            !takes_for_chromium(brands(&["Not A Brand", "WebKit", "Chromium"]), ""),
            "the first engine brand decides, not the last"
        );
        assert!(
            !takes_for_chromium(brands(&[]), "Chrome/1"),
            "no engine brand: the user agent is not asked"
        );
    }

    #[test]
    fn without_brands_the_browser_is_taken_for_a_chromium_one_by_its_user_agent() {
        let chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";
        let firefox =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:127.0) Gecko/20100101 Firefox/127.0";
        let safari = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15";
        assert!(takes_for_chromium(None, chrome), "Chrome");
        assert!(!takes_for_chromium(None, firefox), "Firefox");
        assert!(
            !takes_for_chromium(None, safari),
            "Safari names Safari, not Chrome/"
        );
    }

    /// A JavaScript object of the given properties, in place of the browser's
    /// `navigator` or its `userAgentData`.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn object_of(
        properties: &[(&str, web_sys::wasm_bindgen::JsValue)],
    ) -> web_sys::wasm_bindgen::JsValue {
        use web_sys::js_sys::{Object, Reflect};
        use web_sys::wasm_bindgen::JsValue;

        let object = Object::new();
        for (name, value) in properties {
            Reflect::set(&object, &JsValue::from_str(name), value)
                .expect("a new object takes any property");
        }
        object.into()
    }

    /// A `navigator` of the user agent, whose `userAgentData` is `data`.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    fn navigator_of(
        user_agent: &str,
        data: Option<web_sys::wasm_bindgen::JsValue>,
    ) -> web_sys::wasm_bindgen::JsValue {
        use web_sys::wasm_bindgen::JsValue;

        let mut properties = vec![("userAgent", JsValue::from_str(user_agent))];
        if let Some(data) = data {
            properties.push(("userAgentData", data));
        }
        object_of(&properties)
    }

    /// The `userAgentData` of a browser of the given brands.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    fn data_of_brands(brands: &[&str]) -> web_sys::wasm_bindgen::JsValue {
        use web_sys::js_sys::Array;
        use web_sys::wasm_bindgen::JsValue;

        let brands: Array = brands
            .iter()
            .map(|brand| object_of(&[("brand", JsValue::from_str(brand))]))
            .collect();
        object_of(&[("brands", brands.into())])
    }

    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    #[test]
    fn the_navigator_of_the_browser_is_read_for_its_brands_and_user_agent() {
        use web_sys::wasm_bindgen::JsValue;

        let chrome = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";
        let firefox = "Mozilla/5.0 (X11; Linux x86_64; rv:127.0) Gecko/20100101 Firefox/127.0";
        let brands = data_of_brands(&["Not A Brand", "Chromium", "Google Chrome"]);
        assert!(
            takes_navigator_for_chromium(&navigator_of(firefox, Some(brands))),
            "the brands decide, not the user agent"
        );
        let brands = data_of_brands(&["Gecko"]);
        assert!(
            !takes_navigator_for_chromium(&navigator_of(chrome, Some(brands))),
            "the brands decide, not the user agent"
        );
        assert!(
            takes_navigator_for_chromium(&navigator_of(chrome, None)),
            "no userAgentData: Chrome"
        );
        assert!(
            takes_navigator_for_chromium(&navigator_of(chrome, Some(JsValue::NULL))),
            "userAgentData is null: Chrome"
        );
        assert!(
            !takes_navigator_for_chromium(&navigator_of(firefox, None)),
            "no userAgentData: Firefox"
        );
        assert!(
            !takes_navigator_for_chromium(&navigator_of(chrome, Some(object_of(&[])))),
            "userAgentData without brands names no engine"
        );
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

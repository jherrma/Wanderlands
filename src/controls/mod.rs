//! The player's actions and what triggers them: keys, mouse buttons and
//! controller buttons (`specification/CONTROLS.md`).
//!
//! The systems of play ask [`Controls`] whether an [`Action`] is held or was
//! just triggered, never a device, so the keyboard, the mouse and every
//! connected controller do the same thing through the same code, and work side
//! by side. What triggers each action is stated in one place, [`Bindings`], and
//! the player can change it (`crate::menu::bindings_page`).
//!
//! A controller is known by the places of its buttons, which the engine names
//! alike on every platform: `South` is the bottom face button, `East` the
//! right one, `North` the top one; `LeftTrigger` is the left bumper and
//! `LeftTrigger2` the left trigger; `Start` is the menu button and `Select`
//! the view button.

use std::collections::HashSet;
use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::app_state::{AppState, InGameOverlay, PauseState, overlay_open, player_controls};
use crate::storage::DataFolder;

pub mod bindings;
pub mod names;

#[cfg(test)]
pub mod simulated;
#[cfg(test)]
mod tests;

use bindings::{Bindings, Moments, Trigger};

/// How far a stick may be off its centre and still count as at rest, as a
/// part of its full way (`game-mechanics/CONTROLLER.md`).
pub const DEAD_ZONE: f32 = 0.15;

/// How far the left stick is pushed, as a part of its full way, when it moves
/// the selection of a screen one step. A technical choice: far enough that the
/// direction is clear.
const STEP_PUSH: f32 = 0.5;

/// How long a direction is held until the selection moves again, and the time
/// from then on between two moves (`game-mechanics/CONTROLLER.md`).
const REPEAT_AFTER: Duration = Duration::from_millis(400);
const REPEAT_EVERY: Duration = Duration::from_millis(100);

/// Something the player does with a key or a button, in play or on a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    /// Jump; rise while flying.
    Jump,
    /// Duck; sink while flying.
    Duck,
    /// Keep from walking off an edge.
    KeepFooting,
    /// Start running with one press. On the keyboard the player runs by
    /// pressing [`Action::Forward`] twice quickly instead.
    Run,
    /// Break a block or hit a creature.
    Break,
    /// Place a block or use something.
    Use,
    /// Open and close the inventory.
    Inventory,
    /// Drop from the hotbar slot in hand.
    Drop,
    /// Held while dropping: drop the whole stack.
    WholeStack,
    /// Take the previous hotbar slot in hand.
    PreviousSlot,
    /// Take the next hotbar slot in hand.
    NextSlot,
    /// Take the hotbar slot of this number, from 0, in hand.
    Slot(u8),
    /// Open the in-game menu, or close the message area.
    PauseMenu,
    /// Open the message area.
    OpenMessages,
    /// Show or hide the debug overlay.
    DebugOverlay,
    /// Switch between a window and full screen.
    FullScreen,
    /// Move the selection of a screen, or the value of the selected control.
    /// The left stick does it too, and either goes on while it is held.
    MenuUp,
    MenuDown,
    MenuLeft,
    MenuRight,
    /// Press the selected button.
    Confirm,
    /// [`Action::Confirm`] where Space means something else: while a name is
    /// typed, and on the death screen.
    ConfirmWithoutSpace,
    /// Close a menu, or go back one step.
    Cancel,
    /// On a screen with slots, take or put a whole stack.
    TakeStack,
    /// On a screen with slots, take half a stack or put one item.
    TakeHalf,
    /// On a screen with slots, move the stack of the slot between the backpack
    /// and the hotbar.
    MoveStack,
    /// With a text field selected, show or hide the on-screen keyboard.
    ToggleKeyboard,
    /// On a screen with slots, what a click with shift held does: craft as
    /// many as possible, take a full stack from the item list, or move a stack
    /// into or out of an open chest.
    TakeMost,
    /// On a screen with slots, drop the stack that has been taken.
    DropTaken,
}

/// The directions a selection moves in.
const DIRECTIONS: [Action; 4] = [
    Action::MenuUp,
    Action::MenuDown,
    Action::MenuLeft,
    Action::MenuRight,
];

/// Reads from the controllers what a single look at them does not tell: the
/// steps of a held direction, the device in use, the buttons held over from a
/// screen and the steps of the mouse wheel. It also loads the bindings: added
/// after the storage plugin, whose data folder they are in.
pub struct ControllerPlugin;

impl Plugin for ControllerPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<Bindings>() {
            let bindings = bindings::load_bindings(app.world().get_resource::<DataFolder>());
            app.insert_resource(bindings);
        }
        app.init_resource::<Step>()
            .init_resource::<InputInUse>()
            .init_resource::<HeldOver>()
            .init_resource::<WheelSteps>()
            // The input plugin adds it in the game; a test app may not have it.
            .add_message::<MouseWheel>()
            .init_resource::<ControllerTaken>()
            .add_systems(
                PreUpdate,
                (
                    step_in_direction,
                    note_input_in_use,
                    note_held_over,
                    count_wheel_steps,
                )
                    .chain()
                    .in_set(ReadsControllers)
                    .after(InputSystems),
            );
    }
}

/// The systems of [`ControllerPlugin`], which run before anything asks
/// [`Controls`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadsControllers;

/// The step that the left stick, or a direction held on it or on the d-pad,
/// makes in this frame: one of [`DIRECTIONS`].
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Step(Option<Action>);

/// The direction the controller holds.
#[derive(Debug, Default)]
struct HeldDirection {
    /// The one held on the d-pad; the last one pressed, if there are several.
    button: Option<Action>,
    /// The left stick was pushed far enough for a step and is not back at rest.
    pushed: bool,
    /// The time until the next step, if what is held goes on.
    wait: Option<Duration>,
}

/// Pushing the left stick is one step in the direction it is pushed; the next
/// push needs the stick back at rest first. The stick held there, or a held
/// direction of the d-pad, goes on after a while, step by step. It does not when
/// it was held since before the screen opened, so that a player who walks while
/// opening the inventory keeps the first slot, nor once the player uses the
/// mouse or the keyboard.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads or notes"
)]
fn step_in_direction(
    controllers: Query<&Gamepad>,
    bindings: Res<Bindings>,
    time: Option<Res<Time<Real>>>,
    in_use: Res<InputInUse>,
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut step: ResMut<Step>,
    mut hold: Local<HeldDirection>,
) {
    let on_pad = |action: Action, is: fn(&ButtonInput<GamepadButton>, GamepadButton) -> bool| {
        (bindings.button(action))
            .is_some_and(|button| (controllers.iter()).any(|pad| is(pad.digital(), button)))
    };
    let held = |action: &Action| on_pad(*action, ButtonInput::pressed);
    let pressed = DIRECTIONS
        .into_iter()
        .find(|action| on_pad(*action, ButtonInput::just_pressed));
    hold.button = pressed
        .or(hold.button)
        .filter(held)
        .or_else(|| DIRECTIONS.into_iter().find(held));

    let stick = furthest(controllers.iter().map(Gamepad::left_stick));
    let pushed_to = (stick.abs().max_element() >= STEP_PUSH).then(|| direction_of(stick));
    let began = pressed.or(pushed_to.filter(|_| !hold.pushed));
    hold.pushed = pushed_to.is_some() || hold.pushed && stick != Vec2::ZERO;

    let mut next = began;
    if player_controls(app, pause, overlay) {
        hold.wait = None;
    } else if began.is_some() {
        hold.wait = Some(REPEAT_AFTER);
    } else if let Some(direction) = hold.button.or(pushed_to) {
        if let Some(wait) = hold.wait
            && *in_use == InputInUse::Controller
        {
            let passed = time.map_or(Duration::ZERO, |time| time.delta());
            hold.wait = Some(if passed >= wait {
                next = Some(direction);
                // At most one step a frame: a long frame is not made up for.
                REPEAT_EVERY.saturating_sub(passed - wait)
            } else {
                wait - passed
            });
        }
    } else {
        // A stick eased off but not back at rest waits anew when it is pushed
        // on.
        hold.wait = hold.wait.filter(|_| hold.pushed).map(|_| REPEAT_AFTER);
    }
    step.set_if_neq(Step(next));
}

/// The direction nearest to where `stick` is pushed.
fn direction_of(stick: Vec2) -> Action {
    if stick.x.abs() > stick.y.abs() {
        if stick.x > 0.0 {
            Action::MenuRight
        } else {
            Action::MenuLeft
        }
    } else if stick.y > 0.0 {
        Action::MenuUp
    } else {
        Action::MenuDown
    }
}

/// The input the player used last. Everything works with either at any time;
/// it only decides where a screen shows what a press would act on.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputInUse {
    #[default]
    KeyboardAndMouse,
    Controller,
}

/// A press, a movement of the mouse or a step of the stick makes its device
/// the one in use. A stick that is merely off its centre does not, so that a
/// worn controller lying aside takes nothing from the mouse.
fn note_input_in_use(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    motion: Option<Res<AccumulatedMouseMotion>>,
    controllers: Query<&Gamepad>,
    step: Res<Step>,
    mut in_use: ResMut<InputInUse>,
) {
    let keyboard_or_mouse = keys.is_some_and(|keys| keys.get_just_pressed().next().is_some())
        || mouse.is_some_and(|mouse| mouse.get_just_pressed().next().is_some())
        || motion.is_some_and(|motion| motion.delta != Vec2::ZERO);
    let controller = step.0.is_some()
        || controllers
            .iter()
            .any(|pad| pad.get_just_pressed().next().is_some());
    if keyboard_or_mouse {
        in_use.set_if_neq(InputInUse::KeyboardAndMouse);
    } else if controller {
        in_use.set_if_neq(InputInUse::Controller);
    }
}

/// Whether the on-screen keyboard has the controller in this frame
/// ([`crate::menu::on_screen_keyboard`]): what is pressed on it then does
/// nothing to the screen below.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ControllerTaken(pub bool);

/// The controller buttons that were held outside play and are not let go yet.
#[derive(Resource, Debug, Default)]
pub(crate) struct HeldOver(HashSet<GamepadButton>);

/// A button held while a screen closes needs a new press to act in play: the
/// bottom face button that presses **Resume** does not also jump.
pub(crate) fn note_held_over(
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    controllers: Query<&Gamepad>,
    mut over: ResMut<HeldOver>,
) {
    let held = controllers.iter().flat_map(Gamepad::get_pressed);
    if player_controls(app, pause, overlay) {
        let held: HashSet<&GamepadButton> = held.collect();
        over.0.retain(|button| held.contains(button));
    } else {
        over.0 = held.copied().collect();
    }
}

/// How far a scroll reported in pixels, as a touchpad or a smooth wheel
/// reports it, goes for one step of the wheel. A technical choice, not a
/// rule of the game.
pub const PIXELS_PER_WHEEL_STEP: f32 = 40.0;

/// How many steps the messages of `wheel` turn the mouse wheel up, away from the
/// player; below zero, down.
pub fn wheel_turn(wheel: &mut MessageReader<MouseWheel>) -> f32 {
    wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y,
            MouseScrollUnit::Pixel => turn.y / PIXELS_PER_WHEEL_STEP,
        })
        .filter(|steps| steps.is_finite())
        .sum()
}

/// How far the messages of `wheel` scroll a list up, in interface units, with
/// `line` for one notch of the wheel; below zero, down.
pub fn wheel_scroll(wheel: &mut MessageReader<MouseWheel>, line: f32) -> f32 {
    wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y * line,
            MouseScrollUnit::Pixel => turn.y,
        })
        .filter(|turned| turned.is_finite())
        .sum()
}

/// The whole steps the mouse wheel was turned up in this frame of play; below
/// zero, down. On a screen the wheel is left to that screen.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
struct WheelSteps(i32);

/// Counts the steps of the wheel. What a touchpad scrolled that does not yet
/// make a whole step waits for the rest, but what was scrolled on a screen is
/// not saved up for after it.
fn count_wheel_steps(
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut wheel: MessageReader<MouseWheel>,
    mut steps: ResMut<WheelSteps>,
    mut left: Local<f32>,
) {
    let turned = wheel_turn(&mut wheel);
    let whole = if player_controls(app, pause, overlay) {
        let total = *left + turned;
        *left = total.fract();
        total.trunc()
    } else {
        *left = 0.0;
        0.0
    };
    // A cast keeps to the range of the number.
    steps.set_if_neq(WheelSteps(whole as i32));
}

/// The input of the keyboard, the mouse and every connected controller, read
/// as actions. A device the app does not have triggers nothing.
#[derive(SystemParam)]
pub struct Controls<'w, 's> {
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    wheel: Option<Res<'w, WheelSteps>>,
    controllers: Query<'w, 's, &'static Gamepad>,
    bindings: Option<Res<'w, Bindings>>,
    step: Option<Res<'w, Step>>,
    held_over: Option<Res<'w, HeldOver>>,
    taken: Option<Res<'w, ControllerTaken>>,
}

impl Controls<'_, '_> {
    /// What triggers each action.
    fn bindings(&self) -> &Bindings {
        self.bindings.as_deref().unwrap_or(&bindings::DEFAULTS)
    }

    /// Whether a key or button of `action` is held. A controller button held
    /// since before play went on does not count, and a turn of the mouse wheel
    /// holds for its frame.
    pub fn pressed(&self, action: Action) -> bool {
        self.on_keyboard_or_mouse(action, ButtonInput::pressed, ButtonInput::pressed)
            || !self.is_taken()
                && self.on_controller(action, |pad, button| {
                    pad.pressed(button) && !self.is_held_over(button)
                })
    }

    /// Whether the keyboard or the mouse has a key or button of `action` in the
    /// state asked for, or the wheel was turned for it.
    fn on_keyboard_or_mouse(
        &self,
        action: Action,
        key_is: fn(&ButtonInput<KeyCode>, KeyCode) -> bool,
        button_is: fn(&ButtonInput<MouseButton>, MouseButton) -> bool,
    ) -> bool {
        let bindings = self.bindings();
        (self.keys.as_deref())
            .is_some_and(|keys| bindings.keys(action).any(|key| key_is(keys, key)))
            || match bindings.trigger(action) {
                Some(Trigger::Mouse(button)) => {
                    (self.mouse.as_deref()).is_some_and(|mouse| button_is(mouse, button))
                }
                Some(Trigger::WheelUp | Trigger::WheelDown) => self.wheel_steps(action) > 0,
                Some(Trigger::Key(_)) | None => false,
            }
    }

    /// Whether a controller has the button of `action` in the state `is`.
    fn on_controller(
        &self,
        action: Action,
        is: impl Fn(&ButtonInput<GamepadButton>, GamepadButton) -> bool,
    ) -> bool {
        (self.bindings().button(action))
            .is_some_and(|button| self.controllers.iter().any(|pad| is(pad.digital(), button)))
    }

    /// How many steps the wheel was turned in this frame for `action`.
    fn wheel_steps(&self, action: Action) -> i32 {
        let up = self.wheel.as_ref().map_or(0, |wheel| wheel.0);
        match self.bindings().trigger(action) {
            Some(Trigger::WheelUp) => up.max(0),
            Some(Trigger::WheelDown) => up.saturating_neg().max(0),
            _ => 0,
        }
    }

    fn is_held_over(&self, button: GamepadButton) -> bool {
        (self.held_over.as_ref()).is_some_and(|over| over.0.contains(&button))
    }

    fn is_taken(&self) -> bool {
        self.taken.as_ref().is_some_and(|taken| taken.0)
    }

    /// Whether a key or button of `action` went down in this frame.
    pub fn just_pressed(&self, action: Action) -> bool {
        self.just_pressed_on_keyboard_or_mouse(action) || self.just_pressed_on_controller(action)
    }

    /// How often `action` was triggered in this frame: once for a press, and once
    /// for each step of the wheel.
    pub fn times_pressed(&self, action: Action) -> i32 {
        let pressed = i32::from(self.just_pressed(action));
        self.wheel_steps(action).max(pressed)
    }

    /// [`Controls::just_pressed`] for an action of play that also works while
    /// the screen `overlay` is open. There only its key does it: the mouse and
    /// the controller belong to the screen, and so does Shift, which clicks go
    /// with.
    pub fn just_pressed_behind(
        &self,
        action: Action,
        overlay: Option<&State<InGameOverlay>>,
    ) -> bool {
        if !overlay_open(overlay) {
            return self.just_pressed(action);
        }
        const SHIFT: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
        let mut keys = self.bindings().keys(action);
        (self.keys.as_deref()).is_some_and(|pressed| {
            keys.any(|key| pressed.just_pressed(key) && !SHIFT.contains(&key))
        })
    }

    /// [`Controls::just_pressed`] for an action of play that also works in every
    /// menu and on every screen. There only a key that neither types nor does
    /// anything of the screen's own does it.
    pub fn just_pressed_in_menus(&self, action: Action) -> bool {
        use KeyCode as Key;
        const FREE: [KeyCode; 15] = [
            Key::F1,
            Key::F2,
            Key::F3,
            Key::F4,
            Key::F5,
            Key::F6,
            Key::F7,
            Key::F8,
            Key::F9,
            Key::F10,
            Key::F11,
            Key::F12,
            Key::PrintScreen,
            Key::ScrollLock,
            Key::Pause,
        ];
        let mut keys = self.bindings().keys(action);
        (self.keys.as_deref())
            .is_some_and(|pressed| keys.any(|key| pressed.just_pressed(key) && FREE.contains(&key)))
    }

    /// [`Controls::just_pressed`] for the keys and mouse buttons alone.
    pub fn just_pressed_on_keyboard_or_mouse(&self, action: Action) -> bool {
        self.on_keyboard_or_mouse(action, ButtonInput::just_pressed, ButtonInput::just_pressed)
    }

    /// [`Controls::just_pressed`] for the controller alone. A direction also
    /// counts at each step of the left stick and of a held direction. Nothing
    /// counts while the on-screen keyboard has the controller.
    pub fn just_pressed_on_controller(&self, action: Action) -> bool {
        !self.is_taken() && self.just_pressed_for_keyboard(action)
    }

    /// [`Controls::just_pressed_on_controller`] for the on-screen keyboard
    /// itself.
    pub(crate) fn just_pressed_for_keyboard(&self, action: Action) -> bool {
        self.step
            .as_ref()
            .is_some_and(|step| step.0 == Some(action))
            || self.on_controller(action, ButtonInput::just_pressed)
    }

    /// [`Controls::just_pressed_on_controller`] for an action of play on a
    /// screen, whose own actions, those of `moments`, come first: a button that
    /// does one of them does not do `action` too.
    pub fn just_pressed_beside(&self, action: Action, moments: Moments) -> bool {
        let bindings = self.bindings();
        (bindings.button(action)).is_some_and(|button| !bindings.has_button(button, moments))
            && self.just_pressed_on_controller(action)
    }

    /// Where Tab moves the selection in this frame: one on, one back with Shift
    /// held, or nowhere. The controller has no button for it.
    pub fn tab_step(&self) -> isize {
        let keys = self.keys.as_deref();
        if !any(keys, &[KeyCode::Tab], ButtonInput::just_pressed) {
            0
        } else if any(
            keys,
            &[KeyCode::ShiftLeft, KeyCode::ShiftRight],
            ButtonInput::pressed,
        ) {
            -1
        } else {
            1
        }
    }

    /// Where the left stick is pushed: x to the right and y ahead, zero while
    /// it is at rest.
    pub fn move_stick(&self) -> Vec2 {
        furthest(self.controllers.iter().map(Gamepad::left_stick))
    }

    /// Where the right stick is pushed: x to the right and y up, zero while
    /// it is at rest.
    pub fn look_stick(&self) -> Vec2 {
        furthest(self.controllers.iter().map(Gamepad::right_stick))
    }
}

/// Whether one of `buttons` is in the state `is` in `input`.
fn any<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    input: Option<&ButtonInput<T>>,
    buttons: &[T],
    is: impl Fn(&ButtonInput<T>, T) -> bool,
) -> bool {
    input.is_some_and(|input| buttons.iter().any(|&button| is(input, button)))
}

/// The stick pushed furthest, of the same stick on every controller, or zero
/// when all are at rest: a controller that lies untouched takes nothing from
/// the one in use.
fn furthest(sticks: impl Iterator<Item = Vec2>) -> Vec2 {
    sticks.map(off_rest).fold(Vec2::ZERO, |furthest, stick| {
        if stick.length_squared() > furthest.length_squared() {
            stick
        } else {
            furthest
        }
    })
}

/// The position of a stick, or zero while it is at rest: within
/// [`DEAD_ZONE`] of its centre in whatever direction, or not a number. The
/// tick moves the body by it, so it uses only operations that give the same
/// bits on every target.
fn off_rest(stick: Vec2) -> Vec2 {
    if stick.is_finite() && stick.length_squared() >= DEAD_ZONE * DEAD_ZONE {
        stick
    } else {
        Vec2::ZERO
    }
}

//! The player's actions and what triggers them: keys, mouse buttons and
//! controller buttons (`specification/CONTROLS.md`).
//!
//! The systems of play ask [`Controls`] whether an [`Action`] is held or was
//! just triggered, never a device, so the keyboard, the mouse and every
//! connected controller do the same thing through the same code, and work side
//! by side. What triggers each action is stated in one place,
//! [`Action::bindings`].
//!
//! A controller is known by the places of its buttons, which the engine names
//! alike on every platform: `South` is the bottom face button, `East` the
//! right one, `North` the top one; `LeftTrigger` is the left bumper and
//! `LeftTrigger2` the left trigger; `Start` is the menu button and `Select`
//! the view button.

use std::collections::HashSet;

use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

use crate::app_state::{AppState, InGameOverlay, PauseState, player_controls};

#[cfg(test)]
pub mod simulated;

/// How far a stick may be off its centre and still count as at rest, as a
/// part of its full way (`game-mechanics/CONTROLLER.md`).
pub const DEAD_ZONE: f32 = 0.15;

/// How far the left stick is pushed, as a part of its full way, when it moves
/// the selection of a screen one step. A technical choice: far enough that the
/// direction is clear.
const STEP_PUSH: f32 = 0.5;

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
    /// Open the in-game menu, or close the message area.
    PauseMenu,
    /// Open the message area.
    OpenMessages,
    /// Close the message area, besides [`Action::PauseMenu`].
    CloseMessages,
    /// Move the selection of a screen, or the value of the selected control.
    /// The left stick does it too, one step for each push.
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
}

/// What triggers an action: any one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bindings {
    pub keys: &'static [KeyCode],
    pub mouse: &'static [MouseButton],
    pub controller: &'static [GamepadButton],
}

impl Action {
    /// The keys and buttons a new player starts with
    /// (`specification/CONTROLS.md`, Default layout). Moving and looking have
    /// no controller button: they are on the two sticks.
    pub const fn bindings(self) -> Bindings {
        use GamepadButton as Pad;
        use KeyCode as Key;
        let (keys, mouse, controller): (
            &'static [KeyCode],
            &'static [MouseButton],
            &'static [GamepadButton],
        ) = match self {
            Self::Forward => (&[Key::KeyW], &[], &[]),
            Self::Back => (&[Key::KeyS], &[], &[]),
            Self::Left => (&[Key::KeyA], &[], &[]),
            Self::Right => (&[Key::KeyD], &[], &[]),
            Self::Jump => (&[Key::Space], &[], &[Pad::South]),
            Self::Duck => (&[Key::ControlLeft, Key::ControlRight], &[], &[Pad::East]),
            Self::KeepFooting => (&[Key::ShiftLeft, Key::ShiftRight], &[], &[Pad::DPadLeft]),
            Self::Run => (&[], &[], &[Pad::LeftThumb]),
            Self::Break => (&[], &[MouseButton::Left], &[Pad::RightTrigger2]),
            Self::Use => (&[], &[MouseButton::Right], &[Pad::LeftTrigger2]),
            Self::Inventory => (&[crate::inventory::INVENTORY_KEY], &[], &[Pad::North]),
            Self::Drop => (&[crate::inventory::drops::DROP_KEY], &[], &[Pad::DPadDown]),
            // The controller's way to drop a whole stack is an open question
            // of the spec.
            Self::WholeStack => (&[Key::ControlLeft, Key::ControlRight], &[], &[]),
            Self::PreviousSlot => (&[], &[], &[Pad::LeftTrigger]),
            Self::NextSlot => (&[], &[], &[Pad::RightTrigger]),
            Self::PauseMenu => (&[Key::Escape], &[], &[Pad::Start]),
            Self::OpenMessages => (&crate::messages::MESSAGES_KEYS, &[], &[Pad::Select]),
            Self::CloseMessages => (&[], &[], &[Pad::Select, Pad::East]),
            Self::MenuUp => (&[Key::ArrowUp], &[], &[Pad::DPadUp]),
            Self::MenuDown => (&[Key::ArrowDown], &[], &[Pad::DPadDown]),
            Self::MenuLeft => (&[Key::ArrowLeft], &[], &[Pad::DPadLeft]),
            Self::MenuRight => (&[Key::ArrowRight], &[], &[Pad::DPadRight]),
            Self::Confirm => (&crate::menu::navigation::CONFIRM_KEYS, &[], &[Pad::South]),
            Self::ConfirmWithoutSpace => (&[Key::Enter, Key::NumpadEnter], &[], &[Pad::South]),
            Self::Cancel => (&[crate::menu::submenu::BACK_KEY], &[], &[Pad::East]),
            Self::TakeStack => (&[], &[MouseButton::Left], &[Pad::South]),
            Self::TakeHalf => (&[], &[MouseButton::Right], &[Pad::West]),
            Self::MoveStack => (&[], &[], &[Pad::North]),
            Self::ToggleKeyboard => (&[], &[], &[Pad::West]),
        };
        Bindings {
            keys,
            mouse,
            controller,
        }
    }
}

/// Reads from the controllers what a single look at them does not tell: the
/// steps of the stick, the device in use and the buttons held over from a
/// screen.
pub struct ControllerPlugin;

impl Plugin for ControllerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StickStep>()
            .init_resource::<InputInUse>()
            .init_resource::<HeldOver>()
            .init_resource::<ControllerTaken>()
            .add_systems(
                PreUpdate,
                (step_with_stick, note_input_in_use, note_held_over)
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

/// The step that the left stick makes in this frame: one of the four
/// `Menu` directions of [`Action`].
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
struct StickStep(Option<Action>);

/// Pushing the left stick is one step in the direction it is pushed; the next
/// step needs the stick back at rest first.
fn step_with_stick(
    controllers: Query<&Gamepad>,
    mut step: ResMut<StickStep>,
    mut pushed: Local<bool>,
) {
    let stick = furthest(controllers.iter().map(Gamepad::left_stick));
    let far = stick.abs().max_element() >= STEP_PUSH;
    let next = (far && !*pushed).then(|| {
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
    });
    *pushed = far || *pushed && stick != Vec2::ZERO;
    step.set_if_neq(StickStep(next));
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
    step: Res<StickStep>,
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

/// The input of the keyboard, the mouse and every connected controller, read
/// as actions. A device the app does not have triggers nothing.
#[derive(SystemParam)]
pub struct Controls<'w, 's> {
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    controllers: Query<'w, 's, &'static Gamepad>,
    step: Option<Res<'w, StickStep>>,
    held_over: Option<Res<'w, HeldOver>>,
    taken: Option<Res<'w, ControllerTaken>>,
}

impl Controls<'_, '_> {
    /// Whether a key or button of `action` is held. A controller button held
    /// since before play went on does not count.
    pub fn pressed(&self, action: Action) -> bool {
        let Bindings {
            keys,
            mouse,
            controller,
        } = action.bindings();
        any(self.keys.as_deref(), keys, ButtonInput::pressed)
            || any(self.mouse.as_deref(), mouse, ButtonInput::pressed)
            || !self.is_taken()
                && self.controllers.iter().any(|pad| {
                    any(Some(pad.digital()), controller, |pad, button| {
                        pad.pressed(button) && !self.is_held_over(button)
                    })
                })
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

    /// [`Controls::just_pressed`] for the keys and mouse buttons alone.
    pub fn just_pressed_on_keyboard_or_mouse(&self, action: Action) -> bool {
        let Bindings { keys, mouse, .. } = action.bindings();
        any(self.keys.as_deref(), keys, ButtonInput::just_pressed)
            || any(self.mouse.as_deref(), mouse, ButtonInput::just_pressed)
    }

    /// [`Controls::just_pressed`] for the controller alone, the steps of its
    /// left stick included. Nothing counts while the on-screen keyboard has the
    /// controller.
    pub fn just_pressed_on_controller(&self, action: Action) -> bool {
        !self.is_taken() && self.just_pressed_for_keyboard(action)
    }

    /// [`Controls::just_pressed_on_controller`] for the on-screen keyboard
    /// itself.
    pub(crate) fn just_pressed_for_keyboard(&self, action: Action) -> bool {
        let buttons = action.bindings().controller;
        self.step
            .as_ref()
            .is_some_and(|step| step.0 == Some(action))
            || self
                .controllers
                .iter()
                .any(|pad| any(Some(pad.digital()), buttons, ButtonInput::just_pressed))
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

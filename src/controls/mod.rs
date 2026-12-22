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

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

#[cfg(test)]
pub mod simulated;

/// How far a stick may be off its centre and still count as at rest, as a
/// part of its full way (`game-mechanics/CONTROLLER.md`).
pub const DEAD_ZONE: f32 = 0.15;

/// Something the player does in play with a key or a button.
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
        };
        Bindings {
            keys,
            mouse,
            controller,
        }
    }
}

/// The input of the keyboard, the mouse and every connected controller, read
/// as actions. A device the app does not have triggers nothing.
#[derive(SystemParam)]
pub struct Controls<'w, 's> {
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    controllers: Query<'w, 's, &'static Gamepad>,
}

impl Controls<'_, '_> {
    /// Whether a key or button of `action` is held.
    pub fn pressed(&self, action: Action) -> bool {
        let Bindings {
            keys,
            mouse,
            controller,
        } = action.bindings();
        any(self.keys.as_deref(), keys, ButtonInput::pressed)
            || any(self.mouse.as_deref(), mouse, ButtonInput::pressed)
            || self
                .controllers
                .iter()
                .any(|pad| any(Some(pad.digital()), controller, ButtonInput::pressed))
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

    /// [`Controls::just_pressed`] for the controller buttons alone.
    pub fn just_pressed_on_controller(&self, action: Action) -> bool {
        let buttons = action.bindings().controller;
        self.controllers
            .iter()
            .any(|pad| any(Some(pad.digital()), buttons, ButtonInput::just_pressed))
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

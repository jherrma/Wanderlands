//! The names and the pictures of keys, mouse buttons and controller buttons as
//! the interface shows them. A controller button is named by its place on the
//! controller (`specification/CONTROLS.md`, Controller).

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;

use super::bindings::{Bindings, Trigger};

/// Every key the player can choose, and its name. Escape is none of them. A key with a twin has one name.
pub(super) const KEYS: &[(KeyCode, &str)] = &[
    (KeyCode::KeyA, "A"),
    (KeyCode::KeyB, "B"),
    (KeyCode::KeyC, "C"),
    (KeyCode::KeyD, "D"),
    (KeyCode::KeyE, "E"),
    (KeyCode::KeyF, "F"),
    (KeyCode::KeyG, "G"),
    (KeyCode::KeyH, "H"),
    (KeyCode::KeyI, "I"),
    (KeyCode::KeyJ, "J"),
    (KeyCode::KeyK, "K"),
    (KeyCode::KeyL, "L"),
    (KeyCode::KeyM, "M"),
    (KeyCode::KeyN, "N"),
    (KeyCode::KeyO, "O"),
    (KeyCode::KeyP, "P"),
    (KeyCode::KeyQ, "Q"),
    (KeyCode::KeyR, "R"),
    (KeyCode::KeyS, "S"),
    (KeyCode::KeyT, "T"),
    (KeyCode::KeyU, "U"),
    (KeyCode::KeyV, "V"),
    (KeyCode::KeyW, "W"),
    (KeyCode::KeyX, "X"),
    (KeyCode::KeyY, "Y"),
    (KeyCode::KeyZ, "Z"),
    (KeyCode::Digit0, "0"),
    (KeyCode::Digit1, "1"),
    (KeyCode::Digit2, "2"),
    (KeyCode::Digit3, "3"),
    (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"),
    (KeyCode::Digit6, "6"),
    (KeyCode::Digit7, "7"),
    (KeyCode::Digit8, "8"),
    (KeyCode::Digit9, "9"),
    (KeyCode::Space, "Space"),
    (KeyCode::Enter, "Enter"),
    (KeyCode::ShiftLeft, "Shift"),
    (KeyCode::ControlLeft, "Control"),
    (KeyCode::AltLeft, "Alt"),
    (KeyCode::SuperLeft, "System key"),
    (KeyCode::Tab, "Tab"),
    (KeyCode::Backspace, "Backspace"),
    (KeyCode::CapsLock, "Caps lock"),
    (KeyCode::ContextMenu, "Context menu"),
    (KeyCode::ArrowUp, "Arrow up"),
    (KeyCode::ArrowDown, "Arrow down"),
    (KeyCode::ArrowLeft, "Arrow left"),
    (KeyCode::ArrowRight, "Arrow right"),
    (KeyCode::Insert, "Insert"),
    (KeyCode::Delete, "Delete"),
    (KeyCode::Home, "Home"),
    (KeyCode::End, "End"),
    (KeyCode::PageUp, "Page up"),
    (KeyCode::PageDown, "Page down"),
    (KeyCode::PrintScreen, "Print screen"),
    (KeyCode::ScrollLock, "Scroll lock"),
    (KeyCode::Pause, "Pause"),
    (KeyCode::Backquote, "`"),
    (KeyCode::Minus, "-"),
    (KeyCode::Equal, "="),
    (KeyCode::BracketLeft, "["),
    (KeyCode::BracketRight, "]"),
    (KeyCode::Backslash, "\\"),
    (KeyCode::IntlBackslash, "<"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Quote, "'"),
    (KeyCode::Comma, ","),
    (KeyCode::Period, "."),
    (KeyCode::Slash, "/"),
    (KeyCode::NumLock, "Num lock"),
    (KeyCode::Numpad0, "Keypad 0"),
    (KeyCode::Numpad1, "Keypad 1"),
    (KeyCode::Numpad2, "Keypad 2"),
    (KeyCode::Numpad3, "Keypad 3"),
    (KeyCode::Numpad4, "Keypad 4"),
    (KeyCode::Numpad5, "Keypad 5"),
    (KeyCode::Numpad6, "Keypad 6"),
    (KeyCode::Numpad7, "Keypad 7"),
    (KeyCode::Numpad8, "Keypad 8"),
    (KeyCode::Numpad9, "Keypad 9"),
    (KeyCode::NumpadAdd, "Keypad +"),
    (KeyCode::NumpadSubtract, "Keypad -"),
    (KeyCode::NumpadMultiply, "Keypad *"),
    (KeyCode::NumpadDivide, "Keypad /"),
    (KeyCode::NumpadDecimal, "Keypad ."),
    (KeyCode::NumpadComma, "Keypad ,"),
    (KeyCode::NumpadEqual, "Keypad ="),
    (KeyCode::F1, "F1"),
    (KeyCode::F2, "F2"),
    (KeyCode::F3, "F3"),
    (KeyCode::F4, "F4"),
    (KeyCode::F5, "F5"),
    (KeyCode::F6, "F6"),
    (KeyCode::F7, "F7"),
    (KeyCode::F8, "F8"),
    (KeyCode::F9, "F9"),
    (KeyCode::F10, "F10"),
    (KeyCode::F11, "F11"),
    (KeyCode::F12, "F12"),
];

/// Every controller button the player can choose, its name and its picture.
pub(super) const BUTTONS: &[(GamepadButton, &str, &str)] = &[
    (
        GamepadButton::South,
        "Bottom face button",
        "wanderlands:ui/control_face_bottom",
    ),
    (
        GamepadButton::East,
        "Right face button",
        "wanderlands:ui/control_face_right",
    ),
    (
        GamepadButton::West,
        "Left face button",
        "wanderlands:ui/control_face_left",
    ),
    (
        GamepadButton::North,
        "Top face button",
        "wanderlands:ui/control_face_top",
    ),
    (
        GamepadButton::DPadUp,
        "D-pad up",
        "wanderlands:ui/control_d_pad_up",
    ),
    (
        GamepadButton::DPadDown,
        "D-pad down",
        "wanderlands:ui/control_d_pad_down",
    ),
    (
        GamepadButton::DPadLeft,
        "D-pad left",
        "wanderlands:ui/control_d_pad_left",
    ),
    (
        GamepadButton::DPadRight,
        "D-pad right",
        "wanderlands:ui/control_d_pad_right",
    ),
    (
        GamepadButton::LeftTrigger,
        "Left bumper",
        "wanderlands:ui/control_bumper_left",
    ),
    (
        GamepadButton::RightTrigger,
        "Right bumper",
        "wanderlands:ui/control_bumper_right",
    ),
    (
        GamepadButton::LeftTrigger2,
        "Left trigger",
        "wanderlands:ui/control_trigger_left",
    ),
    (
        GamepadButton::RightTrigger2,
        "Right trigger",
        "wanderlands:ui/control_trigger_right",
    ),
    (GamepadButton::LeftThumb, "Press left stick in", STICK_IN),
    (GamepadButton::RightThumb, "Press right stick in", STICK_IN),
    (
        GamepadButton::Start,
        "Menu button",
        "wanderlands:ui/control_menu",
    ),
    (
        GamepadButton::Select,
        "View button",
        "wanderlands:ui/control_view",
    ),
];

const STICK_IN: &str = "wanderlands:ui/control_stick_pressed";

/// The logical names of the other pictures.
pub const KEY_PICTURE: &str = "wanderlands:ui/control_key";
pub const MOUSE_PICTURE: &str = "wanderlands:ui/control_mouse";
pub const LEFT_MOUSE_PICTURE: &str = "wanderlands:ui/control_mouse_left";
pub const RIGHT_MOUSE_PICTURE: &str = "wanderlands:ui/control_mouse_right";
pub const STICK_PICTURE: &str = "wanderlands:ui/control_stick";
pub const LOCK_PICTURE: &str = "wanderlands:ui/control_lock";
const WHEEL_PICTURE: &str = "wanderlands:ui/control_mouse_wheel";

/// The names of the two main mouse buttons.
pub const LEFT_MOUSE_NAME: &str = "Left mouse button";
pub const RIGHT_MOUSE_NAME: &str = "Right mouse button";

/// The name of `trigger` and the logical name of its picture. A key is named by
/// what the player's keyboard prints on it, where `bindings` knows that.
pub fn trigger_name(trigger: Trigger, bindings: &Bindings) -> (String, &'static str) {
    match trigger {
        Trigger::Key(key) => {
            let name = (KEYS.iter().find(|(own, _)| *own == key)).map_or("", |(_, name)| *name);
            let printed = bindings.printed(key).map(|it| it.to_uppercase().collect());
            (printed.unwrap_or_else(|| name.to_owned()), KEY_PICTURE)
        }
        Trigger::Mouse(button) => {
            let (name, picture) = match button {
                MouseButton::Left => (LEFT_MOUSE_NAME, LEFT_MOUSE_PICTURE),
                MouseButton::Right => (RIGHT_MOUSE_NAME, RIGHT_MOUSE_PICTURE),
                MouseButton::Middle => ("Middle mouse button", WHEEL_PICTURE),
                MouseButton::Back => ("Mouse back", MOUSE_PICTURE),
                MouseButton::Forward => ("Mouse forward", MOUSE_PICTURE),
                MouseButton::Other(_) => ("Mouse button", MOUSE_PICTURE),
            };
            (name.to_owned(), picture)
        }
        Trigger::WheelUp => ("Wheel up".to_owned(), WHEEL_PICTURE),
        Trigger::WheelDown => ("Wheel down".to_owned(), WHEEL_PICTURE),
    }
}

/// The name of a controller button and the logical name of its picture.
pub fn button_name(button: GamepadButton) -> (&'static str, &'static str) {
    (BUTTONS.iter().find(|(own, ..)| *own == button))
        .map_or(("", MOUSE_PICTURE), |(_, name, picture)| (*name, *picture))
}

/// The letter or sign that a key press shows the key to have, if it types a
/// single one. The keys of the keypad keep their own names, which tell them from
/// the others.
pub fn printed_on(press: &KeyboardInput) -> Option<char> {
    let Key::Character(text) = &press.logical_key else {
        return None;
    };
    if format!("{:?}", press.key_code).starts_with("Numpad") {
        return None;
    }
    let mut letters = text.chars();
    letters.next().filter(|letter| {
        letters.next().is_none() && !letter.is_control() && !letter.is_whitespace()
    })
}

//! A simulated controller for tests: it sends the raw messages a connected
//! controller sends, so the engine's own handling of them runs too.

use bevy::input::InputPlugin;
use bevy::input::gamepad::{
    GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
    RawGamepadButtonChangedEvent, RawGamepadEvent,
};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::{ButtonState, keyboard::KeyboardInput};
use bevy::prelude::*;

/// Connects a controller to `app`, whose input then comes from messages, as in
/// the game.
pub fn connect(app: &mut App) -> Entity {
    if !app.is_plugin_added::<InputPlugin>() {
        app.add_plugins(InputPlugin);
    }
    if !app.is_plugin_added::<super::ControllerPlugin>() {
        app.add_plugins(super::ControllerPlugin);
    }
    let pad = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(GamepadConnectionEvent {
        gamepad: pad,
        connection: GamepadConnection::Connected {
            name: "simulated".to_owned(),
            vendor_id: None,
            product_id: None,
        },
    });
    app.update();
    pad
}

/// Pushes the left stick (`left`) or the right one to `to`. The next update
/// sees it.
pub fn push_stick(app: &mut App, pad: Entity, left: bool, to: Vec2) {
    let axes = if left {
        [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY]
    } else {
        [GamepadAxis::RightStickX, GamepadAxis::RightStickY]
    };
    for (axis, value) in axes.into_iter().zip(to.to_array()) {
        app.world_mut()
            .write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
                pad, axis, value,
            )));
    }
}

/// Presses `button` and keeps it held, or lets go of it. The next update sees
/// it.
pub fn set_button(app: &mut App, pad: Entity, button: GamepadButton, held: bool) {
    let value = if held { 1.0 } else { 0.0 };
    app.world_mut()
        .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
            pad, button, value,
        )));
}

/// Presses `button` for one update, then lets go of it for one.
pub fn tap(app: &mut App, pad: Entity, button: GamepadButton) {
    set_button(app, pad, button, true);
    app.update();
    set_button(app, pad, button, false);
    app.update();
}

/// Presses or lets go of a mouse button, as the window reports it.
pub fn set_mouse_button(app: &mut App, button: MouseButton, held: bool) {
    app.world_mut().write_message(MouseButtonInput {
        button,
        state: state(held),
        window: Entity::PLACEHOLDER,
    });
}

/// Presses or lets go of a key, as the window reports it.
pub fn set_key(app: &mut App, key_code: KeyCode, held: bool) {
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key: bevy::input::keyboard::Key::Unidentified(
            bevy::input::keyboard::NativeKey::Unidentified,
        ),
        state: state(held),
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

fn state(held: bool) -> ButtonState {
    if held {
        ButtonState::Pressed
    } else {
        ButtonState::Released
    }
}

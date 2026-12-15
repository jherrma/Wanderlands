//! Holding and releasing the mouse pointer.

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::app_state::{AppState, PauseState, playing};

/// Hides the mouse pointer and holds it in the window while the player plays.
pub(crate) fn hold_cursor(mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut cursor in &mut cursors {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

/// Holds the pointer again when an in-game overlay that freed it closes
/// during play; leaving for the in-game menu or the main menu leaves it
/// free.
pub(crate) fn hold_cursor_in_play(
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    cursors: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if playing(app, pause) {
        hold_cursor(cursors);
    }
}

/// Asks for the hold again when the player clicks. A browser ends the hold
/// itself (Escape, switching tabs) while the options still say it is wanted,
/// so nothing would ask again; marking the options changed makes the window
/// apply them once more, and the click gives the browser the user activation
/// it needs to allow it.
pub(super) fn hold_cursor_again(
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
pub(crate) fn release_cursor(mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut cursor in &mut cursors {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

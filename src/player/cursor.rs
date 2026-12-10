//! Holding and releasing the mouse pointer.

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

/// Hides the mouse pointer and holds it in the window while the player plays.
pub(super) fn hold_cursor(mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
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
pub(super) fn release_cursor(mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut cursor in &mut cursors {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

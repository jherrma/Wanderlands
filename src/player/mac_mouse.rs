//! The mouse's own movement on macOS (issue #307). The window reports how far
//! the pointer moved after the system's pointer acceleration, so a fast hand
//! movement would turn the view further than the same movement made slowly,
//! and further than on Windows and Linux, which report the mouse's own counts.
//! The system's game-controller mouse reports those counts. Before macOS 14
//! its movement is not used: it was unreliable on laptops, so there the
//! window's movement stays.
//!
//! This is the only module that may use unsafe code: every call into the
//! system's game-controller framework is unsafe in Rust, because the compiler
//! cannot check it. Each call says why it is sound.

#![allow(unsafe_code)]

use std::ffi::c_float;
use std::ptr::NonNull;
use std::sync::{Mutex, PoisonError};

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use block2::RcBlock;
use objc2_game_controller::{GCMouse, GCMouseInput};

use super::view::{MouseCounts, look_around};

/// The counts the mice reported since the last frame, y down like the
/// window's movement. The system calls the mice's handlers on its main queue;
/// the lock keeps the sum whole whichever thread reads it.
static COUNTED: Mutex<Vec2> = Mutex::new(Vec2::ZERO);

/// Reads the mouse's own movement each frame into [`MouseCounts`].
pub(super) struct MacMousePlugin;

impl Plugin for MacMousePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, read_mouse_counts.before(look_around));
    }
}

/// Listens to every connected mouse and hands the counts summed since the
/// last frame to [`MouseCounts`]. With no mouse connected, or before macOS 14,
/// it leaves [`MouseCounts`] empty and the window's movement is used. Runs on
/// the main thread (`NonSendMarker`), where the framework is called.
fn read_mouse_counts(_main_thread: NonSendMarker, mut counts: ResMut<MouseCounts>) {
    if !objc2::available!(macos = 14.0) {
        return;
    }
    let listening = listen_to_mice();
    let counted = std::mem::take(&mut *COUNTED.lock().unwrap_or_else(PoisonError::into_inner));
    counts.set_if_neq(MouseCounts(listening.then_some(counted)));
}

/// Gives every connected mouse that has none yet a handler that adds its
/// counts to [`COUNTED`]. Returns whether any mouse is connected.
fn listen_to_mice() -> bool {
    // SAFETY: a class property without arguments, read on the main thread
    // (the caller holds `NonSendMarker`); it returns a retained array.
    let mice = unsafe { GCMouse::mice() };
    let mut any = false;
    for mouse in &mice {
        // SAFETY: a property of a mouse the array keeps alive; it returns a
        // retained input or none.
        let Some(input) = (unsafe { mouse.mouseInput() }) else {
            continue;
        };
        any = true;
        // SAFETY: reads the handler pointer only; it is not called here.
        if !unsafe { input.mouseMovedHandler() }.is_null() {
            continue;
        }
        let handler: RcBlock<dyn Fn(NonNull<GCMouseInput>, c_float, c_float)> =
            RcBlock::new(|_: NonNull<GCMouseInput>, x: c_float, y: c_float| {
                // The framework counts y up; the window counts it down.
                *COUNTED.lock().unwrap_or_else(PoisonError::into_inner) += Vec2::new(x, -y);
            });
        // SAFETY: the pointer is a valid block for the length of the call, and
        // the setter copies the block, so dropping ours afterwards is fine. The
        // block only touches `COUNTED`, which is safe from any thread.
        unsafe { input.setMouseMovedHandler(RcBlock::as_ptr(&handler)) };
    }
    any
}

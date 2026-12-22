//! Using and placing while the button is held: the press acts at once, and
//! holding the button on, the right mouse button or the left trigger alike,
//! acts again and again (`specification/CONTROLS.md`, Controller).

use bevy::prelude::*;

use crate::controls::{Action, Controls};

/// The ticks between two uses while the button is held
/// (`game-mechanics/CONTROLLER.md`).
pub const REPEAT_TICKS: u32 = 4;

/// The use of this frame, and how long the button has been held since the
/// press that began it.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Using {
    /// The button was pressed during play and is still held. A button held
    /// while a screen closes is not: it needs a new press, so a workbench does
    /// not open again at once.
    held: bool,
    /// Whether to use or place in this frame.
    now: bool,
    /// Whether the use of this frame comes from holding on.
    repeated: bool,
    /// Ticks since the last use.
    ticks: u32,
    /// Whether the held button has used a block or planted.
    used_block: bool,
}

impl Using {
    /// Whether to use or place in this frame.
    pub fn now(&self) -> bool {
        self.now
    }

    /// Whether the use of this frame comes from holding the button on, not
    /// from a press.
    pub fn repeated(&self) -> bool {
        self.now && self.repeated
    }

    /// Notes that this use used the pointed block or planted: until the button
    /// is let go, it does not eat the food in hand.
    pub fn note_used_block(&mut self) {
        self.used_block = true;
    }

    /// Whether the button may still eat the food in hand.
    pub fn may_eat(&self) -> bool {
        !self.used_block
    }
}

/// Decides whether the player uses or places in this frame.
pub(super) fn note_use(controls: Controls, mut using: ResMut<Using>) {
    let next = if controls.just_pressed(Action::Use) {
        Using {
            held: controls.pressed(Action::Use),
            now: true,
            ..Using::default()
        }
    } else if !using.held || !controls.pressed(Action::Use) {
        Using::default()
    } else {
        let now = using.ticks >= REPEAT_TICKS;
        Using {
            now,
            repeated: now,
            // One use at most in a frame; a frame of many ticks keeps the
            // rest of its time.
            ticks: using.ticks % REPEAT_TICKS,
            ..*using
        }
    };
    using.set_if_neq(next);
}

/// Counts the ticks the button is held.
pub(super) fn count_use_ticks(mut using: ResMut<Using>) {
    if using.held {
        using.ticks = using.ticks.saturating_add(1);
    }
}

/// Outside play and on a screen nothing is used, and the hold ends.
pub(super) fn end_use(mut using: ResMut<Using>) {
    using.set_if_neq(Using::default());
}

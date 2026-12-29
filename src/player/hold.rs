//! A button that acts at once when pressed and again and again while it is
//! held (`specification/CONTROLS.md`, Controller).

use super::input::PlayerInput;
use crate::controls::Action;

/// Whether a button acts in this frame, and how long it has been held since
/// it last acted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Hold {
    /// The button was pressed during play and is still held. A button held
    /// while a screen closes is not: it needs a new press, so a workbench does
    /// not open again at once.
    held: bool,
    /// Whether the button acts in this frame.
    now: bool,
    /// Whether it acts in this frame from holding on, not from a press.
    repeated: bool,
    /// Ticks since it last acted.
    ticks: u32,
}

impl Hold {
    /// The hold in the next frame, for a button that acts every `every` ticks
    /// while it is held.
    pub(super) fn next(self, input: &PlayerInput, action: Action, every: u32) -> Self {
        if input.just_pressed(action) {
            Self {
                held: input.pressed(action),
                now: true,
                ..Self::default()
            }
        } else if !self.held || !input.pressed(action) {
            Self::default()
        } else {
            let now = self.ticks >= every;
            Self {
                held: true,
                now,
                repeated: now,
                // It acts once at most in a frame; a frame of many ticks keeps
                // the rest of its time.
                ticks: self.ticks % every,
            }
        }
    }

    /// The button goes down in this frame.
    pub(super) fn pressed() -> Self {
        Self {
            held: true,
            now: true,
            ..Self::default()
        }
    }

    /// The button acts again from holding on, if it still may.
    pub(super) fn again(self) -> Self {
        Self {
            now: self.held,
            repeated: self.held,
            ..self
        }
    }

    /// The button does not act any more until it does again.
    pub(super) fn rests(self) -> Self {
        Self {
            now: false,
            repeated: false,
            ..self
        }
    }

    /// Counts a tick the button is held.
    pub(super) fn count_tick(&mut self) {
        if self.held {
            self.ticks = self.ticks.saturating_add(1);
        }
    }

    /// Lets the button act no more until it is pressed again.
    pub(super) fn end(&mut self) {
        self.held = false;
    }

    pub(super) fn now(self) -> bool {
        self.now
    }

    pub(super) fn repeated(self) -> bool {
        self.repeated
    }
}

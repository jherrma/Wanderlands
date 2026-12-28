//! Using and placing while the button is held: the press acts at once, and
//! holding the button on, the right mouse button or the left trigger alike,
//! acts again and again (`specification/CONTROLS.md`, Controller). A usable
//! block, such as a door, and a bucket react to the press alone.

use bevy::prelude::*;

use super::SentMoves;
use super::hold::Hold;
use super::input::PlayerInput;
use super::screens::OpenScreen;
use crate::controls::Action;

/// The ticks between two uses while the button is held
/// (`game-mechanics/CONTROLLER.md`).
pub const REPEAT_TICKS: u32 = 4;

/// The use of a player in this frame, and how long the button has been held since the
/// press that began it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Using {
    hold: Hold,
    /// Whether the held button has pointed at a usable block, planted, or
    /// used bonemeal on a crop or a sapling.
    used_block: bool,
}

impl Using {
    /// Whether to use or place in this frame.
    pub fn now(&self) -> bool {
        self.hold.now()
    }

    /// Whether the use of this frame comes from holding the button on, not
    /// from a press.
    pub fn repeated(&self) -> bool {
        self.hold.repeated()
    }

    /// Notes that this use used the pointed block, planted, or used bonemeal on
    /// a crop or a sapling: until the button is let go, it does not eat the food
    /// in hand.
    pub fn note_used_block(&mut self) {
        self.used_block = true;
    }

    /// Whether this use, pointed at a usable block or with a bucket in hand,
    /// uses it: only a press
    /// does, and that press then does nothing more, so holding on places
    /// nothing through a door it opened. A button held from before leaves the
    /// block alone, such as a door it has just placed.
    pub fn uses_usable_block(&mut self) -> bool {
        self.note_used_block();
        if self.repeated() {
            return false;
        }
        self.hold.end();
        true
    }

    /// A player whose game is on another computer uses once: they press the button,
    /// or hold it on, as that game counts its time.
    pub(crate) fn once(&mut self, holds_on: bool) {
        if holds_on {
            self.hold = self.hold.again();
        } else {
            *self = Self {
                hold: Hold::pressed(),
                used_block: false,
            };
        }
    }

    /// That use is over.
    pub(crate) fn rest(&mut self) {
        self.hold = self.hold.rests();
    }

    /// Whether the button may still eat the food in hand.
    pub fn may_eat(&self) -> bool {
        !self.used_block
    }
}

/// Decides whether each player uses or places in this frame. While a player has a screen
/// or the in-game menu open they do not, and the hold ends. A player whose game is on
/// another computer uses when that game says so ([`Using::once`]).
pub(crate) fn note_use(
    mut players: Query<(&PlayerInput, &OpenScreen, &mut Using), Without<SentMoves>>,
) {
    for (input, open, mut using) in &mut players {
        if !open.acts() {
            using.set_if_neq(Using::default());
            continue;
        }
        let hold = using.hold.next(input, Action::Use, REPEAT_TICKS);
        // What the button has used counts until it is let go or pressed again.
        let used_block =
            using.used_block && input.pressed(Action::Use) && !input.just_pressed(Action::Use);
        using.set_if_neq(Using { hold, used_block });
    }
}

/// Counts the ticks the button is held.
pub(super) fn count_use_ticks(mut players: Query<&mut Using>) {
    for mut using in &mut players {
        using.hold.count_tick();
    }
}

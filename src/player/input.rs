//! The input that moves the player: keys, controller buttons and the left stick.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::movement::MoveInput;
use crate::controls::Action;

/// The time window for pressing W twice quickly to run, in ticks
/// (`game-mechanics/CONTROLLER.md`).
pub const DOUBLE_PRESS_TICKS: u32 = 14;

/// The time window for pressing space, or the bottom face button, twice quickly
/// to start or stop flying in creative mode, in ticks (`game-mechanics/CONTROLLER.md`).
pub const FLY_DOUBLE_PRESS_TICKS: u32 = 7;

/// What one player does in this frame with what they play with: the actions they
/// hold, those they have just triggered and where they push the left stick. The
/// rules ask this and never a key or a button, so that they do the same for every
/// player of a world. [`super::local`] fills it for the player at this computer.
#[derive(Component, Debug, Clone, PartialEq, Default)]
pub struct PlayerInput {
    held: HashSet<Action>,
    /// How often each action was triggered in this frame.
    triggered: HashMap<Action, i32>,
    stick: Vec2,
}

impl PlayerInput {
    /// Notes that `action` is held in this frame.
    pub fn hold(&mut self, action: Action) {
        self.held.insert(action);
    }

    /// Notes that `action` is no longer held.
    pub fn release(&mut self, action: Action) {
        self.held.remove(&action);
    }

    /// Notes that `action` was triggered `times` times in this frame.
    pub fn trigger(&mut self, action: Action, times: i32) {
        self.triggered.insert(action, times);
    }

    /// Ends a frame: what was triggered in it is over, what is held goes on.
    pub fn end_frame(&mut self) {
        self.triggered.clear();
    }

    /// Notes that the left stick is pushed to `stick`.
    pub fn push(&mut self, stick: Vec2) {
        self.stick = stick;
    }

    /// Whether `action` is held.
    pub fn pressed(&self, action: Action) -> bool {
        self.held.contains(&action)
    }

    /// Whether `action` was triggered in this frame.
    pub fn just_pressed(&self, action: Action) -> bool {
        self.times_pressed(action) > 0
    }

    /// How often `action` was triggered in this frame: once for a press, and once
    /// for each step of the wheel.
    pub fn times_pressed(&self, action: Action) -> i32 {
        self.triggered.get(&action).copied().unwrap_or_default()
    }

    /// Where the left stick is pushed: x to the right and y ahead.
    pub fn move_stick(&self) -> Vec2 {
        self.stick
    }
}

/// The presses that start something between two ticks: of what is pressed twice
/// quickly, and of the button that starts running
/// (`specification/CONTROLS.md`, Movement).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyPresses {
    /// W: twice quickly starts running.
    pub forward: Presses,
    /// Jump: twice quickly starts or stops flying in creative mode.
    pub jump: Presses,
    /// Whether the button that starts running was pressed since the last tick.
    pub run: bool,
}

/// The presses of one key, counted as they come between ticks, and how many
/// ticks ago the last one was, to tell at each tick whether the key was
/// pressed twice quickly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Presses {
    /// Presses since the last tick.
    pending: u32,
    /// Ticks since the tick of the last press; `None` before the first.
    since_last: Option<u32>,
    /// Whether the key was held at the end of the last frame seen.
    held: bool,
}

impl Presses {
    /// Notes one frame of the keyboard: whether the key went down during it
    /// (`went_down`) and whether it is held at its end (`held`). A key that
    /// was already held does not count again, even if it is still reported
    /// as gone down; a key that went down and came up within the frame does.
    pub fn see_frame(&mut self, went_down: bool, held: bool) {
        if went_down && !self.held {
            self.press();
        }
        self.held = held;
    }

    /// Notes a press of the key.
    pub fn press(&mut self) {
        self.pending = self.pending.saturating_add(1);
    }

    /// Advances by one tick: whether a press since the last tick came within
    /// `window` ticks of the press before it.
    pub fn double_pressed(&mut self, window: u32) -> bool {
        let since_last = self.since_last.map(|ticks| ticks.saturating_add(1));
        let pending = std::mem::take(&mut self.pending);
        if pending == 0 {
            self.since_last = since_last;
            return false;
        }
        self.since_last = Some(0);
        pending >= 2 || since_last.is_some_and(|ticks| ticks <= window)
    }

    /// Forgets the last press, so that the next one is a first press again
    /// and does not make a pair with it.
    pub fn forget_last(&mut self) {
        self.since_last = None;
    }
}

/// The movement of the actions `held` says are held, and of the left stick
/// pushed to `stick` (`specification/CONTROLS.md`, Movement; Controller).
pub fn move_input(held: impl Fn(Action) -> bool, stick: Vec2) -> MoveInput {
    MoveInput {
        forward: held(Action::Forward),
        back: held(Action::Back),
        left: held(Action::Left),
        right: held(Action::Right),
        stick,
        keep_footing: held(Action::KeepFooting),
        jump: held(Action::Jump),
        duck: held(Action::Duck),
        start_running: held(Action::Run),
        too_hungry_to_run: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::bindings::Bindings;

    /// The movement of `keys` alone.
    fn keys_input(keys: &ButtonInput<KeyCode>) -> MoveInput {
        let bindings = Bindings::default();
        move_input(|action| keys.any_pressed(bindings.keys(action)), Vec2::ZERO)
    }

    const W: MoveInput = MoveInput {
        forward: true,
        back: false,
        left: false,
        right: false,
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };
    const S: MoveInput = MoveInput {
        forward: false,
        back: true,
        left: false,
        right: false,
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };
    const A: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: true,
        right: false,
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };
    const D: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: false,
        right: true,
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };

    #[test]
    fn the_keyboard_keys_w_a_s_and_d_are_forward_left_back_and_right() {
        for (key, expected) in [
            (KeyCode::KeyW, W),
            (KeyCode::KeyA, A),
            (KeyCode::KeyS, S),
            (KeyCode::KeyD, D),
        ] {
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(key);
            assert_eq!(keys_input(&keys), expected, "{key:?}");
        }
        assert_eq!(
            keys_input(&ButtonInput::default()),
            MoveInput::default(),
            "no key held"
        );
    }

    #[test]
    fn either_shift_key_keeps_the_footing() {
        for key in [KeyCode::ShiftLeft, KeyCode::ShiftRight] {
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(key);
            assert!(keys_input(&keys).keep_footing, "{key:?}");
        }
        assert!(
            !keys_input(&ButtonInput::default()).keep_footing,
            "no shift key held"
        );
    }

    #[test]
    fn either_control_key_ducks() {
        for key in [KeyCode::ControlLeft, KeyCode::ControlRight] {
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(key);
            assert!(keys_input(&keys).duck, "{key:?}");
        }
        assert!(
            !keys_input(&ButtonInput::default()).duck,
            "no control key held"
        );
    }

    /// Whether W pressed once, then again `ticks` ticks later, counts as
    /// pressed twice quickly at the tick of the second press.
    fn pressed_twice(ticks: u32) -> bool {
        let mut presses = Presses::default();
        presses.press();
        assert!(
            !presses.double_pressed(DOUBLE_PRESS_TICKS),
            "the first press alone"
        );
        for _ in 1..ticks {
            assert!(
                !presses.double_pressed(DOUBLE_PRESS_TICKS),
                "no press in between"
            );
        }
        presses.press();
        presses.double_pressed(DOUBLE_PRESS_TICKS)
    }

    #[test]
    fn w_pressed_once_is_not_pressed_twice() {
        let mut presses = Presses::default();
        presses.press();
        for tick in 0..100 {
            assert!(!presses.double_pressed(DOUBLE_PRESS_TICKS), "tick {tick}");
        }
    }

    #[test]
    fn w_pressed_again_within_14_ticks_is_pressed_twice_quickly() {
        // Window doubled from 7 to 14 ticks (0.7 s at 20 ticks per second).
        for ticks in 1..=14 {
            assert!(pressed_twice(ticks), "{ticks} ticks apart");
        }
    }

    #[test]
    fn w_pressed_again_after_more_than_14_ticks_is_not_pressed_twice_quickly() {
        for ticks in [15, 16, 20] {
            assert!(!pressed_twice(ticks), "{ticks} ticks apart");
        }
    }

    #[test]
    fn w_reported_as_gone_down_while_held_counts_once() {
        let mut presses = Presses::default();
        for _ in 0..3 {
            presses.see_frame(true, true);
        }
        assert!(
            !presses.double_pressed(DOUBLE_PRESS_TICKS),
            "one press, held"
        );
    }

    #[test]
    fn w_tapped_within_one_frame_counts_as_a_press() {
        let mut presses = Presses::default();
        presses.see_frame(true, false);
        presses.see_frame(true, false);
        assert!(
            presses.double_pressed(DOUBLE_PRESS_TICKS),
            "two taps, each within a frame"
        );
    }

    #[test]
    fn space_jumps() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Space);
        assert!(keys_input(&keys).jump, "space held");
        assert!(!keys_input(&ButtonInput::default()).jump, "no key held");
    }
}

//! The keyboard input of the player.

use bevy::prelude::*;

use super::movement::MoveInput;

/// The keys of `input` on the keyboard: W, A, S and D, either shift key, and
/// space (`specification/CONTROLS.md`, Movement).
pub fn move_input(keys: &ButtonInput<KeyCode>) -> MoveInput {
    MoveInput {
        forward: keys.pressed(KeyCode::KeyW),
        back: keys.pressed(KeyCode::KeyS),
        left: keys.pressed(KeyCode::KeyA),
        right: keys.pressed(KeyCode::KeyD),
        keep_footing: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        jump: keys.pressed(KeyCode::Space),
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const W: MoveInput = MoveInput {
        forward: true,
        back: false,
        left: false,
        right: false,
        keep_footing: false,
        jump: false,
    };
    const S: MoveInput = MoveInput {
        forward: false,
        back: true,
        left: false,
        right: false,
        keep_footing: false,
        jump: false,
    };
    const A: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: true,
        right: false,
        keep_footing: false,
        jump: false,
    };
    const D: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: false,
        right: true,
        keep_footing: false,
        jump: false,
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
            assert_eq!(move_input(&keys), expected, "{key:?}");
        }
        assert_eq!(
            move_input(&ButtonInput::default()),
            MoveInput::default(),
            "no key held"
        );
    }

    #[test]
    fn either_shift_key_keeps_the_footing() {
        for key in [KeyCode::ShiftLeft, KeyCode::ShiftRight] {
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(key);
            assert!(move_input(&keys).keep_footing, "{key:?}");
        }
        assert!(
            !move_input(&ButtonInput::default()).keep_footing,
            "no shift key held"
        );
    }

    #[test]
    fn space_jumps() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Space);
        assert!(move_input(&keys).jump, "space held");
        assert!(!move_input(&ButtonInput::default()).jump, "no key held");
    }
}

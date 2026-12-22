//! Keyboard navigation and button highlighting every menu screen shares:
//! the down arrow and Tab move the selection on, the up arrow and Shift+Tab
//! move it back, and on a screen whose left and right keys do nothing else
//! the right and left arrows move it too. Enter, the keypad's Enter and
//! Space press the selected button. The selected, hovered and pressed
//! buttons look alike on every screen ([`super::buttons`]), and a control
//! that is not a button shows the focus ring while it is selected.

use bevy::ecs::component::Mutable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::Activate;
use bevy::window::PrimaryWindow;

use super::buttons::ControlState;
use crate::theme::{Paint, Ring};

/// The keys that press the selected button.
pub(crate) const CONFIRM_KEYS: [KeyCode; 3] =
    [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space];

/// Whether a Shift key is held.
pub(super) fn shift_held(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
}

/// How many buttons the keys pressed this frame move the selection: one on,
/// one back, or none. `sides` is whether the right and left arrows move it;
/// a screen whose selected row uses them for its own value passes false.
pub(super) fn selection_step(keys: &ButtonInput<KeyCode>, sides: bool) -> isize {
    let tab = keys.just_pressed(KeyCode::Tab);
    let shift = shift_held(keys);
    let on = keys.just_pressed(KeyCode::ArrowDown)
        || (sides && keys.just_pressed(KeyCode::ArrowRight))
        || (tab && !shift);
    let back = keys.just_pressed(KeyCode::ArrowUp)
        || (sides && keys.just_pressed(KeyCode::ArrowLeft))
        || (tab && shift);
    isize::from(on) - isize::from(back)
}

/// The choice `step` places on from `current` in `choices`, wrapping round.
/// A current choice that is not among them counts as the first.
pub(super) fn stepped<T: Copy + PartialEq>(choices: &[T], current: T, step: isize) -> T {
    let count = choices.len() as isize;
    let here = choices
        .iter()
        .position(|choice| *choice == current)
        .unwrap_or(0) as isize;
    let next = (here + step).rem_euclid(count.max(1)) as usize;
    choices.get(next).copied().unwrap_or(current)
}

/// Presses the button that does `selected`, as a click does, when a
/// confirm key was pressed this frame.
pub(super) fn press_selected_on_confirm<A: Component + PartialEq>(
    commands: &mut Commands,
    keys: &ButtonInput<KeyCode>,
    buttons: &Query<(Entity, &A)>,
    selected: &A,
) {
    if keys.any_just_pressed(CONFIRM_KEYS) {
        press_selected(commands, buttons, selected);
    }
}

/// Presses the button that does `selected`, as a click does.
pub(super) fn press_selected<A: Component + PartialEq>(
    commands: &mut Commands,
    buttons: &Query<(Entity, &A)>,
    selected: &A,
) {
    if let Some((entity, _)) = buttons.iter().find(|(_, action)| *action == selected) {
        commands.trigger(Activate { entity });
    }
}

/// The selected button of a menu screen, kept as a resource.
pub(super) trait MenuSelection: Resource<Mutability = Mutable> {
    /// What a button of the screen does.
    type Action: Component + Copy + PartialEq;

    /// The selected button.
    fn selected(&self) -> Self::Action;

    /// Selects the button that does `action`.
    fn select(&mut self, action: Self::Action);

    /// Whether the button that does `action` belongs to the group the player
    /// is choosing from; a button behind a dialog does not.
    fn is_open(&self, _action: &Self::Action) -> bool {
        true
    }

    /// Whether the control of `action` has the focus. A switch whose choices
    /// the selection moves through has it while any of them is selected.
    fn focuses(&self, action: &Self::Action) -> bool {
        self.selected() == *action
    }
}

/// Pointing at a button of the open group selects it, so the mouse and the
/// keyboard always agree on the selected button.
pub(super) fn select_hovered<S: MenuSelection>(
    buttons: Query<(&S::Action, &Hovered), Changed<Hovered>>,
    mut selection: ResMut<S>,
) {
    for (action, hovered) in &buttons {
        if hovered.get() && selection.is_open(action) && selection.selected() != *action {
            selection.select(*action);
        }
    }
}

/// Whether the pointer moved since the last look. On a screen that scrolls, a
/// row that comes to lie under a resting pointer is not one the player points
/// at, so it does not take the selection from the keys.
pub(super) fn pointer_moved(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut last: Local<Option<Vec2>>,
) -> bool {
    // Without a window, as in a test, every hover counts.
    windows.single().map_or(true, |window| {
        let now = window.cursor_position();
        std::mem::replace(&mut *last, now) != now
    })
}

/// The selected button and the hovered and pressed buttons of the open group
/// know it, and so look it (`specification/INTERFACE.md`, Controls and their
/// states).
pub(super) fn show_button_state<S: MenuSelection>(
    selection: Res<S>,
    mut buttons: Query<(&S::Action, &Hovered, Has<Pressed>, &mut ControlState)>,
) {
    for (action, hovered, pressed, mut state) in &mut buttons {
        let open = selection.is_open(action);
        let wanted = ControlState {
            focused: open && selection.selected() == *action,
            hovered: open && hovered.get(),
            pressed: open && pressed,
            current: state.current,
        };
        state.set_if_neq(wanted);
    }
}

/// A control that shows the focus ring while the selection is on its action:
/// a switch, a toggle or the knob of a slider.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FocusShown<A>(pub A);

/// The focused control has the focus ring.
pub(super) fn show_focus<S: MenuSelection>(
    selection: Res<S>,
    mut controls: Query<(&FocusShown<S::Action>, &mut Ring)>,
) {
    for (control, mut ring) in &mut controls {
        ring.set_if_neq(Ring(if selection.focuses(&control.0) {
            Paint::Focus
        } else {
            Paint::Clear
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys just pressed, with Shift held when `shift` is true.
    fn pressed(keys: &[KeyCode], shift: bool) -> ButtonInput<KeyCode> {
        let mut input = ButtonInput::default();
        if shift {
            input.press(KeyCode::ShiftLeft);
        }
        for &key in keys {
            input.press(key);
        }
        input
    }

    #[test]
    fn the_moving_keys_step_on_and_back() {
        // The module's description: down and Tab on, up and Shift+Tab back.
        assert_eq!(
            selection_step(&pressed(&[KeyCode::ArrowDown], false), false),
            1
        );
        assert_eq!(selection_step(&pressed(&[KeyCode::Tab], false), false), 1);
        assert_eq!(
            selection_step(&pressed(&[KeyCode::ArrowUp], false), false),
            -1
        );
        assert_eq!(selection_step(&pressed(&[KeyCode::Tab], true), false), -1);
        assert_eq!(selection_step(&pressed(&[], false), true), 0);
    }

    #[test]
    fn the_side_arrows_move_only_where_the_screen_lets_them() {
        let right = pressed(&[KeyCode::ArrowRight], false);
        let left = pressed(&[KeyCode::ArrowLeft], false);
        assert_eq!(selection_step(&right, true), 1);
        assert_eq!(selection_step(&left, true), -1);
        assert_eq!(selection_step(&right, false), 0, "the row uses right");
        assert_eq!(selection_step(&left, false), 0, "the row uses left");
    }

    #[test]
    fn a_step_wraps_round_the_choices() {
        let choices = [1, 2, 3];
        assert_eq!(stepped(&choices, 3, 1), 1);
        assert_eq!(stepped(&choices, 1, -1), 3);
        assert_eq!(stepped(&choices, 2, 1), 3);
        assert_eq!(
            stepped(&choices, 9, 1),
            2,
            "an unknown choice counts as the first"
        );
        assert_eq!(
            stepped::<i32>(&[], 5, 1),
            5,
            "no choices keep the current one"
        );
    }
}

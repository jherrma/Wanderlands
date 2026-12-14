//! The look every screen of the interface shares: its colours, the sizes of
//! its buttons, rows and slots, and its spacing steps. The design they come
//! from is `assets-src/ui/interface.figcraft`.
//!
//! Placeholder art: no spec or asset sets these values; they are our own.

use bevy::prelude::*;

/// The solid background of a submenu.
pub const BACKGROUND: Color = Color::srgb(0.1, 0.1, 0.12);
/// A button, a row or a panel on the background.
pub const SURFACE: Color = Color::srgb(0.15, 0.15, 0.175);
/// A button or a row the pointer is on.
pub const SURFACE_HOVERED: Color = Color::srgb(0.24, 0.24, 0.28);
/// The edge of a button, a row, a panel or a slot.
pub const EDGE: Color = Color::srgb(0.35, 0.35, 0.4);
/// The selected button: the strongest colour of the interface.
pub const ACCENT: Color = Color::srgb(0.8, 0.52, 0.12);
/// The edge of the selected button, the filled part of a slider and the
/// outline of the slot in hand.
pub const ACCENT_EDGE: Color = Color::srgb(0.95, 0.72, 0.3);
/// A button while it is pressed.
pub const ACCENT_PRESSED: Color = Color::srgb(0.55, 0.34, 0.06);
/// An error, and the edge of a row that asks before deleting.
pub const DANGER: Color = Color::srgb(0.9, 0.15, 0.15);
/// A button that deletes something, while it is neither selected nor
/// hovered.
pub const DANGER_FILL: Color = Color::srgb(0.55, 0.12, 0.12);
/// Text.
pub const TEXT: Color = Color::WHITE;
/// Quiet text: a description, a version number.
pub const TEXT_QUIET: Color = Color::srgb(0.82, 0.82, 0.82);
/// Muted text: a subtitle, a hint.
pub const TEXT_MUTED: Color = Color::srgb(0.6, 0.6, 0.65);

/// The height of every button, in logical pixels.
pub const BUTTON_HEIGHT: f32 = 48.0;
/// The width of a menu button.
pub const BUTTON_WIDTH: f32 = 320.0;
/// The width of a button inside a row.
pub const ROW_BUTTON_WIDTH: f32 = 112.0;
/// The width of the column a submenu lays its rows out in.
pub const CONTENT_WIDTH: f32 = 720.0;
/// The height of a row of a list.
pub const ROW_HEIGHT: f32 = 72.0;
/// The width of the edge of a button, a row or a panel.
pub const EDGE_WIDTH: f32 = 2.0;
/// The rounding of the corners of a button, a row, a panel or a slot.
pub const CORNER: f32 = 4.0;

/// The spacing steps: between a text and its subtitle, between rows,
/// between buttons, inside a row or a panel, and between groups.
pub const SPACE_TINY: f32 = 4.0;
pub const SPACE_SMALL: f32 = 8.0;
pub const SPACE_BUTTONS: f32 = 12.0;
pub const SPACE_INSIDE: f32 = 20.0;
pub const SPACE_GROUPS: f32 = 24.0;

/// The fill of a button that can be pressed: pressed, selected, hovered or
/// idle, in that order of weight.
pub fn button_fill(selected: bool, hovered: bool, pressed: bool) -> Color {
    if pressed {
        ACCENT_PRESSED
    } else if selected {
        ACCENT
    } else if hovered {
        SURFACE_HOVERED
    } else {
        SURFACE
    }
}

/// The edge that goes with a button's fill, so that every state differs in
/// its edge as well as in its fill.
pub fn button_edge(fill: Color) -> Color {
    if fill == ACCENT {
        ACCENT_EDGE
    } else if fill == ACCENT_PRESSED {
        ACCENT
    } else if fill == SURFACE_HOVERED {
        TEXT_MUTED
    } else if fill == DANGER_FILL {
        DANGER
    } else {
        EDGE
    }
}

/// The edge of a button, a row or a panel.
pub fn framed() -> BorderColor {
    BorderColor::all(EDGE)
}

/// The rounded corners of a button, a row, a panel or a slot.
pub fn corners() -> BorderRadius {
    BorderRadius::all(px(CORNER))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn every_button_state_has_its_own_fill_and_edge() {
        // specification/MENUS.md: hovering and pressing give visible
        // feedback, and the selected button differs from the others.
        let states = [
            button_fill(false, false, false),
            button_fill(false, true, false),
            button_fill(true, false, false),
            button_fill(true, true, true),
        ];
        for (i, a) in states.iter().enumerate() {
            for b in states.iter().skip(i + 1) {
                assert_ne!(a, b, "two states share a fill");
                assert_ne!(button_edge(*a), button_edge(*b), "two states share an edge");
            }
        }
    }

    #[test]
    fn an_idle_button_stands_out_from_the_submenu_background() {
        assert_ne!(button_fill(false, false, false), BACKGROUND);
    }
}

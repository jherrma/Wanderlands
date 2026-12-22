//! The text field (`specification/INTERFACE.md`, Controls and their states),
//! as it looks while the player types into it: a green edge, the focus ring
//! and a green caret after the text, and a hint while it is empty.

use bevy::prelude::*;

use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    BUTTON_CORNER, EDGE_WIDTH, Edge, Fill, Paint, SPACE_BUTTONS, TextStyle, focus_ring,
};

/// The height of a text field (`game-mechanics/INTERFACE.md`, Interface:
/// shapes).
const FIELD_HEIGHT: f32 = 44.0;
/// The caret's size. Placeholder: the game spec gives none.
const CARET_WIDTH: f32 = 2.0;
const CARET_HEIGHT: f32 = 22.0;

/// The typed text of a field.
#[derive(Component)]
pub(super) struct FieldText;

/// The hint of a field, shown while nothing is typed.
#[derive(Component)]
pub(super) struct FieldHint;

/// A focused text field that holds `typed` and fills the room beside it in
/// its row.
pub(super) fn text_field(typed: &str, hint: &str) -> impl Bundle + use<> {
    (
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            height: px(FIELD_HEIGHT),
            align_items: AlignItems::Center,
            padding: UiRect::left(px(SPACE_BUTTONS)),
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: BorderRadius::all(px(BUTTON_CORNER)),
            overflow: Overflow::clip(),
            ..default()
        },
        Edge(Paint::Focus),
        Fill(Paint::Slot),
        focus_ring(Paint::Focus),
        children![
            (
                FieldText,
                Text::new(typed),
                interface_text(TextStyle::Setting),
                TextLayout::no_wrap(),
            ),
            (
                Node {
                    width: px(CARET_WIDTH),
                    height: px(CARET_HEIGHT),
                    flex_shrink: 0.0,
                    margin: UiRect::horizontal(px(1)),
                    ..default()
                },
                Fill(Paint::Focus),
            ),
            (
                FieldHint,
                Text::new(hint),
                painted_text(TextStyle::Setting, Paint::SecondaryText),
                TextLayout::no_wrap(),
                Node {
                    display: hint_display(typed),
                    ..default()
                },
            ),
        ],
    )
}

fn hint_display(typed: &str) -> Display {
    if typed.is_empty() {
        Display::Flex
    } else {
        Display::None
    }
}

/// Shows `typed` in the field, and its hint when that is empty.
pub(super) fn show_typed(
    typed: &str,
    texts: &mut Query<&mut Text, With<FieldText>>,
    hints: &mut Query<&mut Node, With<FieldHint>>,
) {
    for mut text in texts {
        if text.0 != typed {
            text.0 = typed.to_owned();
        }
    }
    for mut node in hints {
        if node.display != hint_display(typed) {
            node.display = hint_display(typed);
        }
    }
}

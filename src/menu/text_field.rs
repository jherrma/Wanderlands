//! The text field (`specification/INTERFACE.md`, Controls and their states).
//! A screen says what a field holds and whether the player types into it with
//! its [`TextField`]; [`show_fields`] gives it the look of both: focused, it
//! has a green edge, the focus ring and a green caret after the text, and
//! empty it shows a hint.

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    picking::hover::Hovered,
    prelude::*,
};

use crate::text::font::{interface_text, painted_text};
use crate::theme::{BUTTON_CORNER, Edge, Fill, Paint, Ring, SPACE_BUTTONS, TextStyle, focus_ring};

/// The height of a text field (`game-mechanics/INTERFACE.md`, Interface:
/// shapes).
const FIELD_HEIGHT: f32 = 44.0;
/// The width of a field's edge and the caret's size. Placeholders: the game
/// spec gives none.
const FIELD_EDGE: f32 = 1.0;
const CARET_WIDTH: f32 = 2.0;
const CARET_HEIGHT: f32 = 22.0;

/// What a field holds, and whether the keys type into it.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[require(Hovered)]
pub(super) struct TextField {
    pub typed: String,
    pub focused: bool,
}

/// The typed text of a field.
#[derive(Component)]
pub(super) struct FieldText;

/// The hint of a field, shown while nothing is typed.
#[derive(Component)]
pub(super) struct FieldHint;

/// The caret of a field, shown while the field is focused.
#[derive(Component)]
pub(super) struct FieldCaret;

/// A text field that holds `typed` and fills the room it has across.
pub(super) fn text_field(typed: &str, focused: bool, hint: &str) -> impl Bundle + use<> {
    (
        TextField {
            typed: typed.to_owned(),
            focused,
        },
        Node {
            width: percent(100),
            min_width: px(0),
            height: px(FIELD_HEIGHT),
            align_items: AlignItems::Center,
            padding: UiRect::left(px(SPACE_BUTTONS)),
            border: UiRect::all(px(FIELD_EDGE)),
            border_radius: BorderRadius::all(px(BUTTON_CORNER)),
            overflow: Overflow::clip(),
            ..default()
        },
        Edge(Paint::SlotEdge),
        Fill(Paint::Slot),
        focus_ring(Paint::Clear),
        children![
            (
                FieldText,
                Text::default(),
                interface_text(TextStyle::Setting),
                TextLayout::no_wrap(),
            ),
            (
                FieldCaret,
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
            ),
        ],
    )
}

/// The parts of a field that follow its state.
type FieldParts = (
    &'static TextField,
    &'static Hovered,
    &'static mut Edge,
    &'static mut Fill,
    &'static mut Ring,
    &'static Children,
);

/// A field whose text, focus or pointer changed.
type FieldChanged = Or<(Changed<TextField>, Changed<Hovered>)>;

/// The hints and the carets of the fields, which come and go.
type HintOrCaret = Or<(With<FieldHint>, With<FieldCaret>)>;

/// Gives every field that changed the look of its new state.
pub(super) fn show_fields(
    mut fields: Query<FieldParts, FieldChanged>,
    mut texts: Query<&mut Text, With<FieldText>>,
    mut parts: Query<(&mut Node, Has<FieldCaret>), HintOrCaret>,
) {
    for (field, hovered, mut edge, mut fill, mut ring, children) in &mut fields {
        let (edge_paint, ring_paint) = if field.focused {
            (Paint::Focus, Paint::Focus)
        } else {
            (Paint::SlotEdge, Paint::Clear)
        };
        edge.set_if_neq(Edge(edge_paint));
        ring.set_if_neq(Ring(ring_paint));
        fill.set_if_neq(Fill(if hovered.get() {
            Paint::ButtonHover
        } else {
            Paint::Slot
        }));
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                text.set_if_neq(Text::new(&field.typed));
            }
            if let Ok((mut node, caret)) = parts.get_mut(*child) {
                let shown = if caret {
                    field.focused
                } else {
                    field.typed.is_empty()
                };
                let display = if shown { Display::Flex } else { Display::None };
                if node.display != display {
                    node.display = display;
                }
            }
        }
    }
}

/// Does to `typed` what a key press does to the text of a focused field:
/// Backspace takes the last character away, and a key that makes text adds
/// it, as far as `fits` allows the text it would make. Control characters are
/// left out.
pub(super) fn type_key(typed: &mut String, input: &KeyboardInput, fits: impl Fn(&str) -> bool) {
    if input.state != ButtonState::Pressed {
        return;
    }
    match &input.logical_key {
        Key::Backspace => {
            typed.pop();
        }
        Key::Enter | Key::Escape | Key::Tab => {}
        _ => {
            let text = input.text.iter().flat_map(|text| text.chars());
            for character in text.filter(|character| !character.is_control()) {
                typed.push(character);
                if !fits(typed) {
                    typed.pop();
                    break;
                }
            }
        }
    }
}

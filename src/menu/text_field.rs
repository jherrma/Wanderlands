//! The text field (`specification/INTERFACE.md`, Controls and their states).
//! A screen says what a field holds and whether the player types into it with
//! its [`TextField`]; [`show_fields`] gives it the look of both: focused, it
//! has a green edge, the focus ring and a green caret after the text, and
//! empty it shows a hint. While the on-screen keyboard is shown, the ring is on
//! its highlighted key instead.

use bevy::{
    ecs::system::SystemParam,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    picking::hover::Hovered,
    prelude::*,
};

use super::on_screen_keyboard::OnScreenKeyboard;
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
pub(crate) struct TextField {
    pub typed: String,
    pub focused: bool,
    /// It takes only digits, so the on-screen keyboard opens on them.
    pub digits_only: bool,
}

/// The typed text of a field.
#[derive(Component)]
pub(crate) struct FieldText;

/// The hint of a field, shown while nothing is typed.
#[derive(Component)]
pub(crate) struct FieldHint;

/// The caret of a field, shown while the field is focused.
#[derive(Component)]
pub(crate) struct FieldCaret;

/// The box of a text field.
pub(crate) fn field_node() -> Node {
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
    }
}

/// A text field that holds `typed` and fills the room it has across.
pub(crate) fn text_field(typed: &str, focused: bool, hint: &str) -> impl Bundle + use<> {
    (
        TextField {
            typed: typed.to_owned(),
            focused,
            digits_only: false,
        },
        field_node(),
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
    Ref<'static, TextField>,
    Ref<'static, Hovered>,
    &'static mut Edge,
    &'static mut Fill,
    &'static mut Ring,
    &'static Children,
);

/// The hints and the carets of the fields, which come and go.
type HintOrCaret = Or<(With<FieldHint>, With<FieldCaret>)>;

/// Gives every field that changed the look of its new state.
pub(crate) fn show_fields(
    keyboard: Option<Res<OnScreenKeyboard>>,
    mut keyboard_was_shown: Local<bool>,
    mut fields: Query<FieldParts>,
    mut texts: Query<&mut Text, With<FieldText>>,
    mut parts: Query<(&mut Node, Has<FieldCaret>), HintOrCaret>,
) {
    let keyboard_shown = keyboard.is_some_and(|keyboard| keyboard.is_shown());
    let keyboard_changed =
        std::mem::replace(&mut *keyboard_was_shown, keyboard_shown) != keyboard_shown;
    for (field, hovered, mut edge, mut fill, mut ring, children) in &mut fields {
        if !(field.is_changed() || hovered.is_changed() || keyboard_changed) {
            continue;
        }
        let edge_paint = if field.focused {
            Paint::Focus
        } else {
            Paint::SlotEdge
        };
        let ring_paint = if field.focused && !keyboard_shown {
            Paint::Focus
        } else {
            Paint::Clear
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

/// A text longer than its field shows its end, where the player types.
pub(crate) fn show_ends(
    mut fields: Query<(&mut Node, &ComputedNode, &Children), With<TextField>>,
    parts: Query<&ComputedNode, Without<TextField>>,
) {
    for (mut node, field, children) in &mut fields {
        let parts = parts.iter_many(children).flatten();
        let typed: f32 = parts.map(|part| part.size().x).sum();
        let room = field.size().x - field.padding().min_inset.x - field.border().min_inset.x;
        let wanted = if typed > room && room > 0.0 {
            JustifyContent::FlexEnd
        } else {
            JustifyContent::default()
        };
        if node.justify_content != wanted {
            node.justify_content = wanted;
        }
    }
}

/// What the player does to the text of the focused field.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub(crate) enum Keystroke {
    Add(String),
    /// Take the last character away: the caret is always at the end.
    Delete,
    /// The player is done typing on the on-screen keyboard.
    Done,
}

impl Keystroke {
    /// What a key of the keyboard does to the text, if anything.
    fn of(input: &KeyboardInput) -> Option<Self> {
        if input.state != ButtonState::Pressed {
            return None;
        }
        match &input.logical_key {
            Key::Backspace => Some(Self::Delete),
            Key::Enter | Key::Escape | Key::Tab => None,
            _ => input.text.as_ref().map(|text| Self::Add(text.to_string())),
        }
    }
}

/// What was typed since the last look: on the keyboard, and on the on-screen
/// keyboard, which sends [`Keystroke`]s. Every text field is filled from here,
/// so both follow the same rules.
#[derive(SystemParam)]
pub(crate) struct Typing<'w, 's> {
    keyboard: MessageReader<'w, 's, KeyboardInput>,
    on_screen: MessageReader<'w, 's, Keystroke>,
}

impl Typing<'_, '_> {
    pub fn read(&mut self) -> Vec<Keystroke> {
        let keyboard = self.keyboard.read().filter_map(Keystroke::of);
        keyboard.chain(self.on_screen.read().cloned()).collect()
    }

    pub fn clear(&mut self) {
        self.keyboard.clear();
        self.on_screen.clear();
    }
}

/// Adds what [`Typing`] reads, for an app that lacks the engine's input or the
/// on-screen keyboard, as in a test.
pub(crate) fn add_typing(app: &mut App) {
    app.add_message::<KeyboardInput>()
        .add_message::<Keystroke>();
}

/// Does `stroke` to `typed`, as far as `fits` allows the text it would make.
/// Control characters are left out.
pub(crate) fn type_key(typed: &mut String, stroke: &Keystroke, fits: impl Fn(&str) -> bool) {
    match stroke {
        Keystroke::Delete => {
            typed.pop();
        }
        Keystroke::Done => {}
        Keystroke::Add(text) => {
            for character in text.chars().filter(|character| !character.is_control()) {
                typed.push(character);
                if !fits(typed) {
                    typed.pop();
                    break;
                }
            }
        }
    }
}

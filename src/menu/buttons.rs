//! The buttons every menu shares: one height, one edge and one set of
//! colours for idle, hovered, selected and pressed (`crate::theme`).

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button};

use crate::text::font::painted_text;
use crate::theme::{
    BUTTON_CORNER, BUTTON_HEIGHT, BUTTON_WIDTH, EDGE_WIDTH, Edge, Fill, Paint, ROW_BUTTON_WIDTH,
    TextStyle, button_paint,
};

/// A menu button that does `action` when activated. Every menu uses the
/// same buttons.
pub(super) fn menu_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(action, label, Paint::Text, BUTTON_WIDTH)
}

/// A narrower button that sits inside a row, such as **Edit** and
/// **Save** of a saved world.
pub(super) fn row_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(action, label, Paint::Text, ROW_BUTTON_WIDTH)
}

/// A button inside a row that deletes something: its label is danger text.
pub(super) fn danger_row_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(action, label, Paint::Danger, ROW_BUTTON_WIDTH)
}

fn sized_button<A: Component>(
    action: A,
    label: &str,
    ink: Paint,
    width: f32,
) -> impl Bundle + use<A> {
    (
        action,
        Button,
        Hovered::default(),
        Node {
            width: px(width),
            height: px(BUTTON_HEIGHT),
            flex_shrink: 0.0,
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: BorderRadius::all(px(BUTTON_CORNER)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        button_paint(false, false, false),
        children![(Text::new(label), painted_text(TextStyle::Button, ink))],
    )
}

/// Paints a button for its state.
pub(crate) fn repaint_button(
    fill: &mut Mut<Fill>,
    edge: &mut Mut<Edge>,
    selected: bool,
    hovered: bool,
    pressed: bool,
) {
    let (wanted_fill, wanted_edge) = button_paint(selected, hovered, pressed);
    fill.set_if_neq(wanted_fill);
    edge.set_if_neq(wanted_edge);
}

//! The switch with two or more choices (`specification/INTERFACE.md`,
//! Controls and their states): a recessed track that holds the choices side
//! by side, the chosen one on a thumb in the accent colour. Each choice is a
//! button; what choosing it does stays with the screen that shows it.

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button};

use crate::text::font::text_font;
use crate::theme::{
    Edge, Fill, Glow, Ink, Paint, SWITCH_CORNER, SWITCH_THUMB_CORNER, TextStyle, focus_ring,
};

/// The heights of a switch: in a settings row, as the row of the settings
/// sections and on the new world screen (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
pub(super) const ROW_SWITCH_HEIGHT: f32 = 36.0;
pub(super) const SECTION_SWITCH_HEIGHT: f32 = 40.0;
pub(super) const NEW_WORLD_SWITCH_HEIGHT: f32 = 44.0;
/// How far the thumb lies inside the track, and the width of the track's
/// edge, which is part of that.
const THUMB_INSET: f32 = 3.0;
const TRACK_EDGE: f32 = 1.0;

/// A choice of a switch.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[require(Hovered, Fill(Paint::Clear), Glow(Paint::Clear))]
pub struct SwitchSide {
    pub chosen: bool,
    /// The keys are on this choice, which a confirm key would choose.
    pub focused: bool,
}

/// The track of a switch; its children are its choices ([`switch_side`]).
pub(super) fn switch_track(width: f32, height: f32) -> impl Bundle {
    (
        Node {
            width: px(width),
            height: px(height),
            flex_shrink: 0.0,
            border: UiRect::all(px(TRACK_EDGE)),
            padding: UiRect::all(px(THUMB_INSET - TRACK_EDGE)),
            border_radius: BorderRadius::all(px(SWITCH_CORNER)),
            ..default()
        },
        Fill(Paint::Slot),
        Edge(Paint::SlotEdge),
        focus_ring(Paint::Clear),
    )
}

/// The choice of a switch that `choice` stands for.
pub(super) fn switch_side<C: Component>(
    choice: C,
    label: &str,
    chosen: bool,
) -> impl Bundle + use<C> {
    (
        choice,
        SwitchSide {
            chosen,
            focused: false,
        },
        Button,
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            border_radius: BorderRadius::all(px(SWITCH_THUMB_CORNER)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        children![(
            Text::new(label),
            text_font(TextStyle::Switch),
            TextLayout::no_wrap(),
            Ink::new(Paint::Text)
        )],
    )
}

/// The parts of a choice that follow its state.
type SideParts = (
    &'static SwitchSide,
    &'static Hovered,
    &'static mut Fill,
    &'static mut Glow,
    &'static Children,
);

/// A choice that was chosen, left, focused or pointed at.
type SideChanged = Or<(Changed<SwitchSide>, Changed<Hovered>)>;

/// The chosen side of every switch is the thumb; a side pointed at is
/// brighter glass.
pub(super) fn paint_sides(mut sides: Query<SideParts, SideChanged>, mut labels: Query<&mut Ink>) {
    for (side, hovered, mut fill, mut glow, children) in &mut sides {
        let (paint, label, light) = if side.chosen {
            (Paint::Accent, Paint::OnAccent, Paint::Accent)
        } else if hovered.get() || side.focused {
            (Paint::ButtonHover, Paint::Text, Paint::Clear)
        } else {
            (Paint::Clear, Paint::Text, Paint::Clear)
        };
        fill.set_if_neq(Fill(paint));
        glow.set_if_neq(Glow(light));
        for child in children {
            if let Ok(mut ink) = labels.get_mut(*child) {
                ink.set_if_neq(Ink::new(label));
            }
        }
    }
}

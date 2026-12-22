//! The scrollbar of a scrolling area (`specification/INTERFACE.md`, Controls
//! and their states): a narrow track with a thumb, shown whenever the area
//! holds more than fits. The engine's own scrollbar sizes and places the
//! thumb and lets the mouse drag it.

use bevy::{
    prelude::*,
    ui_widgets::{ControlOrientation, Scrollbar, ScrollbarThumb},
};

use crate::theme::{Fill, Paint};

/// The width of a scrollbar (`game-mechanics/INTERFACE.md`, Interface:
/// shapes).
const SCROLLBAR_WIDTH: f32 = 6.0;
/// The room a scrollbar takes beside what it scrolls: its width and the 8
/// between the two (`game-mechanics/INTERFACE.md`, Interface: shapes).
pub(crate) const SCROLLBAR_ROOM: f32 = SCROLLBAR_WIDTH + 8.0;
/// The shortest thumb, so that it can still be caught in a long list.
/// Placeholder: the game spec gives none.
const SHORTEST_THUMB: f32 = 24.0;

/// The scrollbar of `area`, `right` from the right edge of its parent and
/// `ends` from the parent's top and bottom.
pub(crate) fn scrollbar(area: Entity, right: f32, ends: f32) -> impl Bundle {
    (
        Scrollbar::new(area, ControlOrientation::Vertical, SHORTEST_THUMB),
        Node {
            position_type: PositionType::Absolute,
            right: px(right),
            top: px(ends),
            bottom: px(ends),
            width: px(SCROLLBAR_WIDTH),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        Fill(Paint::Track),
        Visibility::Hidden,
        children![(
            ScrollbarThumb {
                border_radius: BorderRadius::MAX,
                ..default()
            },
            Fill(Paint::ScrollThumb),
        )],
    )
}

/// A scrollbar shows while its area holds more than fits.
pub(super) fn show_scrollbars(
    areas: Query<&ComputedNode>,
    mut bars: Query<(&Scrollbar, &mut Visibility)>,
) {
    for (bar, mut visibility) in &mut bars {
        // Half a pixel, so that rounding alone shows no bar.
        let scrolls = areas
            .get(bar.target)
            .is_ok_and(|area| area.content_size().y > area.size().y + 0.5);
        visibility.set_if_neq(if scrolls {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

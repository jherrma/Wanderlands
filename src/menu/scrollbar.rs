//! The scrollbar of a scrolling area (`specification/INTERFACE.md`, Controls
//! and their states): a narrow track with a thumb, shown whenever the area
//! holds more than fits. The engine's own scrollbar sizes and places the
//! thumb and lets the mouse drag it.

use bevy::{
    prelude::*,
    ui_widgets::{ControlOrientation, Scrollbar, ScrollbarThumb},
};

use crate::theme::{Fill, Paint, visible_if};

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

/// Where the rows scroll to, in interface units from their top: `scroll`
/// moved by the wheel turned by `turned` (up is positive), then just far
/// enough to show the selected row, given by its top and its bottom counted
/// from the top of the rows, if there is one to show, with the rows `content`
/// high seen through an area `view` high.
pub(crate) fn rows_offset(
    scroll: f32,
    turned: f32,
    row: Option<(f32, f32)>,
    content: f32,
    view: f32,
) -> f32 {
    let furthest = (content - view).max(0.0);
    let mut wanted = scroll - turned;
    if let Some((top, bottom)) = row {
        // Down far enough to show the row's foot, then up far enough to
        // show its head, which wins in an area lower than the row.
        wanted = wanted.max(bottom - view).min(top);
    }
    if wanted.is_finite() {
        wanted.clamp(0.0, furthest)
    } else {
        0.0
    }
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
        visibility.set_if_neq(visible_if(scrolls));
    }
}

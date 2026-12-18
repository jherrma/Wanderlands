//! The slider every menu draws alike: a track, the part of it filled up to
//! the value, and a thumb at the value (the settings page and the debug
//! world generation panel). How a slider is moved stays with the screen
//! that shows it.

use bevy::prelude::*;

use crate::theme::{ACCENT_EDGE, BACKGROUND, EDGE, EDGE_WIDTH, TEXT, corners};

/// The height of a slider's track.
pub(crate) const TRACK_HEIGHT: f32 = 8.0;

/// A slider's track with its filled part and its thumb, `thumb_size` high,
/// with the value `along` percent of the way from the lowest value to the
/// highest. The thumb travels the track less its own width, so it never
/// hangs over either end. `fill` and `thumb` are the components the screen
/// finds the two parts by, to keep them in step with the value
/// ([`place_fill`], [`place_thumb`]).
pub(crate) fn slider_track(
    thumb_size: f32,
    along: f32,
    fill: impl Bundle,
    thumb: impl Bundle,
) -> impl Bundle {
    (
        Node {
            height: px(thumb_size),
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (
                Node {
                    width: percent(100),
                    height: px(TRACK_HEIGHT),
                    border: UiRect::all(px(1)),
                    border_radius: corners(),
                    ..default()
                },
                BorderColor::all(EDGE),
                BackgroundColor(BACKGROUND),
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(thumb_size),
                    height: percent(100),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        fill,
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            width: percent(along),
                            height: px(TRACK_HEIGHT),
                            border_radius: corners(),
                            ..default()
                        },
                        BackgroundColor(ACCENT_EDGE),
                    ),
                    (
                        thumb,
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(along),
                            width: px(thumb_size),
                            height: px(thumb_size),
                            border: UiRect::all(px(EDGE_WIDTH)),
                            border_radius: corners(),
                            ..default()
                        },
                        BorderColor::all(ACCENT_EDGE),
                        BackgroundColor(TEXT),
                    ),
                ],
            ),
        ],
    )
}

/// Fills a slider's track `along` percent of its travel; the node is only
/// changed when the value moved.
pub(crate) fn place_fill(node: &mut Mut<Node>, along: f32) {
    let wanted = percent(along);
    if node.width != wanted {
        node.width = wanted;
    }
}

/// Puts a slider's thumb `along` percent of its travel; the node is only
/// changed when the value moved.
pub(crate) fn place_thumb(node: &mut Mut<Node>, along: f32) {
    let wanted = percent(along);
    if node.left != wanted {
        node.left = wanted;
    }
}

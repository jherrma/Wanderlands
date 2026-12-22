//! The slider every menu draws alike: a track, the part of it filled up to
//! the value, and a thumb at the value with room for the focus ring (the settings page and the debug
//! world generation panel). How a slider is moved stays with the screen
//! that shows it.

use bevy::prelude::*;

use crate::theme::{EDGE_WIDTH, Edge, Fill, Paint, focus_ring};

/// The height of a slider's track.
pub(crate) const TRACK_HEIGHT: f32 = 6.0;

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
                    // From where the middle of the thumb starts to where it
                    // ends.
                    flex_grow: 1.0,
                    margin: UiRect::horizontal(px(thumb_size / 2.0)),
                    height: px(TRACK_HEIGHT),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                Fill(Paint::Track),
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
                            left: px(thumb_size / 2.0),
                            width: percent(along),
                            height: px(TRACK_HEIGHT),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        Fill(Paint::Accent),
                    ),
                    (
                        thumb,
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(along),
                            width: px(thumb_size),
                            height: px(thumb_size),
                            border: UiRect::all(px(EDGE_WIDTH)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        Edge(Paint::Accent),
                        Fill(Paint::OnAccent),
                        focus_ring(Paint::Clear),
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

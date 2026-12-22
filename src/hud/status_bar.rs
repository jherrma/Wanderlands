//! The look the health, the hunger and the air bar share
//! (`specification/INTERFACE.md`, Hotbar and status bars): a small rounded
//! glass sheet with an icon at the left, a row of segments and, where the bar
//! has one, the value as a number at the right. What the segments show is up
//! to the bars themselves ([`super::vitals`], [`super::air_bar`]).
//!
//! The sizes are those of `game-mechanics/INTERFACE.md`, Interface: HUD; what
//! it does not give is measured from the approved mockup
//! (`assets-src/ui-mockups/`, the `hotbar` screens).

use bevy::{prelude::*, text::LineHeight};

use crate::assets::lookup::AssetLookup;
use crate::glass::{GLASS_EDGE, Glass, GlassKind};
use crate::text::font::interface_text;
use crate::theme::{Fill, Paint, TextStyle, Tint};

use super::hotbar::HOTBAR_WIDTH;

/// How many segments a bar has.
pub const SEGMENTS: u32 = 10;
/// The height of a bar.
pub const STATUS_HEIGHT: f32 = 28.0;
/// The gap between the hotbar and the health and hunger bars.
pub const ABOVE_HOTBAR: f32 = 10.0;
/// The gap between the hunger bar and the air bar.
pub const ABOVE_HUNGER: f32 = 8.0;
/// How far the highest bar, the air bar, reaches above the hotbar.
pub const BARS_TOP: f32 = ABOVE_HOTBAR + 2.0 * STATUS_HEIGHT + ABOVE_HUNGER;
/// The gap between the health and the hunger bar, and the width that leaves
/// each, as the two are together as wide as the hotbar.
const BETWEEN_BARS: f32 = 10.0;
const STATUS_WIDTH: f32 = (HOTBAR_WIDTH - BETWEEN_BARS) / 2.0;

const SEGMENT_HEIGHT: f32 = 8.0;
const SEGMENT_GAP: f32 = 3.0;
const SEGMENT_CORNER: f32 = 3.0;
/// The edge of a status icon (`game-mechanics/INTERFACE.md`, Interface:
/// icons).
pub(super) const STATUS_ICON: f32 = 16.0;
/// How far the icon, the first segment and the number are from the outside of
/// the bar's nearer end, and the room right of the last segment, which is
/// there on a bar without a number too, so that all bars line up.
const ICON_LEFT: f32 = 9.0;
const SEGMENTS_LEFT: f32 = 32.0;
const SEGMENTS_RIGHT: f32 = 38.0;
const NUMBER_RIGHT: f32 = 8.0;
const NUMBER_LINE_HEIGHT: f32 = 16.0;

/// The filled part of a segment, its child.
#[derive(Component, Debug, Clone, Copy)]
pub struct SegmentFill;

/// The rounding of the filled part of a segment: at both ends, or at the left
/// end only when it ends in the middle of the segment.
pub fn fill_corners(whole: bool) -> BorderRadius {
    if whole {
        BorderRadius::all(px(SEGMENT_CORNER))
    } else {
        BorderRadius::left(px(SEGMENT_CORNER))
    }
}

/// The picture of the interface named `name`, once.
pub fn status_picture(
    name: &str,
    images: Option<&mut Assets<Image>>,
    lookup: Option<&AssetLookup>,
) -> Handle<Image> {
    images
        .zip(lookup)
        .map(|(images, lookup)| images.add(lookup.icon(name)))
        .unwrap_or_default()
}

/// A row above the hotbar and as wide as it, in the middle of the screen, its
/// bottom `above` over the top of the hotbar.
pub fn row_above_hotbar(above: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        bottom: px(super::hotbar::HOTBAR_TOP + above),
        left: percent(50),
        width: px(HOTBAR_WIDTH),
        margin: UiRect::left(px(-HOTBAR_WIDTH / 2.0)),
        ..default()
    }
}

/// Spawns a bar with its `icon` and its segments' filled parts in `colour`,
/// all empty until the bar shows its value. `segment` gets each segment and its
/// place, counted from the left, to mark it, and `number` marks the text at the
/// right, if there is one.
pub fn spawn_status_bar(
    row: &mut ChildSpawnerCommands,
    marker: impl Bundle,
    icon: Handle<Image>,
    colour: Paint,
    segment: impl Fn(&mut EntityCommands, u32),
    number: Option<impl Bundle>,
) {
    row.spawn((
        marker,
        Glass::new(GlassKind::Sheet),
        Node {
            width: px(STATUS_WIDTH),
            height: px(STATUS_HEIGHT),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(STATUS_HEIGHT / 2.0)),
            padding: UiRect {
                left: px(ICON_LEFT - GLASS_EDGE),
                right: px(NUMBER_RIGHT - GLASS_EDGE),
                ..default()
            },
            ..default()
        },
    ))
    .with_children(|bar| {
        bar.spawn((
            ImageNode::new(icon),
            Tint(colour),
            Node {
                width: px(STATUS_ICON),
                height: px(STATUS_ICON),
                flex_shrink: 0.0,
                margin: UiRect::right(px(SEGMENTS_LEFT - ICON_LEFT - STATUS_ICON)),
                ..default()
            },
        ));
        bar.spawn(Node {
            width: px(STATUS_WIDTH - SEGMENTS_LEFT - SEGMENTS_RIGHT),
            flex_shrink: 0.0,
            column_gap: px(SEGMENT_GAP),
            ..default()
        })
        .with_children(|segments| {
            for index in 0..SEGMENTS {
                let mut spawned = segments.spawn((
                    Fill(Paint::EmptySegment),
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: px(SEGMENT_HEIGHT),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: fill_corners(true),
                        ..default()
                    },
                    children![(
                        SegmentFill,
                        Fill(colour),
                        Node {
                            width: percent(0),
                            height: percent(100),
                            border_radius: fill_corners(true),
                            ..default()
                        },
                    )],
                ));
                segment(&mut spawned, index);
            }
        });
        if let Some(number) = number {
            bar.spawn((
                number,
                Text::new(""),
                interface_text(TextStyle::StackCount),
                LineHeight::Px(NUMBER_LINE_HEIGHT),
                Node {
                    margin: UiRect::left(auto()),
                    ..default()
                },
            ));
        }
    });
}

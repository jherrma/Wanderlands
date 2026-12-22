//! What every submenu shares (`specification/MENUS.md`, Submenus): a glass
//! panel over the softened scene, of which only the colours remain, and one
//! key that closes it and goes back one step to the menu it came from.

use bevy::prelude::*;

use crate::glass::{GLASS_EDGE, Glass, GlassKind, glass_panel};
use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    CONTENT_WIDTH, PANEL_CORNER, PANEL_PADDING, Paint, SPACE_BUTTONS, SPACE_GROUPS, SPACE_SMALL,
    TextStyle,
};

/// The room above the name of a panel of a fixed size, as the approved
/// mockups draw it (`assets-src/ui-mockups/`).
const ABOVE_NAME: f32 = 20.0;

/// The key that closes a submenu and goes back one step. No spec names it;
/// Escape, the key that opens the in-game menu (`specification/CONTROLS.md`),
/// already closes it, so it closes every submenu.
pub const BACK_KEY: KeyCode = KeyCode::Escape;

/// The label of the button that goes back one step, as the back key does.
pub const BACK_LABEL: &str = "Back";

/// The root of a submenu: the softened scene and everything on it.
#[derive(Component)]
pub struct Submenu;

/// The root of a submenu: it covers the whole screen, above the main menu
/// and the game, with the softened scene, and centres its panel
/// ([`submenu_panel`]).
pub fn submenu_screen() -> impl Bundle {
    (
        Submenu,
        GlobalZIndex(10),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Glass::backdrop(),
    )
}

/// The panel of a submenu, a centred column of what the submenu holds.
pub fn submenu_panel() -> impl Bundle {
    glass_panel(
        Glass::new(GlassKind::Panel).over(Paint::Veil),
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(SPACE_BUTTONS),
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// The panel of a submenu whose size the game spec gives, `size` with its
/// edge: a column that starts with its name ([`panel_head`]).
pub(super) fn sized_panel(size: Vec2) -> impl Bundle {
    (
        Glass::new(GlassKind::Panel).over(Paint::Veil),
        Node {
            width: px(size.x),
            height: px(size.y),
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            padding: UiRect {
                top: px(ABOVE_NAME - GLASS_EDGE),
                ..UiRect::all(px(PANEL_PADDING - GLASS_EDGE))
            },
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(PANEL_CORNER)),
            ..default()
        },
    )
}

/// The first line of a [`sized_panel`], `height` high: the submenu's name at
/// the left, and `beside` in the room at its right.
pub(super) fn panel_head(name: &str, height: f32, beside: impl Bundle) -> impl Bundle {
    (
        Node {
            height: px(height),
            flex_shrink: 0.0,
            column_gap: px(SPACE_GROUPS),
            ..default()
        },
        children![
            (
                Text::new(name),
                interface_text(TextStyle::PanelTitle),
                TextLayout::no_wrap(),
            ),
            beside,
        ],
    )
}

/// The foot of a [`sized_panel`]: **Back** at its left end and the primary
/// button at its right end.
pub(super) fn panel_foot(back: impl Bundle, primary: impl Bundle) -> impl Bundle {
    (
        Node {
            margin: UiRect::top(auto()),
            justify_content: JustifyContent::SpaceBetween,
            flex_shrink: 0.0,
            ..default()
        },
        children![back, primary],
    )
}

/// The text that says, in danger text at the right of its line, why what the
/// player asked for did not happen. It is empty while there is nothing to
/// say.
#[derive(Component)]
pub(super) struct ProblemText;

pub(super) fn problem_text() -> impl Bundle {
    (
        ProblemText,
        Text::default(),
        painted_text(TextStyle::Hint, Paint::Danger),
        TextLayout::justify(Justify::Right),
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            ..default()
        },
    )
}

/// Shows `problem`, or nothing.
pub(super) fn show_problem(problem: Option<&str>, texts: &mut Query<&mut Text, With<ProblemText>>) {
    let wanted = problem.unwrap_or_default();
    for mut text in texts {
        if text.0 != wanted {
            text.0 = wanted.to_owned();
        }
    }
}

/// The head of a submenu that lays its rows out in the content column: the
/// submenu's name, large, and one quiet line under it, both starting at the
/// column's left edge.
pub fn submenu_header(title: &str, hint: &str) -> impl Bundle {
    (
        Node {
            width: px(CONTENT_WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(SPACE_SMALL),
            margin: UiRect::bottom(px(SPACE_BUTTONS)),
            ..default()
        },
        children![
            (Text::new(title), interface_text(TextStyle::PanelTitle)),
            (
                Text::new(hint),
                painted_text(TextStyle::Hint, Paint::SecondaryText),
            ),
        ],
    )
}

/// The foot of a submenu that lays its rows out in the content column: one
/// button, such as **Back**, at the column's left edge.
pub fn submenu_footer(button: impl Bundle) -> impl Bundle {
    (
        Node {
            width: px(CONTENT_WIDTH),
            margin: UiRect::top(px(SPACE_BUTTONS)),
            ..default()
        },
        children![button],
    )
}

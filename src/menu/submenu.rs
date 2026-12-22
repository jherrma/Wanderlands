//! What every submenu shares (`specification/MENUS.md`, Submenus): a glass
//! panel over what lies behind it, and one key that closes it and goes back
//! one step to the menu it came from. The scene behind most submenus is
//! softened, so that only its colours remain; the game world behind the
//! in-game menu, the difficulty screen and the death screen stays sharp under
//! a thin colour (`specification/INTERFACE.md`, Backdrops).

use bevy::prelude::*;

use crate::glass::{GLASS_EDGE, Glass, GlassKind};
use crate::text::font::{interface_text, painted_text};
use crate::theme::{Fill, PANEL_CORNER, PANEL_PADDING, Paint, SPACE_GROUPS, TextStyle};

/// The room above the name of a panel, as the approved mockups draw it
/// (`assets-src/ui-mockups/`).
const ABOVE_NAME: f32 = 20.0;
/// How far below the top edge of a panel with a name its first row begins
/// (`game-mechanics/INTERFACE.md`, Interface: screens).
pub(crate) const FIRST_ROW: f32 = 60.0;
/// The height of the line of a panel's name.
pub(super) const NAME_HEIGHT: f32 = FIRST_ROW - ABOVE_NAME;

/// The key that closes a submenu and goes back one step. No spec names it;
/// Escape, the key that opens the in-game menu (`specification/CONTROLS.md`),
/// already closes it, so it closes every submenu.
pub const BACK_KEY: KeyCode = KeyCode::Escape;

/// The label of the button that goes back one step, as the back key does.
pub const BACK_LABEL: &str = "Back";

/// The root of a submenu: what it lays over the scene behind it, and
/// everything on that.
#[derive(Component)]
pub struct Submenu;

/// The root of a submenu: it covers the whole screen, above the main menu
/// and the game, with the softened scene, and centres its panel
/// ([`sized_panel`]).
pub fn submenu_screen() -> impl Bundle {
    (covering(), Glass::backdrop())
}

/// The root of a screen over the game world, which stays sharp behind it
/// under the thin colour of `wash`. Its panel is a
/// [`panel_over`] the same colour.
pub(super) fn world_screen(wash: Paint) -> impl Bundle {
    (covering(), Fill(wash))
}

/// A submenu's root over the whole screen, with its panel in the middle.
fn covering() -> impl Bundle {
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
    )
}

/// The panel of a submenu over the softened scene whose size the game spec
/// gives, `size` with its edge: a column that starts with its name
/// ([`panel_head`]).
pub(super) fn sized_panel(size: Vec2) -> impl Bundle {
    panel_over(Paint::Veil, size.x, px(size.y))
}

/// The same, `width` wide with its edge and `height` high, over a screen in
/// the colour of `behind`. With an `auto()` height it is as high as what it
/// holds.
pub(crate) fn panel_over(behind: Paint, width: f32, height: Val) -> impl Bundle {
    (
        Glass::new(GlassKind::Panel).over(behind),
        Node {
            width: px(width),
            height,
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

/// The first line of a panel, [`NAME_HEIGHT`] high: its name at the left, and
/// `beside` in the room at its right.
pub(crate) fn panel_head(name: &str, beside: impl Bundle) -> impl Bundle {
    (
        Node {
            height: px(NAME_HEIGHT),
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

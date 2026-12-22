//! What every submenu shares (`specification/MENUS.md`, Submenus): a glass
//! panel over the softened scene, of which only the colours remain, and one
//! key that closes it and goes back one step to the menu it came from.

use bevy::prelude::*;

use crate::glass::{Glass, GlassKind, glass_panel};
use crate::text::font::{interface_text, painted_text};
use crate::theme::{CONTENT_WIDTH, Paint, SPACE_BUTTONS, SPACE_SMALL, TextStyle};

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
                SubmenuHint,
                Text::new(hint),
                painted_text(TextStyle::Hint, Paint::SecondaryText),
            ),
        ],
    )
}

/// The quiet line under a submenu's name.
#[derive(Component)]
pub struct SubmenuHint;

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

//! What every submenu shares (`specification/MENUS.md`, Submenus): a solid
//! background over the whole screen, so nothing of the example world or of
//! the game shows through it, and one key that closes it and goes back one
//! step to the menu it came from.

use bevy::prelude::*;

/// The solid background of every submenu. Placeholder: no spec or asset
/// sets its colour; it is a neutral dark, fully opaque.
pub const SUBMENU_BACKGROUND: Color = Color::srgb(0.1, 0.1, 0.12);

/// The key that closes a submenu and goes back one step. No spec names it;
/// Escape, the key that opens the in-game menu (`specification/CONTROLS.md`),
/// already closes it, so it closes every submenu.
pub const BACK_KEY: KeyCode = KeyCode::Escape;

/// The label of the button that goes back one step, as the back key does.
pub const BACK_LABEL: &str = "Back";

/// The root of a submenu: its solid background and everything on it.
#[derive(Component)]
pub struct Submenu;

/// The root of a submenu: it covers the whole screen, above the main menu
/// and the game, with a solid background, and lays its contents out in a
/// centred column.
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
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(SUBMENU_BACKGROUND),
    )
}

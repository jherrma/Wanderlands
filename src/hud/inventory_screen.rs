//! The inventory screen: the grid of 3 rows of 9 slots with the 9 hotbar
//! slots below it, in a panel in the middle of the screen
//! (`specification/ITEMS.md`, The inventory screen). E opens and closes it
//! (`crate::inventory`); Escape closes it and opens the in-game menu
//! (`crate::menu::pause_menu`).
//!
//! It is an in-game overlay: the world goes on behind it and stays visible
//! around the panel ([`InGameOverlay`]).

use bevy::prelude::*;

use crate::app_state::InGameOverlay;
use crate::inventory::{GRID_COLUMNS, GRID_ROWS, HOTBAR_SLOTS, Slot};
use crate::text::font::interface_text;

use super::hotbar::hotbar_row;
use super::slots::{SLOT_GAP, slot_view};

/// The title of the inventory screen.
pub const INVENTORY_TITLE: &str = "Inventory";
/// The background of the panel. Placeholder: no spec or asset sets it; it
/// lets the world show through a little.
const PANEL_BACKGROUND: Color = Color::srgba(0.18, 0.18, 0.2, 0.92);

/// The root of the inventory screen.
#[derive(Component, Debug)]
pub struct InventoryScreen;

/// Spawns the inventory screen when the inventory opens; it goes when it
/// closes.
pub struct InventoryScreenPlugin;

impl Plugin for InventoryScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(InGameOverlay::Inventory), spawn_inventory_screen);
    }
}

fn spawn_inventory_screen(mut commands: Commands) {
    commands
        .spawn((
            InventoryScreen,
            DespawnOnExit(InGameOverlay::Inventory),
            GlobalZIndex(5),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(SLOT_GAP),
                        padding: UiRect::all(px(12)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BACKGROUND),
                ))
                .with_children(|panel| {
                    panel.spawn((Text::new(INVENTORY_TITLE), interface_text(1.0)));
                    for row in 0..GRID_ROWS {
                        panel.spawn(hotbar_row()).with_children(|cells| {
                            for column in 0..GRID_COLUMNS {
                                cells.spawn(slot_view(Slot::Grid(row * GRID_COLUMNS + column)));
                            }
                        });
                    }
                    // A wider gap sets the hotbar apart from the grid.
                    panel.spawn(Node {
                        height: px(SLOT_GAP * 2.0),
                        ..default()
                    });
                    panel.spawn(hotbar_row()).with_children(|cells| {
                        for slot in 0..HOTBAR_SLOTS {
                            cells.spawn(slot_view(Slot::Hotbar(slot)));
                        }
                    });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::hud::slots::SlotView;
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins(InventoryScreenPlugin);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn set_overlay(app: &mut App, overlay: InGameOverlay) {
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(overlay);
        app.update();
    }

    fn shown_slots(app: &mut App) -> Vec<Slot> {
        let mut views = app.world_mut().query::<&SlotView>();
        views.iter(app.world()).map(|v| v.0).collect()
    }

    #[test]
    fn the_inventory_screen_shows_the_grid_and_the_hotbar() {
        let mut app = app_in_the_world();
        assert!(shown_slots(&mut app).is_empty(), "closed at first");
        set_overlay(&mut app, InGameOverlay::Inventory);
        let slots = shown_slots(&mut app);
        let grid = slots.iter().filter(|s| matches!(s, Slot::Grid(_))).count();
        let hotbar = slots
            .iter()
            .filter(|s| matches!(s, Slot::Hotbar(_)))
            .count();
        assert_eq!((grid, hotbar), (27, 9));
        for i in 0..27 {
            assert!(slots.contains(&Slot::Grid(i)), "grid slot {i}");
        }
    }

    #[test]
    fn closing_the_inventory_takes_the_screen_away() {
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Inventory);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(shown_slots(&mut app).is_empty());
    }
}

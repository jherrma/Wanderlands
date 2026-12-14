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
use crate::theme::{EDGE_WIDTH, SPACE_BUTTONS, SPACE_INSIDE, TEXT_MUTED, corners, framed};

use super::hotbar::hotbar_row;
use super::slots::{SLOT_GAP, slot_view};

/// The title of the inventory screen.
pub const INVENTORY_TITLE: &str = "Inventory";
/// The small label over the hotbar row of the screen.
pub const HOTBAR_LABEL: &str = "Hotbar";
/// The background of the panel. Placeholder: no spec or asset sets it; it
/// lets the world show through a little.
const PANEL_BACKGROUND: Color = Color::srgba(0.15, 0.15, 0.175, 0.94);
/// The dimming of the world around the panel, light enough that the world
/// stays visible. Placeholder art.
const WORLD_DIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.35);
/// The space between the grid and the hotbar's label.
const GROUP_GAP: f32 = 16.0;

/// The panel of the inventory screen.
#[derive(Component, Debug)]
pub struct InventoryPanel;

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
            BackgroundColor(WORLD_DIM),
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    InventoryPanel,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(SLOT_GAP),
                        padding: UiRect::all(px(SPACE_INSIDE)),
                        border: UiRect::all(px(EDGE_WIDTH)),
                        border_radius: corners(),
                        ..default()
                    },
                    framed(),
                    BackgroundColor(PANEL_BACKGROUND),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(INVENTORY_TITLE),
                        interface_text(2.0),
                        Node {
                            margin: UiRect::bottom(px(SPACE_BUTTONS)),
                            ..default()
                        },
                    ));
                    for row in 0..GRID_ROWS {
                        panel.spawn(hotbar_row()).with_children(|cells| {
                            for column in 0..GRID_COLUMNS {
                                cells.spawn(slot_view(Slot::Grid(row * GRID_COLUMNS + column)));
                            }
                        });
                    }
                    // A wider gap and a small label set the hotbar apart
                    // from the grid.
                    panel.spawn((
                        Text::new(HOTBAR_LABEL),
                        interface_text(1.0),
                        TextColor(TEXT_MUTED),
                        Node {
                            margin: UiRect::new(
                                px(0),
                                px(0),
                                px(GROUP_GAP - SLOT_GAP),
                                px(SLOT_GAP),
                            ),
                            ..default()
                        },
                    ));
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
    fn the_grid_is_3_rows_of_9_above_the_hotbar_row() {
        // specification/ITEMS.md, The inventory screen. The rows of the
        // panel from top to bottom: three of the grid, then the hotbar.
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Inventory);
        let mut panels = app
            .world_mut()
            .query_filtered::<&Children, With<InventoryPanel>>();
        let children: Vec<Entity> = panels
            .iter(app.world())
            .flat_map(|children| children.iter())
            .collect();
        let rows: Vec<Vec<Slot>> = children
            .into_iter()
            .filter_map(|child| app.world().get::<Children>(child))
            .map(|cells| {
                cells
                    .iter()
                    .filter_map(|cell| app.world().get::<SlotView>(cell).map(|view| view.0))
                    .collect::<Vec<Slot>>()
            })
            .filter(|row| !row.is_empty())
            .collect();
        let expected: Vec<Vec<Slot>> = (0..3)
            .map(|row| (0..9).map(|column| Slot::Grid(row * 9 + column)).collect())
            .chain([(0..9).map(Slot::Hotbar).collect()])
            .collect();
        assert_eq!(rows, expected);
    }

    #[test]
    fn the_world_stays_visible_around_and_behind_the_inventory_screen() {
        // The screen is an overlay, not a submenu: nothing of it is solid.
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Inventory);
        let mut screens = app
            .world_mut()
            .query_filtered::<&BackgroundColor, With<InventoryScreen>>();
        let dim: Vec<f32> = screens.iter(app.world()).map(|c| c.0.alpha()).collect();
        assert_eq!(dim.len(), 1);
        assert!(dim[0] < 0.5, "the world shows through the dimming");
        let mut panels = app
            .world_mut()
            .query_filtered::<&BackgroundColor, With<InventoryPanel>>();
        let panel: Vec<f32> = panels.iter(app.world()).map(|c| c.0.alpha()).collect();
        assert_eq!(panel.len(), 1, "one panel");
    }

    #[test]
    fn closing_the_inventory_takes_the_screen_away() {
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Inventory);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(shown_slots(&mut app).is_empty());
    }
}

//! The inventory screen: the grid of 3 rows of 9 slots with the 9 hotbar
//! slots below it, in a panel in the middle of the screen
//! (`specification/ITEMS.md`, The inventory screen), and above them the 2 by
//! 2 crafting grid with its output slot (`specification/RECIPES.md`,
//! Crafting). E opens and closes it
//! (`crate::inventory`); Escape closes it and opens the in-game menu
//! (`crate::menu::pause_menu`).
//!
//! It is an in-game overlay: the world goes on behind it and stays visible
//! around the panel ([`InGameOverlay`]).
//!
//! The workbench screen is the same screen with the workbench's 3 by 3
//! crafting grid in place of the inventory's 2 by 2 one. Using a workbench
//! opens it (`crate::player::placing`), and E or Escape closes it as they
//! close the inventory screen.
//!
//! The furnace screen is the same screen with the used furnace's three
//! slots, input, fuel and output, in place of a crafting grid, and a bar
//! between them that fills as the item in the input slot is worked
//! (`specification/RECIPES.md`, The furnace). Using a furnace opens it, and
//! E or Escape closes it. The furnace keeps its slots and goes on working
//! after the screen closes (`crate::blocks::furnace_work`).
//!
//! While it is open the mouse pointer is free and visible. The mouse moves
//! items between the slots ([`crate::inventory::pointer`]), and a click of
//! any button on the crafting output slot takes the output; the furnace's
//! output slot gives its items to the left and the right button only
//! ([`crate::blocks::kinds::furnace`]). The stack on the pointer
//! is drawn where the pointer is. A right click outside the panel
//! drops that stack into the world, and so does closing the screen
//! ([`crate::inventory::drops`]).

use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

use crate::app_state::{InGameOverlay, UsedBlock};
use crate::assets::lookup::AssetLookup;
use crate::blocks::kinds::furnace::{Furnace, FurnaceSlot};
use crate::blocks::kinds::workbench::{GRID_HEIGHT, GRID_WIDTH};
use crate::inventory::pointer::{DropHeldStack, HeldStack};
use crate::inventory::{CRAFTING_SIZE, GRID_COLUMNS, GRID_ROWS, HOTBAR_SLOTS, Inventory, Slot};
use crate::player::cursor::{hold_cursor_in_play, release_cursor};
use crate::save::load::ChunkStore;
use crate::text::font::interface_text;
use crate::theme::{
    ACCENT, EDGE, EDGE_WIDTH, SPACE_BUTTONS, SPACE_INSIDE, TEXT_MUTED, corners, framed,
};

use super::hotbar::hotbar_row;
use super::slots::{
    ICON_SIZE, ItemIcons, SLOT_GAP, SLOT_SIZE, SlotLabels, SlotPictures, SlotView, show_stack,
    slot_frame, slot_label, slot_view,
};

/// The title of the inventory screen.
pub const INVENTORY_TITLE: &str = "Inventory";
/// The title of the workbench screen.
pub const WORKBENCH_TITLE: &str = "Workbench";
/// The title of the furnace screen (`FEATURE-NAMES.md`).
pub const FURNACE_TITLE: &str = "Furnace";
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
/// The sign between the crafting grid and its output slot. Placeholder art.
const CRAFTING_ARROW: &str = "->";
/// The height of the furnace's progress bar. Placeholder art.
const PROGRESS_HEIGHT: f32 = 8.0;

/// The panel of the inventory screen.
#[derive(Component, Debug)]
pub struct InventoryPanel;

/// The root of the inventory screen.
#[derive(Component, Debug)]
pub struct InventoryScreen;

/// The stack on the pointer, drawn where the pointer is.
#[derive(Component, Debug)]
pub struct HeldStackView;

/// The picture of the item on the pointer.
#[derive(Component, Debug)]
struct HeldStackIcon;

/// The text of the stack on the pointer, as a slot shows it.
#[derive(Component, Debug)]
struct HeldStackLabel;

/// A slot of the furnace screen and which of the used furnace's slots it
/// shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FurnaceSlotView(pub FurnaceSlot);

/// The filled part of the furnace screen's progress bar.
#[derive(Component, Debug)]
pub struct FurnaceProgress;

/// Spawns the inventory screen when the inventory opens, and the workbench
/// screen when a workbench is used, and frees the mouse pointer for it; the
/// screen goes when it closes, and the pointer is held again for play.
pub struct InventoryScreenPlugin;

impl Plugin for InventoryScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DropHeldStack>()
            .init_resource::<ItemIcons>()
            .add_systems(
                OnEnter(InGameOverlay::Inventory),
                (spawn_inventory_screen, release_cursor),
            )
            .add_systems(OnExit(InGameOverlay::Inventory), hold_cursor_in_play)
            .add_systems(
                OnEnter(InGameOverlay::Workbench),
                (spawn_workbench_screen, release_cursor),
            )
            .add_systems(OnExit(InGameOverlay::Workbench), hold_cursor_in_play)
            .add_systems(
                OnEnter(InGameOverlay::Furnace),
                (spawn_furnace_screen, release_cursor),
            )
            .add_systems(OnExit(InGameOverlay::Furnace), hold_cursor_in_play)
            .add_systems(
                Update,
                (
                    (click_slots, follow_pointer, show_held_stack)
                        .chain()
                        .run_if(slots_shown),
                    show_furnace.after(click_slots).run_if(furnace_shown),
                ),
            );
    }
}

/// True while a screen with slots is open: the inventory screen, the
/// workbench screen or the furnace screen.
fn slots_shown(overlay: Option<Res<State<InGameOverlay>>>) -> bool {
    overlay.is_some_and(|overlay| {
        matches!(
            overlay.get(),
            InGameOverlay::Inventory | InGameOverlay::Workbench | InGameOverlay::Furnace
        )
    })
}

/// True while the furnace screen is open.
fn furnace_shown(overlay: Option<Res<State<InGameOverlay>>>) -> bool {
    overlay.is_some_and(|overlay| *overlay.get() == InGameOverlay::Furnace)
}

fn spawn_inventory_screen(commands: Commands) {
    spawn_screen(
        commands,
        InGameOverlay::Inventory,
        INVENTORY_TITLE,
        |area| {
            spawn_crafting(area, (CRAFTING_SIZE, CRAFTING_SIZE));
        },
    );
}

fn spawn_workbench_screen(commands: Commands) {
    spawn_screen(
        commands,
        InGameOverlay::Workbench,
        WORKBENCH_TITLE,
        |area| {
            spawn_crafting(area, (GRID_WIDTH, GRID_HEIGHT));
        },
    );
}

fn spawn_furnace_screen(commands: Commands) {
    spawn_screen(
        commands,
        InGameOverlay::Furnace,
        FURNACE_TITLE,
        spawn_furnace_slots,
    );
}

/// Spawns the screen of `overlay`: its title and what `station` spawns,
/// such as a crafting grid, above the inventory's grid and hotbar.
fn spawn_screen(
    mut commands: Commands,
    overlay: InGameOverlay,
    title: &str,
    station: impl FnOnce(&mut ChildSpawnerCommands),
) {
    commands
        .spawn((
            InventoryScreen,
            DespawnOnExit(overlay),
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
                    RelativeCursorPosition::default(),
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
                    // The title on the left, the crafting grid and its
                    // output slot on the right. Placeholder layout: no spec
                    // places them.
                    panel
                        .spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            margin: UiRect::bottom(px(SPACE_BUTTONS)),
                            ..default()
                        })
                        .with_children(|header| {
                            header.spawn((Text::new(title), interface_text(2.0)));
                            header.spawn(crafting_area()).with_children(station);
                        });
                    for row in 0..GRID_ROWS {
                        panel.spawn(hotbar_row()).with_children(|cells| {
                            for column in 0..GRID_COLUMNS {
                                cells.spawn((
                                    slot_view(Slot::Grid(row * GRID_COLUMNS + column)),
                                    RelativeCursorPosition::default(),
                                ));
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
                            cells.spawn((
                                slot_view(Slot::Hotbar(slot)),
                                RelativeCursorPosition::default(),
                            ));
                        }
                    });
                });
            // Last, so that it is drawn over the panel.
            screen.spawn((
                HeldStackView,
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(ICON_SIZE),
                    height: px(ICON_SIZE),
                    justify_content: JustifyContent::FlexEnd,
                    align_items: AlignItems::FlexEnd,
                    ..default()
                },
                children![
                    (
                        HeldStackIcon,
                        ImageNode::default(),
                        Visibility::Hidden,
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(ICON_SIZE),
                            height: px(ICON_SIZE),
                            ..default()
                        },
                    ),
                    (HeldStackLabel, Text::new(""), interface_text(1.0)),
                ],
            ));
        });
}

/// The part of the panel that holds the crafting grid and its output slot.
fn crafting_area() -> impl Bundle {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(SPACE_BUTTONS),
        ..default()
    }
}

/// Spawns the crafting grid, `width` slots wide and `height` high, row by
/// row, and its output slot to the right.
fn spawn_crafting(area: &mut ChildSpawnerCommands, (width, height): (usize, usize)) {
    area.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(SLOT_GAP),
        ..default()
    })
    .with_children(|grid| {
        for row in 0..height {
            grid.spawn(hotbar_row()).with_children(|cells| {
                for column in 0..width {
                    cells.spawn((
                        slot_view(Slot::Craft(row * width + column)),
                        RelativeCursorPosition::default(),
                    ));
                }
            });
        }
    });
    area.spawn((
        Text::new(CRAFTING_ARROW),
        interface_text(2.0),
        TextColor(TEXT_MUTED),
    ));
    area.spawn((slot_view(Slot::Output), RelativeCursorPosition::default()));
}

/// Spawns the furnace's slots: the input slot above the fuel slot, then the
/// progress bar under an arrow, then the output slot. Placeholder layout:
/// no spec places them.
fn spawn_furnace_slots(area: &mut ChildSpawnerCommands) {
    let furnace_slot = |slot| {
        (
            FurnaceSlotView(slot),
            slot_frame(),
            RelativeCursorPosition::default(),
        )
    };
    area.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(SLOT_GAP),
        ..default()
    })
    .with_children(|column| {
        column.spawn(furnace_slot(FurnaceSlot::Input));
        column.spawn(furnace_slot(FurnaceSlot::Fuel));
    });
    area.spawn(Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(SLOT_GAP),
        ..default()
    })
    .with_children(|column| {
        column.spawn((
            Text::new(CRAFTING_ARROW),
            interface_text(2.0),
            TextColor(TEXT_MUTED),
        ));
        column.spawn((
            Node {
                width: px(SLOT_SIZE),
                height: px(PROGRESS_HEIGHT),
                ..default()
            },
            BackgroundColor(EDGE),
            children![(
                FurnaceProgress,
                Node {
                    width: percent(0),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(ACCENT),
            )],
        ));
    });
    area.spawn(furnace_slot(FurnaceSlot::Output));
}

/// A click on a slot of the screen: the left or the right mouse button moves
/// items between that slot and the pointer, and any button takes what the
/// output slot holds. A click on a slot of the furnace screen goes to the
/// used furnace, which decides what its slots take. A right click outside
/// the panel while the pointer carries a stack asks for the stack to be
/// dropped.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads"
)]
fn click_slots(
    mouse: Res<ButtonInput<MouseButton>>,
    inventory: Option<ResMut<Inventory>>,
    held: Option<ResMut<HeldStack>>,
    slots: Query<(&SlotView, &RelativeCursorPosition)>,
    furnace_slots: Query<(&FurnaceSlotView, &RelativeCursorPosition)>,
    mut store: Option<ResMut<ChunkStore>>,
    used: Option<Res<UsedBlock>>,
    panels: Query<&RelativeCursorPosition, With<InventoryPanel>>,
    mut drops: MessageWriter<DropHeldStack>,
) {
    let (Some(mut inventory), Some(mut held)) = (inventory, held) else {
        return;
    };
    // The left button before the right one, then the others, so that two
    // buttons pressed in one frame always act in the same order.
    let others = mouse
        .get_just_pressed()
        .copied()
        .filter(|button| !matches!(button, MouseButton::Left | MouseButton::Right));
    let pressed = [MouseButton::Left, MouseButton::Right]
        .into_iter()
        .filter(|&button| mouse.just_pressed(button))
        .chain(others);
    for button in pressed {
        if let Some((view, _)) = slots.iter().find(|(_, cursor)| cursor.cursor_over()) {
            inventory.click(view.0, &mut held.0, button);
        } else if let Some((view, _)) = furnace_slots
            .iter()
            .find(|(_, cursor)| cursor.cursor_over())
        {
            let furnace = store
                .as_deref_mut()
                .zip(used.as_deref())
                .and_then(|(store, used)| store.furnace_mut(used.0));
            if let Some(furnace) = furnace {
                furnace.click(view.0, &mut held.0, button);
            }
        } else if button == MouseButton::Right
            && held.0.is_some()
            && !panels.iter().any(RelativeCursorPosition::cursor_over)
        {
            drops.write(DropHeldStack);
        }
    }
}

/// Puts the stack on the pointer where the pointer is, its picture centred
/// on it, and shows it while the pointer carries a stack and is in the
/// window.
fn follow_pointer(
    held: Option<Res<HeldStack>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    mut views: Query<(&mut Node, &mut Visibility), With<HeldStackView>>,
) {
    let carries = held.is_some_and(|held| held.0.is_some());
    let pointer = windows.iter().find_map(Window::cursor_position);
    let scale = scale.map_or(1.0, |scale| scale.0);
    for (mut node, mut visibility) in &mut views {
        let shown = match pointer {
            Some(pointer) if carries => {
                let at = pointer / scale - Vec2::splat(ICON_SIZE / 2.0);
                node.left = px(at.x);
                node.top = px(at.y);
                Visibility::Inherited
            }
            _ => Visibility::Hidden,
        };
        visibility.set_if_neq(shown);
    }
}

/// Shows what the used furnace holds in each slot of the furnace screen, and
/// how far its input has got on the progress bar, whenever the furnaces or
/// the screen changed. A furnace with nothing stored yet is empty and cold.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads or shows"
)]
fn show_furnace(
    used: Option<Res<UsedBlock>>,
    store: Option<Res<ChunkStore>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    new_views: Query<(), Added<FurnaceSlotView>>,
    views: Query<(&FurnaceSlotView, &Children)>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
    mut bars: Query<&mut Node, With<FurnaceProgress>>,
) {
    let changed = store.as_ref().is_some_and(DetectChanges::is_changed)
        || used.as_ref().is_some_and(DetectChanges::is_changed);
    if !changed && new_views.is_empty() {
        return;
    }
    let cold = Furnace::default();
    let furnace = store
        .as_deref()
        .zip(used.as_deref())
        .and_then(|(store, used)| store.furnace(used.0))
        .unwrap_or(&cold);
    for (view, children) in &views {
        let stack = match view.0 {
            FurnaceSlot::Input => furnace.slots.input.as_ref(),
            FurnaceSlot::Fuel => furnace.slots.fuel.as_ref(),
            FurnaceSlot::Output => furnace.slots.output.as_ref(),
        }
        .filter(|stack| stack.count > 0);
        let icon =
            stack.and_then(|stack| icons.icon(stack, images.as_deref_mut(), lookup.as_deref()));
        show_stack(stack, icon, children, &mut pictures, &mut labels);
    }
    let filled = percent(furnace.progress_fraction() * 100.0);
    for mut bar in &mut bars {
        if bar.width != filled {
            bar.width = filled;
        }
    }
}

/// Shows what the pointer carries: the item's picture and the count, as a
/// slot shows them.
fn show_held_stack(
    held: Option<Res<HeldStack>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    new_views: Query<(), Added<HeldStackView>>,
    mut pictures: Query<(&mut ImageNode, &mut Visibility), With<HeldStackIcon>>,
    mut labels: Query<&mut Text, With<HeldStackLabel>>,
) {
    let Some(held) = held else {
        return;
    };
    if !held.is_changed() && new_views.is_empty() {
        return;
    }
    let stack = held.0.as_ref();
    let icon = stack.and_then(|stack| icons.icon(stack, images.as_deref_mut(), lookup.as_deref()));
    for (mut picture, mut visibility) in &mut pictures {
        match &icon {
            Some(icon) => {
                picture.image = icon.clone();
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
    for mut text in &mut labels {
        text.0 = stack.map_or_else(String::new, |stack| {
            slot_label(&stack.id, stack.count, icon.is_some())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::items::stack::ItemStack;
    use bevy::state::app::StatesPlugin;
    use bevy::window::{CursorGrabMode, CursorOptions};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<ButtonInput<MouseButton>>()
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
    fn the_inventory_screen_shows_the_2_by_2_crafting_grid_and_its_output_slot() {
        // specification/RECIPES.md, Crafting: the inventory screen has a 2
        // by 2 crafting grid and an output slot.
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Inventory);
        let slots = shown_slots(&mut app);
        let mut crafting: Vec<Slot> = slots
            .into_iter()
            .filter(|s| matches!(s, Slot::Craft(_) | Slot::Output))
            .collect();
        crafting.sort_by_key(|slot| match slot {
            Slot::Craft(i) => *i,
            _ => usize::MAX,
        });
        let expected: Vec<Slot> = (0..4).map(Slot::Craft).chain([Slot::Output]).collect();
        assert_eq!(crafting, expected);
    }

    #[test]
    fn the_workbench_screen_shows_the_3_by_3_crafting_grid_and_its_output_slot() {
        // game-mechanics/RECIPES.md, Recipes: grids: the workbench grid is 3
        // by 3 slots.
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Workbench);
        let slots = shown_slots(&mut app);
        let mut crafting: Vec<Slot> = slots
            .into_iter()
            .filter(|s| matches!(s, Slot::Craft(_) | Slot::Output))
            .collect();
        crafting.sort_by_key(|slot| match slot {
            Slot::Craft(i) => *i,
            _ => usize::MAX,
        });
        let expected: Vec<Slot> = (0..9).map(Slot::Craft).chain([Slot::Output]).collect();
        assert_eq!(crafting, expected);
    }

    #[test]
    fn the_workbench_screen_shows_the_grid_and_the_hotbar() {
        // No spec states this: the player fills the workbench grid from
        // their own slots, so the screen shows them as the inventory screen
        // does.
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Workbench);
        let slots = shown_slots(&mut app);
        let grid = slots.iter().filter(|s| matches!(s, Slot::Grid(_))).count();
        let hotbar = slots
            .iter()
            .filter(|s| matches!(s, Slot::Hotbar(_)))
            .count();
        assert_eq!((grid, hotbar), (27, 9), "no spec states this; see above");
    }

    #[test]
    fn closing_the_workbench_takes_the_screen_away() {
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Workbench);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(shown_slots(&mut app).is_empty());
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

    const DIRT: &str = "wanderlands:dirt";

    /// The world app with the inventory screen open, `inventory` in it and
    /// `held` on the pointer.
    fn screen_open(inventory: Inventory, held: Option<ItemStack>) -> App {
        let mut app = app_in_the_world();
        app.insert_resource(inventory)
            .insert_resource(HeldStack(held));
        set_overlay(&mut app, InGameOverlay::Inventory);
        app
    }

    /// Puts the mouse pointer over the slot `slot` of the screen, if one is
    /// given; otherwise over the panel between the slots when `panel` is
    /// set, and outside the panel when it is not.
    fn point_at(app: &mut App, slot: Option<Slot>, panel: bool) {
        let mut views = app
            .world_mut()
            .query::<(&SlotView, &mut RelativeCursorPosition)>();
        for (view, mut cursor) in views.iter_mut(app.world_mut()) {
            cursor.cursor_over = Some(view.0) == slot;
        }
        let mut panels = app
            .world_mut()
            .query_filtered::<&mut RelativeCursorPosition, With<InventoryPanel>>();
        for mut cursor in panels.iter_mut(app.world_mut()) {
            cursor.cursor_over = panel || slot.is_some();
        }
    }

    fn click(app: &mut App, button: MouseButton) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(button);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(button);
        mouse.clear();
    }

    fn held(app: &App) -> Option<ItemStack> {
        app.world().resource::<HeldStack>().0.clone()
    }

    fn drop_requests(app: &mut App) -> usize {
        app.world_mut()
            .resource_mut::<Messages<DropHeldStack>>()
            .drain()
            .count()
    }

    #[test]
    fn a_left_click_on_a_slot_takes_its_stack_onto_the_pointer() {
        let mut inventory = Inventory::default();
        inventory.add(&ItemStack::new(DIRT, 7));
        let mut app = screen_open(inventory, None);
        point_at(&mut app, Some(Slot::Hotbar(0)), true);
        click(&mut app, MouseButton::Left);
        assert_eq!(held(&app), Some(ItemStack::new(DIRT, 7)));
        assert_eq!(
            app.world().resource::<Inventory>().get(Slot::Hotbar(0)),
            None
        );
    }

    #[test]
    fn a_left_click_on_the_workbench_screen_puts_the_stack_into_a_slot() {
        // specification/ITEMS.md: the left button puts the whole stack on the
        // pointer into a slot, on every screen with slots.
        let mut app = app_in_the_world();
        app.insert_resource(Inventory::default())
            .insert_resource(HeldStack(Some(ItemStack::new(DIRT, 7))));
        set_overlay(&mut app, InGameOverlay::Workbench);
        point_at(&mut app, Some(Slot::Hotbar(0)), true);
        click(&mut app, MouseButton::Left);
        assert_eq!(
            app.world().resource::<Inventory>().get(Slot::Hotbar(0)),
            Some(&ItemStack::new(DIRT, 7))
        );
    }

    #[test]
    fn a_right_click_on_a_slot_of_the_grid_puts_one_item_there() {
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        point_at(&mut app, Some(Slot::Grid(13)), true);
        click(&mut app, MouseButton::Right);
        assert_eq!(held(&app), Some(ItemStack::new(DIRT, 6)));
        assert_eq!(
            app.world().resource::<Inventory>().get(Slot::Grid(13)),
            Some(&ItemStack::new(DIRT, 1))
        );
    }

    #[test]
    fn a_right_click_outside_the_panel_asks_to_drop_the_stack() {
        // specification/ITEMS.md, The inventory screen.
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        drop_requests(&mut app);
        point_at(&mut app, None, false);
        click(&mut app, MouseButton::Right);
        assert_eq!(drop_requests(&mut app), 1);
    }

    #[test]
    fn a_right_click_on_the_panel_between_the_slots_drops_nothing() {
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        drop_requests(&mut app);
        point_at(&mut app, None, true);
        click(&mut app, MouseButton::Right);
        assert_eq!(drop_requests(&mut app), 0);
        assert_eq!(held(&app), Some(ItemStack::new(DIRT, 7)), "still held");
    }

    #[test]
    fn a_left_click_outside_the_panel_drops_nothing() {
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        drop_requests(&mut app);
        point_at(&mut app, None, false);
        click(&mut app, MouseButton::Left);
        assert_eq!(drop_requests(&mut app), 0);
    }

    /// Whether the primary window's pointer is free and visible.
    fn pointer_free(app: &mut App) -> bool {
        let mut cursors = app
            .world_mut()
            .query_filtered::<&CursorOptions, With<PrimaryWindow>>();
        let cursor = cursors.single(app.world());
        cursor.is_ok_and(|c| c.grab_mode == CursorGrabMode::None && c.visible)
    }

    fn with_held_pointer(app: &mut App) {
        app.world_mut().spawn((
            Window::default(),
            PrimaryWindow,
            CursorOptions {
                grab_mode: CursorGrabMode::Locked,
                visible: false,
                ..default()
            },
        ));
    }

    #[test]
    fn the_pointer_is_free_while_the_inventory_is_open() {
        // specification/ITEMS.md: the player moves items with the mouse
        // pointer on the inventory screen.
        let mut app = app_in_the_world();
        with_held_pointer(&mut app);
        set_overlay(&mut app, InGameOverlay::Inventory);
        assert!(pointer_free(&mut app));
    }

    #[test]
    fn the_pointer_is_free_while_the_workbench_is_open() {
        // specification/ITEMS.md: the player moves items with the pointer,
        // and holds items on it on every screen with slots.
        let mut app = app_in_the_world();
        with_held_pointer(&mut app);
        set_overlay(&mut app, InGameOverlay::Workbench);
        assert!(pointer_free(&mut app));
    }

    #[test]
    fn closing_the_workbench_holds_the_pointer_for_play_again() {
        let mut app = app_in_the_world();
        with_held_pointer(&mut app);
        set_overlay(&mut app, InGameOverlay::Workbench);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(!pointer_free(&mut app));
    }

    #[test]
    fn closing_the_inventory_holds_the_pointer_for_play_again() {
        let mut app = app_in_the_world();
        with_held_pointer(&mut app);
        set_overlay(&mut app, InGameOverlay::Inventory);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(!pointer_free(&mut app));
    }

    #[test]
    fn the_stack_on_the_pointer_is_drawn_at_the_pointer() {
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(300.0, 200.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        let mut views = app
            .world_mut()
            .query_filtered::<(&Node, &Visibility), With<HeldStackView>>();
        let shown: Vec<(Val, Val, Visibility)> = views
            .iter(app.world())
            .map(|(node, visibility)| (node.left, node.top, *visibility))
            .collect();
        let half = ICON_SIZE / 2.0;
        assert_eq!(
            shown,
            vec![(px(300.0 - half), px(200.0 - half), Visibility::Inherited)],
            "shown, its picture centred on the pointer"
        );
    }

    #[test]
    fn the_stack_on_the_pointer_is_drawn_at_the_pointer_at_any_interface_scale() {
        // The interface scale multiplies every size and position of the
        // interface; the window gives the pointer unscaled.
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        app.insert_resource(UiScale(0.5));
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(300.0, 200.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        let mut views = app
            .world_mut()
            .query_filtered::<&Node, With<HeldStackView>>();
        let at: Vec<(Val, Val)> = views
            .iter(app.world())
            .map(|node| (node.left, node.top))
            .collect();
        let half = ICON_SIZE / 2.0;
        assert_eq!(at, vec![(px(600.0 - half), px(400.0 - half))]);
    }

    /// The text shown with the stack on the pointer.
    fn held_label(app: &mut App) -> Vec<String> {
        let mut labels = app
            .world_mut()
            .query_filtered::<&Text, With<HeldStackLabel>>();
        labels
            .iter(app.world())
            .map(|text| text.0.clone())
            .collect()
    }

    #[test]
    fn the_stack_on_the_pointer_shows_its_count_as_a_slot_does() {
        // No spec says how the stack on the pointer looks; this checks the
        // screen's own choice, the look of a slot, and that it follows the
        // stack.
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        app.update();
        assert_eq!(held_label(&mut app), vec![slot_label(DIRT, 7, false)]);
        point_at(&mut app, Some(Slot::Grid(0)), true);
        click(&mut app, MouseButton::Right);
        app.update();
        assert_eq!(
            held_label(&mut app),
            vec![slot_label(DIRT, 6, false)],
            "one item put down"
        );
    }

    #[test]
    fn nothing_is_drawn_at_an_empty_pointer() {
        let mut app = screen_open(Inventory::default(), None);
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(300.0, 200.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        let mut views = app
            .world_mut()
            .query_filtered::<&Visibility, With<HeldStackView>>();
        assert_eq!(views.single(app.world()).ok(), Some(&Visibility::Hidden));
    }

    #[test]
    fn a_middle_click_on_the_output_slot_takes_the_output() {
        // game-mechanics/RECIPES.md, Recipes: grids: any mouse button but
        // the left one takes the output into the inventory. Planks in the
        // left column make 4 sticks.
        const PLANKS: &str = "wanderlands:planks";
        let mut inventory = Inventory::default();
        for slot in [0, 2] {
            let mut planks = Some(ItemStack::new(PLANKS, 1));
            inventory.click(Slot::Craft(slot), &mut planks, MouseButton::Left);
        }
        let output = inventory.get(Slot::Output).cloned();
        assert!(output.is_some(), "the grid makes something");
        let mut app = screen_open(inventory, None);
        point_at(&mut app, Some(Slot::Output), true);
        click(&mut app, MouseButton::Middle);
        let inventory = app.world().resource::<Inventory>();
        assert_eq!(inventory.get(Slot::Hotbar(0)).cloned(), output);
    }

    #[test]
    fn a_left_click_on_the_output_slot_puts_the_output_on_the_pointer() {
        // specification/ITEMS.md, The inventory screen: a left click on the
        // output slot takes the whole output onto the pointer.
        const PLANKS: &str = "wanderlands:planks";
        let mut inventory = Inventory::default();
        for slot in [0, 2] {
            let mut planks = Some(ItemStack::new(PLANKS, 1));
            inventory.click(Slot::Craft(slot), &mut planks, MouseButton::Left);
        }
        let output = inventory.get(Slot::Output).cloned();
        assert!(output.is_some(), "the grid makes something");
        let mut app = screen_open(inventory, None);
        point_at(&mut app, Some(Slot::Output), true);
        click(&mut app, MouseButton::Left);
        assert_eq!(held(&app), output);
        let inventory = app.world().resource::<Inventory>();
        assert_eq!(
            inventory.get(Slot::Hotbar(0)),
            None,
            "not into the inventory"
        );
    }

    use crate::hud::slots::SlotLabel;

    const RAW_IRON: &str = "wanderlands:raw_iron";
    const COAL: &str = "wanderlands:coal";
    /// Where the used furnace stands in the furnace tests.
    const FURNACE_PLACE: IVec3 = IVec3::new(3, 20, 5);

    /// The world app with the furnace screen of `furnace` open, an empty
    /// inventory and `held` on the pointer.
    fn furnace_open(furnace: Furnace, held: Option<ItemStack>) -> App {
        let mut store = ChunkStore::default();
        if let Some(placed) = store.furnace_mut(FURNACE_PLACE) {
            *placed = furnace;
        }
        let mut app = app_in_the_world();
        app.insert_resource(Inventory::default())
            .insert_resource(HeldStack(held))
            .insert_resource(store)
            .insert_resource(UsedBlock(FURNACE_PLACE));
        set_overlay(&mut app, InGameOverlay::Furnace);
        app
    }

    fn shown_furnace_slots(app: &mut App) -> Vec<FurnaceSlot> {
        let mut views = app.world_mut().query::<&FurnaceSlotView>();
        views.iter(app.world()).map(|v| v.0).collect()
    }

    /// The used furnace as the store holds it.
    fn used_furnace(app: &App) -> Option<Furnace> {
        let store = app.world().resource::<ChunkStore>();
        store.furnace(FURNACE_PLACE).cloned()
    }

    /// The width of the filled part of the progress bar, one for each bar.
    fn progress_shown(app: &mut App) -> Vec<Val> {
        let mut bars = app
            .world_mut()
            .query_filtered::<&Node, With<FurnaceProgress>>();
        bars.iter(app.world()).map(|node| node.width).collect()
    }

    /// Puts the mouse pointer over the furnace slot `slot` and nowhere
    /// else.
    fn point_at_furnace(app: &mut App, slot: FurnaceSlot) {
        point_at(app, None, true);
        let mut views = app
            .world_mut()
            .query::<(&FurnaceSlotView, &mut RelativeCursorPosition)>();
        for (view, mut cursor) in views.iter_mut(app.world_mut()) {
            cursor.cursor_over = view.0 == slot;
        }
    }

    #[test]
    fn the_furnace_screen_shows_exactly_three_furnace_slots() {
        // specification/RECIPES.md, The furnace: exactly one input slot, one
        // fuel slot and one output slot.
        let mut app = furnace_open(Furnace::default(), None);
        let mut slots = shown_furnace_slots(&mut app);
        slots.sort_by_key(|slot| *slot as u8);
        assert_eq!(
            slots,
            vec![FurnaceSlot::Input, FurnaceSlot::Fuel, FurnaceSlot::Output]
        );
        let crafting = shown_slots(&mut app)
            .into_iter()
            .filter(|s| matches!(s, Slot::Craft(_) | Slot::Output))
            .count();
        assert_eq!(crafting, 0, "no crafting grid on the furnace screen");
    }

    #[test]
    fn the_furnace_screen_shows_the_grid_and_the_hotbar() {
        // No spec states this: the player fills the furnace from their own
        // slots, so the screen shows them as the workbench screen does.
        let mut app = furnace_open(Furnace::default(), None);
        let slots = shown_slots(&mut app);
        let grid = slots.iter().filter(|s| matches!(s, Slot::Grid(_))).count();
        let hotbar = slots
            .iter()
            .filter(|s| matches!(s, Slot::Hotbar(_)))
            .count();
        assert_eq!((grid, hotbar), (27, 9), "no spec states this; see above");
    }

    #[test]
    fn closing_the_furnace_screen_takes_it_away() {
        let mut app = furnace_open(Furnace::default(), None);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(shown_furnace_slots(&mut app).is_empty());
        assert!(shown_slots(&mut app).is_empty());
    }

    #[test]
    fn the_progress_bar_is_empty_while_the_furnace_is_idle() {
        // specification/RECIPES.md, The furnace: the indicator shows the
        // progress of the item in the input slot, and an empty furnace has
        // none (issue #173: empty when idle).
        let mut app = furnace_open(Furnace::default(), None);
        app.update();
        assert_eq!(progress_shown(&mut app), vec![percent(0)]);
    }

    #[test]
    fn the_progress_bar_is_half_full_after_half_the_cooking_time() {
        // specification/RECIPES.md, The furnace: the indicator fills from
        // empty to full over the cooking time; game-mechanics/FURNACE.md:
        // 200 ticks, 10 s.
        let mut furnace = Furnace::default();
        furnace.slots.input = Some(ItemStack::new(RAW_IRON, 1));
        furnace.slots.fuel = Some(ItemStack::new(COAL, 1));
        for _ in 0..100 {
            furnace.tick();
        }
        let mut app = furnace_open(furnace, None);
        app.update();
        assert_eq!(progress_shown(&mut app), vec![percent(50)]);
    }

    #[test]
    fn the_progress_bar_follows_the_furnace_while_the_screen_is_open() {
        // specification/RECIPES.md, The furnace: the furnace works while its
        // screen is open, and the indicator shows it.
        let mut furnace = Furnace::default();
        furnace.slots.input = Some(ItemStack::new(RAW_IRON, 1));
        furnace.slots.fuel = Some(ItemStack::new(COAL, 1));
        let mut app = furnace_open(furnace, None);
        app.update();
        assert_eq!(progress_shown(&mut app), vec![percent(0)], "not started");
        if let Some(furnace) = app
            .world_mut()
            .resource_mut::<ChunkStore>()
            .furnace_mut(FURNACE_PLACE)
        {
            for _ in 0..50 {
                furnace.tick();
            }
        }
        app.update();
        assert_eq!(progress_shown(&mut app), vec![percent(25)]);
    }

    #[test]
    fn a_left_click_puts_one_item_of_the_stack_into_the_input_slot() {
        // specification/RECIPES.md, The furnace: the input slot holds one
        // item.
        let mut app = furnace_open(Furnace::default(), Some(ItemStack::new(RAW_IRON, 5)));
        point_at_furnace(&mut app, FurnaceSlot::Input);
        click(&mut app, MouseButton::Left);
        let input = used_furnace(&app).and_then(|furnace| furnace.slots.input);
        assert_eq!(input, Some(ItemStack::new(RAW_IRON, 1)));
        assert_eq!(held(&app), Some(ItemStack::new(RAW_IRON, 4)));
    }

    #[test]
    fn a_click_on_the_inventory_on_the_furnace_screen_reaches_the_inventory() {
        // specification/ITEMS.md: the left button puts the whole stack on the
        // pointer into a slot, on every screen with slots.
        let mut app = furnace_open(Furnace::default(), Some(ItemStack::new(DIRT, 7)));
        point_at(&mut app, Some(Slot::Hotbar(0)), true);
        click(&mut app, MouseButton::Left);
        assert_eq!(
            app.world().resource::<Inventory>().get(Slot::Hotbar(0)),
            Some(&ItemStack::new(DIRT, 7))
        );
        assert_eq!(
            used_furnace(&app).map(|f| f.slots),
            Some(Default::default())
        );
    }

    /// The text of the furnace slot `slot` on screen.
    fn furnace_slot_label(app: &mut App, slot: FurnaceSlot) -> Vec<String> {
        let mut views = app.world_mut().query::<(&FurnaceSlotView, &Children)>();
        let children: Vec<Entity> = views
            .iter(app.world())
            .filter(|(view, _)| view.0 == slot)
            .flat_map(|(_, children)| children.iter())
            .collect();
        children
            .into_iter()
            .filter(|&child| app.world().get::<SlotLabel>(child).is_some())
            .filter_map(|child| app.world().get::<Text>(child).map(|text| text.0.clone()))
            .collect()
    }

    #[test]
    fn a_furnace_slot_shows_what_the_furnace_holds() {
        // specification/RECIPES.md, The furnace: the screen shows the
        // furnace's slots; a slot shows its items as every slot does.
        let mut furnace = Furnace::default();
        furnace.slots.fuel = Some(ItemStack::new(COAL, 12));
        let mut app = furnace_open(furnace, None);
        app.update();
        assert_eq!(
            furnace_slot_label(&mut app, FurnaceSlot::Fuel),
            vec![slot_label(COAL, 12, false)]
        );
        assert_eq!(
            furnace_slot_label(&mut app, FurnaceSlot::Input),
            vec![String::new()],
            "empty"
        );
    }

    #[test]
    fn the_furnace_keeps_its_slots_after_its_screen_closes() {
        // specification/RECIPES.md, The furnace: the furnace keeps its items
        // when its screen closes.
        let mut app = furnace_open(Furnace::default(), Some(ItemStack::new(COAL, 3)));
        point_at_furnace(&mut app, FurnaceSlot::Fuel);
        click(&mut app, MouseButton::Left);
        set_overlay(&mut app, InGameOverlay::None);
        let fuel = used_furnace(&app).and_then(|furnace| furnace.slots.fuel);
        assert_eq!(fuel, Some(ItemStack::new(COAL, 3)));
    }

    #[test]
    fn the_pointer_is_free_while_the_furnace_screen_is_open() {
        // specification/ITEMS.md: the player moves items with the pointer on
        // every screen with slots.
        let mut app = app_in_the_world();
        with_held_pointer(&mut app);
        set_overlay(&mut app, InGameOverlay::Furnace);
        assert!(pointer_free(&mut app));
    }

    #[test]
    fn closing_the_furnace_screen_holds_the_pointer_for_play_again() {
        let mut app = app_in_the_world();
        with_held_pointer(&mut app);
        set_overlay(&mut app, InGameOverlay::Furnace);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(!pointer_free(&mut app));
    }
}

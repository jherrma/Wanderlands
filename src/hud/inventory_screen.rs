//! The four screens with slots, the inventory, the workbench, the furnace and
//! the chest (`specification/INTERFACE.md`, Screens with slots). They are one
//! glass panel in one place: its title; a row with the player's figure, the four
//! equipment slots and one card; the backpack (the grid of 3 rows of 9 slots;
//! `specification/ITEMS.md`, The inventory screen); and the hotbar. Only the
//! title and the card differ, but for the chest, which has its own slots in the
//! place of that row. The hotbar of the heads-up display and its bars make way
//! for them ([`super::hotbar`]).
//!
//! Beside the inventory, and beside no other screen, stands the item list
//! ([`super::item_list`]); the two are centred and drawn smaller as one.
//!
//! They are in-game overlays: the world goes on behind them and stays visible
//! around the panel ([`InGameOverlay`]). E opens and closes the inventory
//! (`crate::inventory`) and closes the others, which using a workbench, a
//! furnace or a chest opens (`crate::player::placing`). Escape closes each and opens the
//! in-game menu (`crate::menu::pause_menu`).
//!
//! The inventory's card holds quick crafting, the 2 by 2 crafting grid with its
//! output slot, and the workbench's its 3 by 3 grid (`specification/RECIPES.md`,
//! Crafting). The furnace's holds the used furnace's three slots, input, fuel
//! and output, a flame that shows while it burns and an arrow that fills as the
//! item in the input slot is worked (`specification/RECIPES.md`, The furnace).
//! The furnace keeps its slots and goes on working after the screen closes
//! (`crate::blocks::furnace_work`). The chest screen shows what the used chest
//! holds, which stays in it, with twice the rows for a large chest
//! (`specification/INTERFACE.md`, Chest screens;
//! [`crate::blocks::kinds::chest`]).
//!
//! While it is open the mouse pointer is free and visible. The mouse moves
//! items between the slots ([`crate::inventory::pointer`]), and a click of
//! any button on the crafting output slot takes the output; the furnace's
//! output slot gives its items to the left and the right button only
//! ([`crate::blocks::kinds::furnace`]). The stack on the pointer
//! is drawn where the pointer is. A right click outside the panel
//! drops that stack into the world, and so does closing the screen
//! ([`crate::inventory::drops`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

use crate::app_state::{InGameOverlay, UsedBlock, slots_open};
use crate::assets::lookup::AssetLookup;
use crate::blocks::contents::BlockContents;
use crate::blocks::kinds::chest::{self, CHEST_SLOTS, UsedChest};
use crate::blocks::kinds::furnace::{Furnace, FurnaceSlot};
use crate::blocks::kinds::workbench::{GRID_HEIGHT, GRID_WIDTH};
use crate::inventory::pointer::{DropHeldStack, HeldStack};
use crate::inventory::{CRAFTING_SIZE, GRID_COLUMNS, GRID_ROWS, HOTBAR_SLOTS, Inventory, Slot};
use crate::menu::fit::WINDOW_ROOM;
use crate::menu::on_screen_keyboard::PanelGroup;
use crate::menu::submenu::{panel_head, panel_over};
use crate::modes::GameMode;
use crate::player::cursor::{hold_cursor_in_play, release_cursor};
use crate::text::font::painted_text;
use crate::theme::{
    CARD_CORNER, Edge, Fill, PANEL_PADDING, Paint, TextStyle, Tint, soft_shadow, visible_if,
};

use super::character::{EquipmentSlot, character_preview, equipment_slot};
use super::item_list::{ItemListPanel, ItemListPlugin, LIST_WIDTH, pick_items, spawn_item_list};
use super::slot_focus::{
    FOCUS_LAYER, SlotFocus, SlotFocusPlugin, SlotPresses, focus_ring_view, show_focus_ring,
};
use super::slots::{
    ICON_SIZE, ItemIcons, PLATE_INSET, SLOT_GAP, SLOT_SIZE, SlotIcon, SlotLabel, SlotLabels,
    SlotPictures, SlotView, SlotWear, SlotWearBars, count_plate, result_slot_frame, show_stack,
    sized_slot_view, slot_frame, slot_view, spawn_slot_row, wear_bar,
};
use super::status_bar::status_picture;
use super::tooltip::show_tooltip;

/// The title of the inventory screen.
pub const INVENTORY_TITLE: &str = "Inventory";
/// The title of the workbench screen.
pub const WORKBENCH_TITLE: &str = "Workbench";
/// The title of the furnace screen (`FEATURE-NAMES.md`).
pub const FURNACE_TITLE: &str = "Furnace";
/// The titles of the chest screen, for a single and a large chest
/// (`FEATURE-NAMES.md`).
pub const CHEST_TITLE: &str = "Chest";
pub const LARGE_CHEST_TITLE: &str = "Large chest";
/// The small labels over the parts of the screens (`FEATURE-NAMES.md`).
pub const CHARACTER_LABEL: &str = "Character";
pub const BACKPACK_LABEL: &str = "Backpack";
pub const QUICK_CRAFTING_LABEL: &str = "Quick crafting";
pub const CRAFTING_LABEL: &str = "Crafting";
pub const SMELTING_LABEL: &str = "Smelting";
pub const INPUT_LABEL: &str = "Input";
pub const FUEL_LABEL: &str = "Fuel";
pub const RESULT_LABEL: &str = "Result";

/// The panel of the screens with slots (`game-mechanics/INTERFACE.md`,
/// Interface: screens).
const PANEL: Vec2 = Vec2::new(row_width(GRID_COLUMNS) + 2.0 * PANEL_PADDING, 610.0);
/// The parts of its top row, all as high as the column of equipment slots, and
/// the room between them (`game-mechanics/INTERFACE.md`, Interface: screens).
const CHARACTER: Vec2 = Vec2::new(118.0, row_width(EquipmentSlot::ALL.len()));
const CARD: Vec2 = Vec2::new(326.0, CHARACTER.y);
const PARTS_GAP: f32 = 10.0;
/// The height of the panel of a chest with `rows` rows of slots, which has them
/// in the place of the top row and its labels.
const fn chest_panel_height(rows: usize) -> f32 {
    PANEL.y - LABEL_ROOM - CHARACTER.y + row_width(rows)
}
/// The room from the top of a part's label to the part, and between the top row
/// and the label of the backpack. These and the sizes below that name no other
/// source are measured from the approved mockups.
const LABEL_ROOM: f32 = 24.0;
const BELOW_TOP_ROW: f32 = 20.0;
/// The room between the backpack and the hotbar (`game-mechanics/INTERFACE.md`,
/// Interface: screens).
const ABOVE_HOTBAR_ROW: f32 = 12.0;
/// The edge of the card, the size of its arrow and the room to either side of
/// the arrow.
const CARD_EDGE: f32 = 1.0;
const ARROW: Vec2 = Vec2::new(34.0, 28.0);
const AROUND_ARROW: f32 = 16.0;
/// The result slot of quick crafting, and that of the workbench and the furnace
/// (`game-mechanics/INTERFACE.md`, Interface: shapes), and how far above the
/// larger one the top of its label is.
const QUICK_RESULT_SIZE: f32 = 64.0;
const RESULT_SIZE: f32 = 72.0;
const RESULT_LABEL_ABOVE: f32 = 26.0;
/// The furnace's flame, the room above and below it, and that between a slot of
/// the furnace and the label at its left.
const FLAME: f32 = 28.0;
const AROUND_FLAME: f32 = 18.0;
const BESIDE_SLOT_LABEL: f32 = 8.0;
/// The shadow below the carried stack: its size, how far its middle is below
/// the top of the item's picture, how dark it is, and how wide its soft edge
/// is to either side.
const CARRIED_SHADOW: Vec2 = Vec2::new(36.0, 14.0);
const CARRIED_SHADOW_MIDDLE: f32 = 31.0;
const CARRIED_SHADOW_OPACITY: f32 = 0.25;
const CARRIED_SHADOW_SOFT: f32 = 5.0;

/// A screen with slots, over the parts of the heads-up display.
pub(super) const SCREEN_LAYER: GlobalZIndex = GlobalZIndex(5);

/// The width of `slots` slots side by side.
const fn row_width(slots: usize) -> f32 {
    slots as f32 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP
}

/// The room free above and below a panel, at the least
/// (`game-mechanics/INTERFACE.md`, Interface: screens).
const PANEL_ROOM: f32 = 8.0;

/// The height of the highest screen with slots, the large chest
/// (`game-mechanics/INTERFACE.md`, Interface: screens). It stands centred, and
/// every other one ends at its bottom edge, so that the backpack and the hotbar
/// stay in their place from one screen to another.
const HIGHEST_PANEL: f32 = 702.0;

/// The gap between the inventory panel and the item list
/// (`game-mechanics/INTERFACE.md`, Interface: screens).
const BESIDE_PANEL: f32 = 12.0;

/// The width of the inventory with the item list beside it. Every screen with
/// slots is drawn as small as this needs, so that its slots are as large as the
/// inventory's.
const WIDEST: f32 = PANEL.x + BESIDE_PANEL + LIST_WIDTH;

/// How large the panels of a screen with slots, `height` high at full size, are
/// drawn in a window of the size `window`, in interface units: 1 for their full
/// size, less when they would not fit. Lower ones are drawn as small as the
/// inventory, so that the slots they share stay in their place.
fn panel_scale(window: Vec2, height: f32) -> f32 {
    let room = window - 2.0 * Vec2::new(WINDOW_ROOM, PANEL_ROOM);
    (room / Vec2::new(WIDEST, height.max(PANEL.y)))
        .min_element()
        .clamp(0.0, 1.0)
}

/// How far below the middle of the window the middle of these panels stands, so
/// that they end where the highest screen with slots does.
fn below_middle(window: Vec2, height: f32) -> f32 {
    let drawn = |height| panel_scale(window, height) * height;
    (drawn(HIGHEST_PANEL) - drawn(height)) / 2.0
}

/// The panels of a screen with slots, side by side, and their height at full
/// size. They are drawn smaller as one.
#[derive(Component, Debug)]
#[require(PanelGroup)]
struct SidePanels(f32);

/// Draws the panels of the open screen smaller while they do not fit, and puts
/// them where every screen with slots ends.
fn fit_panel(
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    mut panels: Query<(&SidePanels, &mut Node, &mut UiTransform)>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let window = window.size() / scale.map_or(1.0, |scale| scale.0);
    for (height, mut node, mut drawn) in &mut panels {
        let top = px(below_middle(window, height.0));
        if node.top != top {
            node.top = top;
        }
        // The on-screen keyboard moves them ([`PanelGroup`]).
        let wanted = UiTransform {
            scale: Vec2::splat(panel_scale(window, height.0)),
            ..*drawn
        };
        drawn.set_if_neq(wanted);
    }
}

/// The panel of a screen with slots.
#[derive(Component, Debug)]
pub struct InventoryPanel;

/// The card of a screen's top row, whose content differs from screen to screen.
#[derive(Component, Debug)]
pub struct ScreenCard;

/// The root of a screen with slots.
#[derive(Component, Debug)]
pub struct InventoryScreen;

/// The stack on the pointer, drawn where the pointer is.
#[derive(Component, Debug)]
pub struct HeldStackView;

/// A slot of the furnace screen and which of the used furnace's slots it
/// shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FurnaceSlotView(pub FurnaceSlot);

/// A slot of the chest screen and the number of the used chest's slot it shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestSlotView(pub usize);

/// The filled part of the furnace screen's arrow.
#[derive(Component, Debug)]
pub struct FurnaceProgress;

/// The flame of the furnace screen, which shows while the furnace burns.
#[derive(Component, Debug)]
pub struct FurnaceFlame;

/// Spawns the inventory screen when the inventory opens, and the workbench, the
/// furnace or the chest screen when one of those is used, and frees the mouse
/// pointer for it; the screen goes when it closes, and the pointer is held again
/// for play.
pub struct InventoryScreenPlugin;

impl Plugin for InventoryScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ItemListPlugin, SlotFocusPlugin))
            .add_message::<DropHeldStack>()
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
                OnEnter(InGameOverlay::Chest),
                (spawn_chest_screen, release_cursor),
            )
            .add_systems(OnExit(InGameOverlay::Chest), hold_cursor_in_play)
            .add_systems(
                Update,
                (
                    fit_panel.run_if(slots_open),
                    show_focus_ring.run_if(slots_open),
                    (
                        click_slots,
                        pick_items,
                        follow_pointer,
                        show_held_stack,
                        show_tooltip,
                    )
                        .chain()
                        .run_if(slots_open),
                    show_furnace.after(click_slots).run_if(furnace_shown),
                    show_chest.after(click_slots).run_if(chest_shown),
                ),
            );
    }
}

/// True while the furnace screen is open.
fn furnace_shown(overlay: Option<Res<State<InGameOverlay>>>) -> bool {
    overlay.is_some_and(|overlay| *overlay.get() == InGameOverlay::Furnace)
}

/// True while the chest screen is open.
fn chest_shown(overlay: Option<Res<State<InGameOverlay>>>) -> bool {
    overlay.is_some_and(|overlay| *overlay.get() == InGameOverlay::Chest)
}

/// Loads the pictures the screens show.
#[derive(SystemParam)]
struct ScreenPictures<'w> {
    images: Option<ResMut<'w, Assets<Image>>>,
    lookup: Option<Res<'w, AssetLookup>>,
}

impl ScreenPictures<'_> {
    fn picture(&mut self, name: &str) -> Handle<Image> {
        status_picture(name, self.images.as_deref_mut(), self.lookup.as_deref())
    }

    /// The arrow to a result.
    fn arrow(&mut self) -> Handle<Image> {
        self.picture("wanderlands:ui/arrow_right")
    }
}

/// Spawns the inventory screen, with quick crafting in its card
/// (`specification/INTERFACE.md`, Inventory screen).
fn spawn_inventory_screen(commands: Commands, mut pictures: ScreenPictures) {
    let arrow = pictures.arrow();
    spawn_screen(
        commands,
        pictures,
        InGameOverlay::Inventory,
        (INVENTORY_TITLE, QUICK_CRAFTING_LABEL),
        |card| {
            spawn_slot_grid(card, (CRAFTING_SIZE, CRAFTING_SIZE), |slot| {
                slot_view(Slot::Craft(slot))
            });
            card.spawn(arrow_picture(arrow, Paint::CraftingArrow));
            card.spawn(crafting_result(QUICK_RESULT_SIZE));
        },
    );
}

/// Spawns the workbench screen, with the workbench's crafting grid in its card
/// (`specification/INTERFACE.md`, Workbench screen).
fn spawn_workbench_screen(commands: Commands, mut pictures: ScreenPictures) {
    let arrow = pictures.arrow();
    spawn_screen(
        commands,
        pictures,
        InGameOverlay::Workbench,
        (WORKBENCH_TITLE, CRAFTING_LABEL),
        |card| {
            spawn_slot_grid(card, (GRID_WIDTH, GRID_HEIGHT), |slot| {
                slot_view(Slot::Craft(slot))
            });
            card.spawn(arrow_picture(arrow, Paint::CraftingArrow));
            spawn_labelled_result(card, crafting_result(RESULT_SIZE));
        },
    );
}

/// Spawns the furnace screen, with the used furnace's slots in its card
/// (`specification/INTERFACE.md`, Furnace screen).
fn spawn_furnace_screen(commands: Commands, mut pictures: ScreenPictures) {
    let arrow = pictures.arrow();
    let flame = pictures.picture("wanderlands:ui/flame");
    let core = pictures.picture("wanderlands:ui/flame_core");
    spawn_screen(
        commands,
        pictures,
        InGameOverlay::Furnace,
        (FURNACE_TITLE, SMELTING_LABEL),
        |card| {
            // As wide as the workbench's grid, so that the arrow and the result
            // slot stand where the workbench has them.
            card.spawn(Node {
                width: px(row_width(GRID_WIDTH)),
                align_items: AlignItems::Center,
                row_gap: px(AROUND_FLAME),
                ..column()
            })
            .with_children(|slots| {
                spawn_furnace_slot(slots, FurnaceSlot::Input, INPUT_LABEL);
                slots.spawn(furnace_flame(flame, core));
                spawn_furnace_slot(slots, FurnaceSlot::Fuel, FUEL_LABEL);
            });
            card.spawn(progress_arrow(arrow));
            spawn_labelled_result(
                card,
                (
                    FurnaceSlotView(FurnaceSlot::Output),
                    result_slot_frame(RESULT_SIZE),
                    RelativeCursorPosition::default(),
                ),
            );
        },
    );
}

/// Spawns the screen of a used chest: its slots over the backpack, and none of
/// the parts that the other screens have there (`specification/INTERFACE.md`,
/// Chest screens). The slots stand in rows as wide as the backpack's.
fn spawn_chest_screen(commands: Commands, used: Option<Res<UsedChest>>) {
    let slots = used.map_or(CHEST_SLOTS, |used| used.0.slots());
    let rows = slots / GRID_COLUMNS;
    let title = if slots > CHEST_SLOTS {
        LARGE_CHEST_TITLE
    } else {
        CHEST_TITLE
    };
    spawn_panels(
        commands,
        InGameOverlay::Chest,
        title,
        chest_panel_height(rows),
        |panel| {
            panel
                .spawn(Node {
                    margin: UiRect::bottom(px(BELOW_TOP_ROW)),
                    ..column()
                })
                .with_children(|chest| {
                    spawn_slot_grid(chest, (GRID_COLUMNS, rows), |slot| {
                        (ChestSlotView(slot), slot_frame())
                    });
                });
        },
    );
}

/// Spawns the screen of `overlay`, with everything the inventory, the workbench
/// and the furnace share. `title` names the panel and `card_label` its card,
/// which holds what `card` spawns side by side in its middle.
fn spawn_screen(
    commands: Commands,
    mut pictures: ScreenPictures,
    overlay: InGameOverlay,
    (title, card_label): (&str, &str),
    card: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let figure = pictures.picture("wanderlands:ui/figure");
    let outlines = EquipmentSlot::ALL.map(|slot| (slot, pictures.picture(slot.outline())));
    spawn_panels(commands, overlay, title, PANEL.y, |panel| {
        panel
            .spawn(Node {
                margin: UiRect::bottom(px(BELOW_TOP_ROW)),
                ..row(PARTS_GAP)
            })
            .with_children(|top| {
                top.spawn(column()).with_children(|left| {
                    left.spawn(part_label(CHARACTER_LABEL));
                    left.spawn(character_preview(CHARACTER, figure));
                });
                // The slots have no label: they start where the parts beside
                // them do.
                top.spawn(Node {
                    margin: UiRect::top(px(LABEL_ROOM)),
                    row_gap: px(SLOT_GAP),
                    ..column()
                })
                .with_children(|slots| {
                    for (slot, outline) in outlines {
                        slots.spawn(equipment_slot(slot, outline));
                    }
                });
                top.spawn(column()).with_children(|right| {
                    right.spawn(part_label(card_label));
                    right.spawn(screen_card()).with_children(card);
                });
            });
    });
}

/// Spawns the screen of `overlay`, with everything all the screens with slots
/// share: the panel with its title and, below what `above` spawns, the backpack
/// and the hotbar; beside the inventory the item list. The panel is `height` high.
fn spawn_panels(
    mut commands: Commands,
    overlay: InGameOverlay,
    title: &str,
    height: f32,
    above: impl FnOnce(&mut ChildSpawnerCommands),
) {
    commands
        .spawn((
            InventoryScreen,
            DespawnOnExit(overlay),
            SCREEN_LAYER,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Fill(Paint::BehindSlots),
        ))
        .with_children(|screen| {
            screen
                .spawn((SidePanels(height), row(BESIDE_PANEL)))
                .with_children(|panels| {
                    panels
                        .spawn((
                            InventoryPanel,
                            RelativeCursorPosition::default(),
                            panel_over(Paint::BehindSlots, PANEL.x, px(height)),
                        ))
                        .with_children(|panel| {
                            panel.spawn(panel_head(title, Node::default()));
                            above(panel);
                            spawn_own_slots(panel);
                        });
                    if overlay == InGameOverlay::Inventory {
                        spawn_item_list(panels, PANEL.y);
                    }
                });
            screen.spawn(focus_ring_view());
            screen.spawn(carried_stack());
        });
}

/// Spawns what every screen with slots ends with: the backpack under its label
/// and, a little apart, the hotbar.
fn spawn_own_slots(panel: &mut ChildSpawnerCommands) {
    panel.spawn(part_label(BACKPACK_LABEL));
    spawn_slot_grid(panel, (GRID_COLUMNS, GRID_ROWS), |slot| {
        slot_view(Slot::Grid(slot))
    });
    panel
        .spawn(Node {
            margin: UiRect::top(px(ABOVE_HOTBAR_ROW)),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|place| {
            spawn_slot_row(place, (0..HOTBAR_SLOTS).map(Slot::Hotbar).map(slot_view))
        });
}

/// The stack on the pointer: the item's picture with its shadow below it and
/// its count at the lower right (`specification/INTERFACE.md`, Carried stack).
fn carried_stack() -> impl Bundle {
    (
        HeldStackView,
        // Over the panel and the focus ring.
        GlobalZIndex(FOCUS_LAYER.0 + 1),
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
            soft_shadow(
                Vec2::new(ICON_SIZE / 2.0, CARRIED_SHADOW_MIDDLE),
                CARRIED_SHADOW,
                CARRIED_SHADOW_OPACITY,
                CARRIED_SHADOW_SOFT,
            ),
            (
                SlotIcon,
                ImageNode::default(),
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(ICON_SIZE),
                    height: px(ICON_SIZE),
                    ..default()
                },
            ),
            wear_bar(SlotWear::Whole, 0.0),
            wear_bar(SlotWear::Left, 0.0),
            count_plate(-PLATE_INSET),
        ],
    )
}

/// A column of a screen's parts.
fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        flex_shrink: 0.0,
        ..default()
    }
}

/// A row of a screen's parts, `gap` apart.
fn row(gap: f32) -> Node {
    Node {
        column_gap: px(gap),
        flex_shrink: 0.0,
        ..default()
    }
}

/// The small label of a part of the screen.
fn part_label(label: &str) -> impl Bundle {
    (
        small_text(label),
        Node {
            height: px(LABEL_ROOM),
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// The text of a small label.
fn small_text(label: &str) -> impl Bundle {
    (
        Text::new(label),
        painted_text(TextStyle::Label, Paint::SecondaryText),
        TextLayout::no_wrap(),
    )
}

/// Spawns a grid of slots, `width` wide and `height` high, row by row; `slot`
/// makes the slot at each place.
fn spawn_slot_grid<B: Bundle>(
    parent: &mut ChildSpawnerCommands,
    (width, height): (usize, usize),
    slot: impl Fn(usize) -> B,
) {
    parent
        .spawn(Node {
            row_gap: px(SLOT_GAP),
            ..column()
        })
        .with_children(|grid| {
            for row in 0..height {
                spawn_slot_row(grid, (0..width).map(|column| slot(row * width + column)));
            }
        });
}

/// The card of the top row, whose content stands side by side in its middle.
fn screen_card() -> impl Bundle {
    (
        ScreenCard,
        Node {
            width: px(CARD.x),
            height: px(CARD.y),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(CARD_EDGE)),
            border_radius: BorderRadius::all(px(CARD_CORNER)),
            ..row(AROUND_ARROW)
        },
        Fill(Paint::Card),
        Edge(Paint::SlotEdge),
    )
}

/// The arrow to a result slot, in the colour of `paint`.
fn arrow_picture(picture: Handle<Image>, paint: Paint) -> impl Bundle {
    (
        ImageNode::new(picture),
        Tint(paint),
        Node {
            width: px(ARROW.x),
            height: px(ARROW.y),
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// The furnace's arrow. Over it lies the same arrow in the accent's colour, cut
/// off where the progress of the item in the input slot ends.
fn progress_arrow(picture: Handle<Image>) -> impl Bundle {
    (
        Node {
            width: px(ARROW.x),
            height: px(ARROW.y),
            flex_shrink: 0.0,
            ..default()
        },
        children![
            arrow_picture(picture.clone(), Paint::CraftingArrow),
            (
                FurnaceProgress,
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(0),
                    height: percent(100),
                    overflow: Overflow::clip(),
                    ..default()
                },
                children![arrow_picture(picture, Paint::Focus)],
            ),
        ],
    )
}

/// The result slot of a crafting grid, `size` wide and high.
fn crafting_result(size: f32) -> impl Bundle {
    (
        sized_slot_view(Slot::Output, size),
        RelativeCursorPosition::default(),
    )
}

/// Spawns the large result slot `slot` under its label.
fn spawn_labelled_result(card: &mut ChildSpawnerCommands, slot: impl Bundle) {
    card.spawn(column()).with_children(|result| {
        // Outside the layout, so that the slot stays level with the arrow.
        result.spawn((
            small_text(RESULT_LABEL),
            Node {
                position_type: PositionType::Absolute,
                top: px(-RESULT_LABEL_ABOVE),
                align_self: AlignSelf::Center,
                ..default()
            },
        ));
        result.spawn(slot);
    });
}

/// Spawns the furnace's slot `slot` with `label` at its left.
fn spawn_furnace_slot(parent: &mut ChildSpawnerCommands, slot: FurnaceSlot, label: &str) {
    parent.spawn(column()).with_children(|place| {
        // Outside the layout, so that the slot stays in the middle.
        place
            .spawn(Node {
                position_type: PositionType::Absolute,
                right: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                margin: UiRect::right(px(BESIDE_SLOT_LABEL)),
                ..default()
            })
            .with_child(small_text(label));
        place.spawn((
            FurnaceSlotView(slot),
            slot_frame(),
            RelativeCursorPosition::default(),
        ));
    });
}

/// The furnace's flame, out of sight until the furnace burns: its body in the
/// colour of hunger and warnings, as the approved mockups draw it, and its
/// bright core.
fn furnace_flame(body: Handle<Image>, core: Handle<Image>) -> impl Bundle {
    let place = Node {
        position_type: PositionType::Absolute,
        width: px(FLAME),
        height: px(FLAME),
        ..default()
    };
    (
        FurnaceFlame,
        Visibility::Hidden,
        Node {
            width: px(FLAME),
            height: px(FLAME),
            flex_shrink: 0.0,
            ..default()
        },
        children![
            (ImageNode::new(body), Tint(Paint::Warning), place.clone()),
            (ImageNode::new(core), place),
        ],
    )
}

/// The panels of a screen with slots: its own and the item list.
type IsPanel = Or<(With<InventoryPanel>, With<ItemListPanel>)>;

/// A click on a slot of the screen: the left or the right mouse button moves
/// items between that slot and the pointer, and any button takes what the
/// output slot holds; a left click on the output slot with shift held
/// crafts as often as the grid allows. A click on a slot of the furnace screen goes to the
/// used furnace, which decides what its slots take, and one on a slot of the
/// chest screen to the used chest. While that screen is open, a left click with
/// shift held moves the slot's stack between the chest and the player's own
/// slots. A right click outside the panels while the pointer carries a stack
/// asks for the stack to be dropped. A controller presses the slot it has
/// selected in the same way, and
/// has buttons of its own that move the slot's stack between the backpack and
/// the hotbar, do what a left click with shift held does on the output slot and
/// at the chest, and drop the stack on the pointer.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads"
)]
fn click_slots(
    presses: SlotPresses,
    inventory: Option<ResMut<Inventory>>,
    held: Option<ResMut<HeldStack>>,
    slots: Query<(&SlotView, &RelativeCursorPosition)>,
    furnace_slots: Query<(&FurnaceSlotView, &RelativeCursorPosition)>,
    chest_slots: Query<(&ChestSlotView, &RelativeCursorPosition)>,
    mut contents: Option<ResMut<BlockContents>>,
    used: Option<Res<UsedBlock>>,
    used_chest: Option<Res<UsedChest>>,
    mode: Option<Res<GameMode>>,
    panels: Query<&RelativeCursorPosition, IsPanel>,
    mut drops: MessageWriter<DropHeldStack>,
) {
    let mode = mode.map_or_else(GameMode::default, |mode| *mode);
    let (Some(mut inventory), Some(mut held)) = (inventory, held) else {
        return;
    };
    let slot = slots
        .iter()
        .find(|(_, cursor)| cursor.cursor_over())
        .map(|(view, _)| view.0);
    let chest_slot = chest_slots
        .iter()
        .find(|(_, cursor)| cursor.cursor_over())
        .map(|(view, _)| view.0);
    let chest_open = !chest_slots.is_empty();
    let shift_left = |button| presses.shift() && button == MouseButton::Left;
    if presses.moves_stack()
        && let Some(slot) = slot
    {
        inventory.move_across(slot);
    }
    if chest_open
        && (presses.takes_most() || presses.buttons().into_iter().any(shift_left))
        && let Some((contents, used)) = contents.as_deref_mut().zip(used_chest.as_deref())
    {
        contents.change_chest(used.0, |slots| {
            if let Some(slot) = chest_slot {
                chest::give(slots, slot, &mut inventory);
            } else if let Some(slot) = slot {
                chest::take(slots, slot, &mut inventory);
            }
        });
    }
    if presses.takes_most() && slot == Some(Slot::Output) {
        inventory.shift_click_output(&mut held.0, mode);
    }
    if presses.drops_taken() && held.0.is_some() {
        drops.write(DropHeldStack);
    }
    for button in presses.buttons() {
        if chest_open && shift_left(button) {
            // Moved the slot's stack above.
        } else if let Some(slot) = slot {
            if shift_left(button) && slot == Slot::Output {
                inventory.shift_click_output(&mut held.0, mode);
            } else {
                inventory.click(slot, &mut held.0, button, mode);
            }
        } else if let Some(slot) = chest_slot {
            if let Some((contents, used)) = contents.as_deref_mut().zip(used_chest.as_deref()) {
                contents.change_chest(used.0, |slots| {
                    chest::click(slots, slot, &mut held.0, button);
                });
            }
        } else if let Some((view, _)) = furnace_slots
            .iter()
            .find(|(_, cursor)| cursor.cursor_over())
        {
            let furnace = contents
                .as_deref_mut()
                .zip(used.as_deref())
                .and_then(|(contents, used)| contents.furnace_mut(used.0));
            if let Some(furnace) = furnace {
                furnace.click(view.0, &mut held.0, button);
            }
        } else if presses.clicked_with(MouseButton::Right)
            && button == MouseButton::Right
            && held.0.is_some()
            && !panels.iter().any(RelativeCursorPosition::cursor_over)
        {
            drops.write(DropHeldStack);
        }
    }
}

/// Puts the stack on the pointer where the pointer is, or at the slot that a
/// controller has selected, its picture centred on it, and shows it while the pointer carries a stack and is in the
/// window.
fn follow_pointer(
    held: Option<Res<HeldStack>>,
    focus: Res<SlotFocus>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    mut views: Query<(&mut Node, &mut Visibility), With<HeldStackView>>,
) {
    let carries = held.is_some_and(|held| held.0.is_some());
    let scale = scale.map_or(1.0, |scale| scale.0);
    let pointer = focus.pointer(windows.iter().next(), scale);
    for (mut node, mut visibility) in &mut views {
        let shown = match pointer {
            Some(pointer) if carries => {
                let at = pointer - Vec2::splat(ICON_SIZE / 2.0);
                node.left = px(at.x);
                node.top = px(at.y);
                Visibility::Inherited
            }
            _ => Visibility::Hidden,
        };
        visibility.set_if_neq(shown);
    }
}

/// The arrow of the furnace screen, which is no part of a slot.
type IsArrow = (With<FurnaceProgress>, Without<SlotLabel>, Without<SlotWear>);

/// The flame of the furnace screen, which is no part of a slot.
type IsFlame = (
    With<FurnaceFlame>,
    Without<SlotIcon>,
    Without<SlotLabel>,
    Without<SlotWear>,
);

/// Shows what the used furnace holds in each slot of the furnace screen, and
/// how far its input has got on the arrow, and the flame while it burns, whenever the furnaces or
/// the screen changed. A furnace with nothing stored yet is empty and cold.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads or shows"
)]
fn show_furnace(
    used: Option<Res<UsedBlock>>,
    contents: Option<Res<BlockContents>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    new_views: Query<(), Added<FurnaceSlotView>>,
    views: Query<(&FurnaceSlotView, &Children)>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
    mut wear: SlotWearBars,
    mut arrows: Query<&mut Node, IsArrow>,
    mut flames: Query<&mut Visibility, IsFlame>,
) {
    let changed = contents.as_ref().is_some_and(DetectChanges::is_changed)
        || used.as_ref().is_some_and(DetectChanges::is_changed);
    if !changed && new_views.is_empty() {
        return;
    }
    let cold = Furnace::default();
    let furnace = contents
        .as_deref()
        .zip(used.as_deref())
        .and_then(|(contents, used)| contents.furnace(used.0))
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
        show_stack(stack, icon, children, &mut pictures, &mut labels, &mut wear);
    }
    let filled = percent(furnace.progress_fraction() * 100.0);
    for mut arrow in &mut arrows {
        if arrow.width != filled {
            arrow.width = filled;
        }
    }
    for mut flame in &mut flames {
        flame.set_if_neq(visible_if(furnace.burning()));
    }
}

/// Shows what the used chest holds in each slot of the chest screen, whenever
/// the chests or the screen changed. A chest with nothing stored yet is empty.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads or shows"
)]
fn show_chest(
    used: Option<Res<UsedChest>>,
    contents: Option<Res<BlockContents>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    new_views: Query<(), Added<ChestSlotView>>,
    views: Query<(&ChestSlotView, &Children)>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
    mut wear: SlotWearBars,
) {
    let changed = contents.as_ref().is_some_and(DetectChanges::is_changed)
        || used.as_ref().is_some_and(DetectChanges::is_changed);
    if !changed && new_views.is_empty() {
        return;
    }
    let shown = contents.as_deref().zip(used.as_deref());
    for (view, children) in &views {
        let stack = shown.and_then(|(contents, used)| contents.chest_slot(used.0, view.0));
        let icon =
            stack.and_then(|stack| icons.icon(stack, images.as_deref_mut(), lookup.as_deref()));
        show_stack(stack, icon, children, &mut pictures, &mut labels, &mut wear);
    }
}

/// Shows what the pointer carries: the item's picture and the count, as a
/// slot shows them.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads or shows"
)]
fn show_held_stack(
    held: Option<Res<HeldStack>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    new_views: Query<(), Added<HeldStackView>>,
    views: Query<&Children, With<HeldStackView>>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
    mut wear: SlotWearBars,
) {
    let Some(held) = held else {
        return;
    };
    if !held.is_changed() && new_views.is_empty() {
        return;
    }
    let stack = held.0.as_ref();
    let icon = stack.and_then(|stack| icons.icon(stack, images.as_deref_mut(), lookup.as_deref()));
    for children in &views {
        show_stack(
            stack,
            icon.clone(),
            children,
            &mut pictures,
            &mut labels,
            &mut wear,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::blocks::kinds::chest::ChestPlaces;
    use crate::hud::character::CharacterPreview;
    use crate::hud::hotbar::HotbarPlugin;
    use crate::hud::slots::{SlotLabel, slot_label};
    use crate::items::stack::ItemStack;
    use crate::player::movement::Body;
    use bevy::state::app::StatesPlugin;
    use bevy::window::{CursorGrabMode, CursorOptions};

    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_plugins((InventoryScreenPlugin, HotbarPlugin));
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
    fn closing_the_inventory_takes_the_screen_away() {
        let mut app = app_in_the_world();
        set_overlay(&mut app, InGameOverlay::Inventory);
        set_overlay(&mut app, InGameOverlay::None);
        let left = shown_slots(&mut app);
        assert!(!left.contains(&Slot::Grid(0)), "{left:?}");
    }

    const DIRT: &str = "wanderlands:item:dirt";

    /// The world app with the inventory screen open, `inventory` in it and
    /// `held` on the pointer.
    fn screen_open(inventory: Inventory, held: Option<ItemStack>) -> App {
        let mut app = app_in_the_world();
        app.insert_resource(inventory)
            .insert_resource(HeldStack(held));
        set_overlay(&mut app, InGameOverlay::Inventory);
        app
    }

    #[test]
    fn a_right_click_outside_the_panel_drops_the_stack_in_the_same_frame() {
        // specification/ITEMS.md, The inventory screen: a right click outside
        // the screen's panels drops the stack on the pointer. Dropped at
        // once, a click in the next frame cannot change which stack drops.
        use crate::inventory::drops::DroppedItemsPlugin;
        use crate::world::streaming::MadeWorld;
        use crate::worldgen::WorldSeed;
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        let mut world = MadeWorld::new(WorldSeed::chosen(1));
        world.make_chunk(IVec2::ZERO);
        app.insert_resource(world)
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(DroppedItemsPlugin::<MadeWorld>::default());
        app.world_mut()
            .spawn(Body::at(Vec3::new(8.0, 200.0, 8.0), 0.0));
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        let lying: Vec<ItemStack> = (app.world().resource::<MadeWorld>().items().iter())
            .map(|item| item.stack.clone())
            .collect();
        assert_eq!(lying, [ItemStack::new(DIRT, 7)]);
        assert_eq!(app.world().resource::<HeldStack>().0, None);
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
    fn the_inventory_screen_opens_and_moves_a_stack_from_one_slot_to_another() {
        // The smoke test of the screen. specification/ITEMS.md, The
        // inventory screen: the player moves items by taking them from a
        // slot onto the pointer and placing them in another slot; the left
        // button takes a whole stack and puts a whole stack.
        let mut inventory = Inventory::default();
        inventory.add(&ItemStack::new(DIRT, 7));
        let mut app = app_in_the_world();
        app.insert_resource(inventory)
            .insert_resource(HeldStack(None));
        assert!(
            !shown_slots(&mut app).contains(&Slot::Grid(13)),
            "closed during play"
        );
        set_overlay(&mut app, InGameOverlay::Inventory);
        assert!(
            shown_slots(&mut app).contains(&Slot::Grid(13)),
            "the open screen shows the slots of the grid"
        );
        point_at(&mut app, Some(Slot::Hotbar(0)), true);
        click(&mut app, MouseButton::Left);
        assert_eq!(
            held(&app),
            Some(ItemStack::new(DIRT, 7)),
            "the whole stack is on the pointer"
        );
        point_at(&mut app, Some(Slot::Grid(13)), true);
        click(&mut app, MouseButton::Left);
        assert_eq!(held(&app), None, "the pointer put the stack down");
        let inventory = app.world().resource::<Inventory>();
        assert_eq!(inventory.get(Slot::Hotbar(0)), None, "taken from its slot");
        assert_eq!(
            inventory.get(Slot::Grid(13)),
            Some(&ItemStack::new(DIRT, 7)),
            "the whole stack is in the other slot"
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
    fn closing_the_inventory_holds_the_pointer_for_play_again() {
        let mut app = app_in_the_world();
        with_held_pointer(&mut app);
        set_overlay(&mut app, InGameOverlay::Inventory);
        set_overlay(&mut app, InGameOverlay::None);
        assert!(!pointer_free(&mut app));
    }

    #[test]
    fn the_stack_on_the_pointer_is_drawn_at_the_pointer_at_any_interface_scale() {
        // The interface scale multiplies every size and position of the
        // interface; the window gives the pointer unscaled.
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        app.insert_resource(UiScale(0.5));
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(200.0, 100.0)));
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
        assert_eq!(at, vec![(px(400.0 - half), px(200.0 - half))]);
    }

    #[test]
    fn the_stack_on_the_pointer_shows_its_count_but_not_for_a_single_item() {
        // specification/INTERFACE.md, Carried stack and Slots.
        for (count, wanted) in [(12, Some("12")), (1, None)] {
            let mut app = screen_open(
                Inventory::default(),
                Some(ItemStack::new("wanderlands:item:planks", count)),
            );
            app.init_resource::<AssetLookup>()
                .init_resource::<Assets<Image>>();
            app.world_mut().resource_mut::<HeldStack>().set_changed();
            app.update();
            let mut views = app
                .world_mut()
                .query_filtered::<&Children, With<HeldStackView>>();
            let parts: Vec<Entity> = views.iter(app.world()).flatten().copied().collect();
            let shown = |part: &Entity| {
                app.world().get::<Visibility>(*part) == Some(&Visibility::Inherited)
            };
            let picture = parts
                .iter()
                .any(|part| app.world().get::<SlotIcon>(*part).is_some() && shown(part));
            assert!(picture, "{count} items show the item's picture");
            let counts: Vec<&str> = parts
                .iter()
                .filter(|part| shown(part))
                .filter_map(|part| app.world().get::<Text>(*part).map(|text| text.as_str()))
                .collect();
            assert_eq!(counts, Vec::from_iter(wanted), "the count plate");
        }
    }

    #[test]
    fn every_screen_but_the_chest_shows_the_figure_and_equipment_slots_that_take_nothing() {
        // specification/INTERFACE.md, Screens with slots, and Slots: until
        // armour exists nothing can be put into the equipment slots. Chest
        // screens: they have neither the figure nor these slots.
        for screen in InGameOverlay::WITH_SLOTS {
            if screen != InGameOverlay::Chest {
                equipment_slots_take_nothing(screen);
            }
        }
        let mut app = chest_open(&[], &[], None);
        let mut parts = app.world_mut().query_filtered::<(), Or<(
            With<CharacterPreview>,
            With<EquipmentSlot>,
            With<ScreenCard>,
        )>>();
        assert_eq!(parts.iter(app.world()).count(), 0);
    }

    fn equipment_slots_take_nothing(screen: InGameOverlay) {
        let stack = ItemStack::new(DIRT, 7);
        let mut app = screen_open(Inventory::default(), Some(stack.clone()));
        set_overlay(&mut app, screen);
        let mut figures = app.world_mut().query::<&CharacterPreview>();
        assert_eq!(
            figures.iter(app.world()).count(),
            1,
            "{screen:?}: the figure"
        );
        let mut slots = app.world_mut().query::<(Entity, &EquipmentSlot)>();
        let (places, kinds): (Vec<Entity>, Vec<EquipmentSlot>) = slots
            .iter(app.world())
            .map(|(at, kind)| (at, *kind))
            .unzip();
        assert_eq!(kinds, EquipmentSlot::ALL, "{screen:?}: in this order");
        for place in places {
            point_at(&mut app, None, true);
            app.world_mut()
                .entity_mut(place)
                .insert(RelativeCursorPosition {
                    cursor_over: true,
                    ..default()
                });
            click(&mut app, MouseButton::Left);
            click(&mut app, MouseButton::Right);
            assert_eq!(held(&app), Some(stack.clone()), "{screen:?}: still held");
        }
    }

    #[test]
    fn the_screens_with_slots_name_their_parts_and_nothing_else() {
        // specification/INTERFACE.md, Inventory screen, Workbench screen,
        // Furnace screen and Chest screens: the title and the labels; no label
        // under the result slot nor over the chest's slots. The look: no line
        // that says which key closes the screen. The item list has its title
        // and its field's hint, and names no item.
        let named: [(InGameOverlay, &[&str]); 4] = [
            (
                InGameOverlay::Inventory,
                &[
                    "Backpack",
                    "Character",
                    "Inventory",
                    "Items",
                    "Quick crafting",
                    "Search",
                ],
            ),
            (
                InGameOverlay::Workbench,
                &["Backpack", "Character", "Crafting", "Result", "Workbench"],
            ),
            (
                InGameOverlay::Furnace,
                &[
                    "Backpack",
                    "Character",
                    "Fuel",
                    "Furnace",
                    "Input",
                    "Result",
                    "Smelting",
                ],
            ),
            (InGameOverlay::Chest, &["Backpack", "Chest"]),
        ];
        for (screen, names) in named {
            let mut inventory = Inventory::default();
            let mut log = Some(
                ItemStack::new("wanderlands:item:log", 1)
                    .with_states(crate::blocks::state::tree_states("oak")),
            );
            inventory.click(
                Slot::Craft(0),
                &mut log,
                MouseButton::Left,
                GameMode::Survival,
            );
            assert!(inventory.get(Slot::Output).is_some(), "there is a result");
            let mut app = app_in_the_world();
            app.insert_resource(inventory);
            set_overlay(&mut app, screen);
            let mut texts = app
                .world_mut()
                .query_filtered::<&Text, Without<SlotLabel>>();
            let mut shown: Vec<&str> = texts
                .iter(app.world())
                .map(|text| text.as_str())
                .filter(|text| !text.is_empty())
                .collect();
            shown.sort_unstable();
            assert_eq!(shown, names, "{screen:?}");
        }
    }

    #[test]
    fn a_left_click_on_the_output_slot_puts_the_output_on_the_pointer() {
        // specification/ITEMS.md, The inventory screen: a left click on the
        // output slot takes the whole output onto the pointer.
        const PLANKS: &str = "wanderlands:item:planks";
        let mut inventory = Inventory::default();
        for slot in [0, 2] {
            let mut planks = Some(ItemStack::new(PLANKS, 1));
            inventory.click(
                Slot::Craft(slot),
                &mut planks,
                MouseButton::Left,
                GameMode::Survival,
            );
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

    #[test]
    fn a_shift_left_click_on_the_output_slot_crafts_until_the_logs_run_out() {
        // specification/RECIPES.md, Crafting: with 4 logs in the grid, one
        // shift click uses all 4 logs and the pointer then carries 16 planks.
        let oak = || crate::blocks::state::tree_states("oak");
        let mut inventory = Inventory::default();
        let mut logs = Some(ItemStack::new("wanderlands:item:log", 4).with_states(oak()));
        inventory.click(
            Slot::Craft(0),
            &mut logs,
            MouseButton::Left,
            GameMode::Survival,
        );
        let mut app = screen_open(inventory, None);
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        point_at(&mut app, Some(Slot::Output), true);
        click(&mut app, MouseButton::Left);
        let planks = ItemStack::new("wanderlands:item:planks", 16).with_states(oak());
        assert_eq!(held(&app), Some(planks));
        let inventory = app.world().resource::<Inventory>();
        let grid: Vec<_> = (0..4)
            .filter_map(|i| inventory.get(Slot::Craft(i)))
            .collect();
        assert!(grid.is_empty(), "the grid is empty: {grid:?}");
    }

    #[test]
    fn in_a_creative_world_the_screen_crafts_without_using_the_log_up() {
        // specification/GAME-MODES.md, Creative: crafting uses up no item, with
        // a click and with a shift click.
        let oak = || crate::blocks::state::tree_states("oak");
        let log = ItemStack::new("wanderlands:item:log", 1).with_states(oak());
        for (shift, made) in [(false, 4), (true, 64)] {
            let mut inventory = Inventory::default();
            let mut carried = Some(log.clone());
            inventory.click(
                Slot::Craft(0),
                &mut carried,
                MouseButton::Left,
                GameMode::Creative,
            );
            let mut app = screen_open(inventory, None);
            app.insert_resource(GameMode::Creative)
                .insert_resource(ButtonInput::<KeyCode>::default());
            if shift {
                app.world_mut()
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::ShiftLeft);
            }
            point_at(&mut app, Some(Slot::Output), true);
            click(&mut app, MouseButton::Left);
            let planks = ItemStack::new("wanderlands:item:planks", made).with_states(oak());
            assert_eq!(held(&app), Some(planks), "shift: {shift}");
            let inventory = app.world().resource::<Inventory>();
            assert_eq!(inventory.get(Slot::Craft(0)), Some(&log), "shift: {shift}");
        }
    }

    const RAW_IRON: &str = "wanderlands:item:raw_iron";
    const COAL: &str = "wanderlands:item:coal";
    /// Where the used furnace stands in the furnace tests.
    const FURNACE_PLACE: IVec3 = IVec3::new(3, 20, 5);

    /// The world app with the furnace screen of `furnace` open, an empty
    /// inventory and `held` on the pointer.
    fn furnace_open(furnace: Furnace, held: Option<ItemStack>) -> App {
        let mut contents = BlockContents::default();
        if let Some(placed) = contents.furnace_mut(FURNACE_PLACE) {
            *placed = furnace;
        }
        let mut app = app_in_the_world();
        app.insert_resource(Inventory::default())
            .insert_resource(HeldStack(held))
            .insert_resource(contents)
            .insert_resource(UsedBlock(FURNACE_PLACE));
        set_overlay(&mut app, InGameOverlay::Furnace);
        app
    }

    fn shown_furnace_slots(app: &mut App) -> Vec<FurnaceSlot> {
        let mut views = app.world_mut().query::<&FurnaceSlotView>();
        views.iter(app.world()).map(|v| v.0).collect()
    }

    /// The used furnace as the world holds it.
    fn used_furnace(app: &App) -> Option<Furnace> {
        let contents = app.world().resource::<BlockContents>();
        contents.furnace(FURNACE_PLACE).cloned()
    }

    /// The width of the filled part of the arrow, one for each arrow.
    fn progress_shown(app: &mut App) -> Vec<Val> {
        let mut arrows = app
            .world_mut()
            .query_filtered::<&Node, With<FurnaceProgress>>();
        arrows.iter(app.world()).map(|node| node.width).collect()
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
    fn the_arrow_fills_as_the_furnace_works_while_the_screen_is_open() {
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
            .resource_mut::<BlockContents>()
            .furnace_mut(FURNACE_PLACE)
        {
            for _ in 0..50 {
                furnace.tick(GameMode::Survival);
            }
        }
        app.update();
        assert_eq!(progress_shown(&mut app), vec![percent(25)]);
    }

    #[test]
    fn the_flame_shows_only_while_the_furnace_burns() {
        // specification/INTERFACE.md, Furnace screen.
        let mut app = furnace_open(Furnace::default(), None);
        for burn_left in [0, 2, 0] {
            if let Some(furnace) = app
                .world_mut()
                .resource_mut::<BlockContents>()
                .furnace_mut(FURNACE_PLACE)
            {
                furnace.burn_left = burn_left;
            }
            app.update();
            let mut flames = app
                .world_mut()
                .query_filtered::<&Visibility, With<FurnaceFlame>>();
            let shown: Vec<bool> = flames
                .iter(app.world())
                .map(|flame| *flame != Visibility::Hidden)
                .collect();
            assert_eq!(shown, [burn_left > 0], "burns for {burn_left} more ticks");
        }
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

    /// Where the used chest of the tests below stands.
    const CHEST_PLACE: IVec3 = IVec3::new(4, 64, 4);
    /// Where the lower half stands when it is a large one.
    const LOWER_PLACE: IVec3 = IVec3::new(5, 64, 4);

    /// The world app with the chest screen open, the stacks `chest` in the
    /// first slots of the chest, `own` in those of the hotbar, and `held` on
    /// the pointer.
    fn chest_open(chest: &[ItemStack], own: &[ItemStack], held: Option<ItemStack>) -> App {
        let mut contents = BlockContents::default();
        if let Some(placed) = contents.chest_mut(CHEST_PLACE) {
            for (slot, stack) in placed.slots.iter_mut().zip(chest) {
                *slot = Some(stack.clone());
            }
        }
        let mut inventory = Inventory::default();
        for stack in own {
            inventory.add(stack);
        }
        let mut app = app_in_the_world();
        app.insert_resource(inventory)
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(HeldStack(held))
            .insert_resource(contents)
            .insert_resource(UsedChest(ChestPlaces::single(CHEST_PLACE)));
        set_overlay(&mut app, InGameOverlay::Chest);
        app
    }

    /// [`chest_open`] with a large chest, whose upper half holds `upper` and
    /// whose lower half `lower`, each from its first slot.
    fn large_chest_open(upper: &[ItemStack], lower: &[ItemStack], own: &[ItemStack]) -> App {
        let mut app = chest_open(upper, own, None);
        set_overlay(&mut app, InGameOverlay::None);
        let mut contents = app.world_mut().resource_mut::<BlockContents>();
        if let Some(placed) = contents.chest_mut(LOWER_PLACE) {
            for (slot, stack) in placed.slots.iter_mut().zip(lower) {
                *slot = Some(stack.clone());
            }
        }
        app.insert_resource(UsedChest(ChestPlaces {
            upper: CHEST_PLACE,
            lower: Some(LOWER_PLACE),
        }));
        set_overlay(&mut app, InGameOverlay::Chest);
        app
    }

    /// What the slot `slot` of the used chest holds.
    fn in_chest(app: &App, slot: usize) -> Option<ItemStack> {
        in_half(app, CHEST_PLACE, slot)
    }

    /// What the slot `slot` of the chest block at `place` holds.
    fn in_half(app: &App, place: IVec3, slot: usize) -> Option<ItemStack> {
        let contents = app.world().resource::<BlockContents>();
        contents.chest(place)?.slots.get(slot)?.clone()
    }

    fn own(app: &App, slot: Slot) -> Option<ItemStack> {
        app.world().resource::<Inventory>().get(slot).cloned()
    }

    /// Puts the mouse pointer over the chest's slot `slot` and nowhere else.
    fn point_at_chest(app: &mut App, slot: Option<usize>) {
        point_at(app, None, true);
        let mut views = app
            .world_mut()
            .query::<(&ChestSlotView, &mut RelativeCursorPosition)>();
        for (view, mut cursor) in views.iter_mut(app.world_mut()) {
            cursor.cursor_over = Some(view.0) == slot;
        }
    }

    /// A left click with shift held on the slot under the pointer.
    fn shift_click(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        click(app, MouseButton::Left);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::ShiftLeft);
    }

    #[test]
    fn the_chest_screen_shows_the_27_slots_of_the_chest_and_what_they_hold() {
        // specification/INTERFACE.md, Chest screens; game-mechanics/BLOCKS.md,
        // Blocks: properties: a chest holds 27 slots.
        let mut app = chest_open(&[ItemStack::new(COAL, 12)], &[], None);
        app.update();
        let mut views = app.world_mut().query::<(&ChestSlotView, &Children)>();
        let shown: Vec<(usize, Vec<Entity>)> = views
            .iter(app.world())
            .map(|(view, children)| (view.0, children.iter().collect()))
            .collect();
        let slots: Vec<usize> = shown.iter().map(|(slot, _)| *slot).collect();
        assert_eq!(slots, (0..27).collect::<Vec<_>>());
        for (slot, children) in shown {
            let labels: Vec<&str> = children
                .iter()
                .filter(|&&child| app.world().get::<SlotLabel>(child).is_some())
                .filter_map(|&child| app.world().get::<Text>(child))
                .map(|text| text.as_str())
                .collect();
            let wanted = match slot {
                0 => slot_label(COAL, 12, false),
                _ => String::new(),
            };
            assert_eq!(labels, [wanted.as_str()], "slot {slot}");
        }
        let others = shown_slots(&mut app)
            .into_iter()
            .filter(|slot| matches!(slot, Slot::Craft(_) | Slot::Output));
        assert_eq!(others.count(), 0, "no crafting grid");
    }

    #[test]
    fn clicks_move_items_into_the_chest_and_out_of_it_and_it_keeps_them() {
        // specification/BLOCKS.md, Chest: the player moves items between the
        // chest and the inventory; the items stay in the chest.
        let mut app = chest_open(&[], &[], Some(ItemStack::new(COAL, 5)));
        point_at_chest(&mut app, Some(26));
        click(&mut app, MouseButton::Right);
        assert_eq!(in_chest(&app, 26), Some(ItemStack::new(COAL, 1)));
        assert_eq!(held(&app), Some(ItemStack::new(COAL, 4)));
        click(&mut app, MouseButton::Left);
        assert_eq!(in_chest(&app, 26), Some(ItemStack::new(COAL, 5)));
        assert_eq!(held(&app), None);
        set_overlay(&mut app, InGameOverlay::None);
        assert_eq!(in_chest(&app, 26), Some(ItemStack::new(COAL, 5)), "kept");
        set_overlay(&mut app, InGameOverlay::Chest);
        point_at_chest(&mut app, Some(26));
        click(&mut app, MouseButton::Left);
        assert_eq!(in_chest(&app, 26), None);
        assert_eq!(held(&app), Some(ItemStack::new(COAL, 5)));
        point_at_chest(&mut app, None);
        point_at(&mut app, Some(Slot::Grid(3)), true);
        click(&mut app, MouseButton::Left);
        assert_eq!(own(&app, Slot::Grid(3)), Some(ItemStack::new(COAL, 5)));
        assert_eq!(drop_requests(&mut app), 0);
    }

    #[test]
    fn a_shift_click_moves_a_whole_stack_into_the_chest_and_out_of_it() {
        // Issue #1003: items move both ways, with a shift click too.
        let mut app = chest_open(&[], &[ItemStack::new(COAL, 40)], None);
        point_at(&mut app, Some(Slot::Hotbar(0)), true);
        shift_click(&mut app);
        assert_eq!(own(&app, Slot::Hotbar(0)), None);
        assert_eq!(in_chest(&app, 0), Some(ItemStack::new(COAL, 40)));
        assert_eq!(held(&app), None, "nothing on the pointer");
        point_at_chest(&mut app, Some(0));
        shift_click(&mut app);
        assert_eq!(in_chest(&app, 0), None);
        assert_eq!(own(&app, Slot::Hotbar(0)), Some(ItemStack::new(COAL, 40)));
        assert_eq!(held(&app), None, "nothing on the pointer");
    }

    #[test]
    fn a_large_chest_shows_54_slots_the_upper_half_first() {
        // specification/INTERFACE.md, Chest screens: the title and the rows;
        // specification/BLOCKS.md, Chest: its upper rows are one half.
        let mut app =
            large_chest_open(&[ItemStack::new(COAL, 12)], &[ItemStack::new(COAL, 7)], &[]);
        app.update();
        let mut texts = app.world_mut().query::<&Text>();
        let texts: Vec<String> = texts.iter(app.world()).map(|text| text.0.clone()).collect();
        assert!(texts.iter().any(|text| text == "Large chest"), "{texts:?}");
        assert!(!texts.iter().any(|text| text == "Chest"), "{texts:?}");
        let mut views = app.world_mut().query::<(&ChestSlotView, &Children)>();
        let shown: Vec<(usize, String)> = views
            .iter(app.world())
            .map(|(view, children)| {
                let labels = children
                    .iter()
                    .filter(|&child| app.world().get::<SlotLabel>(child).is_some())
                    .filter_map(|child| app.world().get::<Text>(child));
                (view.0, labels.map(|text| text.0.clone()).collect())
            })
            .collect();
        let wanted: Vec<(usize, String)> = (0..54)
            .map(|slot| {
                let label = match slot {
                    0 => slot_label(COAL, 12, false),
                    27 => slot_label(COAL, 7, false),
                    _ => String::new(),
                };
                (slot, label)
            })
            .collect();
        assert_eq!(shown, wanted);
    }

    #[test]
    fn clicks_in_the_lower_rows_of_a_large_chest_change_its_other_half() {
        // specification/BLOCKS.md, Chest: either half keeps its own items.
        let mut app = large_chest_open(&[], &[ItemStack::new(COAL, 7)], &[]);
        point_at_chest(&mut app, Some(27));
        click(&mut app, MouseButton::Left);
        assert_eq!(held(&app), Some(ItemStack::new(COAL, 7)));
        assert_eq!(in_half(&app, LOWER_PLACE, 0), None);
        point_at_chest(&mut app, Some(53));
        click(&mut app, MouseButton::Left);
        assert_eq!(held(&app), None);
        assert_eq!(
            in_half(&app, LOWER_PLACE, 26),
            Some(ItemStack::new(COAL, 7))
        );
        shift_click(&mut app);
        assert_eq!(in_half(&app, LOWER_PLACE, 26), None);
        assert_eq!(own(&app, Slot::Hotbar(0)), Some(ItemStack::new(COAL, 7)));
    }

    #[test]
    fn a_shift_click_fills_the_stacks_of_both_halves_before_an_empty_slot() {
        // specification/BLOCKS.md, Chest: two halves are one large chest.
        let mut app = large_chest_open(
            &[ItemStack::new(DIRT, 1)],
            &[ItemStack::new(COAL, 60)],
            &[ItemStack::new(COAL, 10)],
        );
        point_at(&mut app, Some(Slot::Hotbar(0)), true);
        shift_click(&mut app);
        assert_eq!(own(&app, Slot::Hotbar(0)), None);
        assert_eq!(
            in_half(&app, LOWER_PLACE, 0),
            Some(ItemStack::new(COAL, 64))
        );
        assert_eq!(in_chest(&app, 0), Some(ItemStack::new(DIRT, 1)));
        assert_eq!(in_chest(&app, 1), Some(ItemStack::new(COAL, 6)));
    }

    #[test]
    fn what_a_shift_click_has_no_room_for_stays_in_its_slot() {
        // No move loses an item.
        let full = vec![ItemStack::new(COAL, 60); 27];
        let mut app = chest_open(&full, &[ItemStack::new(DIRT, 9)], None);
        point_at(&mut app, Some(Slot::Hotbar(0)), true);
        shift_click(&mut app);
        assert_eq!(own(&app, Slot::Hotbar(0)), Some(ItemStack::new(DIRT, 9)));

        let own_full = vec![ItemStack::new(DIRT, 64); 35];
        let mut app = chest_open(&full, &own_full, None);
        app.world_mut()
            .resource_mut::<Inventory>()
            .add(&ItemStack::new(COAL, 50));
        point_at_chest(&mut app, Some(4));
        shift_click(&mut app);
        assert_eq!(in_chest(&app, 4), Some(ItemStack::new(COAL, 46)));
        assert_eq!(own(&app, Slot::Grid(26)), Some(ItemStack::new(COAL, 64)));
    }

    #[test]
    fn what_the_screens_with_slots_share_stays_in_its_place_from_one_to_another() {
        // specification/INTERFACE.md, Screens with slots: one panel, the same
        // size in the same place, and the parts they share stay where they are;
        // Furnace screen: the result slot is where the workbench has it.
        // Chest screens: the chest's own slots are in the place of the top row.
        // Inventory screen: the inventory and the item list are centred together,
        // so there the panel, and all it holds with it, stands further left by
        // half the room of the list, and nothing else moves.
        // game-mechanics/INTERFACE.md, Interface: screens: 564 by 610; the list
        // 288 wide, 12 from the panel. The panel ends where the centred large
        // chest does, which is 702 high, or 16 lower than the window where that
        // is less.
        use crate::menu::{laid_out_menu, place_of};
        use crate::storage::DataFolder;
        // The same but for the rounding of the numbers, far below a pixel.
        let same = |one: Option<(Rect, f32)>, other: Option<(Rect, f32)>| {
            one.zip(other).is_some_and(|((one, _), (other, _))| {
                one.min.abs_diff_eq(other.min, 0.01) && one.max.abs_diff_eq(other.max, 0.01)
            })
        };
        let smallest = crate::app::SMALLEST_WINDOW;
        for (size, bottom) in [
            (smallest, Some(600.0 - 8.0)),
            (Vec2::new(1280.0, 720.0), Some((720.0 + 702.0) / 2.0)),
            // Wide, but too low for the panels at full size.
            (Vec2::new(1280.0, 600.0), Some(600.0 - 8.0)),
            // Too narrow for the item list, and high enough for every panel. No
            // spec says how large the large chest is drawn here.
            (Vec2::new(smallest.x, 1000.0), None),
        ] {
            let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-worlds"));
            let mut app = laid_out_menu(1.0, size, folder);
            app.add_sub_state::<PauseState>()
                .add_sub_state::<InGameOverlay>()
                .add_plugins((InventoryScreenPlugin, HotbarPlugin));
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::InGame);
            app.update();
            let mut first = None;
            let mut results = Vec::new();
            for (screen, title) in [
                (InGameOverlay::Inventory, INVENTORY_TITLE),
                (InGameOverlay::Workbench, WORKBENCH_TITLE),
                (InGameOverlay::Furnace, FURNACE_TITLE),
            ] {
                set_overlay(&mut app, screen);
                app.update();
                app.update();
                let app = &mut app;
                let text = |app: &mut App, wanted: &str| place_of::<Text>(app, |t| t.0 == wanted);
                // The titles are not equally long: each begins at one point.
                let title = text(app, title)
                    .map(|(place, height)| (Rect::from_corners(place.min, place.min), height));
                let mut parts = vec![
                    ("the title", title),
                    ("the panel", place_of::<InventoryPanel>(app, |_| true)),
                    ("the figure", place_of::<CharacterPreview>(app, |_| true)),
                    ("the card", place_of::<ScreenCard>(app, |_| true)),
                    ("the figure's label", text(app, CHARACTER_LABEL)),
                    ("the backpack's label", text(app, BACKPACK_LABEL)),
                ];
                for slot in EquipmentSlot::ALL {
                    parts.push((
                        "an equipment slot",
                        place_of::<EquipmentSlot>(app, |found| *found == slot),
                    ));
                }
                for slot in (0..GRID_COLUMNS * GRID_ROWS).map(Slot::Grid) {
                    let place = place_of::<SlotView>(app, |found| found.0 == slot);
                    parts.push(("a slot of the backpack", place));
                }
                for slot in (0..HOTBAR_SLOTS).map(Slot::Hotbar) {
                    let place = place_of::<SlotView>(app, |found| found.0 == slot);
                    parts.push(("a slot of the hotbar", place));
                }
                for (name, place) in &parts {
                    assert!(place.is_some(), "{screen:?} shows {name}");
                }
                if size.y == 720.0 {
                    let panel = parts[1].1.map(|(place, _)| place.size());
                    assert_eq!(panel, Some(Vec2::new(564.0, 610.0)), "{screen:?}");
                }
                if let Some(bottom) = bottom {
                    let ends = parts[1].1.map_or(0.0, |(place, _)| place.max.y);
                    assert!((ends - bottom).abs() <= 1.0, "{screen:?} at {size}: {ends}");
                }
                if screen == InGameOverlay::Inventory {
                    let wide = parts[1].1.map_or(0.0, |(place, _)| place.width());
                    let further_left = (12.0 + 288.0) / 2.0 * wide / 564.0;
                    for (place, _) in parts.iter_mut().filter_map(|(_, place)| place.as_mut()) {
                        place.min.x += further_left;
                        place.max.x += further_left;
                    }
                }
                let first = first.get_or_insert_with(|| parts.clone());
                for ((name, place), (_, before)) in parts.iter().zip(first) {
                    assert!(
                        same(*place, *before),
                        "{name} of {screen:?} at {size}: {place:?}, was {before:?}"
                    );
                }
                results.push(match screen {
                    InGameOverlay::Furnace => {
                        place_of::<FurnaceSlotView>(app, |found| found.0 == FurnaceSlot::Output)
                    }
                    _ => place_of::<SlotView>(app, |found| found.0 == Slot::Output),
                });
            }
            assert!(
                same(results[1], results[2]),
                "the result slot at {size}: {results:?}"
            );

            // The chest's panel is lower and ends where the others do, but for
            // the rounding of its place to whole pixels.
            let near = |one: Rect, other: Rect| {
                one.min.abs_diff_eq(other.min, 1.0) && one.max.abs_diff_eq(other.max, 1.0)
            };
            // game-mechanics/INTERFACE.md, Interface: screens: 564 wide.
            let first = first.unwrap_or_default();
            set_overlay(&mut app, InGameOverlay::Chest);
            app.update();
            app.update();
            let app = &mut app;
            let label = place_of::<Text>(app, |t| t.0 == BACKPACK_LABEL);
            let slots = (0..GRID_COLUMNS * GRID_ROWS)
                .map(Slot::Grid)
                .chain((0..HOTBAR_SLOTS).map(Slot::Hotbar))
                .map(|slot| place_of::<SlotView>(app, |found| found.0 == slot));
            let there: Vec<_> = std::iter::once(label).chain(slots).collect();
            let before = first
                .iter()
                .filter(|(name, _)| name.contains("backpack") || name.contains("hotbar"));
            assert_eq!(there.len(), before.clone().count());
            for (place, (name, before)) in there.iter().zip(before) {
                let [place, before] = [place, before].map(|found| found.unwrap_or_default().0);
                assert!(
                    near(place, before),
                    "{name} of the chest at {size}: {place:?}, was {before:?}"
                );
            }
            let panel = place_of::<InventoryPanel>(app, |_| true)
                .unwrap_or_default()
                .0;
            let other = first[1].1.unwrap_or_default().0;
            assert!(
                panel.max.abs_diff_eq(other.max, 1.0),
                "{panel:?}, {other:?}"
            );
            assert!((panel.min.x - other.min.x).abs() < 0.01);
            if size.y == 720.0 {
                assert_eq!(panel.size(), Vec2::new(564.0, 528.0));
            }
            // Its slots stand over the backpack's, column by column.
            for slot in 0..CHEST_SLOTS {
                let own = there[1 + slot].unwrap_or_default().0;
                let chest = place_of::<ChestSlotView>(app, |found| found.0 == slot);
                let chest = chest.unwrap_or_default().0;
                assert!((chest.min.x - own.min.x).abs() < 0.01, "{slot}: {chest:?}");
                assert!(chest.max.y < own.min.y, "{slot}: {chest:?}, {own:?}");
                assert!((chest.width() - own.width()).abs() < 0.01);
            }

            // A large chest is in the middle of the window, 564 by 702, and ends
            // where a single chest does. Its lowest row is where that one's is,
            // but in a window too low for it, where only it is drawn smaller.
            let last = place_of::<ChestSlotView>(app, |found| found.0 == CHEST_SLOTS - 1);
            app.insert_resource(UsedChest(ChestPlaces {
                upper: CHEST_PLACE,
                lower: Some(LOWER_PLACE),
            }));
            set_overlay(app, InGameOverlay::None);
            set_overlay(app, InGameOverlay::Chest);
            app.update();
            app.update();
            let large_last = place_of::<ChestSlotView>(app, |found| found.0 == 2 * CHEST_SLOTS - 1);
            if size.y >= 702.0 + 2.0 * 8.0 {
                assert!(
                    near(large_last.unwrap_or_default().0, last.unwrap_or_default().0),
                    "at {size}: {large_last:?}, {last:?}"
                );
            }
            let large = place_of::<InventoryPanel>(app, |_| true)
                .unwrap_or_default()
                .0;
            assert!(
                (large.max.y - panel.max.y).abs() <= 1.0 && large.min.y >= 7.0,
                "at {size}: {large:?}, {panel:?}"
            );
            assert!(large.center().abs_diff_eq(size / 2.0, 1.0), "{large:?}");
            if size.y == 720.0 {
                assert_eq!(large.size(), Vec2::new(564.0, 702.0));
            }
        }
    }

    #[test]
    fn the_hotbar_moves_from_the_bottom_of_the_screen_into_the_panel_and_back() {
        // specification/INTERFACE.md, Hotbar and status bars, and Screens with
        // slots: the hotbar is the lowest row inside the panel, and neither it
        // nor its bars show at the bottom of the screen; they have one size at
        // every time they show. game-mechanics/INTERFACE.md, Interface: screens:
        // the row is 12 below the backpack, and 8 are left above and below.
        use crate::hud::{
            air_bar::{AirBar, AirBarPlugin},
            hotbar::HotbarPanel,
            vitals::{Vital, VitalBar, VitalsPlugin},
        };
        use crate::menu::{inside, laid_out_menu, place_of};
        use crate::storage::DataFolder;
        let smallest = crate::app::SMALLEST_WINDOW;
        let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-worlds"));
        let mut app = laid_out_menu(1.0, smallest, folder);
        app.add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((
                InventoryScreenPlugin,
                HotbarPlugin,
                VitalsPlugin,
                AirBarPlugin,
            ))
            .insert_resource(NextState::Pending(AppState::InGame));
        // Of the hotbar, the bars and the place of the air bar.
        let at_the_bottom = |app: &mut App| {
            [
                place_of::<HotbarPanel>(app, |_| true),
                place_of::<VitalBar>(app, |bar| bar.0 == Vital::Health),
                place_of::<VitalBar>(app, |bar| bar.0 == Vital::Hunger),
                place_of::<AirBar>(app, |_| true),
            ]
        };
        set_overlay(&mut app, InGameOverlay::None);
        let in_play = at_the_bottom(&mut app);
        assert!(in_play.iter().all(Option::is_some), "during play");
        let room = Rect::from_corners(Vec2::ZERO, smallest).inflate(-8.0);
        for screen in InGameOverlay::WITH_SLOTS {
            set_overlay(&mut app, screen);
            app.update();
            assert_eq!(at_the_bottom(&mut app), [None; 4], "{screen:?}");
            let panel = place_of::<InventoryPanel>(&mut app, |_| true).unwrap_or_default();
            assert!(inside(panel.0, room), "{screen:?}: {panel:?}");
            let scale = panel.0.width() / PANEL.x;
            for column in 0..HOTBAR_SLOTS {
                let mut slot = |slot| {
                    let place = place_of::<SlotView>(&mut app, |view| view.0 == slot);
                    place.map(|(place, _)| place).unwrap_or_default()
                };
                let above = slot(Slot::Grid(2 * GRID_COLUMNS + column));
                let slot = slot(Slot::Hotbar(column));
                assert!(inside(slot, panel.0), "{screen:?}: {slot:?}");
                assert!(
                    slot.size().abs_diff_eq(above.size(), 0.01),
                    "{screen:?}: as large as the backpack's"
                );
                let off = slot.min - Vec2::new(above.min.x, above.max.y + 12.0 * scale);
                assert!(off.abs().max_element() < 0.1, "{screen:?}: off by {off}");
            }
            set_overlay(&mut app, InGameOverlay::None);
            assert_eq!(at_the_bottom(&mut app), in_play, "after {screen:?}");
        }
    }
}

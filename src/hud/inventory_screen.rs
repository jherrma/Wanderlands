//! The inventory screen: a glass panel in the middle of the screen with the
//! player's figure and the equipment slots, the backpack (the grid of 3 rows
//! of 9 slots; `specification/ITEMS.md`, The inventory screen), and quick crafting: the 2 by 2 crafting grid with its
//! output slot (`specification/RECIPES.md`, Crafting). Its look is in
//! `specification/INTERFACE.md`, Inventory screen. E opens and closes it
//! (`crate::inventory`); Escape closes it and opens the in-game menu
//! (`crate::menu::pause_menu`). The hotbar of the heads-up display stays below
//! the panel and serves this screen and the next two ([`super::hotbar`]).
//!
//! It is an in-game overlay: the world goes on behind it and stays visible
//! around the panel ([`InGameOverlay`]).
//!
//! The workbench screen has the figure, the equipment slots and the workbench's
//! 3 by 3 crafting grid in a row above the same backpack
//! (`specification/INTERFACE.md`, Workbench screen). Using a workbench opens it (`crate::player::placing`), and E or Escape closes it as they
//! close the inventory screen.
//!
//! The furnace screen has the used furnace's three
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

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

use crate::app_state::{InGameOverlay, UsedBlock, slots_open};
use crate::assets::lookup::AssetLookup;
use crate::blocks::kinds::furnace::{Furnace, FurnaceSlot};
use crate::blocks::kinds::workbench::{GRID_HEIGHT, GRID_WIDTH};
use crate::inventory::pointer::{DropHeldStack, HeldStack};
use crate::inventory::{CRAFTING_SIZE, GRID_COLUMNS, GRID_ROWS, Inventory, Slot};
use crate::menu::fit::{WINDOW_ROOM, fit_window, full_size};
use crate::menu::submenu::panel_over;
use crate::player::cursor::{hold_cursor_in_play, release_cursor};
use crate::save::load::ChunkStore;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    CARD_CORNER, Edge, Fill, PANEL_PADDING, Paint, SPACE_BUTTONS, TextStyle, Tint, soft_shadow,
};

use super::character::{EquipmentSlot, character_preview, equipment_slot};
use super::hotbar::{HOTBAR_LAYER, HOTBAR_TOP, HotbarPanel, hotbar_row};
use super::slots::{
    ICON_SIZE, ItemIcons, PLATE_INSET, SLOT_GAP, SLOT_SIZE, SlotIcon, SlotLabel, SlotLabels,
    SlotPictures, SlotView, count_plate, show_stack, sized_slot_view, slot_frame, slot_view,
};
use super::status_bar::{BARS_TOP, status_picture};

/// The title of the inventory screen.
pub const INVENTORY_TITLE: &str = "Inventory";
/// The title of the workbench screen.
pub const WORKBENCH_TITLE: &str = "Workbench";
/// The title of the furnace screen (`FEATURE-NAMES.md`).
pub const FURNACE_TITLE: &str = "Furnace";
/// The small labels over the parts of the screens (`FEATURE-NAMES.md`).
pub const CHARACTER_LABEL: &str = "Character";
pub const EQUIPMENT_LABEL: &str = "Equipment";
pub const BACKPACK_LABEL: &str = "Backpack";
pub const QUICK_CRAFTING_LABEL: &str = "Quick crafting";
pub const CRAFTING_LABEL: &str = "Crafting";
pub const RESULT_LABEL: &str = "Result";
/// The sign between the furnace's slots. Placeholder art.
const FURNACE_ARROW: &str = "->";
/// The height of the furnace's progress bar. Placeholder art.
const PROGRESS_HEIGHT: f32 = 8.0;

/// The room from the top of the title to the parts under it, and from the top
/// of a part's label to the part; the room above a label that stands under
/// another part. These and the sizes below that name no other source are
/// measured from the approved mockups (`assets-src/ui-mockups/`).
const TITLE_ROOM: f32 = 44.0;
const WORKBENCH_TITLE_ROOM: f32 = 40.0;
const LABEL_ROOM: f32 = 24.0;
const ABOVE_LABEL: f32 = 14.0;
/// The width of the backpack.
const BACKPACK_WIDTH: f32 = row_width(GRID_COLUMNS);
/// The gap between the equipment slots side by side
/// (`game-mechanics/INTERFACE.md`, Interface: shapes).
const EQUIPMENT_GAP: f32 = 8.0;
/// The preview of the player's figure, as wide as the row of equipment slots
/// under it.
const CHARACTER: Vec2 = Vec2::new(
    EquipmentSlot::ALL.len() as f32 * (SLOT_SIZE + EQUIPMENT_GAP) - EQUIPMENT_GAP,
    236.0,
);
/// The card of quick crafting: its size, its edge, the room above the grid and
/// the room above and below the arrow.
const QUICK_CRAFTING: Vec2 = Vec2::new(150.0, 326.0);
const CARD_EDGE: f32 = 1.0;
const CARD_PADDING: f32 = 20.0;
const AROUND_ARROW: f32 = 16.0;
const ARROW_DOWN: Vec2 = Vec2::new(28.0, 30.0);
/// The result slot of quick crafting (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
const QUICK_RESULT_SIZE: f32 = 64.0;
/// The parts of the workbench's top row, all as high as its column of
/// equipment slots, and the room between them (`game-mechanics/INTERFACE.md`,
/// Interface: screens).
const WORKBENCH_CHARACTER: Vec2 = Vec2::new(118.0, row_width(EquipmentSlot::ALL.len()));
const WORKBENCH_CRAFTING: Vec2 = Vec2::new(326.0, WORKBENCH_CHARACTER.y);
const WORKBENCH_PARTS_GAP: f32 = 10.0;
/// The room between the top row and the label of the backpack.
const BELOW_TOP_ROW: f32 = 20.0;
const ARROW_RIGHT: Vec2 = Vec2::new(34.0, 28.0);
/// The result slot of the workbench (`game-mechanics/INTERFACE.md`, Interface:
/// shapes), and how far above it the top of its label is.
const WORKBENCH_RESULT_SIZE: f32 = 72.0;
const RESULT_LABEL_ABOVE: f32 = 26.0;
/// The shadow below the carried stack: its size, how far its middle is below
/// the top of the item's picture, how dark it is, and how wide its soft edge
/// is to either side.
const CARRIED_SHADOW: Vec2 = Vec2::new(36.0, 14.0);
const CARRIED_SHADOW_MIDDLE: f32 = 31.0;
const CARRIED_SHADOW_OPACITY: f32 = 0.25;
const CARRIED_SHADOW_SOFT: f32 = 5.0;

/// The inventory's panel: three columns, as far apart as its padding is wide.
const INVENTORY: Vec2 = Vec2::new(
    CHARACTER.x + BACKPACK_WIDTH + QUICK_CRAFTING.x + 4.0 * PANEL_PADDING,
    442.0,
);
/// The panel of the workbench (`game-mechanics/INTERFACE.md`, Interface:
/// screens).
const WORKBENCH: Vec2 = Vec2::new(BACKPACK_WIDTH + 2.0 * PANEL_PADDING, 546.0);
/// The panel of the furnace, as wide, and the most room its height takes: 402
/// for what it holds, and 2 for the panel's edge, which is never thinner than a
/// pixel when the panel is drawn smaller.
const FURNACE: Vec2 = Vec2::new(WORKBENCH.x, 404.0);

/// The room at the bottom of the screen that the hotbar and its status bars
/// take. The place of the air bar counts while it does not show too, so that the
/// panel does not move when it comes and goes.
const HOTBAR_ROOM: f32 = HOTBAR_TOP + BARS_TOP;

/// The width of `slots` slots side by side.
const fn row_width(slots: usize) -> f32 {
    slots as f32 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP
}

/// The window a screen needs to show its `panel` whole, in interface units,
/// with the same room above it and between it and the bars over the hotbar.
const fn window_for(panel: Vec2) -> Vec2 {
    Vec2::new(
        panel.x + 2.0 * WINDOW_ROOM,
        panel.y + 2.0 * WINDOW_ROOM + HOTBAR_ROOM,
    )
}

/// The panel of the inventory screen.
#[derive(Component, Debug)]
pub struct InventoryPanel;

/// The root of the inventory screen.
#[derive(Component, Debug)]
pub struct InventoryScreen;

/// The stack on the pointer, drawn where the pointer is.
#[derive(Component, Debug)]
pub struct HeldStackView;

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
            .add_systems(
                OnExit(InGameOverlay::Inventory),
                (hold_cursor_in_play, full_size),
            )
            .add_systems(
                OnEnter(InGameOverlay::Workbench),
                (spawn_workbench_screen, release_cursor),
            )
            .add_systems(
                OnExit(InGameOverlay::Workbench),
                (hold_cursor_in_play, full_size),
            )
            .add_systems(
                OnEnter(InGameOverlay::Furnace),
                (spawn_furnace_screen, release_cursor),
            )
            .add_systems(
                OnExit(InGameOverlay::Furnace),
                (hold_cursor_in_play, full_size),
            )
            .add_systems(
                Update,
                (
                    fit_window(window_for(INVENTORY)).run_if(in_state(InGameOverlay::Inventory)),
                    fit_window(window_for(WORKBENCH)).run_if(in_state(InGameOverlay::Workbench)),
                    fit_window(window_for(FURNACE)).run_if(furnace_shown),
                    (click_slots, follow_pointer, show_held_stack)
                        .chain()
                        .run_if(slots_open),
                    show_furnace.after(click_slots).run_if(furnace_shown),
                ),
            );
    }
}

/// True while the furnace screen is open.
fn furnace_shown(overlay: Option<Res<State<InGameOverlay>>>) -> bool {
    overlay.is_some_and(|overlay| *overlay.get() == InGameOverlay::Furnace)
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

    fn figure(&mut self) -> Handle<Image> {
        self.picture("wanderlands:ui/figure")
    }

    /// Every equipment slot with its outline.
    fn outlines(&mut self) -> [(EquipmentSlot, Handle<Image>); 4] {
        EquipmentSlot::ALL.map(|slot| (slot, self.picture(slot.outline())))
    }
}

/// Spawns the inventory screen: the player's figure and the equipment slots at
/// the left, the backpack in the middle, quick crafting at the
/// right (`specification/INTERFACE.md`, Inventory screen).
fn spawn_inventory_screen(commands: Commands, mut pictures: ScreenPictures) {
    let arrow = pictures.picture("wanderlands:ui/arrow_down");
    let figure = pictures.figure();
    let outlines = pictures.outlines();
    spawn_screen(
        commands,
        InGameOverlay::Inventory,
        (INVENTORY_TITLE, TITLE_ROOM),
        (INVENTORY.x, px(INVENTORY.y)),
        |panel| {
            panel.spawn(row(PANEL_PADDING)).with_children(|columns| {
                columns.spawn(column()).with_children(|left| {
                    left.spawn(part_label(CHARACTER_LABEL, 0.0));
                    left.spawn(character_preview(CHARACTER, figure));
                    left.spawn(part_label(EQUIPMENT_LABEL, ABOVE_LABEL));
                    left.spawn(row(EQUIPMENT_GAP))
                        .with_children(|slots| spawn_equipment(slots, outlines));
                });
                columns.spawn(column()).with_children(spawn_backpack);
                columns.spawn(column()).with_children(|right| {
                    right.spawn(part_label(QUICK_CRAFTING_LABEL, 0.0));
                    right
                        .spawn(quick_crafting_card())
                        .with_children(|card| spawn_quick_crafting(card, arrow));
                });
            });
        },
    );
}

/// Spawns the workbench screen: the player's figure, the column of equipment
/// slots and the crafting card in one row, and the backpack below them
/// (`specification/INTERFACE.md`, Workbench screen).
fn spawn_workbench_screen(commands: Commands, mut pictures: ScreenPictures) {
    let arrow = pictures.picture("wanderlands:ui/arrow_right");
    let figure = pictures.figure();
    let outlines = pictures.outlines();
    spawn_screen(
        commands,
        InGameOverlay::Workbench,
        (WORKBENCH_TITLE, WORKBENCH_TITLE_ROOM),
        (WORKBENCH.x, px(WORKBENCH.y)),
        |panel| {
            panel
                .spawn(Node {
                    margin: UiRect::bottom(px(BELOW_TOP_ROW)),
                    ..row(WORKBENCH_PARTS_GAP)
                })
                .with_children(|top| {
                    top.spawn(column()).with_children(|left| {
                        left.spawn(part_label(CHARACTER_LABEL, 0.0));
                        left.spawn(character_preview(WORKBENCH_CHARACTER, figure));
                    });
                    // The slots have no label: they start where the parts
                    // beside them do.
                    top.spawn(Node {
                        margin: UiRect::top(px(LABEL_ROOM)),
                        row_gap: px(SLOT_GAP),
                        ..column()
                    })
                    .with_children(|slots| spawn_equipment(slots, outlines));
                    top.spawn(column()).with_children(|right| {
                        right.spawn(part_label(CRAFTING_LABEL, 0.0));
                        right
                            .spawn(crafting_card())
                            .with_children(|card| spawn_crafting(card, arrow));
                    });
                });
            spawn_backpack(panel);
        },
    );
}

/// Spawns the furnace screen: its slots above the backpack. Placeholder
/// layout: no spec places the furnace's slots.
fn spawn_furnace_screen(commands: Commands) {
    spawn_screen(
        commands,
        InGameOverlay::Furnace,
        (FURNACE_TITLE, TITLE_ROOM),
        (FURNACE.x, auto()),
        |panel| {
            panel
                .spawn(Node {
                    align_self: AlignSelf::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::bottom(px(SPACE_BUTTONS)),
                    ..row(SPACE_BUTTONS)
                })
                .with_children(spawn_furnace_slots);
            spawn_backpack(panel);
        },
    );
}

/// Spawns the screen of `overlay`, with a panel of the size `width` and
/// `height`: its title, `title_room` high, and under it what `parts` spawns.
fn spawn_screen(
    mut commands: Commands,
    overlay: InGameOverlay,
    (title, title_room): (&str, f32),
    (width, height): (f32, Val),
    parts: impl FnOnce(&mut ChildSpawnerCommands),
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
                // The panel stands in the room above the hotbar and its bars.
                padding: UiRect::bottom(px(HOTBAR_ROOM)),
                ..default()
            },
            Fill(Paint::BehindSlots),
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    InventoryPanel,
                    RelativeCursorPosition::default(),
                    panel_over(Paint::BehindSlots, width, height),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(title),
                        interface_text(TextStyle::PanelTitle),
                        Node {
                            height: px(title_room),
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    parts(panel);
                });
            screen.spawn(carried_stack());
        });
}

/// The stack on the pointer: the item's picture with its shadow below it and
/// its count at the lower right (`specification/INTERFACE.md`, Carried stack).
fn carried_stack() -> impl Bundle {
    (
        HeldStackView,
        // Over the panel and the hotbar.
        GlobalZIndex(HOTBAR_LAYER.0 + 1),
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

/// Spawns the four equipment slots, each with its outline.
fn spawn_equipment(
    parent: &mut ChildSpawnerCommands,
    outlines: [(EquipmentSlot, Handle<Image>); 4],
) {
    for (slot, outline) in outlines {
        parent.spawn(equipment_slot(slot, outline));
    }
}

/// The small label of a part of the screen, `above` below what stands over it.
fn part_label(label: &str, above: f32) -> impl Bundle {
    (
        Text::new(label),
        painted_text(TextStyle::Label, Paint::SecondaryText),
        Node {
            height: px(LABEL_ROOM),
            margin: UiRect::top(px(above)),
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// Spawns the backpack under its label, as every screen with slots shows it.
/// The hotbar is not part of the screen: the one of the heads-up display serves
/// it ([`super::hotbar`]).
fn spawn_backpack(parent: &mut ChildSpawnerCommands) {
    parent.spawn(part_label(BACKPACK_LABEL, 0.0));
    spawn_slot_grid(parent, (GRID_COLUMNS, GRID_ROWS), Slot::Grid);
}

/// Spawns a grid of slots, `width` wide and `height` high, row by row; `slot`
/// names the slot at each place.
fn spawn_slot_grid(
    parent: &mut ChildSpawnerCommands,
    (width, height): (usize, usize),
    slot: impl Fn(usize) -> Slot,
) {
    parent
        .spawn(Node {
            row_gap: px(SLOT_GAP),
            ..column()
        })
        .with_children(|grid| {
            for row in 0..height {
                grid.spawn(hotbar_row()).with_children(|cells| {
                    for column in 0..width {
                        cells.spawn((
                            slot_view(slot(row * width + column)),
                            RelativeCursorPosition::default(),
                        ));
                    }
                });
            }
        });
}

/// An inner card of the size `size`, laid out as `inside` says.
fn card(size: Vec2, inside: Node) -> impl Bundle {
    (
        Node {
            width: px(size.x),
            height: px(size.y),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            border: UiRect::all(px(CARD_EDGE)),
            border_radius: BorderRadius::all(px(CARD_CORNER)),
            ..inside
        },
        Fill(Paint::Card),
        Edge(Paint::SlotEdge),
    )
}

fn quick_crafting_card() -> impl Bundle {
    card(
        QUICK_CRAFTING,
        Node {
            padding: UiRect::top(px(CARD_PADDING - CARD_EDGE)),
            row_gap: px(AROUND_ARROW),
            ..column()
        },
    )
}

fn crafting_card() -> impl Bundle {
    card(
        WORKBENCH_CRAFTING,
        Node {
            justify_content: JustifyContent::Center,
            ..row(AROUND_ARROW)
        },
    )
}

/// The arrow from a crafting grid to its result slot.
fn crafting_arrow(picture: Handle<Image>, size: Vec2) -> impl Bundle {
    (
        ImageNode::new(picture),
        Tint(Paint::CraftingArrow),
        Node {
            width: px(size.x),
            height: px(size.y),
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// The result slot of a crafting grid, `size` wide and high.
fn result_slot(size: f32) -> impl Bundle {
    (
        sized_slot_view(Slot::Output, size),
        RelativeCursorPosition::default(),
    )
}

/// Spawns the small crafting grid above an arrow down to its result slot.
fn spawn_quick_crafting(card: &mut ChildSpawnerCommands, arrow: Handle<Image>) {
    spawn_slot_grid(card, (CRAFTING_SIZE, CRAFTING_SIZE), Slot::Craft);
    card.spawn(crafting_arrow(arrow, ARROW_DOWN));
    card.spawn(result_slot(QUICK_RESULT_SIZE));
}

/// Spawns the workbench's crafting grid, and right of it an arrow to its result
/// slot, which stands under its label.
fn spawn_crafting(card: &mut ChildSpawnerCommands, arrow: Handle<Image>) {
    spawn_slot_grid(card, (GRID_WIDTH, GRID_HEIGHT), Slot::Craft);
    card.spawn(crafting_arrow(arrow, ARROW_RIGHT));
    card.spawn(column()).with_children(|result| {
        // Outside the layout, so that the slot stays level with the arrow.
        result.spawn((
            Text::new(RESULT_LABEL),
            painted_text(TextStyle::Label, Paint::SecondaryText),
            TextLayout::justify(Justify::Center),
            Node {
                position_type: PositionType::Absolute,
                top: px(-RESULT_LABEL_ABOVE),
                width: percent(100),
                ..default()
            },
        ));
        result.spawn(result_slot(WORKBENCH_RESULT_SIZE));
    });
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
            Text::new(FURNACE_ARROW),
            painted_text(TextStyle::WorldName, Paint::SecondaryText),
        ));
        column.spawn((
            Node {
                width: px(SLOT_SIZE),
                height: px(PROGRESS_HEIGHT),
                ..default()
            },
            Fill(Paint::Track),
            children![(
                FurnaceProgress,
                Node {
                    width: percent(0),
                    height: percent(100),
                    ..default()
                },
                Fill(Paint::Accent),
            )],
        ));
    });
    area.spawn(furnace_slot(FurnaceSlot::Output));
}

/// The panels of a screen with slots: its own and the hotbar.
type IsPanel = Or<(With<InventoryPanel>, With<HotbarPanel>)>;

/// A click on a slot of the screen: the left or the right mouse button moves
/// items between that slot and the pointer, and any button takes what the
/// output slot holds; a left click on the output slot with shift held
/// crafts as often as the grid allows. A click on a slot of the furnace screen goes to the
/// used furnace, which decides what its slots take. The slots of the hotbar
/// work as those of the panel do. A right click outside the panel and the
/// hotbar while the pointer carries a stack asks for the stack to be
/// dropped.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads"
)]
fn click_slots(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    inventory: Option<ResMut<Inventory>>,
    held: Option<ResMut<HeldStack>>,
    slots: Query<(&SlotView, &RelativeCursorPosition)>,
    furnace_slots: Query<(&FurnaceSlotView, &RelativeCursorPosition)>,
    mut store: Option<ResMut<ChunkStore>>,
    used: Option<Res<UsedBlock>>,
    panels: Query<&RelativeCursorPosition, IsPanel>,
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
    let shift =
        keys.is_some_and(|keys| keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
    for button in pressed {
        if let Some((view, _)) = slots.iter().find(|(_, cursor)| cursor.cursor_over()) {
            if shift && button == MouseButton::Left && view.0 == Slot::Output {
                inventory.shift_click_output(&mut held.0);
            } else {
                inventory.click(view.0, &mut held.0, button);
            }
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
    mut bars: Query<&mut Node, (With<FurnaceProgress>, Without<SlotLabel>)>,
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
        show_stack(stack, icon.clone(), children, &mut pictures, &mut labels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::hud::character::CharacterPreview;
    use crate::hud::hotbar::HotbarPlugin;
    use crate::hud::slots::{KeyNumber, SlotLabel, slot_label};
    use crate::items::stack::ItemStack;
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
    fn every_screen_with_slots_shows_the_grid_and_the_one_hotbar_of_play() {
        // specification/INTERFACE.md, Hotbar and status bars: a screen with
        // slots has no hotbar of its own.
        let mut app = app_in_the_world();
        let hotbar: Vec<Slot> = (0..9).map(Slot::Hotbar).collect();
        assert_eq!(shown_slots(&mut app), hotbar, "closed at first");
        for screen in InGameOverlay::WITH_SLOTS {
            set_overlay(&mut app, screen);
            let slots = shown_slots(&mut app);
            for slot in (0..27).map(Slot::Grid).chain(hotbar.clone()) {
                let shown = slots.iter().filter(|&&shown| shown == slot).count();
                assert_eq!(shown, 1, "{slot:?} on {screen:?}");
            }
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

    #[test]
    fn a_right_click_on_the_hotbar_between_its_slots_drops_nothing() {
        // specification/INTERFACE.md, Hotbar and status bars: the hotbar serves
        // the screen as its panel does.
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        drop_requests(&mut app);
        point_at(&mut app, None, false);
        let mut hotbars = app
            .world_mut()
            .query_filtered::<&mut RelativeCursorPosition, With<HotbarPanel>>();
        for mut cursor in hotbars.iter_mut(app.world_mut()) {
            cursor.cursor_over = true;
        }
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
        // interface; the window gives the pointer unscaled. A window half as
        // large as the screen needs is drawn at half scale.
        let mut app = screen_open(Inventory::default(), Some(ItemStack::new(DIRT, 7)));
        app.init_resource::<UiScale>();
        let half = (window_for(INVENTORY) / 2.0).as_uvec2();
        let mut window = Window {
            resolution: bevy::window::WindowResolution::new(half.x, half.y),
            ..default()
        };
        window.set_cursor_position(Some(Vec2::new(200.0, 100.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        assert_eq!(app.world().resource::<UiScale>().0, 0.5);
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
    fn the_inventory_and_the_workbench_show_the_figure_and_equipment_slots_that_take_nothing() {
        // specification/INTERFACE.md, Inventory screen, Workbench screen, and
        // Slots: until armour exists nothing can be put into the equipment slots.
        for screen in [InGameOverlay::Inventory, InGameOverlay::Workbench] {
            equipment_slots_take_nothing(screen);
        }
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
    fn the_inventory_and_the_workbench_name_their_parts_and_nothing_else() {
        // specification/INTERFACE.md, Inventory screen and Workbench screen: the
        // title and the labels; no label under the result slot. The look: no
        // line that says which key closes the screen.
        let named = [
            (
                InGameOverlay::Inventory,
                &[
                    "Backpack",
                    "Character",
                    "Equipment",
                    "Inventory",
                    "Quick crafting",
                ],
            ),
            (
                InGameOverlay::Workbench,
                &["Backpack", "Character", "Crafting", "Result", "Workbench"],
            ),
        ];
        for (screen, names) in named {
            let mut inventory = Inventory::default();
            let mut log = Some(
                ItemStack::new("wanderlands:item:log", 1)
                    .with_states(crate::blocks::state::tree_states("oak")),
            );
            inventory.click(Slot::Craft(0), &mut log, MouseButton::Left);
            assert!(inventory.get(Slot::Output).is_some(), "there is a result");
            let mut app = app_in_the_world();
            app.insert_resource(inventory);
            set_overlay(&mut app, screen);
            let mut texts = app
                .world_mut()
                .query_filtered::<&Text, (Without<SlotLabel>, Without<KeyNumber>)>();
            let mut shown: Vec<&str> = texts.iter(app.world()).map(|text| text.as_str()).collect();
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

    #[test]
    fn a_shift_left_click_on_the_output_slot_crafts_until_the_logs_run_out() {
        // specification/RECIPES.md, Crafting: with 4 logs in the grid, one
        // shift click uses all 4 logs and the pointer then carries 16 planks.
        let oak = || crate::blocks::state::tree_states("oak");
        let mut inventory = Inventory::default();
        let mut logs = Some(ItemStack::new("wanderlands:item:log", 4).with_states(oak()));
        inventory.click(Slot::Craft(0), &mut logs, MouseButton::Left);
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

    const RAW_IRON: &str = "wanderlands:item:raw_iron";
    const COAL: &str = "wanderlands:item:coal";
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
    fn every_screen_with_slots_fits_the_smallest_window_above_the_hotbar_and_its_bars() {
        // specification/INTERFACE.md, The look: every panel fits fully inside
        // the smallest window; game-mechanics/INTERFACE.md, Interface: screens:
        // at least 16 free at each window edge. Hotbar and status bars: the
        // panel stands centred in the room above the hotbar and its bars.
        use crate::hud::{
            air_bar::{AirBar, AirBarPlugin},
            vitals::VitalsPlugin,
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
            ));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        for overlay in InGameOverlay::WITH_SLOTS {
            set_overlay(&mut app, overlay);
            app.update();
            app.update();
            let panel = place_of::<InventoryPanel>(&mut app, |_| true).map(|(place, _)| place);
            let scale = app.world().resource::<UiScale>().0;
            let window = Rect::from_corners(Vec2::ZERO, smallest).inflate(-WINDOW_ROOM * scale);
            let hotbar = place_of::<HotbarPanel>(&mut app, |_| true).map(|(place, _)| place);
            // The highest of the bars, laid out also while it is hidden.
            let bars = place_of::<AirBar>(&mut app, |_| true).map(|(place, _)| place);
            assert!(
                panel.is_some() && hotbar.is_some() && bars.is_some(),
                "{overlay:?}: {panel:?}, hotbar {hotbar:?}, air bar {bars:?}"
            );
            let [panel, hotbar, bars] = [panel, hotbar, bars].map(Option::unwrap_or_default);
            assert!(inside(panel, window), "{overlay:?}: {panel:?}");
            let whole = Rect::from_corners(Vec2::ZERO, smallest);
            assert!(inside(hotbar, whole), "{overlay:?}: hotbar {hotbar:?}");
            let (above, below) = (panel.min.y, bars.min.y - panel.max.y);
            assert!(below > 0.0, "{overlay:?}: over the bars by {below}");
            assert!(
                (above - below).abs() <= 2.0,
                "{overlay:?}: {above}, {below}"
            );
        }
        set_overlay(&mut app, InGameOverlay::None);
        assert_eq!(app.world().resource::<UiScale>().0, 1.0, "back in play");
    }
}

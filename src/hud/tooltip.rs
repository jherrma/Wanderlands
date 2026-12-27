//! The item tooltip (`specification/INTERFACE.md`, Item tooltip): while a
//! screen with slots is open, a small glass sheet with the name of the item in
//! the slot under the pointer, the slots of the hotbar and the item list
//! included, or in the slot that a controller has selected. It follows the
//! pointer over everything else on the screen and stays inside the window. It
//! does not show while the pointer carries a stack.

use bevy::prelude::*;
use bevy::text::LineHeight;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

use crate::app_state::UsedBlock;
use crate::blocks::contents::BlockContents;
use crate::blocks::kinds::chest::UsedChest;
use crate::blocks::kinds::furnace::FurnaceSlot;
use crate::glass::{GLASS_EDGE, Glass, GlassKind};
use crate::inventory::Inventory;
use crate::inventory::pointer::HeldStack;
use crate::items::names::item_name;
use crate::items::stack::ItemStack;
use crate::player::local::Own;
use crate::text::font::interface_text;
use crate::theme::{Paint, SHEET_CORNER, TextStyle};

use super::inventory_screen::{ChestSlotView, FurnaceSlotView, InventoryScreen};
use super::item_list::ListedItem;
use super::slot_focus::{FOCUS_LAYER, SlotFocus};
use super::slots::SlotView;

/// How far the tooltip lies to the right of and below the tip of the pointer
/// (`game-mechanics/INTERFACE.md`, Interface: tooltip). Placeholder: it lies as
/// far to the left of and above it where it has to change sides; the game spec
/// gives no distance for that.
const FROM_POINTER: Vec2 = Vec2::new(14.0, 18.0);
/// The room beside and above the name, its line height, which with that room
/// makes the tooltip 32 high, and how far its shadow lies below it and how soft
/// it is (the same section).
const PADDING: Vec2 = Vec2::new(12.0, 8.0);
const LINE_HEIGHT: f32 = 16.0;
const SHADOW: (f32, f32) = (6.0, 16.0);

/// The tooltip on screen.
#[derive(Component, Debug)]
pub struct Tooltip;

/// The tooltip with the name `name`, hidden until its size is known.
fn tooltip(name: String) -> impl Bundle {
    let (below, soft) = SHADOW;
    (
        Tooltip,
        // Over the panels and in the place of the carried stack, which never
        // shows with it.
        GlobalZIndex(FOCUS_LAYER.0 + 1),
        Visibility::Hidden,
        Text::new(name),
        interface_text(TextStyle::Switch),
        LineHeight::Px(LINE_HEIGHT),
        TextLayout::no_wrap(),
        Glass::new(GlassKind::Sheet)
            .over(Paint::BehindSlots)
            .with_shadow(below, soft),
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(px(PADDING.x - GLASS_EDGE), px(PADDING.y - GLASS_EDGE)),
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(SHEET_CORNER)),
            ..default()
        },
    )
}

/// Where the top left corner of a tooltip of the size `size` lies in a window
/// of the size `window`, with the tip of the pointer at `pointer`: to the right
/// of and below the pointer, or on its other side where it would leave the
/// window.
fn tooltip_place(pointer: Vec2, size: Vec2, window: Vec2) -> Vec2 {
    let after = pointer + FROM_POINTER;
    let before = pointer - FROM_POINTER - size;
    Vec2::select((after + size).cmpgt(window), before, after)
        // In a window with no room on either side.
        .min(window - size)
        .max(Vec2::ZERO)
}

/// Shows the name of the item under the pointer, at the pointer.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads"
)]
pub fn show_tooltip(
    mut commands: Commands,
    inventory: Option<Own<Inventory>>,
    held: Option<Own<HeldStack>>,
    contents: Option<Res<BlockContents>>,
    used: Option<Res<UsedBlock>>,
    used_chest: Option<Res<UsedChest>>,
    slots: Query<(&SlotView, &RelativeCursorPosition)>,
    furnace_slots: Query<(&FurnaceSlotView, &RelativeCursorPosition)>,
    chest_slots: Query<(&ChestSlotView, &RelativeCursorPosition)>,
    listed: Query<(&ListedItem, &RelativeCursorPosition)>,
    focus: Res<SlotFocus>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    screens: Query<Entity, With<InventoryScreen>>,
    mut tooltips: Query<(Entity, &Text, &ComputedNode, &mut Node, &mut Visibility), With<Tooltip>>,
) {
    let carries = held.is_some_and(|held| held.0.is_some());
    let in_slot = || -> Option<&ItemStack> {
        if let Some((view, _)) = slots.iter().find(|(_, cursor)| cursor.cursor_over()) {
            return inventory.as_deref()?.get(view.0);
        }
        if let Some((item, _)) = listed.iter().find(|(_, cursor)| cursor.cursor_over()) {
            return Some(&item.0);
        }
        if let Some((view, _)) = chest_slots.iter().find(|(_, cursor)| cursor.cursor_over()) {
            return contents
                .as_deref()?
                .chest_slot(used_chest.as_deref()?.0, view.0);
        }
        let (view, _) = furnace_slots
            .iter()
            .find(|(_, cursor)| cursor.cursor_over())?;
        let slots = &contents.as_deref()?.furnace(used.as_deref()?.0)?.slots;
        match view.0 {
            FurnaceSlot::Input => slots.input.as_ref(),
            FurnaceSlot::Fuel => slots.fuel.as_ref(),
            FurnaceSlot::Output => slots.output.as_ref(),
        }
    };
    let name = in_slot()
        .filter(|stack| !carries && stack.count > 0)
        .map(item_name);

    let mut there = false;
    for (tooltip, text, laid_out, mut node, mut visibility) in &mut tooltips {
        if name.as_ref() != Some(&text.0) {
            commands.entity(tooltip).despawn();
            continue;
        }
        there = true;
        let Ok(window) = windows.single() else {
            continue;
        };
        let size = laid_out.size * laid_out.inverse_scale_factor;
        let scale = scale.as_deref().map_or(1.0, |scale| scale.0);
        let pointer = focus
            .pointer(Some(window), scale)
            .filter(|_| size.min_element() > 0.0);
        let Some(pointer) = pointer else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let at = tooltip_place(pointer, size, window.size() / scale);
        (node.left, node.top) = (px(at.x), px(at.y));
        visibility.set_if_neq(Visibility::Inherited);
    }
    if let (false, Some(name), Ok(screen)) = (there, name, screens.single()) {
        commands.entity(screen).with_child(tooltip(name));
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::visibility::VisibilityPlugin;
    use bevy::mesh::MeshPlugin;

    use super::*;
    use crate::app_state::{AppState, InGameOverlay, PauseState};
    use crate::blocks::kinds::chest::ChestPlaces;
    use crate::blocks::kinds::furnace::Furnace;
    use crate::hud::hotbar::HotbarPlugin;
    use crate::hud::inventory_screen::InventoryScreenPlugin;
    use crate::inventory::Slot;
    use crate::menu::{inside, laid_out_menu, place_of};
    use crate::modes::GameMode;
    use crate::player::testing::OwnPlayer;
    use crate::storage::DataFolder;

    const STONE: &str = "wanderlands:item:stone";
    const FURNACE_PLACE: IVec3 = IVec3::new(3, 20, 5);

    /// The world in a window of the size `window` with `screen` open: a full
    /// stack of stone in each slot of the hotbar and the backpack but the last,
    /// a log in the crafting grid, and coal in the used furnace and in the used
    /// chest.
    fn screen_open(window: Vec2, screen: InGameOverlay) -> App {
        let mut inventory = Inventory::default();
        for _ in 0..35 {
            let stone = ItemStack::new(STONE, 1);
            inventory.add(&stone.of_count(stone.limit()));
        }
        let birch = crate::blocks::state::tree_states("birch");
        let mut log = Some(ItemStack::new("wanderlands:item:log", 1).with_states(birch));
        inventory.click(
            Slot::Craft(0),
            &mut log,
            MouseButton::Left,
            GameMode::Survival,
        );
        let mut contents = BlockContents::default();
        if let Some(furnace) = contents.furnace_mut(FURNACE_PLACE) {
            *furnace = Furnace::default();
            furnace.slots.fuel = Some(ItemStack::new("wanderlands:item:coal", 3));
        }
        if let Some(chest) = contents.chest_mut(FURNACE_PLACE) {
            chest.slots[13] = Some(ItemStack::new("wanderlands:item:coal", 3));
        }
        let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-worlds"));
        let mut app = laid_out_menu(1.0, window, folder);
        app.add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((
                // Only nodes that show can be under the pointer.
                MeshPlugin,
                VisibilityPlugin,
                InventoryScreenPlugin,
                HotbarPlugin,
            ))
            .give(inventory)
            .give(HeldStack(None))
            .insert_resource(contents)
            .insert_resource(UsedBlock(FURNACE_PLACE))
            .insert_resource(UsedChest(ChestPlaces::single(FURNACE_PLACE)));
        app.insert_resource(NextState::Pending(AppState::InGame));
        app.update();
        open(&mut app, screen);
        app
    }

    fn open(app: &mut App, screen: InGameOverlay) {
        app.insert_resource(NextState::Pending(screen));
        settle(app);
    }

    /// Lets the interface follow what changed.
    fn settle(app: &mut App) {
        for _ in 0..3 {
            app.update();
        }
    }

    /// Moves the pointer to the middle of the node with `C` that is `wanted`.
    fn point_at<C: Component>(app: &mut App, wanted: impl Fn(&C) -> bool) -> Vec2 {
        let place = place_of(app, wanted).map(|(place, _)| place.center());
        assert!(place.is_some(), "it is on screen");
        let mut windows = app
            .world_mut()
            .query_filtered::<&mut Window, With<PrimaryWindow>>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.set_cursor_position(place);
        }
        settle(app);
        place.unwrap_or_default()
    }

    fn point_at_slot(app: &mut App, slot: Slot) -> Vec2 {
        point_at::<SlotView>(app, |view| view.0 == slot)
    }

    /// What the tooltips on screen say.
    fn shown(app: &mut App) -> Vec<String> {
        let mut tooltips = app
            .world_mut()
            .query_filtered::<(&Text, &InheritedVisibility), With<Tooltip>>();
        tooltips
            .iter(app.world())
            .filter(|(_, visible)| visible.get())
            .map(|(text, _)| text.0.clone())
            .collect()
    }

    const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);

    #[test]
    fn a_slot_that_holds_an_item_shows_its_name_on_every_screen_with_slots() {
        // specification/INTERFACE.md, Item tooltip: the name and nothing else,
        // no count; Screens with slots: each has the hotbar as a row.
        for screen in InGameOverlay::WITH_SLOTS {
            let mut app = screen_open(WINDOW, screen);
            for slot in [Slot::Grid(0), Slot::Hotbar(8)] {
                point_at_slot(&mut app, slot);
                assert_eq!(shown(&mut app), ["Stone"], "{screen:?}, {slot:?}");
            }
            point_at_slot(&mut app, Slot::Grid(26));
            assert!(shown(&mut app).is_empty(), "{screen:?}: an empty slot");
            match screen {
                InGameOverlay::Furnace => {
                    point_at::<FurnaceSlotView>(&mut app, |view| view.0 == FurnaceSlot::Fuel);
                    assert_eq!(shown(&mut app), ["Coal"]);
                }
                InGameOverlay::Chest => {
                    point_at::<ChestSlotView>(&mut app, |view| view.0 == 13);
                    assert_eq!(shown(&mut app), ["Coal"]);
                    point_at::<ChestSlotView>(&mut app, |view| view.0 == 14);
                    assert!(shown(&mut app).is_empty(), "an empty slot of the chest");
                }
                _ => {
                    point_at_slot(&mut app, Slot::Output);
                    assert_eq!(shown(&mut app), ["Birch planks"], "{screen:?}: the result");
                }
            }
        }
    }

    #[test]
    fn the_lower_rows_of_a_large_chest_show_the_names_of_the_other_half() {
        // specification/INTERFACE.md, Item tooltip and Chest screens.
        let mut app = screen_open(WINDOW, InGameOverlay::Inventory);
        app.insert_resource(UsedChest(ChestPlaces {
            upper: FURNACE_PLACE + IVec3::X,
            lower: Some(FURNACE_PLACE),
        }));
        open(&mut app, InGameOverlay::Chest);
        point_at::<ChestSlotView>(&mut app, |view| view.0 == 27 + 13);
        assert_eq!(shown(&mut app), ["Coal"]);
        point_at::<ChestSlotView>(&mut app, |view| view.0 == 13);
        assert!(
            shown(&mut app).is_empty(),
            "an empty slot of the upper half"
        );
    }

    #[test]
    fn the_tooltip_goes_with_the_item_the_free_pointer_and_the_screen() {
        // specification/INTERFACE.md, Item tooltip.
        let mut app = screen_open(WINDOW, InGameOverlay::Inventory);
        point_at_slot(&mut app, Slot::Hotbar(0));
        assert_eq!(shown(&mut app), ["Stone"]);

        app.give(HeldStack(Some(ItemStack::new(STONE, 1))));
        settle(&mut app);
        assert!(shown(&mut app).is_empty(), "the pointer carries a stack");
        app.give(HeldStack(None));
        settle(&mut app);
        assert_eq!(shown(&mut app), ["Stone"], "put away again");

        open(&mut app, InGameOverlay::None);
        assert!(shown(&mut app).is_empty(), "during play");

        open(&mut app, InGameOverlay::Inventory);
        assert_eq!(shown(&mut app), ["Stone"], "open again");
        app.give(Inventory::default());
        settle(&mut app);
        assert!(shown(&mut app).is_empty(), "the item left the slot");
    }

    #[test]
    fn the_tooltip_is_drawn_whole_beside_the_pointer_from_the_first_slot_to_the_last() {
        // specification/INTERFACE.md, Item tooltip, and The look: in the
        // smallest window the panel is drawn smaller and the tooltip is not;
        // game-mechanics/INTERFACE.md, Interface: tooltip: 32 high, 14 to the
        // right of the pointer and 18 below it.
        for window in [WINDOW, crate::app::SMALLEST_WINDOW] {
            let mut app = screen_open(window, InGameOverlay::Inventory);
            for slot in [Slot::Grid(0), Slot::Hotbar(0), Slot::Hotbar(8)] {
                let pointer = point_at_slot(&mut app, slot);
                let place = place_of::<Tooltip>(&mut app, |_| true);
                assert!(place.is_some(), "{window}, {slot:?}");
                let (place, height) = place.unwrap_or_default();
                let whole = Rect::from_corners(Vec2::ZERO, window);
                assert!(inside(place, whole), "{window}, {slot:?}: {place:?}");
                assert!((height - 32.0).abs() < 0.5, "{height} high");
                assert!(!place.contains(pointer), "beside the pointer");
                if slot == Slot::Grid(0) {
                    let away = place.min - pointer - Vec2::new(14.0, 18.0);
                    assert!(away.abs().max_element() <= 1.0, "off by {away}");
                }
            }
        }
    }

    #[test]
    fn the_tooltip_stays_inside_the_window_wherever_the_pointer_is() {
        // specification/INTERFACE.md, Item tooltip.
        let size = Vec2::new(120.0, 32.0);
        for window in [WINDOW, Vec2::new(200.0, 60.0)] {
            for step in 0..=20 {
                for other in 0..=20 {
                    let pointer = window * Vec2::new(step as f32, other as f32) / 20.0;
                    let at = tooltip_place(pointer, size, window);
                    let place = Rect::from_corners(at, at + size);
                    let whole = Rect::from_corners(Vec2::ZERO, window);
                    assert!(inside(place, whole), "{pointer} in {window}: {place:?}");
                    let covered = window == WINDOW && place.contains(pointer);
                    assert!(!covered, "{pointer}: over the pointer");
                }
            }
        }
    }
}

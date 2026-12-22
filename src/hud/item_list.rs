//! The item list beside the inventory (`specification/ITEMS.md`, The item
//! list; `specification/INTERFACE.md`, Inventory screen): a glass panel with a
//! search field above every item of the game ([`crate::items::list`]), one to a
//! slot, four to a row, which scrolls. An item's name shows in the tooltip only
//! ([`super::tooltip`]).
//!
//! In survival mode the list is read-only. In creative mode a click puts one of
//! an item on the pointer, and a shift click a full stack
//! ([`crate::inventory::pointer::pick_item`]).
//!
//! The search field takes typing once the player clicks into it, until they
//! click elsewhere or press Escape. While it does, no other part of the game
//! sees a key go down ([`keep_keys_in_field`]).

use bevy::input::InputSystems;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use crate::app_state::InGameOverlay;
use crate::assets::lookup::AssetLookup;
use crate::controls::{InputInUse, ReadsControllers};
use crate::inventory::pointer::{HeldStack, pick_item};
use crate::items::list::every_item;
use crate::items::names::item_name;
use crate::items::stack::ItemStack;
use crate::menu::on_screen_keyboard::OnScreenKeyboard;
use crate::menu::scrollbar::{SCROLLBAR_ROOM, scrollbar};
use crate::menu::submenu::{panel_head, panel_over};
use crate::menu::text_field::{TextField, Typing, add_typing, text_field, type_key};
use crate::modes::{GameMode, creative};
use crate::scripting::content;
use crate::theme::{PANEL_PADDING, Paint};

use super::slot_focus::SlotPresses;
use super::slots::{
    ItemIcons, SLOT_GAP, SLOT_SIZE, SlotLabels, SlotPictures, show_stack, slot_frame,
};

/// The title of the list and the hint of its search field (`FEATURE-NAMES.md`,
/// item list).
pub const LIST_TITLE: &str = "Items";
pub const SEARCH_HINT: &str = "Search";

/// The slots in a row (`specification/INTERFACE.md`, Inventory screen).
const COLUMNS: u16 = 4;
/// From one row to the next: what one notch of the mouse wheel scrolls.
const ROW_STEP: f32 = SLOT_SIZE + SLOT_GAP;
const ROW_WIDTH: f32 = COLUMNS as f32 * ROW_STEP - SLOT_GAP;
/// The width of the panel (`game-mechanics/INTERFACE.md`, Interface: screens):
/// its slots, the scrollbar and the padding.
pub(super) const LIST_WIDTH: f32 = ROW_WIDTH + SCROLLBAR_ROOM + 2.0 * PANEL_PADDING;
/// The room between the search field and the slots, measured from the approved
/// mockup (`assets-src/ui-mockups/item_list.py`).
const BELOW_FIELD: f32 = 8.0;
/// The longest text the search field takes, so that the caret stays in the
/// field. Placeholder: the game spec gives none.
const LONGEST_SEARCH: usize = 24;

/// The panel of the item list.
#[derive(Component, Debug)]
pub struct ItemListPanel;

/// The search field, a [`TextField`].
#[derive(Component, Debug)]
pub struct ItemSearch;

/// The part of the panel that shows the slots and scrolls.
#[derive(Component, Debug)]
pub struct ItemListArea;

/// A slot of the list and the one item it shows.
#[derive(Component, Debug)]
pub struct ListedItem(pub ItemStack);

/// The search and the scrolling of the item list. The clicks on its slots go
/// with those on the other slots of the screen
/// ([`super::inventory_screen::InventoryScreenPlugin`]).
pub(super) struct ItemListPlugin;

impl Plugin for ItemListPlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        // The input plugin adds it in the game; a test app may not have it.
        app.add_message::<MouseWheel>()
            .add_systems(
                PreUpdate,
                // A key press makes the keyboard the input in use first.
                keep_keys_in_field
                    .after(InputSystems)
                    .after(ReadsControllers),
            )
            .add_systems(
                Update,
                (
                    show_items,
                    (type_search, filter_items, scroll_items).chain(),
                )
                    .run_if(inventory_shown),
            );
    }
}

fn inventory_shown(overlay: Option<Res<State<InGameOverlay>>>) -> bool {
    overlay.is_some_and(|overlay| *overlay.get() == InGameOverlay::Inventory)
}

/// Spawns the list, `height` high.
pub(super) fn spawn_item_list(panels: &mut ChildSpawnerCommands, height: f32) {
    panels
        .spawn((
            ItemListPanel,
            RelativeCursorPosition::default(),
            panel_over(Paint::BehindSlots, LIST_WIDTH, px(height)),
        ))
        .with_children(|panel| {
            panel.spawn(panel_head(LIST_TITLE, Node::default()));
            panel
                .spawn(Node {
                    flex_shrink: 0.0,
                    margin: UiRect::bottom(px(BELOW_FIELD)),
                    ..default()
                })
                .with_child((
                    ItemSearch,
                    RelativeCursorPosition::default(),
                    text_field("", false, SEARCH_HINT),
                ));
            panel
                .spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    ..default()
                })
                .with_children(|place| {
                    let area = place
                        .spawn(items_area())
                        .with_children(|area| {
                            for item in every_item(content::active()) {
                                area.spawn((
                                    ListedItem(item),
                                    slot_frame(),
                                    RelativeCursorPosition::default(),
                                ));
                            }
                        })
                        .id();
                    place.spawn(scrollbar(area, 0.0, 0.0));
                });
        });
}

fn items_area() -> impl Bundle {
    (
        ItemListArea,
        ScrollPosition::default(),
        Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::px(COLUMNS, SLOT_SIZE),
            // The rows keep their height where few are left.
            align_content: AlignContent::Start,
            column_gap: px(SLOT_GAP),
            row_gap: px(SLOT_GAP),
            width: px(ROW_WIDTH),
            height: percent(100),
            overflow: Overflow::scroll_y(),
            ..default()
        },
    )
}

/// While the player types in the search field, the keys type and do nothing
/// else: everything that asks which key went down in this frame sees none. The
/// keys still count as held, so that a key held on after the player leaves the
/// field is not taken for a new press. Escape leaves the field.
fn keep_keys_in_field(
    keys: Option<ResMut<ButtonInput<KeyCode>>>,
    mut fields: Query<&mut TextField, With<ItemSearch>>,
) {
    let Some(mut keys) = keys else {
        return;
    };
    for mut field in &mut fields {
        if field.focused {
            if keys.just_pressed(KeyCode::Escape) {
                field.focused = false;
            }
            keys.clear();
        }
    }
}

/// A click into the search field, or the confirm button of a controller on it,
/// makes it take the keys and the controller shows the on-screen keyboard, a
/// click elsewhere ends that, and what the player types goes into it.
fn type_search(
    presses: SlotPresses,
    mut typed: Typing,
    in_use: Option<Res<InputInUse>>,
    keyboard: Option<ResMut<OnScreenKeyboard>>,
    mut fields: Query<(&mut TextField, &RelativeCursorPosition), With<ItemSearch>>,
) {
    let clicked = !presses.buttons().is_empty();
    let Ok((mut field, pointer)) = fields.single_mut() else {
        typed.clear();
        return;
    };
    let mut wanted = field.clone();
    if wanted.focused {
        for stroke in typed.read() {
            type_key(&mut wanted.typed, &stroke, |text| {
                text.chars().count() <= LONGEST_SEARCH
            });
        }
    } else {
        typed.clear();
    }
    if clicked {
        wanted.focused = pointer.cursor_over();
        if wanted.focused
            && in_use.is_some_and(|in_use| *in_use == InputInUse::Controller)
            && let Some(mut keyboard) = keyboard
        {
            keyboard.show(&wanted.typed, wanted.digits_only);
        }
    }
    field.set_if_neq(wanted);
}

/// Shows only the items whose name contains the text of the search field, in
/// capital or small letters, from the top of the list.
fn filter_items(
    fields: Query<&TextField, (With<ItemSearch>, Changed<TextField>)>,
    mut shown: Local<String>,
    mut items: Query<(&ListedItem, &mut Node)>,
    mut areas: Query<&mut ScrollPosition, With<ItemListArea>>,
) {
    let Ok(field) = fields.single() else {
        return;
    };
    // The focus of the field changes too; a list opened anew shows everything,
    // as its empty field asks.
    if *shown == field.typed {
        return;
    }
    shown.clone_from(&field.typed);
    let wanted = field.typed.to_lowercase();
    for (item, mut node) in &mut items {
        node.display = if item_name(&item.0).to_lowercase().contains(&wanted) {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut scroll in &mut areas {
        *scroll = ScrollPosition::default();
    }
}

/// The mouse wheel scrolls the list while the pointer is over its panel.
fn scroll_items(
    mut wheel: MessageReader<MouseWheel>,
    panels: Query<&RelativeCursorPosition, With<ItemListPanel>>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode), With<ItemListArea>>,
) {
    let turned: f32 = wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y * ROW_STEP,
            MouseScrollUnit::Pixel => turn.y,
        })
        .filter(|turned| turned.is_finite())
        .sum();
    if turned == 0.0 || !panels.iter().any(RelativeCursorPosition::cursor_over) {
        return;
    }
    for (mut scroll, area) in &mut areas {
        let hidden = (area.content_size().y - area.size().y) * area.inverse_scale_factor();
        scroll.y = (scroll.y - turned).clamp(0.0, hidden.max(0.0));
    }
}

/// Shows each item in its slot when the list opens.
fn show_items(
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    items: Query<(&ListedItem, &Children), Added<ListedItem>>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
) {
    for (item, children) in &items {
        let icon = icons.icon(&item.0, images.as_deref_mut(), lookup.as_deref());
        show_stack(Some(&item.0), icon, children, &mut pictures, &mut labels);
    }
}

/// In creative mode, a left click on an item of the list, or the confirm button
/// of a controller, puts it on the pointer; with shift held, or with the right
/// stick pressed in, a full stack of it.
/// In survival mode, and with any other button, nothing happens.
pub(super) fn pick_items(
    presses: SlotPresses,
    mode: Option<Res<GameMode>>,
    held: Option<ResMut<HeldStack>>,
    items: Query<(&ListedItem, &RelativeCursorPosition)>,
) {
    let most = presses.takes_most();
    if !(most || presses.buttons().contains(&MouseButton::Left)) || !creative(mode) {
        return;
    }
    let Some((item, _)) = items.iter().find(|(_, cursor)| cursor.cursor_over()) else {
        return;
    };
    if let Some(mut held) = held {
        pick_item(&item.0, &mut held.0, most || presses.shift());
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::visibility::VisibilityPlugin;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
    use bevy::input::mouse::MouseButtonInput;
    use bevy::mesh::MeshPlugin;
    use bevy::window::PrimaryWindow;

    use super::*;
    use crate::app::SMALLEST_WINDOW;
    use crate::app_state::{AppState, PauseState};
    use crate::hud::hotbar::{HotbarPanel, HotbarPlugin};
    use crate::hud::inventory_screen::{InventoryPanel, InventoryScreenPlugin};
    use crate::hud::tooltip::Tooltip;
    use crate::inventory::drops::DROP_KEY;
    use crate::inventory::pointer::DropHeldStack;
    use crate::inventory::{HOTBAR_KEYS, INVENTORY_KEY, Inventory, InventoryPlugin, Slot};
    use crate::menu::{ControlsPlugin, inside, laid_out_menu, place_of};
    use crate::storage::DataFolder;

    const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);
    const STONE: &str = "wanderlands:item:stone";

    /// A world in `mode` in a window of the size `window`, with the inventory
    /// open and a stack of stone in the hotbar slot in hand.
    fn inventory_open(window: Vec2, mode: GameMode) -> App {
        let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-worlds"));
        let mut app = laid_out_menu(1.0, window, folder);
        let mut inventory = Inventory::default();
        inventory.add(&ItemStack::new(STONE, 5));
        app.add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((
                // Only nodes that show can be under the pointer.
                MeshPlugin,
                VisibilityPlugin,
                ControlsPlugin,
                InventoryPlugin,
                InventoryScreenPlugin,
                HotbarPlugin,
            ))
            .insert_resource(inventory)
            .insert_resource(mode);
        app.insert_resource(NextState::Pending(AppState::InGame));
        app.update();
        open(&mut app, InGameOverlay::Inventory);
        app
    }

    fn open(app: &mut App, screen: InGameOverlay) {
        app.insert_resource(NextState::Pending(screen));
        settle(app);
    }

    /// Lets the interface follow what changed.
    fn settle(app: &mut App) {
        (0..3).for_each(|_| app.update());
    }

    fn center<C: Component>(app: &mut App, wanted: impl Fn(&C) -> bool) -> Vec2 {
        let place = place_of(app, wanted).map(|(place, _)| place.center());
        assert!(place.is_some(), "it is on screen");
        place.unwrap_or_default()
    }

    /// Moves the pointer to `place`.
    fn point_at(app: &mut App, place: Vec2) {
        let mut windows = app
            .world_mut()
            .query_filtered::<&mut Window, With<PrimaryWindow>>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.set_cursor_position(Some(place));
        }
        settle(app);
    }

    fn point_at_item(app: &mut App, name: &str) {
        let place = center::<ListedItem>(app, |item| item_name(&item.0) == name);
        point_at(app, place);
    }

    fn click(app: &mut App, button: MouseButton) {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut().write_message(MouseButtonInput {
                button,
                state,
                window: Entity::PLACEHOLDER,
            });
            settle(app);
        }
    }

    fn key(app: &mut App, key_code: KeyCode, text: Option<&str>, state: ButtonState) {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: text.map_or(Key::Unidentified(NativeKey::Unidentified), |text| {
                Key::Character(text.into())
            }),
            state,
            text: text.map(Into::into),
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        settle(app);
    }

    /// Presses and lets go the key `key_code`, which types `text`.
    fn tap(app: &mut App, key_code: KeyCode, text: &str) {
        key(app, key_code, Some(text), ButtonState::Pressed);
        key(app, key_code, Some(text), ButtonState::Released);
    }

    fn click_search(app: &mut App) {
        let field = center::<ItemSearch>(app, |_| true);
        point_at(app, field);
        click(app, MouseButton::Left);
    }

    /// The names of the items shown in the list.
    fn shown(app: &mut App) -> Vec<String> {
        let mut items = app.world_mut().query::<(&ListedItem, &ComputedNode)>();
        items
            .iter(app.world())
            .filter(|(_, node)| node.size.y > 0.0)
            .map(|(item, _)| item_name(&item.0))
            .collect()
    }

    fn held(app: &App) -> Option<ItemStack> {
        app.world().resource::<HeldStack>().0.clone()
    }

    fn overlay(app: &App) -> InGameOverlay {
        *app.world().resource::<State<InGameOverlay>>().get()
    }

    #[test]
    fn the_list_stands_beside_the_inventory_and_both_fit_the_window_as_one() {
        // specification/INTERFACE.md, Inventory screen: to the right of the
        // inventory panel, as high as it, the two centred together, four slots
        // to a row; no other screen shows it. The look: panels side by side are
        // fitted together, the hotbar keeps its size.
        // game-mechanics/INTERFACE.md, Interface: screens: 288 wide, 12 apart,
        // at least 16 free at each window edge.
        // The smallest window is too low for them, the third one too narrow.
        let narrow = Vec2::new(SMALLEST_WINDOW.x, 1000.0);
        for window in [WINDOW, SMALLEST_WINDOW, narrow] {
            let mut app = inventory_open(window, GameMode::Survival);
            let place = |app: &mut App| place_of::<ItemListPanel>(app, |_| true).map(|(at, _)| at);
            let list = place(&mut app).unwrap_or_default();
            let panel = place_of::<InventoryPanel>(&mut app, |_| true);
            let panel = panel.map(|(place, _)| place).unwrap_or_default();
            let hotbar = place_of::<HotbarPanel>(&mut app, |_| true);
            let hotbar = hotbar.map(|(place, _)| place).unwrap_or_default();
            let near = |one: f32, other: f32| (one - other).abs() <= 1.0;
            let scale = panel.width() / 564.0;
            assert!(near(list.width(), 288.0 * scale), "{window}: {list:?}");
            assert!(near(list.min.x - panel.max.x, 12.0 * scale), "{window}");
            assert!(near(list.min.y, panel.min.y) && near(list.max.y, panel.max.y));
            assert!(
                near(panel.min.x, window.x - list.max.x),
                "{window}: centred"
            );
            assert!(
                panel.min.x >= 15.5 && panel.min.y >= 0.0,
                "{window}: {panel:?}"
            );
            assert!(list.max.y < hotbar.min.y, "{window}: above the hotbar");
            assert_eq!(scale == 1.0, window == WINDOW, "{window}: {scale}");
            let mut slots = app
                .world_mut()
                .query_filtered::<&UiGlobalTransform, With<ListedItem>>();
            let slots: Vec<Vec2> = slots.iter(app.world()).map(|at| at.translation).collect();
            let in_first_row = slots.iter().filter(|at| near(at.y, slots[0].y)).count();
            assert_eq!(in_first_row, 4, "{window}");

            for screen in [InGameOverlay::Workbench, InGameOverlay::Furnace] {
                open(&mut app, screen);
                assert_eq!(place(&mut app), None, "{screen:?}");
            }
        }
    }

    #[test]
    fn in_survival_mode_no_click_on_the_list_changes_anything() {
        // specification/ITEMS.md, The item list. A right click on the list is
        // no click outside the panels, so it drops nothing.
        let mut app = inventory_open(WINDOW, GameMode::Survival);
        let before = app.world().resource::<Inventory>().clone();
        let carried = Some(ItemStack::new(STONE, 7));
        key(&mut app, KeyCode::ShiftLeft, None, ButtonState::Pressed);
        for wanted in [None, carried] {
            app.insert_resource(HeldStack(wanted.clone()));
            point_at_item(&mut app, "Dirt");
            for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
                click(&mut app, button);
                assert_eq!(held(&app), wanted, "{button:?}");
            }
        }
        assert_eq!(*app.world().resource::<Inventory>(), before);
        let drops = app.world().resource::<Messages<DropHeldStack>>();
        assert!(drops.is_empty(), "nothing is dropped");
    }

    #[test]
    fn in_creative_mode_a_click_puts_the_item_on_the_pointer_and_a_shift_click_a_stack() {
        // specification/ITEMS.md, The item list; game-mechanics/MISC.md,
        // Stacking and inventory: 64 to a stack.
        let mut app = inventory_open(WINDOW, GameMode::Creative);
        point_at_item(&mut app, "Dirt");
        click(&mut app, MouseButton::Left);
        assert_eq!(held(&app), Some(ItemStack::new("wanderlands:item:dirt", 1)));
        point_at_item(&mut app, "Sand");
        key(&mut app, KeyCode::ShiftLeft, None, ButtonState::Pressed);
        click(&mut app, MouseButton::Left);
        assert_eq!(
            held(&app),
            Some(ItemStack::new("wanderlands:item:sand", 64))
        );
    }

    #[test]
    fn only_in_creative_mode_the_slot_under_the_pointer_is_brighter_and_in_both_it_is_named() {
        // specification/INTERFACE.md, Inventory screen.
        for (mode, brighter) in [(GameMode::Survival, false), (GameMode::Creative, true)] {
            let mut app = inventory_open(WINDOW, mode);
            let glass = |app: &mut App, name: &str| {
                let mut slots = app
                    .world_mut()
                    .query::<(&ListedItem, &crate::theme::Fill)>();
                let mut slots = slots.iter(app.world());
                let slot = slots.find(|(item, _)| item_name(&item.0) == name);
                slot.map(|(_, fill)| fill.0)
            };
            point_at_item(&mut app, "Dirt");
            let lit = glass(&mut app, "Dirt") != glass(&mut app, "Sand");
            assert_eq!(lit, brighter, "{mode:?}");
            let mut names = app.world_mut().query_filtered::<&Text, With<Tooltip>>();
            let names: Vec<&str> = names.iter(app.world()).map(|text| text.as_str()).collect();
            assert_eq!(names, ["Dirt"], "{mode:?}");
        }
    }

    #[test]
    fn the_wheel_scrolls_to_the_last_item() {
        // The acceptance of issue #263: the whole list can be scrolled through.
        // specification/INTERFACE.md, Inventory screen: the list scrolls.
        let mut app = inventory_open(SMALLEST_WINDOW, GameMode::Survival);
        let last = shown(&mut app).pop().unwrap_or_default();
        let in_view = |app: &mut App| {
            let area = place_of::<ItemListArea>(app, |_| true).map(|(place, _)| place);
            let slot = place_of::<ListedItem>(app, |item| item_name(&item.0) == last);
            area.zip(slot)
                .is_some_and(|(area, (slot, _))| inside(slot, area))
        };
        assert!(!in_view(&mut app), "{last} is out of view at first");
        point_at_item(&mut app, "Dirt");
        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: -100.0,
            window: Entity::PLACEHOLDER,
            phase: bevy::input::touch::TouchPhase::Moved,
        });
        settle(&mut app);
        assert!(in_view(&mut app), "{last} is in view at the end");
    }

    #[test]
    fn the_search_leaves_the_items_whose_name_contains_the_text() {
        // specification/ITEMS.md, The item list: in capital or small letters;
        // the field takes typing only once the player clicks into it.
        let mut app = inventory_open(WINDOW, GameMode::Survival);
        let all = shown(&mut app);
        tap(&mut app, KeyCode::KeyP, "p");
        assert_eq!(shown(&mut app), all, "not clicked into yet");
        click_search(&mut app);
        for (key_code, text) in [
            (KeyCode::KeyP, "P"),
            (KeyCode::KeyL, "l"),
            (KeyCode::KeyA, "A"),
        ] {
            tap(&mut app, key_code, text);
        }
        let planks = ["Oak planks", "Birch planks", "Beech planks", "Pine planks"];
        assert_eq!(shown(&mut app), planks);
        point_at_item(&mut app, "Oak planks");
        click(&mut app, MouseButton::Left);
        tap(&mut app, KeyCode::KeyX, "x");
        assert_eq!(shown(&mut app), planks, "a click elsewhere left the field");
    }

    #[test]
    fn typing_in_the_search_field_does_nothing_else() {
        // specification/ITEMS.md, The item list. No spec says how the player
        // leaves the field with the keyboard; Escape does it and nothing else.
        #[derive(Resource, Default)]
        struct SeenKeys(Vec<KeyCode>);
        let mut app = inventory_open(WINDOW, GameMode::Survival);
        // Any other reader of the keys, such as the one that drops an item.
        app.init_resource::<SeenKeys>().add_systems(
            Update,
            |keys: Res<ButtonInput<KeyCode>>, mut seen: ResMut<SeenKeys>| {
                seen.0.extend(keys.get_just_pressed().copied());
            },
        );
        click_search(&mut app);
        for (key_code, text) in [(INVENTORY_KEY, "e"), (HOTBAR_KEYS[4], "5"), (DROP_KEY, "q")] {
            tap(&mut app, key_code, text);
        }
        key(&mut app, KeyCode::Escape, None, ButtonState::Pressed);
        key(&mut app, KeyCode::Escape, None, ButtonState::Released);
        assert_eq!(app.world().resource::<SeenKeys>().0, []);
        assert_eq!(overlay(&app), InGameOverlay::Inventory, "still open");
        assert_eq!(app.world().resource::<Inventory>().selected(), 0);
        let mut fields = app.world_mut().query::<(&ItemSearch, &TextField)>();
        let typed: Vec<&str> = fields
            .iter(app.world())
            .map(|(_, field)| field.typed.as_str())
            .collect();
        assert_eq!(typed, ["e5q"]);
        assert!(
            app.world()
                .resource::<Inventory>()
                .get(Slot::Hotbar(0))
                .is_some(),
            "nothing dropped"
        );

        tap(&mut app, INVENTORY_KEY, "e");
        assert_eq!(overlay(&app), InGameOverlay::None, "E closes it again");
    }
}

//! The screens with slots with a controller alone
//! (`specification/CONTROLS.md`, Controller).
//!
//! While the controller is the input in use, one slot of the open screen, or
//! the search field of the item list, is selected and shows the focus ring. The
//! d-pad and the left stick move the selection to the next one in their
//! direction, as the slots lie on screen, and on while they are held. The selected slot counts as the one
//! under the pointer: the presses, the item list, the tooltip and the carried
//! stack follow it through the same code as the mouse. Moving the mouse, or
//! pressing any of its buttons or a key, gives the screen back to the mouse
//! pointer.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{RelativeCursorPosition, UiSystems};

use crate::app_state::{InGameOverlay, OpensOverlay, slots_open};
use crate::controls::{Action, Controls, InputInUse, ReadsControllers};
use crate::inventory::Slot;
use crate::menu::on_screen_keyboard::OnScreenKeyboard;
use crate::menu::scrollbar::rows_offset;
use crate::menu::text_field::TextField;
use crate::theme::{Paint, SLOT_CORNER, SPACE_TINY, focus_ring};

use super::inventory_screen::SCREEN_LAYER;
use super::item_list::{ItemListArea, ItemSearch, ListedItem};
use super::slots::{SlotFrame, SlotView};

/// The focus ring is over the panels.
pub(super) const FOCUS_LAYER: GlobalZIndex = GlobalZIndex(SCREEN_LAYER.0 + 1);

/// The slot selected when a screen opens. No spec names one.
const FIRST: Slot = Slot::Grid(0);

/// How much farther than one step ahead a step to the side counts when the
/// next slot is looked for, and how far to the side it may lie at most for each
/// step ahead. Technical choices, fitted to the screens there are.
const ASIDE: f32 = 2.0;
const WIDEST: f32 = 2.0;

/// The slot, or the search field, that the controller has selected.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct SlotFocus {
    selected: Option<Entity>,
    /// Where it lies on screen, in interface units.
    place: Option<Rect>,
    /// The controller is the input in use, so the selection shows and counts as
    /// the slot under the pointer.
    shown: bool,
    /// The selection only began to show in this frame. The press that brought
    /// it back does nothing else: the player did not see what it would act on.
    fresh: bool,
}

impl SlotFocus {
    /// Where the pointer is, in interface units: the upper right corner of the
    /// selected slot, so that a carried stack does not cover what lies in it, or
    /// the mouse pointer in `window`, drawn at `scale`.
    pub(super) fn pointer(&self, window: Option<&Window>, scale: f32) -> Option<Vec2> {
        if self.shown {
            self.place.map(|place| Vec2::new(place.max.x, place.min.y))
        } else {
            window?.cursor_position().map(|at| at / scale)
        }
    }
}

/// The presses on a screen with slots, of the mouse and of a controller.
#[derive(SystemParam)]
pub struct SlotPresses<'w, 's> {
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    controls: Controls<'w, 's>,
    focus: Option<Res<'w, SlotFocus>>,
}

impl SlotPresses<'_, '_> {
    /// Whether the mouse button `button` went down in this frame.
    pub fn clicked_with(&self, button: MouseButton) -> bool {
        self.mouse
            .as_ref()
            .is_some_and(|mouse| mouse.just_pressed(button))
    }

    /// Whether the button of a controller for `action` went down in this frame
    /// while the player saw the selected slot.
    fn pressed_on_controller(&self, action: Action) -> bool {
        self.focus
            .as_ref()
            .is_some_and(|focus| focus.shown && !focus.fresh)
            && self.controls.just_pressed_on_controller(action)
    }

    /// The mouse buttons that went down in this frame, and those a controller
    /// stands in for: the left one before the right one, then the others, so
    /// that two pressed in one frame always act in the same order.
    pub fn buttons(&self) -> Vec<MouseButton> {
        let main = [
            (MouseButton::Left, Action::TakeStack),
            (MouseButton::Right, Action::TakeHalf),
        ];
        let others = self
            .mouse
            .iter()
            .flat_map(|mouse| mouse.get_just_pressed().copied())
            .filter(|button| !matches!(button, MouseButton::Left | MouseButton::Right));
        main.into_iter()
            .filter(|&(button, action)| {
                self.clicked_with(button) || self.pressed_on_controller(action)
            })
            .map(|(button, _)| button)
            .chain(others)
            .collect()
    }

    /// Whether the stack of the slot is to move between the backpack and the
    /// hotbar.
    pub fn moves_stack(&self) -> bool {
        self.pressed_on_controller(Action::MoveStack)
    }

    /// Whether a controller asks for what a click with shift held does.
    pub fn takes_most(&self) -> bool {
        self.pressed_on_controller(Action::TakeMost)
    }

    /// Whether a controller asks to drop the stack that has been taken. No slot
    /// needs to show as selected: the stack shows at the mouse pointer too.
    pub fn drops_taken(&self) -> bool {
        self.controls.just_pressed_on_controller(Action::DropTaken)
    }

    /// Whether shift is held.
    pub fn shift(&self) -> bool {
        self.keys
            .as_ref()
            .is_some_and(|keys| keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]))
    }
}

/// Selecting slots with a controller, and closing their screen with it.
pub(super) struct SlotFocusPlugin;

impl Plugin for SlotFocusPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SlotFocus>()
            .init_resource::<InputInUse>()
            .add_systems(
                PreUpdate,
                // The engine has said by then what the mouse pointer is over.
                select_slots.after(ReadsControllers).after(UiSystems::Focus),
            )
            .add_systems(Update, close_screen.in_set(OpensOverlay).run_if(slots_open));
    }
}

/// What a controller can select on a screen with slots.
type Selectable = Or<(With<SlotFrame>, With<ItemSearch>)>;

/// What is read of it, and whether the pointer is over it.
type SelectableParts = (
    Entity,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    Option<&'static SlotView>,
    Has<ListedItem>,
    &'static mut RelativeCursorPosition,
);

/// Something a controller can select, as it lies on screen.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    entity: Entity,
    /// In physical pixels.
    place: Rect,
    /// The physical pixels of an interface unit.
    scale: f32,
    first: bool,
    /// It belongs to the item list, which scrolls.
    listed: bool,
}

/// Where a node lies on screen, as large as it is drawn.
fn drawn(node: &ComputedNode, at: &UiGlobalTransform) -> Rect {
    Rect::from_center_size(at.translation, at.transform_vector2(node.size()))
}

fn candidates(selectable: &Query<SelectableParts, Selectable>) -> Vec<Candidate> {
    selectable
        .iter()
        // An item that the search leaves out has no size.
        .filter(|(_, node, ..)| node.size().min_element() > 0.0)
        .map(|(entity, node, at, view, listed, _)| Candidate {
            entity,
            place: drawn(node, at),
            scale: 1.0 / node.inverse_scale_factor(),
            first: view.is_some_and(|view| view.0 == FIRST),
            listed,
        })
        .collect()
}

/// Moves the selection with the d-pad and the left stick, and makes the
/// selected slot the one under the pointer.
fn select_slots(
    controls: Controls,
    in_use: Res<InputInUse>,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut focus: ResMut<SlotFocus>,
    mut selectable: Query<SelectableParts, Selectable>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode, &UiGlobalTransform), With<ItemListArea>>,
    mut fields: Query<&mut TextField, With<ItemSearch>>,
) {
    if !slots_open(overlay) {
        focus.set_if_neq(SlotFocus::default());
        return;
    }
    if *in_use != InputInUse::Controller {
        // It comes back where it was.
        let hidden = SlotFocus {
            shown: false,
            ..*focus
        };
        focus.set_if_neq(hidden);
        return;
    }
    let candidates = candidates(&selectable);
    let mut selected = candidates
        .iter()
        .find(|candidate| Some(candidate.entity) == focus.selected)
        .or_else(|| candidates.iter().find(|candidate| candidate.first))
        .copied();
    let fresh = !focus.shown;
    let direction = [
        (Action::MenuUp, Vec2::NEG_Y),
        (Action::MenuDown, Vec2::Y),
        (Action::MenuLeft, Vec2::NEG_X),
        (Action::MenuRight, Vec2::X),
    ]
    .into_iter()
    .find(|(action, _)| controls.just_pressed_on_controller(*action))
    .filter(|_| !fresh)
    .map(|(_, direction)| direction);
    if let (Some(from), Some(direction)) = (selected, direction) {
        let area = areas.iter().next().map(|(_, node, at)| drawn(node, at));
        if let Some(next) = next_in(&candidates, from, direction, area) {
            selected = Some(next);
            for mut field in &mut fields {
                if field.focused {
                    field.focused = false;
                }
            }
            if next.listed {
                show_listed(next.place, &mut areas);
            }
        }
    }
    let next = SlotFocus {
        selected: selected.map(|selected| selected.entity),
        place: selected.map(|selected| Rect {
            min: selected.place.min / selected.scale,
            max: selected.place.max / selected.scale,
        }),
        shown: true,
        fresh,
    };
    focus.set_if_neq(next);
    for (entity, .., mut pointer) in &mut selectable {
        let over = next.selected == Some(entity);
        if pointer.cursor_over != over {
            pointer.cursor_over = over;
        }
    }
}

/// The candidate one step in `direction` from `from`. Within the item list, the
/// next row comes before what lies beside the list, also when it is scrolled out
/// of view; from elsewhere only the rows in view, inside `area`, are there.
fn next_in(
    candidates: &[Candidate],
    from: Candidate,
    direction: Vec2,
    area: Option<Rect>,
) -> Option<Candidate> {
    let in_view = |candidate: &Candidate| {
        !candidate.listed || area.is_some_and(|area| area.contains(candidate.place.center()))
    };
    let nearest = |wanted: &dyn Fn(&Candidate) -> bool| {
        candidates
            .iter()
            .filter(|candidate| wanted(candidate))
            .filter_map(|candidate| {
                Some((
                    *candidate,
                    distance(from.place, candidate.place, direction)?,
                ))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(candidate, _)| candidate)
    };
    let in_list = from
        .listed
        .then(|| nearest(&|candidate| candidate.listed))
        .flatten();
    in_list.or_else(|| nearest(&in_view))
}

/// How far `to` is from `from` for a step in `direction`, or `None` when it does
/// not lie that way.
fn distance(from: Rect, to: Rect, direction: Vec2) -> Option<f32> {
    // Half a pixel, for the rounding to whole ones.
    const ROUNDING: f32 = 0.5;
    let between = to.center() - from.center();
    let sizes = (from.half_size() + to.half_size()).dot(direction.abs());
    let ahead = between.dot(direction);
    if ahead + ROUNDING < sizes {
        return None;
    }
    let across = direction.perp().abs();
    let off_middle = between.dot(across).abs();
    // Nothing for one that lies at least partly straight ahead.
    let aside = (off_middle - (from.half_size() + to.half_size()).dot(across)).max(0.0);
    // Of two as near, the one more in line.
    (aside <= WIDEST * ahead).then_some(ahead + ASIDE * aside + 0.1 * off_middle)
}

/// Scrolls the item list just far enough to show the slot at `place`.
fn show_listed(
    place: Rect,
    areas: &mut Query<(&mut ScrollPosition, &ComputedNode, &UiGlobalTransform), With<ItemListArea>>,
) {
    for (mut scroll, node, at) in areas {
        // The list may be drawn smaller than it is laid out.
        let drawn_at = at.transform_vector2(Vec2::Y).length() / node.inverse_scale_factor();
        if drawn_at <= 0.0 {
            continue;
        }
        let top = drawn(node, at).min.y;
        let row = [place.min.y, place.max.y].map(|edge| (edge - top) / drawn_at + scroll.y);
        let height = |size: Vec2| size.y * node.inverse_scale_factor();
        let wanted = rows_offset(
            scroll.y,
            0.0,
            Some((row[0] - SPACE_TINY, row[1] + SPACE_TINY)),
            height(node.content_size()),
            height(node.size()),
        );
        if scroll.y != wanted {
            scroll.y = wanted;
        }
    }
}

/// The right face button closes the screen, as the inventory key does. While
/// the search field takes the keys it goes back one step first: out of the
/// field.
fn close_screen(
    controls: Controls,
    mut fields: Query<&mut TextField, With<ItemSearch>>,
    mut next: ResMut<NextState<InGameOverlay>>,
) {
    if !controls.just_pressed_on_controller(Action::Cancel) {
        return;
    }
    if let Some(mut field) = fields.iter_mut().find(|field| field.focused) {
        field.focused = false;
    } else {
        next.set(InGameOverlay::None);
    }
}

/// The focus ring around the selected slot.
#[derive(Component, Debug)]
pub struct FocusRingView;

/// The ring, out of sight until a slot is selected. It lies over the screen and
/// not in the slot, whose own ring marks the slot in hand or a result.
pub(super) fn focus_ring_view() -> impl Bundle {
    (
        FocusRingView,
        FOCUS_LAYER,
        Visibility::Hidden,
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            border_radius: BorderRadius::all(px(SLOT_CORNER)),
            ..default()
        },
        focus_ring(Paint::Focus),
    )
}

/// Puts the focus ring around the selected slot. While the on-screen keyboard
/// is shown, the ring is on its highlighted key instead.
pub(super) fn show_focus_ring(
    focus: Res<SlotFocus>,
    keyboard: Option<Res<OnScreenKeyboard>>,
    mut rings: Query<(&mut Node, &mut Visibility), With<FocusRingView>>,
) {
    let shown = focus.shown && !keyboard.is_some_and(|keyboard| keyboard.is_shown());
    for (mut node, mut visibility) in &mut rings {
        let Some(place) = focus.place.filter(|_| shown) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let wanted = Node {
            left: px(place.min.x),
            top: px(place.min.y),
            width: px(place.width()),
            height: px(place.height()),
            ..node.clone()
        };
        node.set_if_neq(wanted);
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet, VecDeque};

    use bevy::camera::visibility::VisibilityPlugin;
    use bevy::input::mouse::MouseMotion;
    use bevy::mesh::MeshPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app::SMALLEST_WINDOW;
    use crate::app_state::{AppState, PauseState, UsedBlock};
    use crate::blocks::contents::BlockContents;
    use crate::blocks::kinds::chest::{ChestPlaces, UsedChest};
    use crate::blocks::kinds::furnace::{Furnace, FurnaceSlot};
    use crate::controls::simulated::{connect, push_stick, set_button, set_key, tap};
    use crate::hud::hotbar::HotbarPlugin;
    use crate::hud::inventory_screen::{
        ChestSlotView, FurnaceSlotView, HeldStackView, InventoryScreenPlugin,
    };
    use crate::hud::tooltip::Tooltip;
    use crate::inventory::pointer::{DropHeldStack, HeldStack};
    use crate::inventory::{Inventory, InventoryPlugin};
    use crate::items::stack::ItemStack;
    use crate::menu::{inside, laid_out_menu, place_of};
    use crate::modes::GameMode;
    use crate::player::testing::OwnPlayer;
    use crate::storage::DataFolder;

    use GamepadButton as Pad;

    const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);
    /// The time of one update.
    const FRAME: std::time::Duration = std::time::Duration::from_millis(20);
    const STONE: &str = "wanderlands:item:stone";
    const COAL: &str = "wanderlands:item:coal";
    const FURNACE_PLACE: IVec3 = IVec3::new(3, 20, 5);
    const DIRECTIONS: [(Vec2, Pad); 4] = [
        (Vec2::NEG_Y, Pad::DPadUp),
        (Vec2::Y, Pad::DPadDown),
        (Vec2::NEG_X, Pad::DPadLeft),
        (Vec2::X, Pad::DPadRight),
    ];

    fn stone(count: u32) -> ItemStack {
        ItemStack::new(STONE, count)
    }

    fn logs(count: u32) -> ItemStack {
        let birch = crate::blocks::state::tree_states("birch");
        ItemStack::new("wanderlands:item:log", count).with_states(birch)
    }

    /// Survival play in a window of the size `window`, with a controller
    /// connected, `hotbar` in the first slots of the hotbar and a cold furnace.
    fn play(window: Vec2, hotbar: &[ItemStack]) -> (App, Entity) {
        let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-worlds"));
        let mut app = laid_out_menu(1.0, window, folder);
        let mut slots: [Option<ItemStack>; 9] = Default::default();
        for (slot, stack) in slots.iter_mut().zip(hotbar) {
            *slot = Some(stack.clone());
        }
        let mut contents = BlockContents::default();
        if let Some(furnace) = contents.furnace_mut(FURNACE_PLACE) {
            *furnace = Furnace::default();
        }
        app.add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((
                // Only nodes that show can be under the pointer.
                MeshPlugin,
                VisibilityPlugin,
                crate::player::local::OwnInputPlugin,
                InventoryPlugin,
                InventoryScreenPlugin,
                HotbarPlugin,
            ))
            .give((
                crate::player::movement::Body::at(Vec3::ZERO, 0.0),
                Inventory::from_slots(slots, [const { None }; 27], 0),
            ))
            .insert_resource(GameMode::Survival)
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .insert_resource(contents)
            .insert_resource(UsedBlock(FURNACE_PLACE))
            .insert_resource(UsedChest(ChestPlaces::single(FURNACE_PLACE)));
        app.insert_resource(NextState::Pending(AppState::InGame));
        let pad = connect(&mut app);
        app.update();
        (app, pad)
    }

    /// The same with the inventory opened by the controller.
    fn inventory_open(hotbar: &[ItemStack]) -> (App, Entity) {
        let (mut app, pad) = play(WINDOW, hotbar);
        tap(&mut app, pad, Pad::North);
        settle(&mut app);
        (app, pad)
    }

    fn open(app: &mut App, pad: Entity, screen: InGameOverlay) {
        // The controller is the input in use, as when it used the block.
        tap(app, pad, Pad::LeftTrigger2);
        app.insert_resource(NextState::Pending(screen));
        settle(app);
    }

    /// Lets the interface follow what changed.
    fn settle(app: &mut App) {
        (0..3).for_each(|_| app.update());
    }

    fn overlay(app: &App) -> InGameOverlay {
        *app.world().resource::<State<InGameOverlay>>().get()
    }

    fn held(app: &App) -> Option<ItemStack> {
        app.own::<HeldStack>().0.clone()
    }

    fn slot(app: &App, slot: Slot) -> Option<ItemStack> {
        app.own::<Inventory>().get(slot).cloned()
    }

    fn selected(app: &App) -> Option<Entity> {
        app.world().resource::<SlotFocus>().selected
    }

    fn selected_slot(app: &App) -> Option<Slot> {
        let view = app.world().get::<SlotView>(selected(app)?)?;
        Some(view.0)
    }

    /// What can be selected, and where the item list is in view.
    fn on_screen(app: &mut App) -> (Vec<Candidate>, Option<Rect>) {
        let all =
            app.world_mut()
                .run_system_cached(|selectable: Query<SelectableParts, Selectable>| {
                    candidates(&selectable)
                });
        let area = place_of::<ItemListArea>(app, |_| true).map(|(place, _)| place);
        (all.unwrap_or_default(), area)
    }

    /// From each candidate that `start` leads to, the presses that lead there.
    fn paths(
        (all, area): &(Vec<Candidate>, Option<Rect>),
        start: Entity,
    ) -> HashMap<Entity, Vec<Pad>> {
        let mut paths = HashMap::from([(start, Vec::new())]);
        let mut open = VecDeque::from([start]);
        while let Some(entity) = open.pop_front() {
            let Some(from) = all.iter().find(|candidate| candidate.entity == entity) else {
                continue;
            };
            for (direction, button) in DIRECTIONS {
                let Some(next) = next_in(all, *from, direction, *area) else {
                    continue;
                };
                if paths.contains_key(&next.entity) {
                    continue;
                }
                let mut path = paths[&entity].clone();
                path.push(button);
                paths.insert(next.entity, path);
                open.push_back(next.entity);
            }
        }
        paths
    }

    /// Selects the first control with `C` that is `wanted`, with the d-pad.
    fn go_to<C: Component>(app: &mut App, pad: Entity, wanted: impl Fn(&C) -> bool) {
        let mut found = app.world_mut().query::<(Entity, &C, &ComputedNode)>();
        let target = found
            .iter(app.world())
            // The hotbar of play is hidden and has no size.
            .find(|(_, c, node)| wanted(c) && node.size().min_element() > 0.0)
            .map(|(entity, ..)| entity);
        let here = on_screen(app);
        let path = selected(app)
            .zip(target)
            .and_then(|(from, target)| paths(&here, from).remove(&target));
        assert!(path.is_some(), "the d-pad leads there");
        for button in path.unwrap_or_default() {
            tap(app, pad, button);
        }
        assert_eq!(selected(app), target);
    }

    fn go_to_slot(app: &mut App, pad: Entity, slot: Slot) {
        go_to::<SlotView>(app, pad, |view| view.0 == slot);
    }

    /// Where the focus ring is on screen.
    fn ring(app: &mut App) -> Option<Rect> {
        let mut rings = app
            .world_mut()
            .query_filtered::<&InheritedVisibility, With<FocusRingView>>();
        let shown = rings.iter(app.world()).any(|shown| shown.get());
        place_of::<FocusRingView>(app, |_| true)
            .filter(|_| shown)
            .map(|(place, _)| place)
    }

    #[test]
    fn every_slot_can_be_reached_from_every_other() {
        // specification/CONTROLS.md, Controller: the left stick and the d-pad
        // move from slot to slot, on every screen with slots; in the smallest
        // window the panels are drawn smaller.
        for window in [WINDOW, SMALLEST_WINDOW] {
            for screen in InGameOverlay::WITH_SLOTS {
                let (mut app, pad) = play(window, &[]);
                open(&mut app, pad, screen);
                let here = on_screen(&mut app);
                assert!(here.0.len() > 36, "{screen:?} shows its slots");
                let start = selected(&app).unwrap_or(Entity::PLACEHOLDER);
                let there = paths(&here, start);
                // From each slot one step after the other leads back to the
                // first one.
                let mut back = HashSet::from([start]);
                loop {
                    let known = back.len();
                    for from in &here.0 {
                        let leads = |(direction, _)| {
                            next_in(&here.0, *from, direction, here.1)
                                .is_some_and(|next| back.contains(&next.entity))
                        };
                        if !back.contains(&from.entity) && DIRECTIONS.into_iter().any(leads) {
                            back.insert(from.entity);
                        }
                    }
                    if back.len() == known {
                        break;
                    }
                }
                for one in &here.0 {
                    assert!(there.contains_key(&one.entity), "{screen:?}, to {one:?}");
                    assert!(back.contains(&one.entity), "{screen:?}, from {one:?}");
                }
            }
        }
    }

    #[test]
    fn a_push_of_the_stick_moves_one_slot_and_the_ring_goes_with_the_selection() {
        // specification/CONTROLS.md, Controller; specification/INTERFACE.md,
        // Controls and their states: what the controller would act on shows the
        // focus ring.
        let (mut app, pad) = inventory_open(&[]);
        let first = selected_slot(&app);
        assert!(first.is_some(), "a slot is selected from the start");
        push_stick(&mut app, pad, true, Vec2::X);
        (0..10).for_each(|_| app.update());
        assert_eq!(selected_slot(&app), Some(Slot::Grid(1)), "from {first:?}");
        push_stick(&mut app, pad, true, Vec2::ZERO);
        app.update();
        push_stick(&mut app, pad, true, Vec2::NEG_Y);
        settle(&mut app);
        assert_eq!(selected_slot(&app), Some(Slot::Grid(10)));
        let place = place_of::<SlotView>(&mut app, |view| view.0 == Slot::Grid(10));
        let ring = ring(&mut app);
        assert!(ring.is_some(), "the ring shows");
        assert_eq!(ring, place.map(|(place, _)| place));
    }

    #[test]
    fn a_held_direction_moves_on_after_0_4_seconds_and_then_every_0_1() {
        // game-mechanics/CONTROLLER.md, Held direction in a menu, for the d-pad
        // and the left stick alike. The item list has rows enough to go down.
        for stick in [true, false] {
            let (mut app, pad) = inventory_open(&[]);
            go_to::<ItemSearch>(&mut app, pad, |_| true);
            let hold = |app: &mut App, held: bool| {
                if stick {
                    let to = if held { Vec2::NEG_Y } else { Vec2::ZERO };
                    push_stick(app, pad, true, to);
                } else {
                    set_button(app, pad, Pad::DPadDown, held);
                }
            };
            hold(&mut app, true);
            let mut before = selected(&app);
            let mut moves = Vec::new();
            for update in 0..=35 {
                app.update();
                if selected(&app) != before {
                    moves.push(update * FRAME.as_millis());
                }
                before = selected(&app);
            }
            assert_eq!(moves, [0, 400, 500, 600, 700], "stick: {stick}");
            hold(&mut app, false);
            (0..30).for_each(|_| app.update());
            assert_eq!(selected(&app), before, "let go, stick: {stick}");
        }
    }

    #[test]
    fn a_direction_held_since_before_the_screen_opened_moves_nothing() {
        // No spec states this: a player who walks on while opening the
        // inventory has not asked for another slot.
        let (mut app, pad) = play(WINDOW, &[]);
        push_stick(&mut app, pad, true, Vec2::X);
        set_button(&mut app, pad, Pad::DPadDown, true);
        app.update();
        tap(&mut app, pad, Pad::North);
        (0..40).for_each(|_| app.update());
        assert_eq!(selected_slot(&app), Some(FIRST));
    }

    #[test]
    fn a_taken_stack_goes_with_the_selection_and_the_view_button_drops_it() {
        // specification/CONTROLS.md, Controller.
        let (mut app, pad) = inventory_open(&[stone(5)]);
        go_to_slot(&mut app, pad, Slot::Hotbar(0));
        tap(&mut app, pad, Pad::Select);
        let asked = |app: &mut App| {
            let mut drops = app.world_mut().resource_mut::<Messages<DropHeldStack>>();
            drops.drain().count()
        };
        assert_eq!(asked(&mut app), 0, "nothing is taken yet");
        tap(&mut app, pad, Pad::South);
        for button in [Pad::DPadUp, Pad::DPadRight] {
            let stack_at = |app: &mut App| {
                let place = place_of::<HeldStackView>(app, |_| true);
                place.map(|(place, _)| place.center())
            };
            settle(&mut app);
            let from = (stack_at(&mut app), ring(&mut app));
            tap(&mut app, pad, button);
            settle(&mut app);
            let to = (stack_at(&mut app), ring(&mut app));
            let moved = |from: Option<Vec2>, to: Option<Vec2>| Some(to? - from?);
            let ring_moved = moved(from.1.map(|r| r.center()), to.1.map(|r| r.center()));
            assert!(ring_moved.is_some_and(|by| by != Vec2::ZERO), "{button:?}");
            assert_eq!(moved(from.0, to.0), ring_moved, "{button:?}");
        }
        assert_eq!(held(&app), Some(stone(5)), "still taken");
        set_button(&mut app, pad, Pad::Select, true);
        app.update();
        // The world, which this test has none of, drops it when asked
        // (`crate::inventory::drops`).
        assert_eq!(asked(&mut app), 1);
        assert_eq!(overlay(&app), InGameOverlay::Inventory, "it stays open");
    }

    #[test]
    fn pressing_the_right_stick_in_crafts_as_many_as_possible() {
        // specification/CONTROLS.md, Controller; on any other slot of the
        // inventory it does nothing.
        let (mut app, pad) = inventory_open(&[logs(3)]);
        go_to_slot(&mut app, pad, Slot::Hotbar(0));
        tap(&mut app, pad, Pad::RightThumb);
        assert_eq!(held(&app), None, "not a result slot");
        tap(&mut app, pad, Pad::South);
        go_to_slot(&mut app, pad, Slot::Craft(1));
        tap(&mut app, pad, Pad::South);
        go_to_slot(&mut app, pad, Slot::Output);
        let once = slot(&app, Slot::Output).map_or(0, |made| made.count);
        assert!(once > 0, "logs make planks");
        tap(&mut app, pad, Pad::RightThumb);
        assert_eq!(held(&app).map(|made| made.count), Some(3 * once));
        assert_eq!(slot(&app, Slot::Craft(1)), None, "all used up");
    }

    #[test]
    fn a_controller_takes_puts_splits_and_swaps_as_the_mouse_does() {
        // specification/CONTROLS.md, Controller; specification/ITEMS.md, The
        // inventory screen.
        let (mut app, pad) = inventory_open(&[stone(5), ItemStack::new(COAL, 2)]);
        go_to_slot(&mut app, pad, Slot::Hotbar(0));
        tap(&mut app, pad, Pad::West);
        assert_eq!(held(&app), Some(stone(3)), "the larger half");
        go_to_slot(&mut app, pad, Slot::Grid(4));
        tap(&mut app, pad, Pad::West);
        assert_eq!(slot(&app, Slot::Grid(4)), Some(stone(1)), "one put");
        go_to_slot(&mut app, pad, Slot::Grid(13));
        tap(&mut app, pad, Pad::South);
        assert_eq!(slot(&app, Slot::Grid(13)), Some(stone(2)), "the rest put");
        assert_eq!(held(&app), None);
        tap(&mut app, pad, Pad::South);
        assert_eq!(held(&app), Some(stone(2)), "the whole stack taken");
        go_to_slot(&mut app, pad, Slot::Hotbar(1));
        tap(&mut app, pad, Pad::South);
        assert_eq!(slot(&app, Slot::Hotbar(1)), Some(stone(2)), "swapped");
        assert_eq!(held(&app), Some(ItemStack::new(COAL, 2)));
    }

    #[test]
    fn the_top_face_button_moves_a_stack_between_the_backpack_and_the_hotbar() {
        // specification/CONTROLS.md, Controller; what does not fit stays, as
        // no move loses an item.
        let full: Vec<ItemStack> = [stone(60)]
            .into_iter()
            .chain((0..8).map(|_| ItemStack::new(COAL, 64)))
            .collect();
        let (mut app, pad) = inventory_open(&full);
        go_to_slot(&mut app, pad, Slot::Hotbar(0));
        tap(&mut app, pad, Pad::North);
        assert_eq!(slot(&app, Slot::Hotbar(0)), None);
        assert_eq!(slot(&app, Slot::Grid(0)), Some(stone(60)));
        let mut inventory = app.own_mut::<Inventory>();
        inventory.add(&stone(14));
        assert_eq!(slot(&app, Slot::Hotbar(0)), Some(stone(10)));
        go_to_slot(&mut app, pad, Slot::Grid(0));
        tap(&mut app, pad, Pad::North);
        assert_eq!(slot(&app, Slot::Hotbar(0)), Some(stone(64)), "joined");
        assert_eq!(slot(&app, Slot::Grid(0)), Some(stone(10)), "no room for it");
        assert_eq!(overlay(&app), InGameOverlay::Inventory, "it stays open");
    }

    #[test]
    fn a_controller_crafts_at_both_grids() {
        // specification/CONTROLS.md, Controller; specification/RECIPES.md,
        // Crafting.
        for screen in [InGameOverlay::Inventory, InGameOverlay::Workbench] {
            let (mut app, pad) = play(WINDOW, &[logs(2)]);
            open(&mut app, pad, screen);
            go_to_slot(&mut app, pad, Slot::Hotbar(0));
            tap(&mut app, pad, Pad::South);
            go_to_slot(&mut app, pad, Slot::Craft(1));
            tap(&mut app, pad, Pad::South);
            assert_eq!(held(&app), None, "{screen:?}: both in the grid");
            go_to_slot(&mut app, pad, Slot::Output);
            let made = slot(&app, Slot::Output);
            assert!(made.is_some(), "{screen:?} makes planks");
            tap(&mut app, pad, Pad::South);
            assert_eq!(held(&app), made, "{screen:?}: onto the pointer");
            tap(&mut app, pad, Pad::West);
            assert_eq!(slot(&app, Slot::Hotbar(0)), made, "{screen:?}: put away");
            assert_eq!(slot(&app, Slot::Craft(1)), None, "{screen:?}: used up");
        }
    }

    #[test]
    fn a_controller_fills_the_furnace_and_takes_its_output() {
        // specification/CONTROLS.md, Controller; specification/RECIPES.md, The
        // furnace.
        let (mut app, pad) = play(WINDOW, &[logs(1), ItemStack::new(COAL, 2)]);
        open(&mut app, pad, InGameOverlay::Furnace);
        for (from, to) in [(0, FurnaceSlot::Input), (1, FurnaceSlot::Fuel)] {
            go_to_slot(&mut app, pad, Slot::Hotbar(from));
            tap(&mut app, pad, Pad::South);
            go_to::<FurnaceSlotView>(&mut app, pad, |view| view.0 == to);
            tap(&mut app, pad, Pad::South);
        }
        let mut contents = app.world_mut().resource_mut::<BlockContents>();
        let furnace = contents.furnace_mut(FURNACE_PLACE);
        let slots = furnace.map(|furnace| {
            let filled = (furnace.slots.input.clone(), furnace.slots.fuel.clone());
            furnace.slots.output = Some(stone(4));
            filled
        });
        assert_eq!(slots, Some((Some(logs(1)), Some(ItemStack::new(COAL, 2)))));
        go_to::<FurnaceSlotView>(&mut app, pad, |view| view.0 == FurnaceSlot::Output);
        tap(&mut app, pad, Pad::South);
        assert_eq!(held(&app), Some(stone(4)));
    }

    #[test]
    fn a_controller_moves_stacks_into_the_chest_and_out_of_it() {
        // Issue #1003: items move both ways with a controller too.
        // specification/CONTROLS.md, Controller: pressing the right stick in
        // does what shift does with the mouse.
        let (mut app, pad) = play(WINDOW, &[stone(40)]);
        open(&mut app, pad, InGameOverlay::Chest);
        let in_chest = |app: &App, slot: usize| {
            let contents = app.world().resource::<BlockContents>();
            contents.chest(FURNACE_PLACE)?.slots.get(slot)?.clone()
        };
        go_to_slot(&mut app, pad, Slot::Hotbar(0));
        tap(&mut app, pad, Pad::RightThumb);
        assert_eq!(slot(&app, Slot::Hotbar(0)), None);
        assert_eq!(in_chest(&app, 0), Some(stone(40)));
        go_to::<ChestSlotView>(&mut app, pad, |view| view.0 == 0);
        tap(&mut app, pad, Pad::South);
        assert_eq!(held(&app), Some(stone(40)), "onto the pointer");
        go_to::<ChestSlotView>(&mut app, pad, |view| view.0 == 20);
        tap(&mut app, pad, Pad::South);
        assert_eq!(in_chest(&app, 20), Some(stone(40)));
        tap(&mut app, pad, Pad::RightThumb);
        assert_eq!(in_chest(&app, 20), None);
        assert_eq!(slot(&app, Slot::Hotbar(0)), Some(stone(40)));
        assert_eq!(held(&app), None);
    }

    #[test]
    fn a_controller_reaches_the_lower_rows_of_a_large_chest() {
        // specification/BLOCKS.md, Chest: either half keeps its own items;
        // specification/CONTROLS.md: a controller can do everything the mouse can.
        let (mut app, pad) = play(WINDOW, &[stone(40)]);
        let lower = FURNACE_PLACE + IVec3::X;
        app.insert_resource(UsedChest(ChestPlaces {
            upper: FURNACE_PLACE,
            lower: Some(lower),
        }));
        open(&mut app, pad, InGameOverlay::Chest);
        let in_lower = |app: &App, slot: usize| {
            let contents = app.world().resource::<BlockContents>();
            contents.chest(lower)?.slots.get(slot)?.clone()
        };
        go_to_slot(&mut app, pad, Slot::Hotbar(0));
        tap(&mut app, pad, Pad::South);
        go_to::<ChestSlotView>(&mut app, pad, |view| view.0 == 27 + 20);
        tap(&mut app, pad, Pad::South);
        assert_eq!(in_lower(&app, 20), Some(stone(40)));
        tap(&mut app, pad, Pad::RightThumb);
        assert_eq!(in_lower(&app, 20), None);
        assert_eq!(slot(&app, Slot::Hotbar(0)), Some(stone(40)));
    }

    #[test]
    fn the_top_button_moves_between_backpack_and_hotbar_at_a_chest_too() {
        // specification/CONTROLS.md, Controller: on the inventory screen and
        // every other screen with slots.
        let (mut app, pad) = play(WINDOW, &[stone(40)]);
        open(&mut app, pad, InGameOverlay::Chest);
        for (from, to) in [
            (Slot::Hotbar(0), Slot::Grid(0)),
            (Slot::Grid(0), Slot::Hotbar(0)),
        ] {
            go_to_slot(&mut app, pad, from);
            tap(&mut app, pad, Pad::North);
            assert_eq!(slot(&app, from), None, "{from:?}");
            assert_eq!(slot(&app, to), Some(stone(40)), "{from:?}");
        }
    }

    #[test]
    fn a_controller_scrolls_the_item_list_and_picks_from_it_in_creative_mode_only() {
        // specification/ITEMS.md, The item list; specification/CONTROLS.md: a
        // controller can do everything the mouse can.
        for mode in [GameMode::Survival, GameMode::Creative] {
            let (mut app, pad) = inventory_open(&[]);
            app.insert_resource(mode);
            go_to::<ItemSearch>(&mut app, pad, |_| true);
            (0..12).for_each(|_| tap(&mut app, pad, Pad::DPadDown));
            settle(&mut app);
            let item = selected(&app).and_then(|slot| app.world().get::<ListedItem>(slot));
            let item = item.map(|item| item.0.clone());
            assert!(item.is_some(), "still in the list");
            let ring = ring(&mut app).unwrap_or_default();
            let area = place_of::<ItemListArea>(&mut app, |_| true).map(|(place, _)| place);
            assert!(
                area.is_some_and(|area| inside(ring, area)),
                "{ring:?} is in view in {area:?}"
            );
            let mut tooltips = app.world_mut().query_filtered::<(), With<Tooltip>>();
            assert_eq!(tooltips.iter(app.world()).count(), 1, "it is named");
            tap(&mut app, pad, Pad::South);
            let wanted = item.filter(|_| mode == GameMode::Creative);
            assert_eq!(held(&app), wanted, "{mode:?}");
            // specification/CONTROLS.md, Controller: a full stack.
            tap(&mut app, pad, Pad::RightThumb);
            let full = wanted.map(|item| item.of_count(item.limit()));
            assert_eq!(held(&app), full, "{mode:?}, the right stick");
        }
    }

    #[test]
    fn the_search_field_is_entered_and_left_and_then_the_screen_closes() {
        // specification/CONTROLS.md, Default layout: the right face button goes
        // back one step.
        let (mut app, pad) = inventory_open(&[]);
        let typing = |app: &mut App| {
            let mut fields = app
                .world_mut()
                .query_filtered::<&TextField, With<ItemSearch>>();
            fields.iter(app.world()).any(|field| field.focused)
        };
        go_to::<ItemSearch>(&mut app, pad, |_| true);
        assert!(!typing(&mut app), "it is only selected");
        tap(&mut app, pad, Pad::South);
        assert!(typing(&mut app), "the keyboard types into it");
        tap(&mut app, pad, Pad::DPadDown);
        assert!(!typing(&mut app), "the selection left it");
        tap(&mut app, pad, Pad::DPadUp);
        tap(&mut app, pad, Pad::South);
        tap(&mut app, pad, Pad::East);
        assert!(!typing(&mut app));
        assert_eq!(overlay(&app), InGameOverlay::Inventory, "one step only");
        tap(&mut app, pad, Pad::East);
        assert_eq!(overlay(&app), InGameOverlay::None);
    }

    #[test]
    fn the_item_list_is_searched_with_the_on_screen_keyboard() {
        // specification/CONTROLS.md, On-screen keyboard: it serves every text
        // field; what is pressed on it does nothing to the screen below.
        for button in [Pad::South, Pad::West] {
            let (mut app, pad) = inventory_open(&[stone(5)]);
            app.add_plugins(crate::menu::ControlsPlugin);
            go_to::<ItemSearch>(&mut app, pad, |_| true);
            let search = selected(&app);
            tap(&mut app, pad, button);
            let shown = |app: &App| app.world().resource::<OnScreenKeyboard>().is_shown();
            assert!(shown(&app), "{button:?}");
            assert_eq!(ring(&mut app), None, "the ring is on the keyboard");
            // It opens on the middle letter of the capitals.
            tap(&mut app, pad, Pad::South);
            tap(&mut app, pad, Pad::DPadLeft);
            tap(&mut app, pad, Pad::South);
            tap(&mut app, pad, Pad::North);
            settle(&mut app);
            let typed = |app: &App| Some(app.world().get::<TextField>(search?)?.typed.clone());
            assert_eq!(typed(&app).as_deref(), Some("Gf"));
            assert_eq!(selected(&app), search, "the selection below stays");
            tap(&mut app, pad, Pad::East);
            assert!(!shown(&app));
            assert_eq!(typed(&app).as_deref(), Some("Gf"));
            assert_eq!(overlay(&app), InGameOverlay::Inventory);
            assert_eq!(held(&app), None);
        }
    }

    #[test]
    fn the_mouse_takes_over_and_the_controller_shows_its_slot_before_it_acts() {
        // specification/CONTROLS.md, Controller: the player can switch at any
        // time. That the first press after the mouse acts on nothing is our own
        // choice: the player did not see what it would act on.
        let (mut app, pad) = inventory_open(&[stone(5)]);
        go_to_slot(&mut app, pad, Slot::Hotbar(0));
        assert!(ring(&mut app).is_some());
        app.world_mut()
            .write_message(MouseMotion { delta: Vec2::X });
        settle(&mut app);
        assert_eq!(ring(&mut app), None, "the mouse is in use");
        tap(&mut app, pad, Pad::South);
        assert_eq!(held(&app), None, "the press only shows the slot");
        assert!(ring(&mut app).is_some());
        tap(&mut app, pad, Pad::South);
        assert_eq!(held(&app), Some(stone(5)));
        // The keys work on beside it.
        set_key(&mut app, crate::inventory::INVENTORY_KEY, true);
        settle(&mut app);
        assert_eq!(overlay(&app), InGameOverlay::None);
    }
}

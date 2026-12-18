//! The player's inventory: a hotbar of 9 slots and a grid of 3 rows of 9
//! further slots, with one hotbar slot in hand (`specification/ITEMS.md`,
//! Inventory and stacking; `game-mechanics/MISC.md`, Stacking and
//! inventory).
//!
//! Items of one kind in one state join into one stack up to the stack
//! limit, 64. The keys
//! 1 to 9 choose the hotbar slot in hand, the mouse wheel moves it to the
//! previous or the next slot during play, and E opens and closes the
//! inventory screen (`specification/CONTROLS.md`, Inventory and menu). The
//! screen is an in-game overlay: the world keeps running while it is open,
//! but the player's own looking, walking, breaking and placing wait until it
//! closes ([`crate::app_state::player_controls`]). Escape closes it and opens
//! the in-game menu (`crate::menu::pause_menu`).
//!
//! The inventory also has its own 2 by 2 crafting grid and the grid's
//! output slot, which the inventory screen shows (`specification/RECIPES.md`,
//! Crafting). A left click on the output slot takes the whole output onto
//! the pointer ([`pointer`]). A click of any other mouse button takes the
//! output into the inventory: when there is no room for any of it, nothing
//! is made; when there is room for part of it, the craft is made and the
//! rest stays in the output slot. When the screen closes, the items in the
//! grid and output left in the output slot go back into the inventory, and
//! what does not fit is dropped into the world ([`drops`]).
//!
//! While the workbench screen is open, its 3 by 3 grid takes the place of
//! the inventory's own grid, with the same output slot and the same rules;
//! E closes it as it closes the inventory screen.
//!
//! Moving items with the mouse on the inventory screen is in [`pointer`],
//! dropping items and picking them up again in [`drops`].

pub mod drops;
pub mod pointer;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::app_state::{AppState, InGameOverlay, OpensOverlay, overlay_open, playing};
use crate::blocks::kinds::workbench::{GRID_HEIGHT, GRID_WIDTH};
use crate::crafting::grid::CraftingGrid;
use crate::items::stack::ItemStack;
use crate::items::tools::Tool;

use pointer::{DropHeldStack, HeldStack};

/// Slots in the hotbar (`game-mechanics/MISC.md`, Stacking and inventory).
pub const HOTBAR_SLOTS: usize = 9;
/// Rows of the grid of further slots.
pub const GRID_ROWS: usize = 3;
/// Slots in each row of the grid.
pub const GRID_COLUMNS: usize = 9;
/// Slots in the grid.
pub const GRID_SLOTS: usize = GRID_ROWS * GRID_COLUMNS;
/// The most items one slot holds, the same for every kind
/// (`game-mechanics/MISC.md`, Stacking and inventory).
pub const STACK_LIMIT: u32 = 64;
/// The width and the height of the inventory's own crafting grid, in slots
/// (`specification/RECIPES.md`, Crafting).
pub const CRAFTING_SIZE: usize = 2;

/// The key that opens and closes the inventory screen
/// (`specification/CONTROLS.md`, Inventory and menu).
pub const INVENTORY_KEY: KeyCode = KeyCode::KeyE;

/// The keys 1 to 9, each choosing the hotbar slot of its number.
pub const HOTBAR_KEYS: [KeyCode; HOTBAR_SLOTS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// One slot of the inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// A hotbar slot, from 0 (key 1) to 8 (key 9).
    Hotbar(usize),
    /// A grid slot, row by row from the top left, from 0 to 26.
    Grid(usize),
    /// A slot of the crafting grid, row by row from the top left.
    Craft(usize),
    /// The output slot of the crafting grid.
    Output,
}

/// The player's inventory: what each slot holds and which hotbar slot is in
/// hand. A slot holds no stack of 0 items and no stack above the limit.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Inventory {
    hotbar: [Option<ItemStack>; HOTBAR_SLOTS],
    grid: [Option<ItemStack>; GRID_SLOTS],
    selected: usize,
    /// The crafting grid of the open screen: the inventory's own, 2 by 2,
    /// or the workbench's, 3 by 3, while the workbench screen is open.
    /// Closing either screen empties it ([`drops`]).
    crafting: CraftingGrid,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::from_slots(Default::default(), Default::default(), 0)
    }
}

impl Inventory {
    /// An inventory holding these slots, as a save keeps them. A stack of 0
    /// items leaves its slot empty, a stack above the limit is cut to the
    /// limit, and a hotbar slot beyond the last is taken as the first.
    pub fn from_slots(
        hotbar: [Option<ItemStack>; HOTBAR_SLOTS],
        grid: [Option<ItemStack>; GRID_SLOTS],
        selected: usize,
    ) -> Self {
        let fit = |slot: Option<ItemStack>| {
            slot.filter(|stack| stack.count > 0).map(|stack| ItemStack {
                count: stack.count.min(STACK_LIMIT),
                ..stack
            })
        };
        Self {
            hotbar: hotbar.map(fit),
            grid: grid.map(fit),
            selected: if selected < HOTBAR_SLOTS { selected } else { 0 },
            crafting: CraftingGrid::new(CRAFTING_SIZE, CRAFTING_SIZE),
        }
    }

    /// The hotbar slots, from key 1 to key 9.
    pub fn hotbar(&self) -> &[Option<ItemStack>; HOTBAR_SLOTS] {
        &self.hotbar
    }

    /// The grid slots, row by row from the top left.
    pub fn grid(&self) -> &[Option<ItemStack>; GRID_SLOTS] {
        &self.grid
    }

    /// The hotbar slot in hand, from 0 (key 1) to 8 (key 9).
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The stack in hand, from the selected hotbar slot; `None` for an empty
    /// hand.
    pub fn item_in_hand(&self) -> Option<&ItemStack> {
        self.get(Slot::Hotbar(self.selected))
    }

    /// The tool or sword in hand, from the selected hotbar slot; `None` for
    /// an empty hand and for an item that is no tool.
    pub fn tool_in_hand(&self) -> Option<Tool> {
        self.item_in_hand().and_then(|held| Tool::from_id(&held.id))
    }

    /// Puts the hotbar slot `slot` in hand. Returns false, and changes
    /// nothing, for a slot beyond the last.
    pub fn select(&mut self, slot: usize) -> bool {
        if slot < HOTBAR_SLOTS {
            self.selected = slot;
        }
        slot < HOTBAR_SLOTS
    }

    /// What a slot holds; `None` for an empty slot and a slot beyond the
    /// last.
    pub fn get(&self, slot: Slot) -> Option<&ItemStack> {
        match slot {
            Slot::Hotbar(i) => self.hotbar.get(i).and_then(Option::as_ref),
            Slot::Grid(i) => self.grid.get(i).and_then(Option::as_ref),
            Slot::Craft(i) => self.crafting.get(i),
            Slot::Output => self.crafting.output(),
        }
    }

    /// Every slot, the hotbar first, then the grid.
    fn slots_mut(&mut self) -> impl Iterator<Item = &mut Option<ItemStack>> {
        self.hotbar.iter_mut().chain(self.grid.iter_mut())
    }

    /// How many items of `stack`'s kind and state the inventory has room
    /// for.
    pub fn room_for(&self, stack: &ItemStack) -> u32 {
        self.hotbar
            .iter()
            .chain(self.grid.iter())
            .map(|slot| match slot {
                None => STACK_LIMIT,
                Some(held) if held.stacks_with(stack) => STACK_LIMIT.saturating_sub(held.count),
                Some(_) => 0,
            })
            .sum()
    }

    /// Puts as many items of `stack` into the inventory as fit, and returns
    /// how many it took; the rest is left over. They first fill the stacks
    /// of the same kind and state that are not full, then the empty slots, each in
    /// slot order: the hotbar first, then the grid.
    pub fn add(&mut self, stack: &ItemStack) -> u32 {
        let mut left = stack.count;
        for held in self.slots_mut().flatten() {
            if left == 0 {
                break;
            }
            if held.stacks_with(stack) && held.count < STACK_LIMIT {
                let moved = left.min(STACK_LIMIT - held.count);
                held.count += moved;
                left -= moved;
            }
        }
        for slot in self.slots_mut() {
            if left == 0 {
                break;
            }
            if slot.is_none() {
                let moved = left.min(STACK_LIMIT);
                *slot = Some(stack.of_count(moved));
                left -= moved;
            }
        }
        stack.count - left
    }

    /// Empties the crafting grid when its screen closes: the items in it
    /// and output left in the output slot go into the inventory as far as
    /// there is room. Returns what did not fit, to be dropped into the
    /// world. The inventory's own 2 by 2 grid is the crafting grid again.
    pub fn close_crafting(&mut self) -> Vec<ItemStack> {
        let mut rest = Vec::new();
        for stack in self.crafting.empty() {
            let taken = self.add(&stack);
            if taken < stack.count {
                rest.push(stack.of_count(stack.count - taken));
            }
        }
        self.crafting = CraftingGrid::new(CRAFTING_SIZE, CRAFTING_SIZE);
        rest
    }

    /// Makes the workbench's empty 3 by 3 grid the crafting grid when its
    /// screen opens (`game-mechanics/RECIPES.md`, Recipes: grids). The
    /// workbench keeps no items, so the grid always opens empty. What the
    /// grid held before is put back as on closing; returns what did not
    /// fit, to be dropped into the world.
    pub fn open_workbench(&mut self) -> Vec<ItemStack> {
        let rest = self.close_crafting();
        self.crafting = CraftingGrid::new(GRID_WIDTH, GRID_HEIGHT);
        rest
    }

    /// Takes what the output slot holds into the inventory. Output left in
    /// the slot is taken as far as there is room, and nothing is crafted.
    /// Otherwise one craft is made when the inventory has room for any of
    /// its output, and what does not fit stays in the output slot.
    fn take_output(&mut self) {
        let Some(output) = self.crafting.output().cloned() else {
            return;
        };
        if !self.crafting.is_left_over() {
            if self.room_for(&output) == 0 {
                return;
            }
            for empty in self.crafting.use_inputs() {
                self.add(&empty);
            }
        }
        let taken = self.add(&output);
        let rest = (taken < output.count).then(|| output.of_count(output.count - taken));
        self.crafting.leave(rest);
    }

    /// Takes every item out of the inventory, the crafting grid included,
    /// and returns them, each slot's stack as it was: when the player dies,
    /// they drop all their items (`specification/ITEMS.md`).
    pub fn take_all(&mut self) -> Vec<ItemStack> {
        let mut all: Vec<ItemStack> = self
            .hotbar
            .iter_mut()
            .chain(self.grid.iter_mut())
            .filter_map(Option::take)
            .collect();
        all.extend(self.crafting.empty());
        all
    }

    /// Takes items out of the hotbar slot in hand: one item, or the whole
    /// stack when `whole_stack` is set. `None` when the slot is empty.
    pub fn take_selected(&mut self, whole_stack: bool) -> Option<ItemStack> {
        let slot = self.hotbar.get_mut(self.selected)?;
        let held = slot.as_mut()?;
        if whole_stack || held.count <= 1 {
            return slot.take();
        }
        held.count -= 1;
        Some(held.of_count(1))
    }
}

/// The inventory, the hotbar keys and the key that opens the inventory
/// screen. Dropping and picking up need the world the items lie in, so the
/// world area adds them ([`drops::DroppedItemsPlugin`]).
pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DropHeldStack>()
            // The input plugin adds it in the game; a test app may not have it.
            .add_message::<MouseWheel>()
            .add_systems(OnEnter(AppState::InGame), start_inventory)
            .add_systems(OnExit(AppState::InGame), forget_inventory)
            .add_systems(
                Update,
                (
                    select_with_number_keys,
                    select_with_wheel,
                    toggle_inventory_screen.in_set(OpensOverlay),
                )
                    .run_if(playing)
                    .run_if(resource_exists::<Inventory>),
            );
    }
}

/// A new world starts with an empty inventory; a world opened from its save
/// keeps the inventory the save put in. The pointer starts empty.
fn start_inventory(mut commands: Commands, existing: Option<Res<Inventory>>) {
    if existing.is_none() {
        commands.insert_resource(Inventory::default());
    }
    commands.insert_resource(HeldStack::default());
}

/// The inventory and the pointer do not outlast the world they belong to.
fn forget_inventory(mut commands: Commands) {
    commands.remove_resource::<Inventory>();
    commands.remove_resource::<HeldStack>();
}

/// How far a scroll reported in pixels, as a touchpad or a smooth wheel
/// reports it, goes for one step of the wheel. A technical choice, not a
/// rule of the game.
const PIXELS_PER_WHEEL_STEP: f32 = 40.0;

/// The keys 1 to 9 choose the hotbar slot in hand, also on the inventory
/// screen.
fn select_with_number_keys(keys: Res<ButtonInput<KeyCode>>, mut inventory: ResMut<Inventory>) {
    if let Some(slot) = HOTBAR_KEYS.iter().position(|&key| keys.just_pressed(key))
        && inventory.selected() != slot
    {
        inventory.select(slot);
    }
}

/// The hotbar slot `steps` slots after `selected`: a negative count goes
/// back. The selection wraps around at both ends of the hotbar
/// (`specification/CONTROLS.md`, Inventory and menu).
pub fn stepped_slot(selected: usize, steps: i32) -> usize {
    // Whole numbers that cannot overflow: a slot below 9 and any step count.
    let slots = HOTBAR_SLOTS as i64;
    let slot = (selected as i64 % slots + i64::from(steps)).rem_euclid(slots);
    usize::try_from(slot).unwrap_or(0)
}

/// The steps of the wheel not yet used, as a fraction of one step: what a
/// touchpad scrolled that does not yet make a whole step.
#[derive(Default)]
struct WheelLeft(f32);

/// The mouse wheel moves the hotbar slot in hand during play while no
/// screen is open: down to the next slot, up to the previous one, one slot
/// per step, wrapping around at both ends (`specification/CONTROLS.md`,
/// Inventory and menu). On a screen the wheel is left to that screen, and
/// what was scrolled there is not saved up for later.
fn select_with_wheel(
    mut wheel: MessageReader<MouseWheel>,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut left: Local<WheelLeft>,
    mut inventory: ResMut<Inventory>,
) {
    let turned: f32 = wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y,
            MouseScrollUnit::Pixel => turn.y / PIXELS_PER_WHEEL_STEP,
        })
        .filter(|steps| steps.is_finite())
        .sum();
    if overlay_open(overlay.as_deref()) {
        left.0 = 0.0;
        return;
    }
    // Up (a positive turn) goes back to the previous slot.
    let total = left.0 - turned;
    let whole = total.trunc();
    left.0 = total - whole;
    // A turn of more steps than the hotbar has slots wraps around anyway.
    let steps = (whole % HOTBAR_SLOTS as f32) as i32;
    if steps != 0 {
        let slot = stepped_slot(inventory.selected(), steps);
        inventory.select(slot);
    }
}

/// The inventory key opens the inventory screen during play and closes it
/// again; it also closes the workbench screen. The in-game menu is not open
/// meanwhile ([`playing`]).
fn toggle_inventory_screen(
    keys: Res<ButtonInput<KeyCode>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    next: Option<ResMut<NextState<InGameOverlay>>>,
) {
    if !keys.just_pressed(INVENTORY_KEY) {
        return;
    }
    let (Some(overlay), Some(mut next)) = (overlay, next) else {
        return;
    };
    next.set(match overlay.get() {
        InGameOverlay::None => InGameOverlay::Inventory,
        // E also closes the workbench screen (`specification/CONTROLS.md`)
        // and the furnace screen, which no spec names yet.
        InGameOverlay::Inventory | InGameOverlay::Workbench | InGameOverlay::Furnace => {
            InGameOverlay::None
        }
        // The inventory does not open over the debug world generation
        // panel.
        InGameOverlay::WorldGenPanel => InGameOverlay::WorldGenPanel,
        // Only returning to the world closes the death screen.
        InGameOverlay::Death => InGameOverlay::Death,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const DIRT: &str = "wanderlands:dirt";
    const SAND: &str = "wanderlands:sand";

    fn stack(id: &str, count: u32) -> ItemStack {
        ItemStack::new(id, count)
    }

    /// `count` planks of the tree type `tree`.
    fn planks(tree: &str, count: u32) -> ItemStack {
        let states = crate::blocks::state::tree_states(tree);
        ItemStack::new("wanderlands:planks", count).with_states(states)
    }

    // specification/ITEMS.md, Wood and planks: planks of different tree
    // types do not stack together.
    #[test]
    fn planks_of_two_tree_types_take_two_slots() {
        let mut inventory = Inventory::default();
        assert_eq!(inventory.add(&planks("oak", 10)), 10);
        assert_eq!(inventory.add(&planks("birch", 10)), 10);
        assert_eq!(inventory.get(Slot::Hotbar(0)), Some(&planks("oak", 10)));
        assert_eq!(inventory.get(Slot::Hotbar(1)), Some(&planks("birch", 10)));
    }

    // specification/ITEMS.md, Wood and planks: a stack of oak planks has no
    // room for birch planks.
    #[test]
    fn a_stack_of_one_tree_type_has_no_room_for_another() {
        let oak = || Some(planks("oak", 60));
        let inventory = Inventory::from_slots(
            std::array::from_fn(|_| oak()),
            std::array::from_fn(|_| oak()),
            0,
        );
        assert_eq!(inventory.room_for(&planks("birch", 1)), 0);
    }

    // specification/ITEMS.md, What an item is: one item dropped from a
    // stack is of the stack's tree type.
    #[test]
    fn one_item_taken_from_the_hand_keeps_its_tree_type() {
        let mut inventory = Inventory::default();
        inventory.add(&planks("beech", 5));
        assert_eq!(inventory.take_selected(false), Some(planks("beech", 1)));
    }

    const STICK: &str = crate::crafting::recipes::STICK_ID;
    const FENCE: &str = crate::blocks::kinds::fence::FENCE_ID;

    /// An inventory with the workbench's grid open and each of `stacks` put
    /// into its grid slot, numbered row by row from the top left.
    fn workbench_holding(stacks: &[(usize, ItemStack)]) -> Inventory {
        let mut inventory = Inventory::default();
        assert!(inventory.open_workbench().is_empty(), "the grid was empty");
        for (slot, stack) in stacks {
            let mut held = Some(stack.clone());
            inventory.click(Slot::Craft(*slot), &mut held, MouseButton::Left);
        }
        inventory
    }

    /// The fence pattern, PSP / PSP, in the rows `top` and `top + 1` of the
    /// workbench grid.
    fn fence_from_row(top: usize) -> Inventory {
        let first = top * GRID_WIDTH;
        let plank = || planks("oak", 1);
        let stick = || stack(STICK, 1);
        workbench_holding(&[
            (first, plank()),
            (first + 1, stick()),
            (first + 2, plank()),
            (first + GRID_WIDTH, plank()),
            (first + GRID_WIDTH + 1, stick()),
            (first + GRID_WIDTH + 2, plank()),
        ])
    }

    // game-mechanics/RECIPES.md, Recipes: grids and counts: Fence, PSP /
    // PSP, 3 by 3, gives 3 fences.
    #[test]
    fn the_workbench_grid_makes_a_fence_in_its_top_two_rows() {
        let inventory = fence_from_row(0);
        assert_eq!(inventory.get(Slot::Output), Some(&stack(FENCE, 3)));
    }

    // specification/RECIPES.md, Crafting: a recipe may be placed anywhere
    // in the grid where it fits.
    #[test]
    fn the_workbench_grid_makes_a_fence_in_its_bottom_two_rows() {
        let inventory = fence_from_row(1);
        assert_eq!(inventory.get(Slot::Output), Some(&stack(FENCE, 3)));
    }

    // specification/RECIPES.md, Crafting: a recipe made for the small grid
    // also works in the workbench's larger grid. Sticks, P / P, here in the
    // right column of the bottom two rows.
    #[test]
    fn a_recipe_of_the_small_grid_works_in_a_corner_of_the_workbench_grid() {
        let inventory = workbench_holding(&[(5, planks("oak", 1)), (8, planks("oak", 1))]);
        assert_eq!(inventory.get(Slot::Output), Some(&stack(STICK, 4)));
    }

    // game-mechanics/RECIPES.md, Recipes: grids: the inventory grid is 2 by
    // 2 slots, so it has no fifth slot.
    #[test]
    fn closing_the_workbench_gives_the_inventory_its_2_by_2_grid_again() {
        let mut inventory = workbench_holding(&[]);
        assert!(inventory.close_crafting().is_empty(), "the grid was empty");
        let mut held = Some(stack(DIRT, 1));
        inventory.click(Slot::Craft(4), &mut held, MouseButton::Left);
        assert_eq!(held, Some(stack(DIRT, 1)), "the fifth slot took the stack");
    }

    /// An inventory whose every slot holds a full stack of sand.
    fn full_of_sand() -> Inventory {
        let full = || Some(stack(SAND, STACK_LIMIT));
        Inventory::from_slots(
            std::array::from_fn(|_| full()),
            std::array::from_fn(|_| full()),
            0,
        )
    }

    #[test]
    fn the_inventory_is_a_hotbar_of_9_and_a_grid_of_3_rows_of_9() {
        // The user's decision: 3 rows of 9 and a hotbar of 9.
        let inventory = Inventory::default();
        assert_eq!(inventory.hotbar().len(), 9);
        assert_eq!(inventory.grid().len(), 3 * 9);
        assert!(
            inventory.get(Slot::Hotbar(9)).is_none() && inventory.get(Slot::Grid(27)).is_none()
        );
    }

    #[test]
    fn every_hotbar_slot_can_be_in_hand_and_none_beyond() {
        let mut inventory = Inventory::default();
        for slot in 0..9 {
            assert!(inventory.select(slot));
            assert_eq!(inventory.selected(), slot);
        }
        assert!(!inventory.select(9), "there is no tenth hotbar slot");
        assert_eq!(inventory.selected(), 8, "the slot in hand is unchanged");
    }

    #[test]
    fn items_of_one_kind_join_one_stack_up_to_64() {
        // game-mechanics/MISC.md: every item stacks to 64; the items beyond
        // the limit take another slot.
        let mut inventory = Inventory::default();
        assert_eq!(inventory.add(&stack(DIRT, 40)), 40);
        assert_eq!(inventory.add(&stack(DIRT, 40)), 40);
        assert_eq!(inventory.get(Slot::Hotbar(0)), Some(&stack(DIRT, 64)));
        assert_eq!(inventory.get(Slot::Hotbar(1)), Some(&stack(DIRT, 16)));
    }

    #[test]
    fn a_stack_of_more_than_64_takes_more_than_one_slot() {
        let mut inventory = Inventory::default();
        assert_eq!(inventory.add(&stack(DIRT, 130)), 130);
        let counts: Vec<u32> = inventory
            .hotbar()
            .iter()
            .flatten()
            .map(|s| s.count)
            .collect();
        assert_eq!(counts, vec![64, 64, 2]);
    }

    #[test]
    fn items_of_another_kind_take_a_slot_of_their_own() {
        let mut inventory = Inventory::default();
        inventory.add(&stack(DIRT, 1));
        inventory.add(&stack(SAND, 1));
        assert_eq!(inventory.get(Slot::Hotbar(0)), Some(&stack(DIRT, 1)));
        assert_eq!(inventory.get(Slot::Hotbar(1)), Some(&stack(SAND, 1)));
    }

    #[test]
    fn the_grid_takes_items_once_the_hotbar_is_full() {
        let mut inventory = Inventory::default();
        assert_eq!(inventory.add(&stack(DIRT, 64 * 10)), 64 * 10);
        assert!(inventory.hotbar().iter().all(Option::is_some));
        assert_eq!(inventory.get(Slot::Grid(0)), Some(&stack(DIRT, 64)));
        assert_eq!(inventory.get(Slot::Grid(1)), None);
    }

    #[test]
    fn a_full_inventory_takes_nothing() {
        // specification/ITEMS.md: a full inventory accepts no new item.
        let mut inventory = full_of_sand();
        assert_eq!(inventory.room_for(&stack(DIRT, 1)), 0);
        assert_eq!(inventory.add(&stack(DIRT, 1)), 0);
        assert_eq!(inventory, full_of_sand(), "nothing changed");
    }

    #[test]
    fn an_inventory_with_room_for_part_of_a_stack_takes_that_part() {
        let mut inventory = full_of_sand();
        let mut hotbar = inventory.hotbar().clone();
        hotbar[4] = Some(stack(DIRT, 60));
        inventory = Inventory::from_slots(hotbar, inventory.grid().clone(), 0);
        assert_eq!(inventory.room_for(&stack(DIRT, 1)), 4);
        assert_eq!(inventory.add(&stack(DIRT, 10)), 4, "4 of the 10 fit");
        assert_eq!(inventory.get(Slot::Hotbar(4)), Some(&stack(DIRT, 64)));
    }

    #[test]
    fn a_saved_inventory_never_holds_an_empty_or_overfull_stack() {
        let mut hotbar: [Option<ItemStack>; HOTBAR_SLOTS] = Default::default();
        hotbar[0] = Some(stack(DIRT, 0));
        hotbar[1] = Some(stack(DIRT, 1000));
        let inventory = Inventory::from_slots(hotbar, Default::default(), 42);
        assert_eq!(inventory.get(Slot::Hotbar(0)), None);
        assert_eq!(inventory.get(Slot::Hotbar(1)), Some(&stack(DIRT, 64)));
        assert_eq!(inventory.selected(), 0);
    }

    #[test]
    fn q_takes_one_item_from_the_slot_in_hand() {
        // game-mechanics/MISC.md: one press of Q drops 1 item.
        let mut inventory = Inventory::default();
        inventory.add(&stack(DIRT, 5));
        assert_eq!(inventory.take_selected(false), Some(stack(DIRT, 1)));
        assert_eq!(inventory.get(Slot::Hotbar(0)), Some(&stack(DIRT, 4)));
    }

    #[test]
    fn control_and_q_take_the_whole_stack_in_hand() {
        // game-mechanics/MISC.md: Control and Q drop the whole stack.
        let mut inventory = Inventory::default();
        inventory.add(&stack(DIRT, 5));
        assert_eq!(inventory.take_selected(true), Some(stack(DIRT, 5)));
        assert_eq!(inventory.get(Slot::Hotbar(0)), None);
    }

    #[test]
    fn the_last_item_taken_empties_the_slot() {
        let mut inventory = Inventory::default();
        inventory.add(&stack(DIRT, 1));
        assert_eq!(inventory.take_selected(false), Some(stack(DIRT, 1)));
        assert_eq!(inventory.get(Slot::Hotbar(0)), None);
        assert_eq!(inventory.take_selected(false), None, "nothing is left");
    }

    #[test]
    fn q_takes_only_from_the_slot_in_hand() {
        let mut inventory = Inventory::default();
        inventory.add(&stack(DIRT, 64 + 3));
        inventory.select(1);
        assert_eq!(inventory.take_selected(true), Some(stack(DIRT, 3)));
        inventory.select(2);
        assert_eq!(inventory.take_selected(true), None, "slot 3 is empty");
        assert_eq!(inventory.get(Slot::Hotbar(0)), Some(&stack(DIRT, 64)));
    }

    /// A test app in a world with the inventory plugin and the overlay state.
    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<crate::app_state::PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins(InventoryPlugin);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    fn overlay(app: &App) -> InGameOverlay {
        *app.world().resource::<State<InGameOverlay>>().get()
    }

    #[test]
    fn the_keys_1_to_9_choose_the_hotbar_slot() {
        let mut app = app_in_the_world();
        for (slot, key) in HOTBAR_KEYS.into_iter().enumerate().rev() {
            tap(&mut app, key);
            assert_eq!(app.world().resource::<Inventory>().selected(), slot);
        }
    }

    #[test]
    fn e_opens_the_inventory_screen_and_closes_it_again() {
        // specification/CONTROLS.md: E opens the inventory.
        let mut app = app_in_the_world();
        assert_eq!(overlay(&app), InGameOverlay::None);
        tap(&mut app, INVENTORY_KEY);
        assert_eq!(overlay(&app), InGameOverlay::Inventory);
        tap(&mut app, INVENTORY_KEY);
        assert_eq!(overlay(&app), InGameOverlay::None);
    }

    #[test]
    fn e_closes_the_workbench_screen() {
        // specification/CONTROLS.md: E closes the workbench screen.
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Workbench);
        app.update();
        tap(&mut app, INVENTORY_KEY);
        assert_eq!(overlay(&app), InGameOverlay::None);
    }

    #[test]
    fn e_closes_the_furnace_screen() {
        // No spec states this: specification/CONTROLS.md names E for the
        // inventory and workbench screens only, and the furnace screen
        // follows them.
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Furnace);
        app.update();
        tap(&mut app, INVENTORY_KEY);
        assert_eq!(
            overlay(&app),
            InGameOverlay::None,
            "no spec states this; see above"
        );
    }

    #[test]
    fn e_leaves_the_death_screen_open() {
        // specification/PLAYER.md, Death and return: the dead player returns
        // to the world. No spec states what E does on the death screen; it
        // does not close it, so the player cannot play on while dead.
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Death);
        app.update();
        tap(&mut app, INVENTORY_KEY);
        assert_eq!(overlay(&app), InGameOverlay::Death, "no spec states this");
    }

    /// Turns the mouse wheel by `lines` lines in one message: a positive
    /// count turns it up, away from the player.
    fn turn_wheel(app: &mut App, unit: MouseScrollUnit, y: f32) {
        app.world_mut().write_message(MouseWheel {
            unit,
            x: 0.0,
            y,
            window: Entity::PLACEHOLDER,
            phase: bevy::input::touch::TouchPhase::Moved,
        });
        app.update();
    }

    fn selected(app: &App) -> usize {
        app.world().resource::<Inventory>().selected()
    }

    fn select(app: &mut App, slot: usize) {
        app.world_mut().resource_mut::<Inventory>().select(slot);
    }

    #[test]
    fn turning_the_wheel_down_one_step_selects_the_next_slot() {
        // specification/CONTROLS.md: down moves to the next slot, to the right.
        let mut app = app_in_the_world();
        select(&mut app, 3);
        turn_wheel(&mut app, MouseScrollUnit::Line, -1.0);
        assert_eq!(selected(&app), 4);
    }

    #[test]
    fn turning_the_wheel_up_one_step_selects_the_previous_slot() {
        let mut app = app_in_the_world();
        select(&mut app, 3);
        turn_wheel(&mut app, MouseScrollUnit::Line, 1.0);
        assert_eq!(selected(&app), 2);
    }

    #[test]
    fn the_wheel_wraps_around_at_both_ends_of_the_hotbar() {
        let mut app = app_in_the_world();
        select(&mut app, HOTBAR_SLOTS - 1);
        turn_wheel(&mut app, MouseScrollUnit::Line, -1.0);
        assert_eq!(selected(&app), 0, "from the last slot down to the first");
        turn_wheel(&mut app, MouseScrollUnit::Line, 1.0);
        assert_eq!(
            selected(&app),
            HOTBAR_SLOTS - 1,
            "from the first slot up to the last"
        );
    }

    #[test]
    fn turning_the_wheel_by_several_steps_moves_as_many_slots() {
        let mut app = app_in_the_world();
        turn_wheel(&mut app, MouseScrollUnit::Line, -3.0);
        assert_eq!(selected(&app), 3, "three steps down in one turn");
        for _ in 0..2 {
            turn_wheel(&mut app, MouseScrollUnit::Line, 1.0);
        }
        assert_eq!(selected(&app), 1, "two single steps up");
    }

    #[test]
    fn small_smooth_scrolls_add_up_to_one_step() {
        // A touchpad reports scrolling in pixels, a little at a time: the
        // pieces add up, and only a whole step moves the selection.
        let mut app = app_in_the_world();
        let piece = PIXELS_PER_WHEEL_STEP / 4.0;
        for _ in 0..3 {
            turn_wheel(&mut app, MouseScrollUnit::Pixel, -piece);
            assert_eq!(selected(&app), 0, "less than one step");
        }
        turn_wheel(&mut app, MouseScrollUnit::Pixel, -piece);
        assert_eq!(selected(&app), 1, "one whole step");
    }

    #[test]
    fn the_wheel_does_not_change_the_slot_while_a_screen_is_open() {
        // specification/CONTROLS.md: on a screen the wheel is left to it.
        let mut app = app_in_the_world();
        tap(&mut app, INVENTORY_KEY);
        turn_wheel(&mut app, MouseScrollUnit::Line, -1.0);
        assert_eq!(selected(&app), 0);
        tap(&mut app, INVENTORY_KEY);
        app.update();
        assert_eq!(selected(&app), 0, "no scroll saved up for after");
    }

    #[test]
    fn stepped_slot_matches_stepping_one_slot_at_a_time() {
        // Differential test (AGENTS.md rule 53) against the simplest
        // reading of the spec: one slot per step, wrapping at the ends.
        fn reference(mut slot: usize, steps: i32) -> usize {
            for _ in 0..steps.unsigned_abs() {
                slot = if steps > 0 {
                    if slot + 1 == HOTBAR_SLOTS {
                        0
                    } else {
                        slot + 1
                    }
                } else if slot == 0 {
                    HOTBAR_SLOTS - 1
                } else {
                    slot - 1
                };
            }
            slot
        }
        for selected in 0..HOTBAR_SLOTS {
            for steps in -40..=40 {
                assert_eq!(
                    stepped_slot(selected, steps),
                    reference(selected, steps),
                    "{selected} by {steps}"
                );
            }
        }
        assert!(stepped_slot(4, i32::MAX) < HOTBAR_SLOTS, "no overflow");
        assert!(stepped_slot(4, i32::MIN) < HOTBAR_SLOTS, "no overflow");
    }

    #[test]
    fn a_new_world_starts_with_an_empty_inventory() {
        let app = app_in_the_world();
        assert_eq!(
            app.world().get_resource::<Inventory>(),
            Some(&Inventory::default())
        );
    }
}

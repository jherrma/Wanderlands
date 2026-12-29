//! The player's inventory: a hotbar of 9 slots and a grid of 3 rows of 9
//! further slots, with one hotbar slot in hand (`specification/ITEMS.md`,
//! Inventory and stacking; `game-mechanics/MISC.md`, Stacking and
//! inventory).
//!
//! Items of one kind in one state join into one stack up to the stack
//! limit, 64; tools, swords and full buckets never stack. The keys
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

pub mod clicks;
pub mod drops;
pub(crate) mod floating;
pub mod pointer;

use bevy::prelude::*;

use crate::app_state::{InGameOverlay, OpensOverlay, moves_on};
use crate::blocks::kinds::workbench::{GRID_HEIGHT, GRID_WIDTH};
use crate::controls::Action;
use crate::crafting::grid::CraftingGrid;
use crate::items::stack::ItemStack;
use crate::items::tools::{Tool, uses_of};
use crate::modes::GameMode;
use crate::player::input::PlayerInput;
use crate::player::screens::{OpenScreen, Screens, add_screens};

use pointer::DropHeldStack;

/// Slots in the hotbar (`game-mechanics/MISC.md`, Stacking and inventory).
pub const HOTBAR_SLOTS: usize = 9;
/// Rows of the grid of further slots.
pub const GRID_ROWS: usize = 3;
/// Slots in each row of the grid.
pub const GRID_COLUMNS: usize = 9;
/// Slots in the grid.
pub const GRID_SLOTS: usize = GRID_ROWS * GRID_COLUMNS;
/// The most items a slot can ever hold: the script that says how many it does
/// (`data/scripts/core/carrying.lua`) can give no more, and more in a save is
/// damage (`game-mechanics/MISC.md`, Stacking and inventory).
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

/// A player's inventory: what each slot holds and which hotbar slot is in
/// hand. A slot holds no stack of 0 items, and none above the limit except
/// what an older save left there ([`spread`]).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Inventory {
    hotbar: [Option<ItemStack>; HOTBAR_SLOTS],
    grid: [Option<ItemStack>; GRID_SLOTS],
    selected: usize,
    /// The crafting grid of the open screen: the inventory's own, 2 by 2,
    /// or the workbench's, 3 by 3, while the workbench screen is open.
    /// Closing either screen empties it ([`drops`]).
    crafting: CraftingGrid,
}

/// What came of wearing the tool or sword in hand
/// ([`Inventory::wear_selected`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Worn {
    /// The tool or sword, when it broke.
    pub broke: Option<ItemStack>,
    /// The unused items of its stack that no slot had room for.
    pub left_over: Option<ItemStack>,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::from_slots(Default::default(), Default::default(), 0)
    }
}

impl Inventory {
    /// An inventory holding these slots, as a save keeps them. A stack of 0
    /// items leaves its slot empty, a stack above [`STACK_LIMIT`] is cut to
    /// it, a stack of items that do not stack is [`spread`] over the empty
    /// slots, and a hotbar slot beyond the last is taken as the first.
    pub fn from_slots(
        hotbar: [Option<ItemStack>; HOTBAR_SLOTS],
        grid: [Option<ItemStack>; GRID_SLOTS],
        selected: usize,
    ) -> Self {
        let fit = |slot: Option<ItemStack>| slot.and_then(ItemStack::fit);
        let mut inventory = Self {
            hotbar: hotbar.map(fit),
            grid: grid.map(fit),
            selected: if selected < HOTBAR_SLOTS { selected } else { 0 },
            crafting: CraftingGrid::new(CRAFTING_SIZE, CRAFTING_SIZE),
        };
        spread(inventory.slots_mut().collect());
        inventory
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

    /// How many slots the crafting grid has.
    pub fn crafting_slots(&self) -> usize {
        self.crafting.slots()
    }

    /// Empties every slot, with the crafting grid of the workbench or the
    /// inventory's own, so that [`Inventory::show`] can fill them.
    pub fn show_nothing(&mut self, workbench: bool) {
        *self = Self::from_slots(Default::default(), Default::default(), self.selected);
        if workbench {
            self.open_workbench();
        }
    }

    /// Puts `holds` into `slot` as the game says whose world it is. A slot beyond
    /// the last stays out.
    pub fn show(&mut self, slot: Slot, holds: Option<ItemStack>) {
        match slot {
            Slot::Output => self.crafting.show_output(holds),
            slot => {
                if let Some(slot) = self.slot_mut(slot) {
                    *slot = holds;
                }
            }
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
                None => stack.limit(),
                Some(held) if held.stacks_with(stack) => stack.limit().saturating_sub(held.count),
                Some(_) => 0,
            })
            .sum()
    }

    /// Puts as many items of `stack` into the inventory as fit, and returns
    /// how many it took; the rest is left over. They first fill the stacks
    /// of the same kind and state that are not full, then the empty slots, each in
    /// slot order: the hotbar first, then the grid.
    pub fn add(&mut self, stack: &ItemStack) -> u32 {
        fill(self.slots_mut().collect(), stack)
    }

    /// Moves the stack of `slot`, a slot that is not the inventory's, into the
    /// inventory, as [`Inventory::add`] does. What does not fit stays in
    /// `slot`.
    pub fn take_from(&mut self, slot: &mut Option<ItemStack>) {
        move_stack(slot, self.slots_mut().collect());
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
    fn take_output(&mut self, mode: GameMode) {
        let Some(output) = self.crafting.output().cloned() else {
            return;
        };
        if !self.crafting.is_left_over()
            && (self.room_for(&output) == 0 || !self.crafting.use_inputs(mode))
        {
            return;
        }
        let taken = self.add(&output);
        let rest = (taken < output.count).then(|| output.of_count(output.count - taken));
        self.crafting.leave(rest);
    }

    /// Takes every item out of the inventory, the crafting grid included,
    /// and returns them, each slot's stack as it was: when the player dies,
    /// they drop all their items (`specification/ITEMS.md`).
    pub fn take_all(&mut self) -> Vec<ItemStack> {
        let mut all: Vec<ItemStack> = self.slots_mut().filter_map(Option::take).collect();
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

    /// Wears the tool or sword in hand by `uses` uses
    /// (`specification/TOOLS-AND-WEAPONS.md`, Wear). One with no use left
    /// breaks and is gone; uses beyond its last wear nothing else. Of a stack
    /// that an older save left in the hand ([`spread`]), only one is worn: it
    /// stays in hand and the others go to other slots. An empty hand and an
    /// item that is no tool stay as they are.
    pub fn wear_selected(&mut self, uses: u32) -> Worn {
        let lasts = self.item_in_hand().and_then(|held| uses_of(&held.id));
        let Some(lasts) = lasts.filter(|_| uses > 0) else {
            return Worn::default();
        };
        let Some(mut used) = self.take_selected(false) else {
            return Worn::default();
        };
        used.wear = used.wear.saturating_add(uses);
        if used.wear >= lasts {
            return Worn {
                broke: Some(used),
                left_over: None,
            };
        }
        let others = self
            .hotbar
            .get_mut(self.selected)
            .and_then(|slot| slot.replace(used));
        let left_over = others.and_then(|others| {
            let left = others.count - self.add(&others);
            (left > 0).then(|| others.of_count(left))
        });
        Worn {
            broke: None,
            left_over,
        }
    }

    /// Turns one item in hand into `item`, one item, as filling a bucket does
    /// outside creative mode (`specification/FLUIDS.md`, Buckets): a single
    /// item is replaced in the hand; of a stack, one is taken and `item` goes
    /// into the inventory.
    /// Returns `item` when there is no room for it. An empty hand changes
    /// nothing.
    pub fn turn_selected_into(&mut self, item: ItemStack) -> Option<ItemStack> {
        self.take_selected(false)?;
        if let Some(slot @ None) = self.hotbar.get_mut(self.selected) {
            *slot = Some(item);
            return None;
        }
        (self.add(&item) == 0).then_some(item)
    }
}

/// Moves the stack of the slot `from` into the slots `to`, as [`fill`] does.
/// What does not fit there stays in `from`.
fn move_stack(from: &mut Option<ItemStack>, to: Vec<&mut Option<ItemStack>>) {
    if let Some(stack) = from.take() {
        let moved = fill(to, &stack);
        *from = (moved < stack.count).then(|| stack.of_count(stack.count - moved));
    }
}

/// Puts as many items of `stack` into `slots` as fit, first onto the stacks of
/// the same kind and state that are not full, then into the empty slots, each
/// in order, and returns how many that are.
fn fill(mut slots: Vec<&mut Option<ItemStack>>, stack: &ItemStack) -> u32 {
    let limit = stack.limit();
    let mut left = stack.count;
    for held in slots.iter_mut().filter_map(|slot| slot.as_mut()) {
        if left == 0 {
            break;
        }
        if held.stacks_with(stack) && held.count < limit {
            let moved = left.min(limit - held.count);
            held.count += moved;
            left -= moved;
        }
    }
    for slot in slots {
        if left == 0 {
            break;
        }
        if slot.is_none() {
            let moved = left.min(limit);
            *slot = Some(stack.of_count(moved));
            left -= moved;
        }
    }
    stack.count - left
}

/// Gives the items above the limit of their slot the empty slots of `slots`, as
/// [`fill`] does. A save made when tools and swords still stacked holds such
/// stacks. What finds no slot stays where it is, so no item is lost.
pub(crate) fn spread(mut slots: Vec<&mut Option<ItemStack>>) {
    for i in 0..slots.len() {
        let Some(stack) = slots[i].as_mut() else {
            continue;
        };
        let over = stack.count.saturating_sub(stack.limit());
        if over == 0 {
            continue;
        }
        stack.count -= over;
        let rest = stack.of_count(over);
        let moved = fill(slots.iter_mut().map(|slot| &mut **slot).collect(), &rest);
        if let Some(stack) = slots[i].as_mut() {
            stack.count += over - moved;
        }
    }
}

/// The inventory, the hotbar keys and the key that opens the inventory
/// screen. Dropping and picking up need the world the items lie in, so the
/// world area adds them ([`drops::DroppedItemsPlugin`]).
pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        add_screens(app);
        clicks::add_clicks(app);
        app.add_message::<DropHeldStack>().add_systems(
            Update,
            (
                (select_with_slot_keys, select_beside).run_if(moves_on),
                toggle_inventory_screen
                    .in_set(OpensOverlay)
                    .run_if(moves_on),
            ),
        );
    }
}

/// The keys of the hotbar slots, 1 to 9 for a new player, choose the slot in
/// hand, also on the inventory screen.
fn select_with_slot_keys(mut players: Query<(&PlayerInput, &mut Inventory)>) {
    for (input, mut inventory) in &mut players {
        let pressed = |slot: &u8| input.just_pressed(Action::Slot(*slot));
        if let Some(slot) = (0..HOTBAR_SLOTS as u8).find(pressed).map(usize::from)
            && inventory.selected() != slot
        {
            inventory.select(slot);
        }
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

/// The mouse wheel and the bumpers of a controller, or what the player gave the
/// two actions, move the hotbar slot in hand during play while no screen is
/// open: the wheel turned up and the left bumper to the previous slot, turned
/// down and the right one to the next, one slot per step or press, wrapping
/// around at both ends (`specification/CONTROLS.md`, Inventory and menu).
fn select_beside(mut players: Query<(&PlayerInput, &OpenScreen, &mut Inventory)>) {
    for (input, open, mut inventory) in &mut players {
        if !open.acts() {
            continue;
        }
        let steps =
            input.times_pressed(Action::NextSlot) - input.times_pressed(Action::PreviousSlot);
        if steps != 0 {
            let slot = stepped_slot(inventory.selected(), steps);
            inventory.select(slot);
        }
    }
}

/// The inventory key, or the top face button of a controller, opens the
/// inventory screen during play. The key also closes it again, and the other
/// screens with slots; on a controller another button does
/// (`crate::hud::slot_focus`). The in-game menu is not open meanwhile
/// ([`playing`]).
fn toggle_inventory_screen(players: Query<(Entity, &PlayerInput)>, mut screens: Screens) {
    for (player, input) in &players {
        if !input.just_pressed(Action::Inventory) {
            continue;
        }
        let next = match screens.screen(player) {
            InGameOverlay::None => InGameOverlay::Inventory,
            // E also closes the workbench screen (`specification/CONTROLS.md`)
            // and those of the furnace and the chest, which no spec names yet.
            InGameOverlay::Inventory
            | InGameOverlay::Workbench
            | InGameOverlay::Furnace
            | InGameOverlay::Chest => InGameOverlay::None,
            // The inventory does not open over the debug world generation
            // panel.
            InGameOverlay::WorldGenPanel => InGameOverlay::WorldGenPanel,
            // Only returning to the world closes the death screen.
            InGameOverlay::Death => InGameOverlay::Death,
            InGameOverlay::Sleep => InGameOverlay::Sleep,
            // The inventory does not open over the open message area.
            InGameOverlay::Messages => InGameOverlay::Messages,
        };
        screens.open(player, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::AppState;
    use crate::controls::{ControllerPlugin, PIXELS_PER_WHEEL_STEP, simulated};
    use crate::player::testing::OwnPlayer;
    use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
    use bevy::state::app::StatesPlugin;

    const DIRT: &str = "wanderlands:item:dirt";
    const SAND: &str = "wanderlands:item:sand";

    fn stack(id: &str, count: u32) -> ItemStack {
        ItemStack::new(id, count)
    }

    /// `count` planks of the tree type `tree`.
    fn planks(tree: &str, count: u32) -> ItemStack {
        let states = crate::blocks::state::tree_states(tree);
        ItemStack::new("wanderlands:item:planks", count).with_states(states)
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

    #[test]
    fn a_bucket_of_water_or_of_lava_never_stacks() {
        // game-mechanics/MISC.md, Stacking and inventory: one slot holds one
        // bucket of water or of lava; the empty buckets stack.
        for id in [
            "wanderlands:item:wood_water_bucket",
            "wanderlands:item:iron_water_bucket",
            "wanderlands:item:iron_lava_bucket",
        ] {
            let mut inventory = Inventory::default();
            assert_eq!(inventory.add(&stack(id, 2)), 2, "{id}");
            assert_eq!(inventory.get(Slot::Hotbar(0)), Some(&stack(id, 1)), "{id}");
            assert_eq!(inventory.get(Slot::Hotbar(1)), Some(&stack(id, 1)), "{id}");
        }
        let mut inventory = Inventory::default();
        inventory.add(&stack("wanderlands:item:iron_bucket", 2));
        assert_eq!(
            inventory.get(Slot::Hotbar(0)),
            Some(&stack("wanderlands:item:iron_bucket", 2)),
            "an empty bucket stacks"
        );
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
    const FENCE: &str = "wanderlands:item:fence";

    /// An inventory with the workbench's grid open and each of `stacks` put
    /// into its grid slot, numbered row by row from the top left.
    fn workbench_holding(stacks: &[(usize, ItemStack)]) -> Inventory {
        let mut inventory = Inventory::default();
        assert!(inventory.open_workbench().is_empty(), "the grid was empty");
        for (slot, stack) in stacks {
            let mut held = Some(stack.clone());
            inventory.click(
                Slot::Craft(*slot),
                &mut held,
                MouseButton::Left,
                GameMode::Survival,
            );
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

    // game-mechanics/RECIPES.md, Recipes: grids: the inventory grid is 2 by
    // 2 slots, so it has no fifth slot.
    #[test]
    fn closing_the_workbench_gives_the_inventory_its_2_by_2_grid_again() {
        let mut inventory = workbench_holding(&[]);
        assert!(inventory.close_crafting().is_empty(), "the grid was empty");
        let mut held = Some(stack(DIRT, 1));
        inventory.click(
            Slot::Craft(4),
            &mut held,
            MouseButton::Left,
            GameMode::Survival,
        );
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
            .add_plugins((
                ControllerPlugin,
                crate::player::local::OwnInputPlugin,
                InventoryPlugin,
            ))
            .give(crate::player::movement::Body::at(Vec3::ZERO, 0.0));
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
            assert_eq!(app.own::<Inventory>().selected(), slot);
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

    #[test]
    fn a_bumper_moves_the_selection_one_slot_per_press_and_does_nothing_on_a_screen() {
        // specification/CONTROLS.md, Default layout: the left bumper selects
        // the previous slot and the right one the next, one slot per press
        // however long it is held, wrapping around as the wheel does; on a
        // screen with slots they do nothing.
        let mut app = app_in_the_world();
        let pad = simulated::connect(&mut app);
        let selected = |app: &App| app.own::<Inventory>().selected();
        simulated::tap(&mut app, pad, GamepadButton::LeftTrigger);
        assert_eq!(selected(&app), HOTBAR_SLOTS - 1, "back from the first slot");
        simulated::set_button(&mut app, pad, GamepadButton::RightTrigger, true);
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(selected(&app), 0, "one slot on, though the bumper is held");
        simulated::set_button(&mut app, pad, GamepadButton::RightTrigger, false);
        app.update();
        simulated::tap(&mut app, pad, GamepadButton::North);
        assert_eq!(overlay(&app), InGameOverlay::Inventory);
        simulated::tap(&mut app, pad, GamepadButton::RightTrigger);
        assert_eq!(selected(&app), 0, "nothing on the inventory screen");
    }

    #[test]
    fn the_top_face_button_opens_the_inventory_screen_and_does_not_close_it() {
        // specification/CONTROLS.md, Default layout: on the screen it moves
        // stacks, and the right face button closes.
        let mut app = app_in_the_world();
        let pad = simulated::connect(&mut app);
        simulated::tap(&mut app, pad, GamepadButton::North);
        assert_eq!(overlay(&app), InGameOverlay::Inventory);
        simulated::tap(&mut app, pad, GamepadButton::North);
        assert_eq!(overlay(&app), InGameOverlay::Inventory);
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
        app.own::<Inventory>().selected()
    }

    fn select(app: &mut App, slot: usize) {
        app.own_mut::<Inventory>().select(slot);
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

    const GOLD_AXE: &str = "wanderlands:item:gold_axe";
    /// How many uses it lasts (game-mechanics/TOOLS-AND-WEAPONS.md, Wear).
    const GOLD_USES: u32 = 32;

    #[test]
    fn a_tool_breaks_with_its_last_use_and_is_gone() {
        // specification/TOOLS-AND-WEAPONS.md, Wear.
        let mut inventory = Inventory::default();
        inventory.add(&stack(GOLD_AXE, 1));
        for used in 1..GOLD_USES {
            assert_eq!(inventory.wear_selected(1), Worn::default(), "use {used}");
        }
        assert!(inventory.item_in_hand().is_some(), "one use is left");
        assert!(inventory.wear_selected(1).broke.is_some());
        assert_eq!(inventory.item_in_hand(), None);
    }

    #[test]
    fn tools_picked_up_together_take_a_slot_each() {
        // specification/ITEMS.md, Inventory and stacking.
        let mut inventory = Inventory::default();
        assert_eq!(inventory.add(&stack(GOLD_AXE, 2)), 2);
        assert_eq!(inventory.add(&stack(GOLD_AXE, 1)), 1);
        assert_eq!(inventory.hotbar()[..3], [1; 3].map(axes));
    }

    /// A slot with `count` new axes.
    fn axes(count: u32) -> Option<ItemStack> {
        Some(stack(GOLD_AXE, count))
    }

    #[test]
    fn a_saved_stack_of_tools_takes_a_slot_for_each() {
        // specification/ITEMS.md, Inventory and stacking.
        let mut hotbar = [const { None }; HOTBAR_SLOTS];
        hotbar[0] = axes(12);
        let inventory = Inventory::from_slots(hotbar, [const { None }; GRID_SLOTS], 0);
        assert_eq!(inventory.hotbar(), &[1; HOTBAR_SLOTS].map(axes));
        assert_eq!(inventory.grid()[..3], [1; 3].map(axes));
        assert_eq!(inventory.grid()[3], None);
    }

    /// An inventory opened from a save that holds 5 axes in the hand and dirt
    /// in every other slot.
    fn full_with_a_stack_of_axes() -> Inventory {
        let dirt = |_| Some(stack(DIRT, STACK_LIMIT));
        let mut hotbar = [(); HOTBAR_SLOTS].map(dirt);
        hotbar[0] = axes(5);
        Inventory::from_slots(hotbar, [(); GRID_SLOTS].map(dirt), 0)
    }

    #[test]
    fn a_saved_stack_of_tools_with_no_free_slot_loses_none() {
        // specification/ITEMS.md, Inventory and stacking. No spec says where
        // they go: they stay in their slot.
        assert_eq!(full_with_a_stack_of_axes().hotbar()[0], axes(5));
    }

    #[test]
    fn new_tools_with_no_slot_to_go_to_are_given_back() {
        let mut inventory = full_with_a_stack_of_axes();
        let left = inventory.wear_selected(1).left_over;
        assert_eq!(left, axes(4));
        let worn = stack(GOLD_AXE, 1).with_wear(1);
        assert_eq!(inventory.item_in_hand(), Some(&worn));
    }

    #[test]
    fn many_uses_at_once_break_only_the_tool_in_hand() {
        // specification/BLOCKS.md, Felling a tree: the axe wears for each log
        // and may break partway.
        let mut inventory = Inventory::default();
        inventory.add(&stack(GOLD_AXE, 2));
        assert!(inventory.wear_selected(GOLD_USES + 10).broke.is_some());
        assert_eq!(inventory.item_in_hand(), None);
        assert_eq!(inventory.hotbar()[1], axes(1), "the other one is new");
    }

    #[test]
    fn the_fishing_rod_does_not_wear() {
        // specification/TOOLS-AND-WEAPONS.md, Wear.
        let rod = stack("wanderlands:item:fishing_rod", 1);
        let mut inventory = Inventory::default();
        inventory.add(&rod);
        inventory.wear_selected(1);
        assert_eq!(inventory.item_in_hand(), Some(&rod));
    }
}

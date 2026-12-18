//! The furnace as a block (issue #134): its id, properties, breaking times,
//! light, look, the items it holds and what it drops, and where it keeps
//! working while the player is away.
//!
//! It also holds the furnace's work (issue #173): what each slot takes from
//! the pointer, which items burn and for how long, which inputs it turns into
//! which outputs, and one tick of burning and smelting. The block registry
//! (issue #14) is not on `main` yet, so the furnace is described here, beside
//! the tables of `blocks`, `stone` and `wood`, whose tool and id types it
//! shares. Every value comes from the game spec: `specification/BLOCKS.md`
//! (Furnace, Breaking rules, Light), `specification/RECIPES.md` (The furnace),
//! `game-mechanics/BLOCKS.md` (properties, drops and tools),
//! `game-mechanics/BREAKING-TIMES.md` (Breaking times),
//! `game-mechanics/FURNACE.md` (Furnace), `game-mechanics/LIGHT.md` (Light
//! sources) and `game-mechanics/WORLD.md` (Chunks, Simulation distance).

#![allow(
    dead_code,
    reason = "the furnace's light and lit look are not shown yet"
)]

use std::collections::HashMap;
use std::time::Duration;

use bevy::input::mouse::MouseButton;
use bevy::math::IVec3;

use crate::app_state::InGameOverlay;
use crate::food;

use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
use crate::blocks::kinds::glass;
use crate::blocks::kinds::sapling::SAPLING_ID;
use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::kinds::workbench::WORKBENCH_ID;
use crate::blocks::times::{self, WOODEN_BLOCK_BURN_TICKS};
use crate::crafting::recipes::{
    CHARCOAL_ID, COAL_ID, COPPER_INGOT_ID, GOLD_INGOT_ID, IRON_INGOT_ID, STICK_ID,
    WOODEN_STAIRS_ID, WOOL_ID,
};
use crate::inventory::STACK_LIMIT;
use crate::inventory::pointer::click_slot;
use crate::items::stack::ItemStack;
use crate::items::tools::{Material, Tool, ToolClass};
use crate::modes::GameMode;

/// The furnace's full id (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
/// The item of a placed furnace uses the same id; whether an item shares its
/// block's id is open in the game spec (`game-mechanics/BLOCKS.md`, Ids).
pub const FURNACE_ID: &str = "wanderlands:furnace";

/// The furnace's block properties (`game-mechanics/BLOCKS.md`, Blocks:
/// properties).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Properties {
    /// The player stands on it and cannot walk through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// The player places it like any block, on or against a solid block.
    pub placeable: bool,
    /// Using it opens its screen.
    pub usable: bool,
}

/// The furnace's properties.
pub fn properties() -> Properties {
    Properties {
        solid: true,
        opaque: true,
        placeable: true,
        usable: true,
    }
}

/// The light level of a burning furnace (`game-mechanics/LIGHT.md`, Light
/// sources). A cold furnace gives 0.
pub const BURNING_LIGHT: u8 = 13;

/// How long a furnace takes to break with `tool` (`None` is the hand). The
/// hand and every tool give the furnace back; a pickaxe is only faster
/// (`specification/BLOCKS.md`, Soft blocks give their drop by hand).
pub fn break_time(tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    match tool {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        }) => times::HARDNESS_3_5.tool_time(material, true),
        _ => times::HARDNESS_3_5.hand_time(true),
    }
}

/// The furnace's three slots (`specification/BLOCKS.md`, Furnace). What
/// each slot takes is decided by [`Furnace::click`]; here they only hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FurnaceSlots {
    /// The thing to be heated.
    pub input: Option<ItemStack>,
    /// The fuel.
    pub fuel: Option<ItemStack>,
    /// The result.
    pub output: Option<ItemStack>,
}

impl FurnaceSlots {
    /// The stacks in the slots, input, fuel and output, skipping empty slots.
    pub fn stacks(&self) -> impl Iterator<Item = &ItemStack> {
        [&self.input, &self.fuel, &self.output]
            .into_iter()
            .flatten()
            .filter(|stack| stack.count > 0)
    }
}

/// One placed furnace: what it holds, how long its fuel still burns and how
/// far the item in its input slot has got. Whether burning is a block state
/// is open in the game spec (`game-mechanics/BLOCKS.md`, Blocks: ids and
/// states), so it is kept with the slots, not in the block's id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Furnace {
    pub slots: FurnaceSlots,
    /// The ticks the fuel item that is burning still burns; 0 when it is cold.
    pub burn_left: u32,
    /// The ticks the item in the input slot has been worked, up to
    /// [`SMELT_TICKS`].
    pub progress: u32,
}

impl Furnace {
    /// Whether a fuel item is burning in it.
    pub fn burning(&self) -> bool {
        self.burn_left > 0
    }

    /// The light level it gives: 13 while it burns, 0 when it is cold.
    pub fn light(&self) -> u8 {
        if self.burning() { BURNING_LIGHT } else { 0 }
    }

    /// The logical name of its front face texture, for the asset lookup
    /// (`src/assets.rs`): it looks lit while it burns.
    pub fn front_texture(&self) -> &'static str {
        if self.burning() {
            "wanderlands:block/furnace_front_lit"
        } else {
            "wanderlands:block/furnace_front"
        }
    }

    /// The logical name of the texture of its other faces.
    pub fn side_texture(&self) -> &'static str {
        "wanderlands:block/furnace"
    }

    /// What breaking it gives, whatever breaks it: one furnace and every item
    /// in its slots (`game-mechanics/BLOCKS.md`, Blocks: drops and tools).
    pub fn drops(&self) -> Vec<ItemStack> {
        let mut drops = vec![ItemStack::new(FURNACE_ID, 1)];
        drops.extend(self.slots.stacks().cloned());
        drops
    }
}

/// How long the furnace works one input into its output: 10 s, the same for
/// every recipe (`game-mechanics/FURNACE.md`, Furnace: Speed).
pub const SMELT_TICKS: u32 = 200;

/// How long coal and charcoal burn (`game-mechanics/FURNACE.md`, Fuel).
const COAL_BURN_TICKS: u32 = 1600;
/// How long a wood tool or sword burns, worn or new.
const WOOD_TOOL_BURN_TICKS: u32 = 200;
/// How long a stick, a sapling or wool burns.
const SMALL_FUEL_BURN_TICKS: u32 = 100;

/// How many ticks one item of `id` burns as fuel, or `None` for an item that
/// is not fuel (`game-mechanics/FURNACE.md`, Fuel). The fishing rod's burn
/// time is open in the game spec, so it is not fuel yet.
pub fn burn_ticks(id: &str) -> Option<u32> {
    match id {
        COAL_ID | CHARCOAL_ID => Some(COAL_BURN_TICKS),
        STICK_ID | SAPLING_ID | WOOL_ID => Some(SMALL_FUEL_BURN_TICKS),
        WOODEN_STAIRS_ID | FENCE_ID | FENCE_GATE_ID | WORKBENCH_ID => Some(WOODEN_BLOCK_BURN_TICKS),
        _ if WoodKind::from_id(id).is_some() => Some(WOODEN_BLOCK_BURN_TICKS),
        _ => Tool::from_id(id)
            .filter(|tool| tool.material == Material::Wood)
            .map(|_| WOOD_TOOL_BURN_TICKS),
    }
}

/// The furnace recipes for the items there are so far: each input id and
/// the id of its output (`game-mechanics/FURNACE.md`, Furnace recipes). A
/// log of any tree type gives the one charcoal.
const RECIPES: [(&str, &str); 9] = [
    ("wanderlands:raw_iron", IRON_INGOT_ID),
    ("wanderlands:raw_gold", GOLD_INGOT_ID),
    ("wanderlands:raw_copper", COPPER_INGOT_ID),
    ("wanderlands:iron_ore", IRON_INGOT_ID),
    ("wanderlands:gold_ore", GOLD_INGOT_ID),
    ("wanderlands:copper_ore", COPPER_INGOT_ID),
    (COBBLESTONE_ID, STONE_ID),
    ("wanderlands:log", CHARCOAL_ID),
    (SAND_ID, glass::ID),
];

/// The id of sand, which the furnace turns into glass.
const SAND_ID: &str = "wanderlands:sand";

/// What the furnace turns one item of `input` into, or `None` for an input
/// that has no furnace recipe. Cooking food and baking dough are the food
/// area's recipes.
pub fn smelted(input: &ItemStack) -> Option<ItemStack> {
    RECIPES
        .iter()
        .find(|(from, _)| *from == input.id)
        .map(|(_, to)| *to)
        .or_else(|| food::cooked(&input.id))
        .map(|to| ItemStack::new(to, 1))
}

/// Using a placed block with the right mouse button: a furnace opens its
/// screen (`specification/BLOCKS.md`, Furnace; `specification/RECIPES.md`,
/// The furnace). `None` for every other block id.
pub fn use_block(id: &str) -> Option<InGameOverlay> {
    (id == FURNACE_ID).then_some(InGameOverlay::Furnace)
}

/// The three slots of the furnace screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FurnaceSlot {
    Input,
    Fuel,
    Output,
}

impl Furnace {
    /// The output the item in the input slot will give, when the output slot
    /// has room for it: empty, or a stack of the same kind below the stack
    /// limit. `None` when the furnace has nothing to work or must wait.
    fn next_result(&self) -> Option<ItemStack> {
        let input = self.slots.input.as_ref().filter(|input| input.count > 0)?;
        let result = smelted(input)?;
        match &self.slots.output {
            None => Some(result),
            Some(output) if output.stacks_with(&result) && output.count < STACK_LIMIT => {
                Some(result)
            }
            Some(_) => None,
        }
    }

    /// One game tick of the furnace (`specification/RECIPES.md`, The
    /// furnace). A cold furnace with something to work starts the next fuel
    /// item, which leaves the fuel slot at once. A fuel item burns its whole
    /// time, even while the furnace waits. While it burns and the input can
    /// be worked, the input moves one tick towards its output; after
    /// [`SMELT_TICKS`] the input becomes its output in the output slot. When
    /// the fuel runs out, the input and its progress stay.
    pub fn tick(&mut self) {
        let result = self.next_result();
        if !self.burning() && result.is_some() {
            self.start_fuel();
        }
        if !self.burning() {
            return;
        }
        self.burn_left -= 1;
        let Some(result) = result else {
            return;
        };
        // A progress read from a save is not checked, so it may be at the
        // top of its range (AGENTS.md rule 28).
        self.progress = self.progress.saturating_add(1);
        if self.progress < SMELT_TICKS {
            return;
        }
        self.progress = 0;
        self.slots.input = None;
        match self.slots.output.as_mut() {
            Some(output) => output.count += result.count,
            None => self.slots.output = Some(result),
        }
    }

    /// Takes one fuel item out of the fuel slot and burns it.
    fn start_fuel(&mut self) {
        let Some(fuel) = self.slots.fuel.as_mut() else {
            return;
        };
        let Some(ticks) = burn_ticks(&fuel.id).filter(|_| fuel.count > 0) else {
            return;
        };
        fuel.count -= 1;
        if fuel.count == 0 {
            self.slots.fuel = None;
        }
        self.burn_left = ticks;
    }

    /// How far the item in the input slot has got towards its output, from
    /// 0 (not started) to 1 (done).
    pub fn progress_fraction(&self) -> f32 {
        self.progress.min(SMELT_TICKS) as f32 / SMELT_TICKS as f32
    }

    /// A click of `button` on the slot `slot` of the furnace screen, with
    /// `held` on the pointer (`specification/RECIPES.md`, The furnace;
    /// `game-mechanics/MISC.md`, Stacking and inventory).
    ///
    /// - The input slot holds one item: a click with a stack on the pointer
    ///   puts one item into an empty input slot, a click with an empty
    ///   pointer takes the input, and a click with one item of another kind
    ///   swaps the two. Taking the input out discards its progress.
    /// - The fuel slot takes whole stacks, as an inventory slot does, but
    ///   only of fuel.
    /// - The output slot takes nothing from the pointer: a click with an
    ///   empty pointer takes from it as from an inventory slot, and a left
    ///   click with the same kind on the pointer takes as much as fits.
    pub fn click(&mut self, slot: FurnaceSlot, held: &mut Option<ItemStack>, button: MouseButton) {
        if !matches!(button, MouseButton::Left | MouseButton::Right) {
            return;
        }
        match slot {
            FurnaceSlot::Input => self.click_input(held),
            FurnaceSlot::Fuel => {
                if held
                    .as_ref()
                    .is_none_or(|carried| burn_ticks(&carried.id).is_some())
                {
                    click_slot(&mut self.slots.fuel, held, button);
                }
            }
            FurnaceSlot::Output => match (self.slots.output.as_mut(), held.as_mut()) {
                (_, None) => click_slot(&mut self.slots.output, held, button),
                (Some(lying), Some(carried))
                    if button == MouseButton::Left && lying.stacks_with(carried) =>
                {
                    let moved = lying.count.min(STACK_LIMIT.saturating_sub(carried.count));
                    carried.count += moved;
                    lying.count -= moved;
                    if lying.count == 0 {
                        self.slots.output = None;
                    }
                }
                _ => {}
            },
        }
    }

    /// A click on the input slot, which holds one item.
    fn click_input(&mut self, held: &mut Option<ItemStack>) {
        match (self.slots.input.as_ref(), held.as_mut()) {
            (Some(_), None) => *held = self.slots.input.take(),
            (None, Some(carried)) => {
                self.slots.input = Some(carried.of_count(1));
                carried.count -= 1;
                if carried.count == 0 {
                    *held = None;
                }
            }
            (Some(lying), Some(carried)) if carried.count == 1 && !lying.stacks_with(carried) => {
                std::mem::swap(&mut self.slots.input, held);
            }
            _ => return,
        }
        self.progress = 0;
    }
}

/// The placed furnaces of a world, by place. A furnace keeps its items here
/// after its screen closes and the player walks away
/// (`specification/BLOCKS.md`, Holds items).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Furnaces {
    by_place: HashMap<IVec3, Furnace>,
}

impl Furnaces {
    /// A new, empty and cold furnace at `place`. A furnace already there is
    /// kept as it is.
    pub fn place(&mut self, place: IVec3) {
        self.by_place.entry(place).or_default();
    }

    pub fn get(&self, place: IVec3) -> Option<&Furnace> {
        self.by_place.get(&place)
    }

    pub fn get_mut(&mut self, place: IVec3) -> Option<&mut Furnace> {
        self.by_place.get_mut(&place)
    }

    /// Breaks the furnace at `place` and returns what it drops. A furnace the
    /// world knows nothing about still gives itself back.
    pub fn break_at(&mut self, place: IVec3) -> Vec<ItemStack> {
        self.by_place.remove(&place).unwrap_or_default().drops()
    }

    /// The places of the furnaces that keep working: those within the
    /// simulation distance of at least one player at `players`. The caller
    /// says through `reaches` whether the simulation distance of a player
    /// (first place) reaches a furnace (second place).
    pub fn working<'a>(
        &'a self,
        players: &'a [IVec3],
        reaches: impl Fn(IVec3, IVec3) -> bool + 'a,
    ) -> impl Iterator<Item = IVec3> + 'a {
        self.by_place
            .keys()
            .copied()
            .filter(move |&place| players.iter().any(|&player| reaches(player, place)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::def::BLOCKS;
    use crate::blocks::kinds::stone::STONE_BLOCKS;
    use crate::crafting::recipes::GLASS_PANE_ID;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::Material;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The column order of the Breaking times table.
    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const NOT_PICKAXES: [ToolClass; 5] = [
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    fn pickaxe(material: Material) -> Option<Tool> {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        })
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn full_furnace() -> Furnace {
        Furnace {
            slots: FurnaceSlots {
                input: Some(ItemStack::new("wanderlands:raw_iron", 1)),
                fuel: Some(ItemStack::new("wanderlands:coal", 5)),
                output: Some(ItemStack::new("wanderlands:iron_ingot", 3)),
            },
            burn_left: 1,
            progress: 0,
        }
    }

    const RAW_IRON: &str = "wanderlands:raw_iron";

    fn stack(id: &str, count: u32) -> Option<ItemStack> {
        Some(ItemStack::new(id, count))
    }

    /// A cold furnace holding `input`, `fuel` and `output`.
    fn furnace_with(
        input: Option<ItemStack>,
        fuel: Option<ItemStack>,
        output: Option<ItemStack>,
    ) -> Furnace {
        Furnace {
            slots: FurnaceSlots {
                input,
                fuel,
                output,
            },
            ..Furnace::default()
        }
    }

    fn run(furnace: &mut Furnace, ticks: u32) {
        for _ in 0..ticks {
            furnace.tick();
        }
    }

    #[test]
    fn coal_and_charcoal_burn_1600_ticks() {
        // game-mechanics/FURNACE.md, Fuel.
        assert_eq!(burn_ticks(COAL_ID), Some(1600));
        assert_eq!(burn_ticks(CHARCOAL_ID), Some(1600));
    }

    #[test]
    fn wooden_blocks_burn_300_ticks() {
        // game-mechanics/FURNACE.md, Fuel: logs, planks, wooden stairs,
        // fence, fence gate and workbench.
        for id in [
            WoodKind::Log.id(),
            WoodKind::Planks.id(),
            WOODEN_STAIRS_ID,
            FENCE_ID,
            FENCE_GATE_ID,
            WORKBENCH_ID,
        ] {
            assert_eq!(burn_ticks(id), Some(300), "{id}");
        }
    }

    #[test]
    fn wood_tools_and_the_wood_sword_burn_200_ticks() {
        // game-mechanics/FURNACE.md, Fuel: the wood pickaxe, shovel, axe,
        // hoe and sword.
        for class in [
            ToolClass::Pickaxe,
            ToolClass::Shovel,
            ToolClass::Axe,
            ToolClass::Hoe,
            ToolClass::Sword,
        ] {
            let tool = Tool {
                class,
                material: Material::Wood,
            };
            let id = tool.id();
            assert!(id.is_some(), "the {tool:?} has an item");
            let Some(id) = id else { return };
            assert_eq!(burn_ticks(id), Some(200), "{id}");
        }
    }

    #[test]
    fn sticks_saplings_and_wool_burn_100_ticks() {
        // game-mechanics/FURNACE.md, Fuel.
        for id in [STICK_ID, SAPLING_ID, WOOL_ID] {
            assert_eq!(burn_ticks(id), Some(100), "{id}");
        }
    }

    #[test]
    fn stone_ingots_the_bed_and_other_tools_are_not_fuel() {
        // specification/RECIPES.md, The furnace: Fuel; game-mechanics/FURNACE.md:
        // tools of other materials and the bed are not fuel.
        for id in [
            STONE_ID,
            COBBLESTONE_ID,
            IRON_INGOT_ID,
            crate::crafting::recipes::BED_ID,
        ] {
            assert_eq!(burn_ticks(id), None, "{id}");
        }
        for material in MATERIALS.into_iter().filter(|m| *m != Material::Wood) {
            for class in [ToolClass::Pickaxe, ToolClass::Sword] {
                if let Some(id) = (Tool { class, material }).id() {
                    assert_eq!(burn_ticks(id), None, "{id}");
                }
            }
        }
    }

    #[test]
    fn every_furnace_recipe_gives_one_item_of_its_output() {
        // game-mechanics/FURNACE.md, Furnace recipes.
        for (input, output) in [
            (RAW_IRON, IRON_INGOT_ID),
            ("wanderlands:raw_gold", GOLD_INGOT_ID),
            ("wanderlands:raw_copper", COPPER_INGOT_ID),
            ("wanderlands:iron_ore", IRON_INGOT_ID),
            ("wanderlands:gold_ore", GOLD_INGOT_ID),
            ("wanderlands:copper_ore", COPPER_INGOT_ID),
            (COBBLESTONE_ID, STONE_ID),
            (WoodKind::Log.id(), CHARCOAL_ID),
            (SAND_ID, glass::ID),
        ] {
            assert_eq!(
                smelted(&ItemStack::new(input, 1)),
                Some(ItemStack::new(output, 1)),
                "{input}"
            );
        }
    }

    #[test]
    fn the_glass_block_and_the_glass_pane_are_not_fuel() {
        // specification/ITEMS.md, Glass block and Glass pane: neither burns
        // as fuel.
        for id in [glass::ID, GLASS_PANE_ID] {
            assert_eq!(burn_ticks(id), None, "{id}");
        }
    }

    #[test]
    fn sand_becomes_one_glass_block_after_200_ticks() {
        // game-mechanics/FURNACE.md: sand gives a glass block in 10 s, 200
        // ticks.
        let mut furnace = furnace_with(stack(SAND_ID, 1), stack(COAL_ID, 1), None);
        run(&mut furnace, SMELT_TICKS - 1);
        assert_eq!(furnace.slots.output, None, "not done a tick early");
        run(&mut furnace, 1);
        assert_eq!(furnace.slots.output, stack(glass::ID, 1));
    }

    #[test]
    fn one_coal_smelts_eight_sand_into_eight_glass_blocks() {
        // game-mechanics/FURNACE.md, Fuel: coal smelts 8 items (issue #218).
        // The input slot holds one item (specification/RECIPES.md, The
        // furnace), so the sand goes in one at a time.
        let mut furnace = furnace_with(None, stack(COAL_ID, 1), None);
        for _ in 0..8 {
            furnace.slots.input = stack(SAND_ID, 1);
            run(&mut furnace, SMELT_TICKS);
        }
        assert_eq!(furnace.slots.output, stack(glass::ID, 8));
        furnace.slots.input = stack(SAND_ID, 1);
        run(&mut furnace, SMELT_TICKS);
        assert_eq!(
            furnace.slots.output,
            stack(glass::ID, 8),
            "the coal is used up after eight"
        );
    }

    #[test]
    fn the_furnace_cooks_food_and_bakes_dough_into_bread() {
        // specification/RECIPES.md and game-mechanics/RECIPES.md, the furnace
        // rows: raw meats, fish, the egg and the potato cook; dough bakes
        // into bread. Issue #711.
        for (input, output) in [
            (food::RAW_BEEF_ID, food::COOKED_BEEF_ID),
            (food::RAW_PORK_ID, food::COOKED_PORK_ID),
            (food::RAW_CHICKEN_ID, food::COOKED_CHICKEN_ID),
            (food::RAW_MUTTON_ID, food::COOKED_MUTTON_ID),
            (food::FISH_ID, food::COOKED_FISH_ID),
            (food::EGG_ID, food::BOILED_EGG_ID),
            (food::POTATO_ID, food::BAKED_POTATO_ID),
            (food::DOUGH_ID, food::BREAD_ID),
        ] {
            assert_eq!(
                smelted(&ItemStack::new(input, 1)),
                Some(ItemStack::new(output, 1)),
                "{input}"
            );
        }
    }

    #[test]
    fn planks_and_sticks_give_no_charcoal() {
        // specification/RECIPES.md, The furnace recipes.
        assert_eq!(smelted(&ItemStack::new(WoodKind::Planks.id(), 1)), None);
        assert_eq!(smelted(&ItemStack::new(STICK_ID, 1)), None);
    }

    #[test]
    fn the_input_becomes_its_output_after_200_ticks() {
        // game-mechanics/FURNACE.md, Speed: 10 s, 200 ticks.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), None);
        run(&mut furnace, 199);
        assert_eq!(furnace.slots.output, None, "not done after 199 ticks");
        assert!(furnace.progress_fraction() < 1.0);
        run(&mut furnace, 1);
        assert_eq!(furnace.slots.output, stack(IRON_INGOT_ID, 1));
        assert_eq!(furnace.slots.input, None, "the input is used up");
    }

    #[test]
    fn the_next_input_takes_the_whole_time_again() {
        // game-mechanics/FURNACE.md, Speed: each item takes 200 ticks.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), None);
        run(&mut furnace, SMELT_TICKS);
        furnace.slots.input = stack(RAW_IRON, 1);
        run(&mut furnace, SMELT_TICKS - 1);
        assert_eq!(furnace.slots.output, stack(IRON_INGOT_ID, 1));
        run(&mut furnace, 1);
        assert_eq!(furnace.slots.output, stack(IRON_INGOT_ID, 2));
    }

    #[test]
    fn progress_is_empty_again_once_the_output_appears() {
        // specification/RECIPES.md, The furnace: the progress indicator shows
        // the progress of the item in the input slot, and none is left.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), None);
        run(&mut furnace, SMELT_TICKS);
        assert_eq!(furnace.progress_fraction(), 0.0);
    }

    #[test]
    fn a_progress_at_the_top_of_its_range_finishes_the_input() {
        // AGENTS.md rule 28: a damaged save must not crash the game. No spec
        // states what such a furnace does; it finishes the input.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), None);
        furnace.progress = u32::MAX;
        run(&mut furnace, 1);
        assert_eq!(furnace.slots.output, stack(IRON_INGOT_ID, 1));
    }

    #[test]
    fn progress_is_empty_before_work_and_grows_to_full() {
        // specification/RECIPES.md, The furnace: the progress indicator.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), None);
        assert_eq!(furnace.progress_fraction(), 0.0);
        run(&mut furnace, SMELT_TICKS / 2);
        assert_eq!(furnace.progress_fraction(), 0.5);
    }

    #[test]
    fn a_fuel_item_leaves_the_slot_when_it_starts_to_burn() {
        // specification/RECIPES.md, The furnace: Fuel.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 3), None);
        run(&mut furnace, 1);
        assert_eq!(furnace.slots.fuel, stack(COAL_ID, 2));
        assert!(furnace.burning());
    }

    #[test]
    fn an_input_without_a_recipe_does_not_start_the_furnace() {
        // specification/RECIPES.md, The furnace: Rules.
        let mut furnace = furnace_with(stack(STONE_ID, 1), stack(COAL_ID, 3), None);
        run(&mut furnace, 10);
        assert_eq!(furnace.slots.fuel, stack(COAL_ID, 3), "no fuel was used");
        assert!(!furnace.burning());
    }

    #[test]
    fn a_fuel_item_burns_its_whole_time_with_nothing_left_to_smelt() {
        // specification/RECIPES.md, The furnace: Fuel.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), None);
        run(&mut furnace, SMELT_TICKS + 1);
        assert_eq!(furnace.slots.input, None, "nothing is left to smelt");
        run(&mut furnace, 1600 - SMELT_TICKS - 2);
        assert!(
            furnace.burning(),
            "the coal still burns in its last tick with nothing to smelt"
        );
        run(&mut furnace, 1);
        assert!(!furnace.burning(), "the coal is out after 1600 ticks");
    }

    #[test]
    fn when_the_fuel_runs_out_the_input_and_its_progress_stay() {
        // specification/RECIPES.md, The furnace: Fuel. A stick burns 100 ticks.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(STICK_ID, 1), None);
        run(&mut furnace, 150);
        assert!(!furnace.burning());
        assert_eq!(furnace.slots.input, stack(RAW_IRON, 1));
        assert_eq!(furnace.progress_fraction(), 0.5, "100 of 200 ticks worked");
    }

    #[test]
    fn results_of_the_same_kind_join_the_output_stack() {
        // specification/RECIPES.md, The furnace: Rules.
        let mut furnace = furnace_with(
            stack(RAW_IRON, 1),
            stack(COAL_ID, 1),
            stack(IRON_INGOT_ID, 3),
        );
        run(&mut furnace, SMELT_TICKS);
        assert_eq!(furnace.slots.output, stack(IRON_INGOT_ID, 4));
    }

    #[test]
    fn the_furnace_waits_while_the_output_holds_another_kind_or_a_full_stack() {
        // specification/RECIPES.md, The furnace: Rules.
        for output in [stack(STONE_ID, 1), stack(IRON_INGOT_ID, 64)] {
            let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), output.clone());
            run(&mut furnace, SMELT_TICKS);
            assert_eq!(furnace.slots.output, output, "the output is unchanged");
            assert_eq!(furnace.slots.input, stack(RAW_IRON, 1), "the input waits");
            assert_eq!(furnace.progress, 0, "{output:?}");
        }
    }

    #[test]
    fn a_stack_put_into_the_input_slot_puts_one_item() {
        // specification/RECIPES.md, The furnace: the input slot holds one item.
        let mut furnace = Furnace::default();
        let mut held = stack(RAW_IRON, 5);
        furnace.click(FurnaceSlot::Input, &mut held, MouseButton::Left);
        assert_eq!(furnace.slots.input, stack(RAW_IRON, 1));
        assert_eq!(held, stack(RAW_IRON, 4));
    }

    #[test]
    fn the_fuel_slot_takes_a_whole_stack_of_fuel() {
        // specification/RECIPES.md, The furnace: Fuel.
        let mut furnace = Furnace::default();
        let mut held = stack(COAL_ID, 12);
        furnace.click(FurnaceSlot::Fuel, &mut held, MouseButton::Left);
        assert_eq!(furnace.slots.fuel, stack(COAL_ID, 12));
        assert_eq!(held, None);
    }

    #[test]
    fn the_fuel_slot_refuses_items_that_do_not_burn() {
        // specification/RECIPES.md, The furnace: Fuel.
        for id in [STONE_ID, IRON_INGOT_ID] {
            let mut furnace = Furnace::default();
            let mut held = stack(id, 2);
            for button in [MouseButton::Left, MouseButton::Right] {
                furnace.click(FurnaceSlot::Fuel, &mut held, button);
            }
            assert_eq!(furnace.slots.fuel, None, "{id}");
            assert_eq!(held, stack(id, 2), "{id}");
        }
    }

    #[test]
    fn the_output_slot_refuses_items_from_the_pointer() {
        // specification/RECIPES.md, The furnace: the player takes the output.
        for output in [None, stack(IRON_INGOT_ID, 2)] {
            let mut furnace = furnace_with(None, None, output.clone());
            let mut held = stack(STONE_ID, 3);
            for button in [MouseButton::Left, MouseButton::Right] {
                furnace.click(FurnaceSlot::Output, &mut held, button);
            }
            assert_eq!(furnace.slots.output, output);
            assert_eq!(held, stack(STONE_ID, 3));
        }
    }

    #[test]
    fn the_player_takes_the_output() {
        // specification/RECIPES.md, The furnace.
        let mut furnace = furnace_with(None, None, stack(IRON_INGOT_ID, 4));
        let mut held = None;
        furnace.click(FurnaceSlot::Output, &mut held, MouseButton::Left);
        assert_eq!(held, stack(IRON_INGOT_ID, 4));
        assert_eq!(furnace.slots.output, None);
    }

    #[test]
    fn taking_the_input_out_discards_its_progress() {
        // specification/RECIPES.md, The furnace.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(COAL_ID, 1), None);
        run(&mut furnace, 50);
        let mut held = None;
        furnace.click(FurnaceSlot::Input, &mut held, MouseButton::Left);
        assert_eq!(held, stack(RAW_IRON, 1));
        furnace.click(FurnaceSlot::Input, &mut held, MouseButton::Left);
        assert_eq!(furnace.progress_fraction(), 0.0, "the progress starts over");
    }

    #[test]
    fn using_the_furnace_opens_the_furnace_screen() {
        // specification/BLOCKS.md, Furnace: using it opens its screen.
        assert_eq!(use_block(FURNACE_ID), Some(InGameOverlay::Furnace));
    }

    #[test]
    fn using_another_block_opens_no_furnace_screen() {
        for id in [WORKBENCH_ID, COBBLESTONE_ID, STONE_ID, "wanderlands:dirt"] {
            // No spec states this: only the furnace names a furnace screen.
            assert_eq!(
                use_block(id),
                None,
                "no spec states this: {id:?} is not a furnace"
            );
        }
    }

    #[test]
    fn the_furnace_id_is_in_the_base_namespace_and_not_taken() {
        assert!(is_valid_id(FURNACE_ID));
        assert_eq!(FURNACE_ID.split(':').next(), Some(BASE_NAMESPACE));
        assert!(BLOCKS.iter().all(|def| def.id != FURNACE_ID));
        assert!(STONE_BLOCKS.iter().all(|def| def.id != FURNACE_ID));
    }

    #[test]
    fn the_furnace_is_solid_opaque_placeable_and_usable() {
        // game-mechanics/BLOCKS.md, Blocks: properties, row "Furnace".
        let furnace = properties();
        assert!(furnace.solid, "the furnace is solid");
        assert!(furnace.opaque, "the furnace is not transparent");
        assert!(furnace.placeable, "the furnace can be placed");
        assert!(furnace.usable, "using the furnace opens its screen");
    }

    #[test]
    fn the_hand_and_tools_that_are_not_pickaxes_take_5_25_s() {
        // game-mechanics/BREAKING-TIMES.md, row "Furnace", Hand column.
        assert_eq!(break_time(None, GameMode::Survival), ms(5_250));
        for class in NOT_PICKAXES {
            for material in MATERIALS {
                let tool = Some(Tool { class, material });
                assert_eq!(break_time(tool, GameMode::Survival), ms(5_250), "{tool:?}");
            }
        }
    }

    #[test]
    fn pickaxe_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Furnace".
        let expected = [2_650, 1_350, 1_050, 900, 450, 700];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(pickaxe(material), GameMode::Survival),
                ms(millis),
                "{material:?} pickaxe"
            );
        }
    }

    #[test]
    fn creative_mode_breaks_at_once() {
        assert_eq!(break_time(None, GameMode::Creative), Duration::ZERO);
        assert_eq!(
            break_time(pickaxe(Material::Wood), GameMode::Creative),
            Duration::ZERO
        );
    }

    #[test]
    fn a_burning_furnace_gives_light_13_and_a_cold_one_none() {
        // game-mechanics/LIGHT.md, Light sources.
        let mut furnace = Furnace::default();
        assert_eq!(furnace.light(), 0, "a cold furnace gives no light");
        furnace.burn_left = 1;
        assert_eq!(furnace.light(), 13, "a burning furnace gives light 13");
    }

    #[test]
    fn a_burning_furnace_looks_different_from_a_cold_one() {
        let cold = Furnace::default();
        let burning = Furnace {
            burn_left: 1,
            ..Furnace::default()
        };
        // That the two names give two different pictures is checked with
        // the built-in assets, in tests/block_textures.rs.
        assert_ne!(cold.front_texture(), burning.front_texture());
    }

    #[test]
    fn an_empty_furnace_drops_only_itself() {
        assert_eq!(
            Furnace::default().drops(),
            vec![ItemStack::new(FURNACE_ID, 1)]
        );
    }

    #[test]
    fn a_broken_furnace_drops_itself_and_every_item_in_its_slots() {
        let furnace = full_furnace();
        let drops = furnace.drops();
        assert!(drops.contains(&ItemStack::new(FURNACE_ID, 1)));
        for stack in furnace.slots.stacks() {
            assert!(drops.contains(stack), "{stack:?} is dropped");
        }
        assert_eq!(drops.len(), 4, "the furnace and three stacks");
    }

    #[test]
    fn items_stay_in_a_placed_furnace_until_it_is_broken() {
        let place = IVec3::new(3, 70, -9);
        let mut furnaces = Furnaces::default();
        furnaces.place(place);
        if let Some(furnace) = furnaces.get_mut(place) {
            furnace.slots = full_furnace().slots;
        }
        // The screen closes and the player walks away: nothing touches it.
        assert_eq!(
            furnaces.get(place).map(|f| &f.slots),
            Some(&full_furnace().slots)
        );
        let drops = furnaces.break_at(place);
        assert_eq!(drops.len(), 4, "the furnace and its three stacks");
        assert_eq!(furnaces.get(place), None, "a broken furnace is gone");
    }

    #[test]
    fn placing_again_keeps_the_items() {
        let place = IVec3::ZERO;
        let mut furnaces = Furnaces::default();
        furnaces.place(place);
        if let Some(furnace) = furnaces.get_mut(place) {
            furnace.slots = full_furnace().slots;
        }
        furnaces.place(place);
        assert_eq!(
            furnaces.get(place).map(|f| &f.slots),
            Some(&full_furnace().slots)
        );
    }

    #[test]
    fn breaking_an_unknown_furnace_still_gives_it_back() {
        let drops = Furnaces::default().break_at(IVec3::new(1, 2, 3));
        assert_eq!(drops, vec![ItemStack::new(FURNACE_ID, 1)]);
    }
}

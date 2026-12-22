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
    reason = "the world has no block light yet, so a lit furnace's light is not shown"
)]

use std::collections::HashMap;
use std::time::Duration;

use bevy::input::mouse::MouseButton;
use bevy::math::IVec3;

use crate::app_state::InGameOverlay;
use crate::blocks::state::{BlockStates, FACING, LIT, NO, YES};
#[cfg(test)]
use crate::food;

use crate::blocks::kinds::door;
use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
use crate::blocks::kinds::sapling::SAPLING_ID;
use crate::blocks::kinds::stairs::{Facing, Stairs};
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::kinds::workbench::WORKBENCH_ID;
use crate::blocks::times::{self, WOODEN_BLOCK_BURN_TICKS};
use crate::crafting::recipes::{CHARCOAL_ID, COAL_ID, STICK_ID, WOOL_ID};
use crate::ids::block_of_item;
use crate::inventory::pointer::click_slot;
use crate::items::stack::ItemStack;
use crate::items::tools::{Material, Tool, ToolClass};
use crate::modes::GameMode;
#[cfg(test)]
use crate::{
    blocks::kinds::stone::{COBBLESTONE_ID, COBBLESTONE_ITEM_ID, STONE_ID, STONE_ITEM_ID},
    crafting::recipes::{COPPER_INGOT_ID, GOLD_INGOT_ID, IRON_INGOT_ID},
};

/// The furnace's full id (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
/// The item of a placed furnace uses the same id; whether an item shares its
/// block's id is open in the game spec (`game-mechanics/BLOCKS.md`, Ids).
pub const FURNACE_ID: &str = "wanderlands:block:furnace";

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
/// far the item in its input slot has got. Whether it burns is also the
/// block's state `lit` (`game-mechanics/BLOCKS.md`, Blocks: ids and states),
/// which the world keeps in step with [`Furnace::burning`]
/// (`blocks::furnace_work`).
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

    /// What breaking it gives, whatever breaks it: one furnace and every item
    /// in its slots (`game-mechanics/BLOCKS.md`, Blocks: drops and tools).
    pub fn drops(&self) -> Vec<ItemStack> {
        let mut drops = vec![ItemStack::of_block(FURNACE_ID, 1)];
        drops.extend(self.slots.stacks().cloned());
        drops
    }
}

/// The logical name of the texture of the furnace's upright faces but its
/// front: stone without the opening.
pub const SIDE_TEXTURE: &str = "wanderlands:block/furnace";

/// The logical name of the texture of the furnace's top and bottom: stone
/// with a smoke vent.
pub const TOP_TEXTURE: &str = "wanderlands:block/furnace_top";

/// The logical name of the texture of the front of a furnace that does not
/// burn: the opening of the fire, dark.
pub const FRONT_TEXTURE: &str = "wanderlands:block/furnace_front";

/// The logical name of the texture of the front of a furnace that burns:
/// the opening with a fire in it.
pub const FRONT_LIT_TEXTURE: &str = "wanderlands:block/furnace_front_lit";

/// The states of a furnace placed by a player whose view turns by `yaw`
/// (`player::Body::yaw`): its front faces the player who placed it, as a
/// placed stair does, and it does not burn (`specification/BLOCKS.md`,
/// Furnace; `game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub fn placed_states(yaw: f32) -> BlockStates {
    let facing = Facing::toward_player(yaw);
    BlockStates::new()
        .with(FACING, facing.state_value())
        .and_then(|states| states.with(LIT, NO))
        .unwrap_or_default()
}

/// The side of a furnace in the states `states` its front is on. A furnace
/// with no facing or one the game does not know, as in a save written
/// before the furnace had one, shows its front to the north, the first
/// value the game spec lists; the game spec does not say which (rule 28:
/// never a crash).
pub fn facing(states: &BlockStates) -> Facing {
    states
        .get(FACING)
        .and_then(Facing::from_state_value)
        .unwrap_or(Facing::North)
}

/// Whether a furnace in the states `states` is lit, that is, burns. A
/// furnace without the state is not.
pub fn is_lit(states: &BlockStates) -> bool {
    states.get(LIT) == Some(YES)
}

/// The states `states` of a furnace with its lit state set to `lit`.
pub fn with_lit(states: &BlockStates, lit: bool) -> BlockStates {
    let mut states = states.clone();
    // Both names and values are valid state parts, so this cannot fail; a
    // block at the most states keeps the states it has.
    let _ = states.set(LIT, if lit { YES } else { NO });
    states
}

/// The light level a furnace in the states `states` gives: 13 while it is
/// lit, 0 otherwise (`game-mechanics/LIGHT.md`, Light sources).
pub fn light_of(states: &BlockStates) -> u8 {
    if is_lit(states) { BURNING_LIGHT } else { 0 }
}

/// The logical name of the texture of the face of a furnace in the states
/// `states` whose outward direction is `normal`: its front on its facing
/// side, lit while it burns; plain stone on the other upright faces; stone
/// with a smoke vent on the top and the bottom (`specification/BLOCKS.md`,
/// Furnace).
pub fn face_texture(states: &BlockStates, normal: IVec3) -> &'static str {
    if normal.y != 0 {
        TOP_TEXTURE
    } else if normal == facing(states).normal() {
        if is_lit(states) {
            FRONT_LIT_TEXTURE
        } else {
            FRONT_TEXTURE
        }
    } else {
        SIDE_TEXTURE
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
    // The item of a block burns as that block does (`game-mechanics/BLOCKS.md`, Ids).
    let block = block_of_item(id).unwrap_or_default();
    match block.as_str() {
        SAPLING_ID => return Some(SMALL_FUEL_BURN_TICKS),
        door::ID => return Some(door::BURN_TICKS),
        Stairs::WOODEN_ID | FENCE_ID | FENCE_GATE_ID | WORKBENCH_ID => {
            return Some(WOODEN_BLOCK_BURN_TICKS);
        }
        _ if WoodKind::from_id(&block).is_some() => return Some(WOODEN_BLOCK_BURN_TICKS),
        _ => {}
    }
    match id {
        COAL_ID | CHARCOAL_ID => Some(COAL_BURN_TICKS),
        STICK_ID | WOOL_ID => Some(SMALL_FUEL_BURN_TICKS),
        _ => Tool::from_id(id)
            .filter(|tool| tool.material == Material::Wood)
            .map(|_| WOOD_TOOL_BURN_TICKS),
    }
}

/// A furnace recipe: one item of any of `input` gives one `output` (`specification/RECIPES.md`,
/// The furnace). Furnace recipes are defined by scripts (`data/scripts/core/furnace.lua`;
/// `crate::scripting::content`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FurnaceRecipe {
    /// The recipe's id, by which a mod's recipe may replace it.
    pub id: Option<&'static str>,
    /// The id of the base game's furnace recipe this one replaces, if any.
    pub replaces: Option<&'static str>,
    /// The name of the script that defined the recipe, to name it in an error.
    pub from: String,
    pub input: Vec<&'static str>,
    pub output: &'static str,
}

impl FurnaceRecipe {
    /// The recipe as an error names it: its id, or that it has none, and its script.
    pub fn name(&self) -> String {
        match self.id {
            Some(id) => format!("the furnace recipe `{id}` of `{}`", self.from),
            None => format!("a furnace recipe without an id of `{}`", self.from),
        }
    }
}

/// The id of the glass item, which the furnace makes from sand.
#[cfg(test)]
const GLASS_ITEM_ID: &str = "wanderlands:item:glass";

/// The id of sand, which the furnace turns into glass.
#[cfg(test)]
const SAND_ID: &str = "wanderlands:item:sand";

/// What the furnace turns one item of `input` into, or `None` for an input
/// that has no furnace recipe.
pub fn smelted(input: &ItemStack) -> Option<ItemStack> {
    crate::scripting::content::active()
        .smelted(&input.id)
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
            Some(output) if output.stacks_with(&result) && output.count < output.limit() => {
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
    /// the fuel runs out, the input and its progress stay. In creative mode
    /// the fuel item and the input stay in their slots.
    pub fn tick(&mut self, mode: GameMode) {
        let result = self.next_result();
        if !self.burning() && result.is_some() {
            self.start_fuel(mode);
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
        if mode != GameMode::Creative {
            self.slots.input = None;
        }
        match self.slots.output.as_mut() {
            Some(output) => output.count += result.count,
            None => self.slots.output = Some(result),
        }
    }

    /// Takes one fuel item out of the fuel slot and burns it. In creative
    /// mode it burns without leaving the slot.
    fn start_fuel(&mut self, mode: GameMode) {
        let Some(fuel) = self.slots.fuel.as_mut() else {
            return;
        };
        let Some(ticks) = burn_ticks(&fuel.id).filter(|_| fuel.count > 0) else {
            return;
        };
        self.burn_left = ticks;
        if mode == GameMode::Creative {
            return;
        }
        fuel.count -= 1;
        if fuel.count == 0 {
            self.slots.fuel = None;
        }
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
                    let moved = lying
                        .count
                        .min(carried.limit().saturating_sub(carried.count));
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
    use crate::items::tools::Material;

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
                input: Some(ItemStack::new("wanderlands:item:raw_iron", 1)),
                fuel: Some(ItemStack::new("wanderlands:item:coal", 5)),
                output: Some(ItemStack::new("wanderlands:item:iron_ingot", 3)),
            },
            burn_left: 1,
            progress: 0,
        }
    }

    const RAW_IRON: &str = "wanderlands:item:raw_iron";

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
            furnace.tick(GameMode::Survival);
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
        for block in [
            WoodKind::Log.id(),
            WoodKind::Planks.id(),
            Stairs::WOODEN_ID,
            FENCE_ID,
            FENCE_GATE_ID,
            WORKBENCH_ID,
        ] {
            let id = crate::ids::item_of_block(block).unwrap_or_default();
            assert_eq!(burn_ticks(&id), Some(300), "{id}");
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
    fn a_wooden_door_burns_200_ticks() {
        // game-mechanics/FURNACE.md, Fuel: row "Wooden door", 10 s.
        assert_eq!(burn_ticks(door::ITEM_ID), Some(200));
    }

    #[test]
    fn sticks_saplings_and_wool_burn_100_ticks() {
        // game-mechanics/FURNACE.md, Fuel.
        for id in [
            STICK_ID,
            crate::blocks::kinds::sapling::SAPLING_ITEM_ID,
            WOOL_ID,
        ] {
            assert_eq!(burn_ticks(id), Some(100), "{id}");
        }
    }

    #[test]
    fn stone_ingots_the_bed_and_other_tools_are_not_fuel() {
        // specification/RECIPES.md, The furnace: Fuel; game-mechanics/FURNACE.md:
        // tools of other materials and the bed are not fuel.
        for id in [
            STONE_ITEM_ID,
            COBBLESTONE_ITEM_ID,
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
            ("wanderlands:item:raw_gold", GOLD_INGOT_ID),
            ("wanderlands:item:raw_copper", COPPER_INGOT_ID),
            ("wanderlands:item:iron_ore", IRON_INGOT_ID),
            ("wanderlands:item:gold_ore", GOLD_INGOT_ID),
            ("wanderlands:item:copper_ore", COPPER_INGOT_ID),
            ("wanderlands:item:cobblestone", "wanderlands:item:stone"),
            (WoodKind::Log.item_id(), CHARCOAL_ID),
            (SAND_ID, GLASS_ITEM_ID),
        ] {
            assert_eq!(
                smelted(&ItemStack::new(input, 1)),
                Some(ItemStack::new(output, 1)),
                "{input}"
            );
        }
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
        assert_eq!(furnace.slots.output, stack(GLASS_ITEM_ID, 8));
        furnace.slots.input = stack(SAND_ID, 1);
        run(&mut furnace, SMELT_TICKS);
        assert_eq!(
            furnace.slots.output,
            stack(GLASS_ITEM_ID, 8),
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
        assert_eq!(
            smelted(&ItemStack::of_block(WoodKind::Planks.id(), 1)),
            None
        );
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
    fn in_creative_mode_the_fuel_and_the_input_stay_in_their_slots() {
        // specification/GAME-MODES.md, Creative; specification/RECIPES.md, The
        // furnace: Creative mode. A stick burns 100 ticks, so each item takes
        // two.
        let mut furnace = furnace_with(stack(RAW_IRON, 1), stack(STICK_ID, 1), None);
        for made in 1..=2 {
            for _ in 0..SMELT_TICKS {
                furnace.tick(GameMode::Creative);
            }
            assert_eq!(furnace.slots.output, stack(IRON_INGOT_ID, made));
            assert_eq!(furnace.slots.input, stack(RAW_IRON, 1), "the input stays");
            assert_eq!(furnace.slots.fuel, stack(STICK_ID, 1), "the fuel stays");
        }
    }

    #[test]
    fn an_input_without_a_recipe_does_not_start_the_furnace() {
        // specification/RECIPES.md, The furnace: Rules.
        let mut furnace = furnace_with(stack(STONE_ITEM_ID, 1), stack(COAL_ID, 3), None);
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
        for output in [stack(STONE_ITEM_ID, 1), stack(IRON_INGOT_ID, 64)] {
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
        for id in [STONE_ITEM_ID, IRON_INGOT_ID] {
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
            let mut held = stack(STONE_ITEM_ID, 3);
            for button in [MouseButton::Left, MouseButton::Right] {
                furnace.click(FurnaceSlot::Output, &mut held, button);
            }
            assert_eq!(furnace.slots.output, output);
            assert_eq!(held, stack(STONE_ITEM_ID, 3));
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
        for id in [
            WORKBENCH_ID,
            COBBLESTONE_ID,
            STONE_ID,
            "wanderlands:block:dirt",
        ] {
            // No spec states this: only the furnace names a furnace screen.
            assert_eq!(
                use_block(id),
                None,
                "no spec states this: {id:?} is not a furnace"
            );
        }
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
    fn a_broken_furnace_drops_itself_and_every_item_in_its_slots() {
        let furnace = full_furnace();
        let drops = furnace.drops();
        assert!(drops.contains(&ItemStack::of_block(FURNACE_ID, 1)));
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
        assert_eq!(drops, vec![ItemStack::of_block(FURNACE_ID, 1)]);
    }
}

//! The furnace as a block (issue #134): its id, properties, breaking times,
//! light, look, the items it holds and what it drops, and where it keeps
//! working while the player is away.
//!
//! Its screen, its fuel and its cooking are separate issues; this module only
//! keeps the three slots and the burning state they will change. The block
//! registry (issue #14) is not on `main` yet, so the furnace is described here,
//! beside the tables of `blocks`, `stone` and `wood`, whose tool and id types
//! it shares. Every value comes from the game spec: `specification/BLOCKS.md`
//! (Furnace, Breaking rules, Light), `game-mechanics/BLOCKS.md` (properties,
//! drops and tools), `game-mechanics/BREAKING-TIMES.md` (Breaking times),
//! `game-mechanics/LIGHT.md` (Light sources) and `game-mechanics/WORLD.md`
//! (Chunks, Simulation distance).

#![allow(
    dead_code,
    reason = "placing, breaking, the furnace screen and cooking are not written yet"
)]

use std::collections::HashMap;
use std::time::Duration;

use bevy::math::IVec3;

use crate::items::tools::{Material, Tool, ToolClass};

use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::tick::TICK;
use crate::world::simulation::SimulationDistance;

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

/// Breaking time by hand, or with a tool that is not a pickaxe, in ticks:
/// 5.25 s (`game-mechanics/BREAKING-TIMES.md`, row "Furnace").
const FURNACE_HAND_TICKS: u32 = 105;

/// Breaking time with a pickaxe, in ticks, per material in the column order of
/// the Breaking times table: wood 2.65, stone 1.35, copper 1.05, iron 0.9,
/// gold 0.45, diamond 0.7 s.
const PICKAXE_TICKS: [u32; 6] = [53, 27, 21, 18, 9, 14];

/// How long a furnace takes to break with `tool` (`None` is the hand). The
/// hand and every tool give the furnace back; a pickaxe is only faster
/// (`specification/BLOCKS.md`, Soft blocks give their drop by hand).
pub fn break_time(tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    let ticks = match tool {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        }) => PICKAXE_TICKS[column(material)],
        _ => FURNACE_HAND_TICKS,
    };
    TICK * ticks
}

/// The column of a material in the Breaking times table.
const fn column(material: Material) -> usize {
    match material {
        Material::Wood => 0,
        Material::Stone => 1,
        Material::Copper => 2,
        Material::Iron => 3,
        Material::Gold => 4,
        Material::Diamond => 5,
    }
}

/// The furnace's three slots (`specification/BLOCKS.md`, Furnace). How much
/// each slot takes is decided by the furnace screen; here they only hold.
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

/// One placed furnace: what it holds and whether it burns. Whether burning is
/// a block state is open in the game spec (`game-mechanics/BLOCKS.md`, Blocks:
/// ids and states), so it is kept with the slots, not in the block's id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Furnace {
    pub slots: FurnaceSlots,
    pub burning: bool,
}

impl Furnace {
    /// The light level it gives: 13 while it burns, 0 when it is cold.
    pub fn light(&self) -> u8 {
        if self.burning { BURNING_LIGHT } else { 0 }
    }

    /// The logical name of its front face texture, for the asset lookup
    /// (`src/assets.rs`): it looks lit while it burns.
    pub fn front_texture(&self) -> &'static str {
        if self.burning {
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
    /// simulation distance of at least one player at `players`.
    pub fn working<'a>(
        &'a self,
        players: &'a [IVec3],
        distance: SimulationDistance,
    ) -> impl Iterator<Item = IVec3> + 'a {
        self.by_place.keys().copied().filter(move |&place| {
            players
                .iter()
                .any(|&player| distance.reaches(player, place))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::built_in::BuiltIn;
    use crate::assets::lookup::AssetSource;
    use crate::blocks::def::BLOCKS;
    use crate::blocks::kinds::stone::STONE_BLOCKS;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::world::block_world::CHUNK_WIDTH;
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
            burning: true,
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
        furnace.burning = true;
        assert_eq!(furnace.light(), 13, "a burning furnace gives light 13");
    }

    #[test]
    fn a_burning_furnace_looks_different_from_a_cold_one() {
        let cold = Furnace::default();
        let burning = Furnace {
            burning: true,
            ..Furnace::default()
        };
        assert_ne!(cold.front_texture(), burning.front_texture());
        assert_ne!(
            BuiltIn.bytes(cold.front_texture()),
            BuiltIn.bytes(burning.front_texture()),
            "the lit front is its own picture"
        );
    }

    #[test]
    fn every_face_has_a_16_by_16_texture() {
        // game-mechanics/ART-STYLE.md: every block texture is 16 by 16 pixels.
        let cold = Furnace::default();
        let burning = Furnace {
            burning: true,
            ..Furnace::default()
        };
        for name in [
            cold.side_texture(),
            cold.front_texture(),
            burning.front_texture(),
        ] {
            let png = BuiltIn.bytes(name).unwrap_or_default();
            assert_eq!(png_size(png), Some((16, 16)), "{name}");
        }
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

    #[test]
    fn a_furnace_works_within_the_simulation_distance_and_not_beyond() {
        // 25 chunks: the 5 by 5 chunks round the player's chunk, two chunks
        // (32 blocks) to each side.
        let player = [IVec3::new(8, 64, 8)];
        let near = IVec3::new(8 + 2 * CHUNK_WIDTH, 64, 8 - 2 * CHUNK_WIDTH);
        let far = IVec3::new(8 + 3 * CHUNK_WIDTH, 64, 8);
        let mut furnaces = Furnaces::default();
        furnaces.place(near);
        furnaces.place(far);
        let working: Vec<IVec3> = furnaces
            .working(&player, SimulationDistance::Chunks25)
            .collect();
        assert_eq!(working, vec![near]);
    }
    #[test]
    fn no_player_means_no_furnace_works() {
        let mut furnaces = Furnaces::default();
        furnaces.place(IVec3::ZERO);
        assert_eq!(
            furnaces.working(&[], SimulationDistance::Chunks81).count(),
            0
        );
    }

    /// Width and height from a PNG's header chunk.
    fn png_size(png: &[u8]) -> Option<(u32, u32)> {
        if png.get(..8)? != b"\x89PNG\r\n\x1a\n" || png.get(12..16)? != b"IHDR" {
            return None;
        }
        let word = |at: usize| png.get(at..at + 4)?.try_into().ok().map(u32::from_be_bytes);
        Some((word(16)?, word(20)?))
    }
}

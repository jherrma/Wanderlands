//! Grass and high grass (issue #130): small passable plants. Their ids, names,
//! properties, drops and breaking times.
//!
//! The block registry (issue #14) is not on `main` yet, so these kinds are a
//! small table here, beside the tables of `blocks`, `stone` and `wood`, whose
//! tool types they share. Every value comes from the game spec:
//! `specification/BLOCKS.md` (Plants), `game-mechanics/BLOCKS.md` (Ids,
//! properties, drops and tools), `game-mechanics/BREAKING-TIMES.md` and
//! `game-mechanics/CROPS.md` (Crops).
//!
//! Flowers are not here yet: the game spec has not confirmed their kinds and
//! their names are not in `FEATURE-NAMES.md` (`game-mechanics/WORLD.md`,
//! Flowers), so no flower id or name can be given.
//!
//! Values the game spec leaves open are `None` or [`PlantDrop::Undecided`]
//! here, never a guess: whether grass and high grass can be placed, what grass
//! drops, and how long high grass takes to break in survival mode.

#![allow(
    dead_code,
    reason = "breaking, placing, drops and world generation are not written yet"
)]

use std::time::Duration;

use crate::items::tools::Tool;

use crate::modes::GameMode;
use crate::world::registry::AIR_ID;

/// The item id of wheat seeds. Item ids are open in the game spec
/// (`game-mechanics/BLOCKS.md`, Blocks: drops and tools); this one is proposed.
pub const WHEAT_SEEDS_ID: &str = "wanderlands:wheat_seeds";

/// The plant block kinds of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plant {
    Grass,
    HighGrass,
}

/// What breaking a plant gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantDrop {
    /// No item.
    Nothing,
    /// `count` of the item with this full id.
    Item(&'static str, u32),
    /// The game spec has not decided the drop yet.
    Undecided,
}

impl Plant {
    pub const ALL: [Plant; 2] = [Plant::Grass, Plant::HighGrass];

    /// The full id, `namespace:name` (`game-mechanics/BLOCKS.md`, Blocks: ids
    /// and states). Neither plant has a state.
    pub fn id(self) -> &'static str {
        match self {
            Plant::Grass => "wanderlands:grass",
            Plant::HighGrass => "wanderlands:high_grass",
        }
    }

    /// The plant for a full id; `None` for any other id.
    pub fn from_id(id: &str) -> Option<Plant> {
        Plant::ALL.into_iter().find(|plant| plant.id() == id)
    }

    /// The name the player sees (English; `FEATURE-NAMES.md`).
    pub fn name(self) -> &'static str {
        match self {
            Plant::Grass => "grass",
            Plant::HighGrass => "high grass",
        }
    }

    /// Plants are passable: the player and creatures walk through them
    /// (`specification/BLOCKS.md`, Plants).
    pub fn is_solid(self) -> bool {
        false
    }

    /// Placing a block in a plant's place removes the plant
    /// (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn is_replaceable(self) -> bool {
        true
    }

    /// Whether the player can place it; `None` because the game spec leaves it
    /// open for grass and high grass (`game-mechanics/BLOCKS.md`, Blocks:
    /// properties).
    pub fn is_placeable(self) -> Option<bool> {
        None
    }

    /// The light level it gives (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn light(self) -> u8 {
        0
    }

    /// How long breaking it takes, by hand (`None`) or with a tool. Grass has
    /// hardness 0 and breaks at once; no tool class is faster on either plant.
    /// In creative mode every block breaks at once. `None` where the game spec
    /// has not decided the time yet (high grass in survival mode).
    pub fn break_time(self, tool: Option<Tool>, mode: GameMode) -> Option<Duration> {
        let _ = tool;
        if mode == GameMode::Creative {
            return Some(Duration::ZERO);
        }
        match self {
            Plant::Grass => Some(Duration::ZERO),
            Plant::HighGrass => None,
        }
    }

    /// What breaking it gives, by hand (`None`) or with a tool; the hand and
    /// every tool give the same. `roll` is 64 random bits from a named, seeded
    /// random stream: high grass drops one wheat seeds when its top bit is
    /// clear, so with a chance of exactly one half, and nothing otherwise
    /// (`game-mechanics/CROPS.md`, Crops).
    pub fn drops(self, tool: Option<Tool>, roll: u64) -> PlantDrop {
        let _ = tool;
        match self {
            Plant::Grass => PlantDrop::Undecided,
            Plant::HighGrass if roll >> 63 == 0 => PlantDrop::Item(WHEAT_SEEDS_ID, 1),
            Plant::HighGrass => PlantDrop::Nothing,
        }
    }
}

/// Whether a block placed at a place holding the block `id` goes there: true
/// for air and for a replaceable plant, which the placed block removes. Any
/// other id, an unknown one included, keeps its place.
pub fn placing_replaces(id: &str) -> bool {
    id == AIR_ID || Plant::from_id(id).is_some_and(Plant::is_replaceable)
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, ToolClass};
    use crate::world::block_world::BlockWorld;
    use crate::world::registry::BlockRegistry;
    use crate::worldgen::WorldSeed;
    use bevy::math::IVec3;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const CLASSES: [ToolClass; 6] = [
        ToolClass::Pickaxe,
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    /// Every breaker: the hand and every tool of every class and material.
    fn breakers() -> Vec<Option<Tool>> {
        let tools = CLASSES
            .into_iter()
            .flat_map(|class| MATERIALS.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    #[test]
    fn the_plants_have_the_ids_of_the_game_spec() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states.
        assert_eq!(Plant::Grass.id(), "wanderlands:grass");
        assert_eq!(Plant::HighGrass.id(), "wanderlands:high_grass");
    }

    #[test]
    fn every_id_is_a_valid_id_in_the_wanderlands_namespace_and_round_trips() {
        for plant in Plant::ALL {
            let id = plant.id();
            assert!(is_valid_id(id), "{id} breaks the id rules of AGENTS.md");
            assert_eq!(id.split(':').next(), Some(BASE_NAMESPACE));
            assert_eq!(Plant::from_id(id), Some(plant));
        }
    }

    #[test]
    fn an_unknown_id_is_no_plant() {
        for id in ["", "grass", "wanderlands:grass_block", "otherpack:grass"] {
            assert_eq!(Plant::from_id(id), None, "{id:?}");
        }
    }

    #[test]
    fn the_player_sees_the_names_of_the_feature_names_list() {
        // FEATURE-NAMES.md, Terrain and resources.
        assert_eq!(Plant::Grass.name(), "grass");
        assert_eq!(Plant::HighGrass.name(), "high grass");
    }

    #[test]
    fn plants_are_passable_replaceable_and_dark() {
        // specification/BLOCKS.md, Plants; game-mechanics/BLOCKS.md, Blocks: properties.
        for plant in Plant::ALL {
            assert!(!plant.is_solid(), "{plant:?} can be walked through");
            assert!(plant.is_replaceable(), "{plant:?} is replaceable");
            assert_eq!(plant.light(), 0, "{plant:?} gives no light");
        }
    }

    #[test]
    fn grass_breaks_at_once_by_hand_and_with_every_tool() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass, sapling, torch".
        for tool in breakers() {
            assert_eq!(
                Plant::Grass.break_time(tool, GameMode::Survival),
                Some(Duration::ZERO),
                "grass with {tool:?}"
            );
        }
    }

    #[test]
    fn high_grass_has_no_survival_time_until_the_spec_decides_it() {
        // game-mechanics/BREAKING-TIMES.md, row "High grass, flowers": open.
        for tool in breakers() {
            assert_eq!(
                Plant::HighGrass.break_time(tool, GameMode::Survival),
                None,
                "high grass with {tool:?}"
            );
        }
    }

    #[test]
    fn creative_mode_breaks_every_plant_at_once() {
        // specification/GAME-MODES.md: every breakable block breaks at once.
        for plant in Plant::ALL {
            for tool in breakers() {
                assert_eq!(
                    plant.break_time(tool, GameMode::Creative),
                    Some(Duration::ZERO)
                );
            }
        }
    }

    #[test]
    fn high_grass_drops_one_wheat_seeds_or_nothing_alike_for_every_breaker() {
        // game-mechanics/CROPS.md, Crops: 1 wheat seeds or nothing.
        let mut stream = WorldSeed::chosen(7).stream("high grass drops");
        for _ in 0..256 {
            let roll = stream.next_u64();
            let by_hand = Plant::HighGrass.drops(None, roll);
            assert!(
                matches!(
                    by_hand,
                    PlantDrop::Nothing | PlantDrop::Item(WHEAT_SEEDS_ID, 1)
                ),
                "high grass never drops anything else: {by_hand:?}"
            );
            for tool in breakers() {
                assert_eq!(Plant::HighGrass.drops(tool, roll), by_hand, "{tool:?}");
            }
        }
    }

    #[test]
    fn about_half_of_broken_high_grass_drops_wheat_seeds() {
        // game-mechanics/CROPS.md, Crops: a chance of 50 percent.
        let mut stream = WorldSeed::chosen(130).stream("high grass drops");
        let breaks = 4096;
        let seeds = (0..breaks)
            .filter(|_| {
                Plant::HighGrass.drops(None, stream.next_u64())
                    == PlantDrop::Item(WHEAT_SEEDS_ID, 1)
            })
            .count();
        // Five standard deviations (32 for 4096 breaks) either side of half.
        assert!(
            (breaks / 2 - 160..=breaks / 2 + 160).contains(&seeds),
            "{seeds} of {breaks} breaks dropped wheat seeds"
        );
    }

    #[test]
    fn the_two_halves_of_the_rolls_split_the_drop() {
        // A chance of exactly one half: the lower half of the rolls drops
        // wheat seeds, the upper half nothing.
        let half = 1u64 << 63;
        let seeds = PlantDrop::Item(WHEAT_SEEDS_ID, 1);
        for roll in [0, 1, half / 2, half - 1] {
            assert_eq!(Plant::HighGrass.drops(None, roll), seeds, "{roll}");
        }
        for roll in [half, half + 1, u64::MAX - 1, u64::MAX] {
            assert_eq!(
                Plant::HighGrass.drops(None, roll),
                PlantDrop::Nothing,
                "{roll}"
            );
        }
    }

    #[test]
    fn the_grass_drop_stays_undecided() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools: grass drop open.
        for tool in breakers() {
            assert_eq!(Plant::Grass.drops(tool, 0), PlantDrop::Undecided);
        }
    }

    #[test]
    fn placing_a_block_where_a_plant_stands_removes_the_plant() {
        let mut registry = BlockRegistry::bootstrap();
        let mut world = BlockWorld::new();
        let Some(stone) = registry.kind("wanderlands:stone") else {
            unreachable!("the bootstrap registry holds stone");
        };
        for (i, plant) in Plant::ALL.into_iter().enumerate() {
            let pos = IVec3::new(i32::try_from(i).unwrap_or_default(), 64, 0);
            let Ok(kind) = registry.register(plant.id()) else {
                unreachable!("{} is a new, valid id", plant.id());
            };
            assert_eq!(world.set(pos, kind), Ok(()));
            let here = world.get(pos).ok().and_then(|k| registry.id(k));
            assert!(
                here.is_some_and(placing_replaces),
                "a block can be placed where {plant:?} stands"
            );
            assert_eq!(world.set(pos, stone), Ok(()));
            assert_eq!(
                world.get(pos),
                Ok(stone),
                "the block took the plant's place"
            );
        }
    }

    #[test]
    fn placing_goes_into_air_but_never_into_other_blocks() {
        assert!(placing_replaces("wanderlands:air"));
        for id in [
            "wanderlands:stone",
            "wanderlands:dirt",
            "wanderlands:grass_block",
            "otherpack:grass",
            "",
        ] {
            assert!(!placing_replaces(id), "{id:?} keeps its place");
        }
    }
}

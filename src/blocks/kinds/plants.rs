//! Grass, high grass (issue #130), the small flowers of the plains (issue
//! #512), the crops and the sapling: small passable plants. Their ids, names,
//! properties, drops, breaking times and textures.
//!
//! The block registry (issue #14) is not on `main` yet, so these kinds are a
//! small table here, beside the tables of `blocks`, `stone` and `wood`, whose
//! tool types they share. Every value comes from the game spec:
//! `specification/BLOCKS.md` (Plants), `game-mechanics/BLOCKS.md` (Ids,
//! properties, drops and tools, Blocks: plants), `game-mechanics/FLOWERS.md`,
//! `game-mechanics/BREAKING-TIMES.md` and `game-mechanics/CROPS.md` (Crops).
//!
//! The tall flowers are not here yet: how their two halves are kept and
//! broken is open (`specification/BLOCKS.md`, Open questions). Whether grass
//! and high grass can be placed is open too, so it is `None` here.

#![allow(
    dead_code,
    reason = "placing plants from the inventory is not written yet"
)]

use std::time::Duration;

use crate::items::tools::Tool;

use super::air::AIR_ID;
use super::crops::Crop;
use super::sapling::{SAPLING_ID, Sapling};
use crate::blocks::tree_type::TreeType;
use crate::modes::GameMode;

/// The item id of wheat seeds. Item ids are open in the game spec
/// (`game-mechanics/BLOCKS.md`, Blocks: drops and tools); this one is proposed.
pub const WHEAT_SEEDS_ID: &str = "wanderlands:item:wheat_seeds";

/// The small flower kinds of the plains (`game-mechanics/FLOWERS.md`, Flower
/// kinds, Ids).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Flower {
    Dandelion,
    Poppy,
    AzureBluet,
    RedTulip,
    OrangeTulip,
    WhiteTulip,
    PinkTulip,
    OxeyeDaisy,
    Cornflower,
}

impl Flower {
    /// Every small flower kind.
    pub const ALL: [Flower; 9] = [
        Flower::Dandelion,
        Flower::Poppy,
        Flower::AzureBluet,
        Flower::RedTulip,
        Flower::OrangeTulip,
        Flower::WhiteTulip,
        Flower::PinkTulip,
        Flower::OxeyeDaisy,
        Flower::Cornflower,
    ];

    /// The flowers that grow in the common patches of the plains: every
    /// kind but the tulips (`game-mechanics/FLOWERS.md`, Where flowers grow).
    pub const COMMON: [Flower; 5] = [
        Flower::Dandelion,
        Flower::Poppy,
        Flower::AzureBluet,
        Flower::OxeyeDaisy,
        Flower::Cornflower,
    ];

    /// The tulips, which grow only in rare patches.
    pub const TULIPS: [Flower; 4] = [
        Flower::RedTulip,
        Flower::OrangeTulip,
        Flower::WhiteTulip,
        Flower::PinkTulip,
    ];

    /// The name part of its id, which is also the name of its texture.
    fn key(self) -> &'static str {
        match self {
            Flower::Dandelion => "dandelion",
            Flower::Poppy => "poppy",
            Flower::AzureBluet => "azure_bluet",
            Flower::RedTulip => "red_tulip",
            Flower::OrangeTulip => "orange_tulip",
            Flower::WhiteTulip => "white_tulip",
            Flower::PinkTulip => "pink_tulip",
            Flower::OxeyeDaisy => "oxeye_daisy",
            Flower::Cornflower => "cornflower",
        }
    }

    /// The name the player sees (English; `FEATURE-NAMES.md`).
    pub fn name(self) -> &'static str {
        match self {
            Flower::Dandelion => "dandelion",
            Flower::Poppy => "poppy",
            Flower::AzureBluet => "azure bluet",
            Flower::RedTulip => "red tulip",
            Flower::OrangeTulip => "orange tulip",
            Flower::WhiteTulip => "white tulip",
            Flower::PinkTulip => "pink tulip",
            Flower::OxeyeDaisy => "oxeye daisy",
            Flower::Cornflower => "cornflower",
        }
    }
}

/// The plant block kinds of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Plant {
    Grass,
    HighGrass,
    Flower(Flower),
    /// A potato, carrot or wheat crop; its growth stage is a state
    /// ([`super::crops`]).
    Crop(Crop),
    /// The sapling of every tree type; the tree type is a state
    /// ([`super::sapling`]).
    Sapling,
}

/// The sapling whose tree type is not known here: oak, as whatever is given no
/// tree type (`specification/BLOCKS.md`, Trees: Oak). The saplings differ only
/// in their name and look.
const OAK_SAPLING: Sapling = Sapling {
    tree: TreeType::Oak,
};

/// What breaking a plant gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantDrop {
    /// No item.
    Nothing,
    /// `count` of the item with this full id.
    Item(&'static str, u32),
}

impl Plant {
    /// Every plant kind: grass, high grass, every small flower, the
    /// crops and the sapling.
    pub const ALL: [Plant; 15] = [
        Plant::Grass,
        Plant::HighGrass,
        Plant::Flower(Flower::Dandelion),
        Plant::Flower(Flower::Poppy),
        Plant::Flower(Flower::AzureBluet),
        Plant::Flower(Flower::RedTulip),
        Plant::Flower(Flower::OrangeTulip),
        Plant::Flower(Flower::WhiteTulip),
        Plant::Flower(Flower::PinkTulip),
        Plant::Flower(Flower::OxeyeDaisy),
        Plant::Flower(Flower::Cornflower),
        Plant::Crop(Crop::Potato),
        Plant::Crop(Crop::Carrot),
        Plant::Crop(Crop::Wheat),
        Plant::Sapling,
    ];

    /// The full id, `namespace:kind:descriptor` (`game-mechanics/BLOCKS.md`, Blocks: ids
    /// and states; `game-mechanics/FLOWERS.md`, Ids). The tree type of a sapling
    /// and the growth stage of a crop are states, not part of the id.
    pub fn id(self) -> &'static str {
        match self {
            Plant::Grass => "wanderlands:block:grass",
            Plant::HighGrass => "wanderlands:block:high_grass",
            Plant::Flower(Flower::Dandelion) => "wanderlands:block:dandelion",
            Plant::Flower(Flower::Poppy) => "wanderlands:block:poppy",
            Plant::Flower(Flower::AzureBluet) => "wanderlands:block:azure_bluet",
            Plant::Flower(Flower::RedTulip) => "wanderlands:block:red_tulip",
            Plant::Flower(Flower::OrangeTulip) => "wanderlands:block:orange_tulip",
            Plant::Flower(Flower::WhiteTulip) => "wanderlands:block:white_tulip",
            Plant::Flower(Flower::PinkTulip) => "wanderlands:block:pink_tulip",
            Plant::Flower(Flower::OxeyeDaisy) => "wanderlands:block:oxeye_daisy",
            Plant::Flower(Flower::Cornflower) => "wanderlands:block:cornflower",
            Plant::Crop(crop) => crop.id(),
            Plant::Sapling => SAPLING_ID,
        }
    }

    /// The plant for a full id; `None` for any other id.
    pub fn from_id(id: &str) -> Option<Plant> {
        // Drawing asks this of many blocks: every plant id starts the same
        // way, and most other ids are of another length.
        if !id.starts_with("wanderlands:block:") {
            return None;
        }
        Plant::ALL.into_iter().find(|plant| plant.id() == id)
    }

    /// The name the player sees (English; `FEATURE-NAMES.md`).
    pub fn name(self) -> &'static str {
        match self {
            Plant::Grass => "grass",
            Plant::HighGrass => "high grass",
            Plant::Flower(flower) => flower.name(),
            Plant::Crop(crop) => crop.name(),
            Plant::Sapling => OAK_SAPLING.name(),
        }
    }

    /// The logical name of its texture, for the asset lookup: the picture
    /// drawn on both of its crossed faces (`game-mechanics/BLOCKS.md`,
    /// Blocks: plants).
    pub fn texture(self) -> &'static str {
        match self {
            Plant::Grass => "wanderlands:block/grass",
            Plant::HighGrass => "wanderlands:block/high_grass",
            Plant::Flower(Flower::Dandelion) => "wanderlands:block/dandelion",
            Plant::Flower(Flower::Poppy) => "wanderlands:block/poppy",
            Plant::Flower(Flower::AzureBluet) => "wanderlands:block/azure_bluet",
            Plant::Flower(Flower::RedTulip) => "wanderlands:block/red_tulip",
            Plant::Flower(Flower::OrangeTulip) => "wanderlands:block/orange_tulip",
            Plant::Flower(Flower::WhiteTulip) => "wanderlands:block/white_tulip",
            Plant::Flower(Flower::PinkTulip) => "wanderlands:block/pink_tulip",
            Plant::Flower(Flower::OxeyeDaisy) => "wanderlands:block/oxeye_daisy",
            Plant::Flower(Flower::Cornflower) => "wanderlands:block/cornflower",
            // A crop's look follows its growth stage; with none, it is
            // just planted.
            Plant::Crop(crop) => crop.texture(0),
            // A sapling's look follows its tree type.
            Plant::Sapling => OAK_SAPLING.texture(),
        }
    }

    /// Whether it takes the colour of the grass block under it where that
    /// colour varies (`game-mechanics/BLOCKS.md`, Blocks: plants): grass and
    /// high grass do, flowers keep their own colours.
    pub fn takes_grass_colour(self) -> bool {
        matches!(self, Plant::Grass | Plant::HighGrass)
    }

    /// Plants are passable: the player and creatures walk through them
    /// (`specification/BLOCKS.md`, Plants).
    pub fn is_solid(self) -> bool {
        false
    }

    /// Placing a block in the place of grass or high grass removes the
    /// plant; a flower and a sapling keep their place
    /// (`game-mechanics/BLOCKS.md`, Blocks: properties, Blocks: plants).
    /// Whether a crop is replaceable is open there, so a crop keeps its
    /// place, and a misplaced block does not destroy a field.
    pub fn is_replaceable(self) -> bool {
        matches!(self, Plant::Grass | Plant::HighGrass)
    }

    /// Whether the player can place it: a flower can be placed
    /// (`specification/BLOCKS.md`, Plants) and so can a sapling
    /// (`game-mechanics/BLOCKS.md`, Blocks: properties); for grass and high
    /// grass the same table leaves it open, so `None`.
    pub fn is_placeable(self) -> Option<bool> {
        match self {
            Plant::Flower(_) | Plant::Sapling => Some(true),
            Plant::Grass | Plant::HighGrass => None,
            // A crop is planted from its produce or seeds, never placed as
            // a block item (`specification/BLOCKS.md`, Crops).
            Plant::Crop(_) => Some(false),
        }
    }

    /// The light level it gives (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn light(self) -> u8 {
        0
    }

    /// How long breaking it takes, by hand (`None`) or with a tool. Every
    /// plant has hardness 0 and breaks at once, with the hand and with every
    /// tool, in both game modes (`game-mechanics/BREAKING-TIMES.md`, rows
    /// "Grass, sapling, torch" and "High grass, flowers").
    pub fn break_time(self, tool: Option<Tool>, mode: GameMode) -> Option<Duration> {
        let _ = (tool, mode);
        Some(Duration::ZERO)
    }

    /// What breaking it gives, by hand (`None`) or with a tool; the hand and
    /// every tool give the same. `roll` is 64 random bits: high grass drops
    /// one wheat seeds when its top bit is clear, so with a chance of exactly
    /// one half, and nothing otherwise (`game-mechanics/CROPS.md`, Crops).
    /// Grass drops nothing (`game-mechanics/BLOCKS.md`, Blocks: plants); a
    /// flower drops itself (`specification/BLOCKS.md`, Plants), and so does a
    /// sapling.
    pub fn drops(self, tool: Option<Tool>, roll: u64) -> PlantDrop {
        let _ = tool;
        match self {
            Plant::Grass => PlantDrop::Nothing,
            Plant::HighGrass if roll >> 63 == 0 => PlantDrop::Item(WHEAT_SEEDS_ID, 1),
            Plant::HighGrass => PlantDrop::Nothing,
            Plant::Flower(_) | Plant::Sapling => {
                PlantDrop::Item(crate::ids::item_of_defined_block(self.id()), 1)
            }
            // Without its growth stage a crop counts as just planted; the
            // player's breaking reads the stage ([`super::crops::Crop::drops`]).
            Plant::Crop(Crop::Wheat) => PlantDrop::Item(WHEAT_SEEDS_ID, 1),
            Plant::Crop(_) => PlantDrop::Nothing,
        }
    }
}

/// The blocks a flower stands on: the soil of the MVP
/// (`game-mechanics/FLOWERS.md`, Ground).
pub const SOIL_IDS: [&str; 3] = [
    "wanderlands:block:grass_block",
    "wanderlands:block:dirt",
    "wanderlands:block:tilled_dirt",
];

impl Plant {
    /// Whether it can stand on the block `ground`: on soil only
    /// (`specification/BLOCKS.md`, Plants: a flower stands only on soil;
    /// grass grows on a grass block; Sapling: on a grass block or dirt).
    pub fn stands_on(self, ground: &str) -> bool {
        match self {
            Plant::Flower(_) => SOIL_IDS.contains(&ground),
            Plant::Grass | Plant::HighGrass => ground == "wanderlands:block:grass_block",
            Plant::Crop(crop) => crop.stands_on(ground),
            Plant::Sapling => OAK_SAPLING.can_be_planted_on(ground),
        }
    }
}

/// Whether a block placed at a place holding the block `id` goes there: true
/// for air and for a replaceable plant, which the placed block removes. Any
/// other id, an unknown one included, keeps its place.
pub fn placing_replaces(id: &str) -> bool {
    id == AIR_ID || Plant::from_id(id).is_some_and(Plant::is_replaceable)
}

/// Whether the block `id` is a small passable plant: grass, high grass, a
/// flower, a crop or a sapling (`game-mechanics/BLOCKS.md`, Blocks: properties,
/// Solid or passable). Any other id, an unknown one included, is not.
pub fn is_passable_plant(id: &str) -> bool {
    Plant::from_id(id).is_some_and(|plant| !plant.is_solid())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, ToolClass};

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
    fn every_id_is_a_valid_id_in_the_wanderlands_namespace_and_round_trips() {
        for plant in Plant::ALL {
            let id = plant.id();
            assert!(
                is_valid_id(id),
                "{id} breaks the id rules of game-mechanics/BLOCKS.md (Ids)"
            );
            assert_eq!(id.split(':').next(), Some(BASE_NAMESPACE));
            assert_eq!(Plant::from_id(id), Some(plant));
        }
    }

    #[test]
    fn plants_and_saplings_are_passable_and_solid_blocks_are_not() {
        // game-mechanics/BLOCKS.md, Blocks: properties: grass, high grass
        // and the sapling are passable.
        for id in [
            "wanderlands:block:grass",
            "wanderlands:block:high_grass",
            SAPLING_ID,
        ] {
            assert!(is_passable_plant(id), "{id} is passable");
        }
        // game-mechanics/BLOCKS.md, Blocks: properties: flowers are passable.
        for flower in Flower::ALL {
            let id = Plant::Flower(flower).id();
            assert!(is_passable_plant(id), "{id} is passable");
        }
        for id in [
            "wanderlands:block:stone",
            "wanderlands:block:sand",
            AIR_ID,
            "",
        ] {
            assert!(!is_passable_plant(id), "{id:?} is no passable plant");
        }
    }

    #[test]
    fn an_unknown_id_is_no_plant() {
        for id in [
            "",
            "grass",
            "wanderlands:block:grass_block",
            "otherpack:grass",
        ] {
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
    fn grass_and_high_grass_are_replaceable_and_flowers_are_not() {
        // game-mechanics/BLOCKS.md, Blocks: properties, Blocks: plants.
        assert!(Plant::Grass.is_replaceable());
        assert!(Plant::HighGrass.is_replaceable());
        for flower in Flower::ALL {
            let plant = Plant::Flower(flower);
            assert!(!plant.is_replaceable(), "{plant:?} keeps its place");
            assert!(!placing_replaces(plant.id()), "{plant:?} keeps its place");
        }
    }

    #[test]
    fn a_flower_stands_only_on_soil() {
        // specification/BLOCKS.md, Plants; game-mechanics/FLOWERS.md, Ground:
        // grass block, dirt and tilled dirt.
        for flower in Flower::ALL {
            let plant = Plant::Flower(flower);
            for ground in SOIL_IDS {
                assert!(plant.stands_on(ground), "{plant:?} on {ground}");
            }
            for ground in [
                "wanderlands:block:stone",
                "wanderlands:block:sand",
                AIR_ID,
                plant.id(),
                "",
            ] {
                assert!(!plant.stands_on(ground), "{plant:?} on {ground:?}");
            }
        }
    }

    #[test]
    fn a_flower_can_be_placed() {
        // specification/BLOCKS.md, Plants: a flower can be placed.
        for flower in Flower::ALL {
            assert_eq!(Plant::Flower(flower).is_placeable(), Some(true));
        }
    }

    #[test]
    fn the_flower_groups_split_the_flowers_of_the_plains() {
        // game-mechanics/FLOWERS.md, Where flowers grow: tulips and the five
        // other plains flowers.
        let mut both: Vec<Flower> = Flower::COMMON.into_iter().chain(Flower::TULIPS).collect();
        both.sort();
        let mut all = Flower::ALL.to_vec();
        all.sort();
        assert_eq!(both, all);
    }

    #[test]
    fn placing_goes_into_air_but_never_into_other_blocks() {
        assert!(placing_replaces("wanderlands:block:air"));
        for id in [
            "wanderlands:block:stone",
            "wanderlands:block:dirt",
            "wanderlands:block:grass_block",
            "otherpack:grass",
            "",
        ] {
            assert!(!placing_replaces(id), "{id:?} keeps its place");
        }
    }
}

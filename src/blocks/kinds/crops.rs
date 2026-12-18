//! Farming (issue #712): tilled dirt, which a hoe makes from dirt or a grass
//! block, and the potato, carrot and wheat crops planted on it, which grow
//! through eight growth stages and give their produce when broken.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Tilled
//! dirt; Plants: Crops), `specification/ITEMS.md` (Hoe, Wheat, Wheat seeds,
//! Potatoes and carrots), `game-mechanics/BLOCKS.md` (Ids, states, drops),
//! `game-mechanics/BREAKING-TIMES.md` and `game-mechanics/CROPS.md` (Crops).
//!
//! The crops are plants ([`super::plants::Plant::Crop`]): small passable
//! plants drawn as two crossed pictures, which break at once and break with
//! the block under them. Whether crops are passable is open in the game spec
//! (`game-mechanics/BLOCKS.md`, Open questions); they are passable here, like
//! every other small plant.

use bevy::math::IVec3;

use super::plants::WHEAT_SEEDS_ID;
use crate::blocks::state::{BlockStates, GROWTH_STAGE};
use crate::food::{CARROT_ID, POTATO_ID};
use crate::items::stack::ItemStack;
use crate::items::tools::{Tool, ToolClass};

/// The id of tilled dirt (`game-mechanics/BLOCKS.md`, Ids).
pub const TILLED_DIRT_ID: &str = "wanderlands:tilled_dirt";
/// The id of wheat, the produce of the wheat crop. Item ids are open in the
/// game spec; this one is proposed.
pub const WHEAT_ID: &str = "wanderlands:wheat";

/// The ids of the blocks a hoe turns into tilled dirt: dirt and the grass
/// block (`specification/BLOCKS.md`, Dirt, Grass block).
const TILLABLE_IDS: [&str; 2] = ["wanderlands:dirt", "wanderlands:grass_block"];

/// The last growth stage: a crop at it is grown. Stages run from 0 when
/// planted to 7 (`game-mechanics/CROPS.md`, Crops).
pub const GROWN_STAGE: u8 = 7;

/// How far water wets tilled dirt, in blocks (`game-mechanics/CROPS.md`,
/// Crops).
pub const WETTING_DISTANCE: i32 = 4;

/// The shortest time a crop takes from planting to grown, in ticks: 10
/// minutes at 20 ticks a second (`game-mechanics/CROPS.md`, Crops).
pub const LEAST_GROWTH_TICKS: u64 = 10 * 60 * 20;
/// The longest time: 15 minutes.
pub const MOST_GROWTH_TICKS: u64 = 15 * 60 * 20;

/// The three crops of the MVP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Crop {
    Potato,
    Carrot,
    Wheat,
}

impl Crop {
    /// Every crop.
    pub const ALL: [Crop; 3] = [Crop::Potato, Crop::Carrot, Crop::Wheat];

    /// The full id of the crop block (`game-mechanics/BLOCKS.md`, Ids).
    pub fn id(self) -> &'static str {
        match self {
            Crop::Potato => "wanderlands:potato_crop",
            Crop::Carrot => "wanderlands:carrot_crop",
            Crop::Wheat => "wanderlands:wheat_crop",
        }
    }

    /// The crop with this full block id; `None` for any other id.
    pub fn from_id(id: &str) -> Option<Crop> {
        Crop::ALL.into_iter().find(|crop| crop.id() == id)
    }

    /// The crop that the item `item` grows into when it is planted: a
    /// potato, a carrot or wheat seeds (`specification/BLOCKS.md`, Crops).
    pub fn planted_from(item: &str) -> Option<Crop> {
        Crop::ALL
            .into_iter()
            .find(|crop| crop.planted_item() == item)
    }

    /// The item that is planted to grow this crop.
    pub fn planted_item(self) -> &'static str {
        match self {
            Crop::Potato => POTATO_ID,
            Crop::Carrot => CARROT_ID,
            Crop::Wheat => WHEAT_SEEDS_ID,
        }
    }

    /// The name the player sees (English; `FEATURE-NAMES.md`).
    pub fn name(self) -> &'static str {
        match self {
            Crop::Potato => "potatoes",
            Crop::Carrot => "carrots",
            Crop::Wheat => "wheat",
        }
    }

    /// The logical name of the picture the crop shows at `stage`. The eight
    /// stages show four looks, two stages each, so the player sees it grow.
    pub fn texture(self, stage: u8) -> &'static str {
        let look = stage.min(GROWN_STAGE) / 2;
        let looks: [&'static str; 4] = match self {
            Crop::Potato => [
                "wanderlands:block/potato_crop_0",
                "wanderlands:block/potato_crop_1",
                "wanderlands:block/potato_crop_2",
                "wanderlands:block/potato_crop_3",
            ],
            Crop::Carrot => [
                "wanderlands:block/carrot_crop_0",
                "wanderlands:block/carrot_crop_1",
                "wanderlands:block/carrot_crop_2",
                "wanderlands:block/carrot_crop_3",
            ],
            Crop::Wheat => [
                "wanderlands:block/wheat_crop_0",
                "wanderlands:block/wheat_crop_1",
                "wanderlands:block/wheat_crop_2",
                "wanderlands:block/wheat_crop_3",
            ],
        };
        looks[usize::from(look)]
    }

    /// A crop stands only on tilled dirt (`specification/BLOCKS.md`, Crops).
    pub fn stands_on(self, ground: &str) -> bool {
        ground == TILLED_DIRT_ID
    }

    /// What breaking the crop at `stage` gives, by hand or with any tool.
    /// `roll` is 64 random bits that choose each count within its range;
    /// the chance of each count is open in the game spec, so each is equally
    /// likely (`game-mechanics/CROPS.md`, Crops):
    /// - a grown potato or carrot crop gives 3 to 4 potatoes or carrots;
    /// - a grown wheat crop gives 2 to 3 wheat seeds and 2 to 3 wheat;
    /// - a wheat crop that is not grown gives 1 wheat seeds;
    /// - a potato or carrot crop that is not grown gives nothing.
    pub fn drops(self, stage: u8, roll: u64) -> Vec<ItemStack> {
        let first = u32::from(roll & 1 == 1);
        let second = u32::from(roll >> 1 & 1 == 1);
        match (self, stage >= GROWN_STAGE) {
            (Crop::Potato | Crop::Carrot, true) => {
                vec![ItemStack::new(self.planted_item(), 3 + first)]
            }
            (Crop::Potato | Crop::Carrot, false) => Vec::new(),
            (Crop::Wheat, true) => vec![
                ItemStack::new(WHEAT_SEEDS_ID, 2 + first),
                ItemStack::new(WHEAT_ID, 2 + second),
            ],
            (Crop::Wheat, false) => vec![ItemStack::new(WHEAT_SEEDS_ID, 1)],
        }
    }
}

/// The growth stage in the states `states`: 0 when the states hold none, or
/// one that is not a whole number from 0 to 7, as a damaged save could
/// (`AGENTS.md` rule 28).
pub fn stage(states: &BlockStates) -> u8 {
    states
        .get(GROWTH_STAGE)
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|&stage| stage <= GROWN_STAGE)
        .unwrap_or(0)
}

/// The states of a crop at `stage`.
pub fn stage_states(stage: u8) -> BlockStates {
    let mut states = BlockStates::new();
    // A number is always a valid state value.
    let _ = states.set(GROWTH_STAGE, &stage.min(GROWN_STAGE).to_string());
    states
}

/// Whether using `tool` on the block `ground` with the right mouse button
/// turns it into tilled dirt: a hoe of any material on dirt or a grass
/// block (`specification/ITEMS.md`, Hoe).
pub fn hoe_tills(tool: Option<Tool>, ground: &str) -> bool {
    tool.is_some_and(|tool| tool.class == ToolClass::Hoe) && TILLABLE_IDS.contains(&ground)
}

/// How many ticks a crop waits at each stage before the next, for one
/// random draw: its whole growth, from planting to grown, lies between
/// [`LEAST_GROWTH_TICKS`] and [`MOST_GROWTH_TICKS`], and each of its seven
/// steps takes the same time.
pub fn ticks_per_stage(draw: u64) -> u64 {
    let total = LEAST_GROWTH_TICKS + draw % (MOST_GROWTH_TICKS - LEAST_GROWTH_TICKS + 1);
    total / u64::from(GROWN_STAGE)
}

/// Whether the tilled dirt at `soil` is wet: water lies within
/// [`WETTING_DISTANCE`] blocks of it, across in any direction, at its own
/// height or one block above (`specification/BLOCKS.md`, Tilled dirt).
/// `is_water` tells whether a place holds water.
pub fn is_wet(soil: IVec3, is_water: impl Fn(IVec3) -> bool) -> bool {
    let reach = WETTING_DISTANCE;
    (0..=1).any(|dy| {
        (-reach..=reach)
            .any(|dx| (-reach..=reach).any(|dz| is_water(soil + IVec3::new(dx, dy, dz))))
    })
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::ids::is_valid_id;
    use crate::items::tools::Material;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn count(drops: &[ItemStack], id: &str) -> u32 {
        drops.iter().filter(|s| s.id == id).map(|s| s.count).sum()
    }

    #[test]
    fn crop_ids_follow_the_spec_and_the_id_rules() {
        // game-mechanics/BLOCKS.md, Ids.
        for crop in Crop::ALL {
            assert!(is_valid_id(crop.id()), "{crop:?}");
            assert_eq!(Crop::from_id(crop.id()), Some(crop));
        }
        assert_eq!(Crop::Potato.id(), "wanderlands:potato_crop");
        assert_eq!(Crop::Carrot.id(), "wanderlands:carrot_crop");
        assert_eq!(Crop::Wheat.id(), "wanderlands:wheat_crop");
    }

    #[test]
    fn a_potato_a_carrot_and_wheat_seeds_grow_into_their_crops() {
        // specification/BLOCKS.md, Crops.
        assert_eq!(Crop::planted_from(POTATO_ID), Some(Crop::Potato));
        assert_eq!(Crop::planted_from(CARROT_ID), Some(Crop::Carrot));
        assert_eq!(Crop::planted_from(WHEAT_SEEDS_ID), Some(Crop::Wheat));
        assert_eq!(Crop::planted_from(WHEAT_ID), None, "wheat is not planted");
    }

    #[test]
    fn crops_stand_only_on_tilled_dirt() {
        for crop in Crop::ALL {
            assert!(crop.stands_on(TILLED_DIRT_ID), "{crop:?}");
            for ground in [
                "wanderlands:dirt",
                "wanderlands:grass_block",
                "wanderlands:sand",
            ] {
                assert!(!crop.stands_on(ground), "{crop:?} on {ground}");
            }
        }
    }

    #[test]
    fn a_hoe_of_any_material_tills_dirt_and_grass_blocks_only() {
        // specification/ITEMS.md, Hoe: alike in every material.
        for material in Material::ALL {
            let hoe = Some(Tool {
                class: ToolClass::Hoe,
                material,
            });
            assert!(hoe_tills(hoe, "wanderlands:dirt"), "{material:?}");
            assert!(hoe_tills(hoe, "wanderlands:grass_block"), "{material:?}");
            assert!(!hoe_tills(hoe, "wanderlands:stone"), "{material:?}");
            assert!(!hoe_tills(hoe, TILLED_DIRT_ID), "{material:?}");
        }
        let shovel = Some(Tool {
            class: ToolClass::Shovel,
            material: Material::Iron,
        });
        assert!(!hoe_tills(shovel, "wanderlands:dirt"), "only the hoe tills");
        assert!(
            !hoe_tills(None, "wanderlands:dirt"),
            "the hand does not till"
        );
    }

    #[test]
    fn a_grown_potato_or_carrot_crop_gives_3_to_4_and_an_unripe_one_nothing() {
        // game-mechanics/CROPS.md, Crops.
        for crop in [Crop::Potato, Crop::Carrot] {
            let mut seen = std::collections::BTreeSet::new();
            for roll in 0..8 {
                let drops = crop.drops(GROWN_STAGE, roll);
                let n = count(&drops, crop.planted_item());
                assert!((3..=4).contains(&n), "{crop:?} roll {roll}: {n}");
                assert_eq!(drops.len(), 1, "{crop:?} gives only its produce");
                seen.insert(n);
            }
            assert_eq!(seen.len(), 2, "{crop:?} gives 3 and 4");
            for stage in 0..GROWN_STAGE {
                assert!(crop.drops(stage, 0).is_empty(), "{crop:?} at {stage}");
            }
        }
    }

    #[test]
    fn a_grown_wheat_crop_gives_seeds_and_wheat_and_an_unripe_one_one_seeds() {
        // game-mechanics/CROPS.md, Crops.
        let mut seen = std::collections::BTreeSet::new();
        for roll in 0..8 {
            let drops = Crop::Wheat.drops(GROWN_STAGE, roll);
            let seeds = count(&drops, WHEAT_SEEDS_ID);
            let wheat = count(&drops, WHEAT_ID);
            assert!((2..=3).contains(&seeds), "roll {roll}: {seeds} seeds");
            assert!((2..=3).contains(&wheat), "roll {roll}: {wheat} wheat");
            seen.insert((seeds, wheat));
        }
        assert_eq!(seen.len(), 4, "every pair of counts can come");
        for stage in 0..GROWN_STAGE {
            let drops = Crop::Wheat.drops(stage, 0);
            assert_eq!(
                drops,
                vec![ItemStack::new(WHEAT_SEEDS_ID, 1)],
                "stage {stage}"
            );
        }
    }

    #[test]
    fn the_growth_stage_reads_back_and_a_damaged_one_counts_as_planted() {
        for stage in 0..=GROWN_STAGE {
            assert_eq!(super::stage(&stage_states(stage)), stage);
        }
        assert_eq!(super::stage(&BlockStates::new()), 0);
        for bad in ["8", "-1", "seven", "255"] {
            let mut states = BlockStates::new();
            let _ = states.set(GROWTH_STAGE, bad);
            assert_eq!(super::stage(&states), 0, "{bad}");
        }
    }

    #[test]
    fn each_crop_shows_four_looks_and_differs_from_the_others() {
        // specification/BLOCKS.md, Crops: the player sees the stages;
        // game-mechanics/CROPS.md: four looks.
        let mut all = std::collections::BTreeSet::new();
        for crop in Crop::ALL {
            let looks: std::collections::BTreeSet<_> =
                (0..=GROWN_STAGE).map(|stage| crop.texture(stage)).collect();
            assert_eq!(looks.len(), 4, "{crop:?}");
            assert_ne!(crop.texture(0), crop.texture(GROWN_STAGE), "{crop:?}");
            all.extend(looks);
        }
        assert_eq!(all.len(), 12, "no two crops share a look");
    }

    #[test]
    fn the_whole_growth_takes_10_to_15_minutes() {
        // game-mechanics/CROPS.md, Crops: 10 to 15 minutes, 20 ticks a second.
        for draw in [0, 1, 6000, 6001, u64::MAX, 123_456_789] {
            let total = ticks_per_stage(draw) * u64::from(GROWN_STAGE);
            assert!(total >= 10 * 60 * 20 - 7, "draw {draw}: {total}");
            assert!(total <= 15 * 60 * 20, "draw {draw}: {total}");
        }
        assert_ne!(ticks_per_stage(0), ticks_per_stage(6000), "draws differ");
    }

    #[test]
    fn water_within_four_blocks_wets_tilled_dirt_and_farther_water_does_not() {
        // game-mechanics/CROPS.md, Crops: up to 4 blocks away.
        let soil = IVec3::new(10, 64, 10);
        for at in [
            IVec3::new(4, 0, 0),
            IVec3::new(-4, 0, 3),
            IVec3::new(2, 1, -4),
        ] {
            assert!(is_wet(soil, |pos| pos == soil + at), "water at {at}");
        }
        for at in [
            IVec3::new(5, 0, 0),
            IVec3::new(0, 0, -5),
            IVec3::new(0, -1, 1),
        ] {
            assert!(!is_wet(soil, |pos| pos == soil + at), "water at {at}");
        }
        assert!(!is_wet(soil, |_| false), "no water, dry");
    }
}

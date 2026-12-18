//! The picture an item shows in a slot (`specification/ITEMS.md`, What an
//! item is; issues #235 and #645). An item that is not a block, and a
//! block item whose block looks unlike a flat icon (stairs, the fence, the
//! fence gate, the bed, the torch, the glass pane), shows a texture of its own, named
//! `namespace:item/name`; the furnace shows its front. Every other block item
//! shows the side texture of its block in the item's state. An item with
//! neither shows its name instead.

use crate::blocks::breaking::item_face_texture;
use crate::blocks::def::Face;
use crate::blocks::kinds::crops::WHEAT_ID;
use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
use crate::blocks::kinds::furnace::FURNACE_ID;
use crate::blocks::kinds::plants::WHEAT_SEEDS_ID;
use crate::blocks::kinds::sapling::SAPLING_ID;
use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::blocks::tree_type::TreeType;
use crate::crafting::recipes::{
    BED_ID, BONE_ID, BONEMEAL_ID, CHARCOAL_ID, COAL_ID, COPPER_INGOT_ID, DIAMOND_ID,
    FISHING_ROD_ID, GLASS_PANE_ID, GOLD_INGOT_ID, IRON_INGOT_ID, STICK_ID, STONE_STAIRS_ID,
    TORCH_ID, WOODEN_STAIRS_ID, WOOL_ID,
};
use crate::food;
use crate::items::buckets::Bucket;
use crate::items::materials;
use crate::items::tools::Tool;

/// The logical name of the stick's texture.
pub const STICK_TEXTURE: &str = "wanderlands:item/stick";

/// The texture the furnace's item shows: the front of the furnace.
const FURNACE_ICON: &str = "wanderlands:block/furnace_front";

/// The item kinds, other than the tools, that show a texture of their own,
/// named after the kind: `wanderlands:iron_ingot` shows
/// `wanderlands:item/iron_ingot`. Every tool, every food and every material of
/// [`materials`] shows one too.
const OWN_PICTURES: &[&str] = &[
    STICK_ID,
    WOOL_ID,
    WOODEN_STAIRS_ID,
    STONE_STAIRS_ID,
    BED_ID,
    IRON_INGOT_ID,
    COPPER_INGOT_ID,
    GOLD_INGOT_ID,
    "wanderlands:raw_iron",
    "wanderlands:raw_copper",
    "wanderlands:raw_gold",
    DIAMOND_ID,
    COAL_ID,
    CHARCOAL_ID,
    TORCH_ID,
    BONE_ID,
    BONEMEAL_ID,
    FENCE_ID,
    FENCE_GATE_ID,
    GLASS_PANE_ID,
    WHEAT_ID,
    WHEAT_SEEDS_ID,
];

/// The logical name of the texture an item of the kind `id` in the states
/// `states` shows in a slot, if it has one.
pub fn icon_texture(id: &str, states: &BlockStates) -> Option<String> {
    item_texture(id)
        .or_else(|| sapling_texture(id, states))
        .or_else(|| item_face_texture(id, states, Face::Side))
}

/// The picture of a sapling item: one of its own for each tree type, named
/// `namespace:item/<tree>_sapling` (issue #717). `None` for any other item
/// and for a sapling without a known tree type.
fn sapling_texture(id: &str, states: &BlockStates) -> Option<String> {
    if id != SAPLING_ID {
        return None;
    }
    let tree = states.get(TREE_TYPE).and_then(TreeType::from_state_value)?;
    Some(format!("wanderlands:item/{}_sapling", tree.state_value()))
}

/// The texture of an item that shows a picture of its own, if it does.
fn item_texture(id: &str) -> Option<String> {
    if id == FURNACE_ID {
        return Some(FURNACE_ICON.to_owned());
    }
    let own = OWN_PICTURES.contains(&id)
        || Tool::from_id(id).is_some()
        || food::kind(id).is_some()
        || materials::MATERIALS.contains(&id)
        || Bucket::from_id(id).is_some()
        || id == FISHING_ROD_ID
        || id == food::DOUGH_ID;
    own.then(|| id.replacen(':', ":item/", 1))
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use std::collections::BTreeSet;

    use super::*;
    use crate::assets::built_in::BuiltIn;
    use crate::blocks::breaking;
    use crate::blocks::def::BLOCKS;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::fence::FENCES;
    use crate::blocks::kinds::glass;
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::stone::STONE_BLOCKS;
    use crate::blocks::kinds::wood::WoodKind;
    use crate::blocks::kinds::workbench::WORKBENCH_ID;
    use crate::blocks::state::tree_states;
    use crate::crafting::recipes;
    use crate::items::tools::{Material, Tool, ToolClass};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Every tool, and the hand.
    fn every_tool() -> Vec<Option<Tool>> {
        let classes = [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
            ToolClass::Scissors,
        ];
        let materials = [
            Material::Wood,
            Material::Stone,
            Material::Copper,
            Material::Iron,
            Material::Gold,
            Material::Diamond,
        ];
        let tools = classes
            .into_iter()
            .flat_map(|class| materials.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    /// The item kinds the game knows so far, until the item list exists
    /// (issue #263): what each recipe makes and takes, and what each block
    /// kind gives when broken, by hand or with any tool.
    fn known_item_kinds() -> BTreeSet<&'static str> {
        let mut kinds: BTreeSet<&'static str> = recipes::output_ids().collect();
        kinds.extend(recipes::input_ids());
        kinds.extend(food::kinds().map(|food| food.id));
        kinds.extend(materials::MATERIALS);
        kinds.extend(food::COOKING.iter().flat_map(|(from, to)| [*from, *to]));
        let blocks = BLOCKS
            .iter()
            .map(|block| block.id)
            .chain(STONE_BLOCKS.iter().map(|block| block.id))
            .chain(FENCES.iter().map(|fence| fence.id))
            .chain(WoodKind::ALL.map(WoodKind::id))
            .chain([FURNACE_ID, BED.id, WORKBENCH_ID, leaves::ID, glass::ID]);
        for block in blocks {
            for tool in every_tool() {
                if let Some((item, _)) = breaking::drop(block, tool) {
                    kinds.insert(item);
                }
            }
        }
        kinds
    }

    /// The states an item of the kind `id` is held in: the wood kinds carry
    /// a tree type.
    fn held_states(id: &str) -> BlockStates {
        if WoodKind::from_id(id).is_some() {
            tree_states("oak")
        } else {
            BlockStates::new()
        }
    }

    /// Whether an item of the kind `id` shows a picture the game has.
    fn has_picture(id: &str) -> bool {
        icon_texture(id, &held_states(id)).is_some_and(|name| BuiltIn::find(&name).is_some())
    }

    #[test]
    fn every_known_item_kind_has_a_picture() {
        // Issues #235 and #645: every item shows its own icon.
        let missing: Vec<&str> = known_item_kinds()
            .into_iter()
            .filter(|id| !has_picture(id))
            .collect();
        assert!(missing.is_empty(), "no picture: {missing:?}");
    }

    #[test]
    fn every_tool_and_sword_has_a_picture_of_its_own() {
        // Issue #645: the pickaxe, the shovel, the axe, the hoe and the sword
        // in every material, and the scissors; no two look the same.
        let mut seen = BTreeSet::new();
        for tool in every_tool().into_iter().flatten() {
            let Some(id) = tool.id() else { continue };
            assert!(has_picture(id), "{id} has no picture");
            let texture = icon_texture(id, &BlockStates::new());
            assert!(seen.insert(texture.clone()), "{id} shares {texture:?}");
        }
        assert_eq!(seen.len(), 31, "thirty tools and swords and the scissors");
    }

    #[test]
    fn the_workbench_and_the_stick_have_pictures() {
        // Issue #595.
        assert!(has_picture(WORKBENCH_ID));
        assert!(has_picture(STICK_ID));
        assert!(known_item_kinds().contains(WORKBENCH_ID));
        assert!(known_item_kinds().contains(STICK_ID));
    }

    #[test]
    fn every_food_has_a_picture_of_its_own() {
        // Issue #710 (specification/ITEMS.md, What an item is: every item has
        // an icon): no two foods look the same.
        let mut seen = BTreeSet::new();
        for food in food::kinds() {
            assert!(has_picture(food.id), "{} has no picture", food.id);
            let texture = icon_texture(food.id, &BlockStates::new());
            assert!(
                seen.insert(texture.clone()),
                "{} shares {texture:?}",
                food.id
            );
        }
    }

    #[test]
    fn dough_and_bread_are_known_item_kinds() {
        // Issue #711: the furnace bakes dough into bread.
        let kinds = known_item_kinds();
        assert!(kinds.contains(food::DOUGH_ID), "dough missing: {kinds:?}");
        assert!(kinds.contains(food::BREAD_ID));
    }

    #[test]
    fn wheat_and_wheat_seeds_have_pictures_of_their_own() {
        // Issue #712 (specification/ITEMS.md, Wheat, Wheat seeds).
        assert!(has_picture(WHEAT_ID));
        assert!(has_picture(WHEAT_SEEDS_ID));
        assert_ne!(
            icon_texture(WHEAT_ID, &BlockStates::new()),
            icon_texture(WHEAT_SEEDS_ID, &BlockStates::new())
        );
    }

    #[test]
    fn string_the_snowball_and_the_arrow_have_pictures_of_their_own() {
        // Issue #713: each has its own icon.
        let mut seen = BTreeSet::new();
        for id in [
            materials::STRING_ID,
            materials::SNOWBALL_ID,
            materials::ARROW_ID,
        ] {
            assert!(has_picture(id), "{id} has no picture");
            assert!(seen.insert(icon_texture(id, &BlockStates::new())), "{id}");
        }
    }

    #[test]
    fn every_bucket_and_the_fishing_rod_have_pictures_of_their_own() {
        // Issue #714: each item has its own icon.
        let ids = crate::items::buckets::Bucket::ALL
            .map(|bucket| bucket.id())
            .into_iter()
            .chain([recipes::FISHING_ROD_ID]);
        let mut seen = BTreeSet::new();
        for id in ids {
            assert!(has_picture(id), "{id} has no picture");
            assert!(seen.insert(icon_texture(id, &BlockStates::new())), "{id}");
        }
    }

    #[test]
    fn snow_and_the_snow_block_have_pictures_that_differ() {
        // Issue #715: each has its own icon.
        use crate::blocks::kinds::snow::{SNOW_BLOCK_ID, SNOW_ID};
        assert!(has_picture(SNOW_ID));
        assert!(has_picture(SNOW_BLOCK_ID));
        assert_ne!(
            icon_texture(SNOW_ID, &BlockStates::new()),
            icon_texture(SNOW_BLOCK_ID, &BlockStates::new())
        );
    }

    #[test]
    fn the_sapling_of_every_tree_type_has_a_picture_of_its_own() {
        // Issue #717; specification/ITEMS.md, What an item is: items of one
        // kind with different states look different.
        let mut seen = BTreeSet::new();
        for tree in TreeType::ALL {
            let states = tree_states(tree.state_value());
            let texture = icon_texture(SAPLING_ID, &states);
            let shown = texture
                .as_deref()
                .is_some_and(|name| BuiltIn::find(name).is_some());
            assert!(shown, "the {tree:?} sapling has no picture: {texture:?}");
            assert!(seen.insert(texture), "{tree:?} shares its picture");
        }
    }

    #[test]
    fn bones_and_bonemeal_are_known_item_kinds() {
        // Issue #605: the bonemeal recipe takes a bone and makes bonemeal
        // (game-mechanics/RECIPES.md, Bonemeal).
        let kinds = known_item_kinds();
        assert!(kinds.contains(recipes::BONE_ID), "bone missing: {kinds:?}");
        assert!(kinds.contains(recipes::BONEMEAL_ID));
    }

    #[test]
    fn the_workbench_shows_its_side_and_the_stick_its_own_texture() {
        assert_eq!(
            icon_texture(WORKBENCH_ID, &BlockStates::new()).as_deref(),
            Some("wanderlands:block/workbench_side")
        );
        assert_eq!(
            icon_texture(STICK_ID, &BlockStates::new()).as_deref(),
            Some(STICK_TEXTURE)
        );
    }

    #[test]
    fn the_glass_pane_looks_unlike_the_glass_block() {
        // specification/BLOCKS.md: the pane is a thin upright sheet, the
        // glass block a full block, so their items show different pictures.
        assert!(has_picture(GLASS_PANE_ID), "the glass pane has a picture");
        let pane = icon_texture(GLASS_PANE_ID, &BlockStates::new());
        let block = icon_texture(glass::ID, &BlockStates::new());
        assert_ne!(pane, block);
    }

    #[test]
    fn planks_show_the_picture_of_their_tree_type() {
        let oak = icon_texture(WoodKind::Planks.id(), &tree_states("oak"));
        let birch = icon_texture(WoodKind::Planks.id(), &tree_states("birch"));
        assert!(oak.is_some() && birch.is_some() && oak != birch);
    }
}

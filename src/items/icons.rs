//! The picture an item shows in a slot (`specification/ITEMS.md`, What an
//! item is; issue #235). An item kind that is a block shows the side texture
//! of that block in the item's state; an item that is not a block shows a
//! texture of its own, named `namespace:item/name`. An item with neither
//! shows its name instead.

use crate::blocks::breaking::item_face_texture;
use crate::blocks::def::Face;
use crate::blocks::state::BlockStates;
use crate::crafting::recipes::STICK_ID;

/// The logical name of the stick's texture.
pub const STICK_TEXTURE: &str = "wanderlands:item/stick";

/// The logical name of the texture an item of the kind `id` in the states
/// `states` shows in a slot, if it has one.
pub fn icon_texture(id: &str, states: &BlockStates) -> Option<String> {
    item_face_texture(id, states, Face::Side).or_else(|| item_texture(id).map(str::to_owned))
}

/// The texture of an item that is not a block, if it has one.
fn item_texture(id: &str) -> Option<&'static str> {
    match id {
        STICK_ID => Some(STICK_TEXTURE),
        _ => None,
    }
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
    use crate::blocks::kinds::furnace::FURNACE_ID;
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::stone::STONE_BLOCKS;
    use crate::blocks::kinds::wood::WoodKind;
    use crate::blocks::kinds::workbench::WORKBENCH_ID;
    use crate::blocks::state::tree_states;
    use crate::crafting::recipes;
    use crate::items::tools::{Material, Tool, ToolClass};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Item kinds that have no picture of their own yet (issue #235 and its
    /// follow-ups). A kind leaves this list in the change that draws it.
    const WAITING_FOR_A_PICTURE: &[&str] = &[
        recipes::WOOL_ID,
        recipes::WOODEN_STAIRS_ID,
        recipes::STONE_STAIRS_ID,
        recipes::BED_ID,
        recipes::IRON_INGOT_ID,
        recipes::SCISSORS_ID,
        recipes::COAL_ID,
        recipes::CHARCOAL_ID,
        recipes::TORCH_ID,
        recipes::BONE_ID,
        recipes::BONEMEAL_ID,
        crate::blocks::kinds::fence::FENCE_ID,
        crate::blocks::kinds::fence::FENCE_GATE_ID,
        // The furnace block has its faces, but its item does not show them
        // yet.
        crate::blocks::kinds::furnace::FURNACE_ID,
        "wanderlands:raw_copper",
        "wanderlands:raw_iron",
        "wanderlands:raw_gold",
        "wanderlands:diamond",
        recipes::COPPER_INGOT_ID,
        recipes::GOLD_INGOT_ID,
        // The tools and swords the workbench makes.
        "wanderlands:wood_pickaxe",
        "wanderlands:wood_axe",
        "wanderlands:wood_shovel",
        "wanderlands:wood_sword",
        "wanderlands:stone_pickaxe",
        "wanderlands:stone_axe",
        "wanderlands:stone_shovel",
        "wanderlands:stone_sword",
        "wanderlands:copper_pickaxe",
        "wanderlands:copper_axe",
        "wanderlands:copper_shovel",
        "wanderlands:copper_sword",
        "wanderlands:iron_pickaxe",
        "wanderlands:iron_axe",
        "wanderlands:iron_shovel",
        "wanderlands:iron_sword",
        "wanderlands:gold_pickaxe",
        "wanderlands:gold_axe",
        "wanderlands:gold_shovel",
        "wanderlands:gold_sword",
        "wanderlands:diamond_pickaxe",
        "wanderlands:diamond_axe",
        "wanderlands:diamond_shovel",
        "wanderlands:diamond_sword",
    ];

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
        let blocks = BLOCKS
            .iter()
            .map(|block| block.id)
            .chain(STONE_BLOCKS.iter().map(|block| block.id))
            .chain(FENCES.iter().map(|fence| fence.id))
            .chain(WoodKind::ALL.map(WoodKind::id))
            .chain([FURNACE_ID, BED.id, WORKBENCH_ID, leaves::ID]);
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
        // Issue #235: every item shows its own icon.
        let missing: Vec<&str> = known_item_kinds()
            .into_iter()
            .filter(|id| !WAITING_FOR_A_PICTURE.contains(id) && !has_picture(id))
            .collect();
        assert!(missing.is_empty(), "no picture: {missing:?}");
    }

    #[test]
    fn the_kinds_waiting_for_a_picture_still_have_none() {
        // So the list shrinks as pictures are drawn and never hides one.
        for id in WAITING_FOR_A_PICTURE {
            assert!(!has_picture(id), "{id} has a picture: take it off the list");
        }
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
    fn planks_show_the_picture_of_their_tree_type() {
        let oak = icon_texture(WoodKind::Planks.id(), &tree_states("oak"));
        let birch = icon_texture(WoodKind::Planks.id(), &tree_states("birch"));
        assert!(oak.is_some() && birch.is_some() && oak != birch);
    }
}

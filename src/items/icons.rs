//! The picture an item shows in a slot (`specification/ITEMS.md`, What an
//! item is; `specification/INTERFACE.md`, Icons). Every item of the base
//! game shows an icon of its own, named `namespace:item/name`; an item with
//! a tree type has one for each, named `namespace:item/<tree>_name`. A block
//! of a mod, which brings no icon, shows the side texture of its block. An
//! item with neither shows its name instead.

use crate::blocks::breaking::item_face_texture;
use crate::blocks::def::Face;
use crate::blocks::kinds::crops::WHEAT_ID;
use crate::blocks::kinds::plants::WHEAT_SEEDS_ID;
use crate::blocks::kinds::sapling::SAPLING_ITEM_ID;
use crate::blocks::state::BlockStates;
use crate::blocks::tree_type::tree_of;
use crate::crafting::recipes::{
    BED_ID, BONE_ID, BONEMEAL_ID, CHARCOAL_ID, COAL_ID, COPPER_INGOT_ID, DIAMOND_ID,
    FISHING_ROD_ID, GLASS_PANE_ID, GOLD_INGOT_ID, IRON_INGOT_ID, STICK_ID, STONE_STAIRS_ID,
    TORCH_ID, WOODEN_STAIRS_ID, WOOL_ID,
};
use crate::food;
use crate::items::buckets::Bucket;
use crate::items::materials;
use crate::items::tools::Tool;

/// The id of the furnace item.
const FURNACE_ITEM_ID: &str = "wanderlands:item:furnace";
/// The id of the fence item.
const FENCE_ITEM_ID: &str = "wanderlands:item:fence";
/// The id of the fence gate item.
const FENCE_GATE_ITEM_ID: &str = "wanderlands:item:fence_gate";

/// The item kinds, other than the tools, that show a texture of their own,
/// named after the kind: `wanderlands:item:iron_ingot` shows
/// `wanderlands:item/iron_ingot`. Every tool, every food and every material of
/// [`materials`] shows one too.
const OWN_PICTURES: &[&str] = &[
    FURNACE_ITEM_ID,
    STICK_ID,
    WOOL_ID,
    STONE_STAIRS_ID,
    BED_ID,
    IRON_INGOT_ID,
    COPPER_INGOT_ID,
    GOLD_INGOT_ID,
    "wanderlands:item:raw_iron",
    "wanderlands:item:raw_copper",
    "wanderlands:item:raw_gold",
    DIAMOND_ID,
    COAL_ID,
    CHARCOAL_ID,
    TORCH_ID,
    BONE_ID,
    BONEMEAL_ID,
    FENCE_ITEM_ID,
    FENCE_GATE_ITEM_ID,
    crate::blocks::kinds::door::ITEM_ID,
    GLASS_PANE_ID,
    WHEAT_ID,
    WHEAT_SEEDS_ID,
];

/// The items made from a block with a tree type: each shows a picture of its
/// tree type.
const TREE_ITEMS: &[&str] = &[
    "wanderlands:item:log",
    "wanderlands:item:leaves",
    SAPLING_ITEM_ID,
    "wanderlands:item:planks",
    WOODEN_STAIRS_ID,
];

/// The logical name of the texture an item of the kind `id` in the states
/// `states` shows in a slot, if it has one.
pub fn icon_texture(id: &str, states: &BlockStates) -> Option<String> {
    item_texture(id).or_else(|| block_icon(id, states))
}

/// The picture of an item that is a block. An item given no tree type is
/// oak (`specification/BLOCKS.md`, Trees: Oak); one of a tree type the game
/// does not know has no picture.
fn block_icon(id: &str, states: &BlockStates) -> Option<String> {
    let face = item_face_texture(id, states, Face::Side)?;
    let name = crate::ids::parse_id(id)?;
    if name.namespace != crate::ids::BASE_NAMESPACE {
        return Some(face);
    }
    if TREE_ITEMS.contains(&id) {
        let tree = tree_of(states)?.state_value();
        return Some(format!(
            "{}:item/{tree}_{}",
            name.namespace, name.descriptor
        ));
    }
    Some(format!("{}:item/{}", name.namespace, name.descriptor))
}

/// The texture of an item that shows a picture of its own, if it does.
fn item_texture(id: &str) -> Option<String> {
    let own = OWN_PICTURES.contains(&id)
        || Tool::from_id(id).is_some()
        || food::kind(id).is_some()
        || materials::MATERIALS.contains(&id)
        || Bucket::from_id(id).is_some()
        || id == FISHING_ROD_ID
        || id == food::DOUGH_ID;
    let id = crate::ids::parse_id(id)?;
    own.then(|| format!("{}:item/{}", id.namespace, id.descriptor))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::assets::built_in::BuiltIn;
    use crate::blocks::breaking;
    use crate::blocks::def::blocks;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::fence::FENCES;
    use crate::blocks::kinds::glass;
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::stone::stone_blocks;
    use crate::blocks::kinds::wood::WoodKind;
    use crate::blocks::kinds::workbench::WORKBENCH_ID;
    use crate::blocks::state::tree_states;
    use crate::crafting::recipes;
    use crate::items::tools::{Material, Tool, ToolClass};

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

    /// The item kinds the player can come by: what each recipe makes and
    /// takes, and what each block kind gives when broken, by hand or with any
    /// tool.
    fn known_item_kinds() -> BTreeSet<&'static str> {
        let mut kinds: BTreeSet<&'static str> = recipes::output_ids().collect();
        kinds.extend(recipes::input_ids());
        kinds.extend(food::kinds().map(|food| food.id));
        kinds.extend(materials::MATERIALS);
        kinds.extend(
            crate::scripting::content::active()
                .furnace_recipes()
                .iter()
                .flat_map(|recipe| recipe.input.iter().copied().chain([recipe.output])),
        );
        let blocks = blocks()
            .iter()
            .map(|block| block.id)
            .chain(stone_blocks().iter().map(|block| block.id))
            .chain(FENCES.iter().map(|fence| fence.id))
            .chain(WoodKind::ALL.map(WoodKind::id))
            .chain([
                crate::blocks::kinds::furnace::FURNACE_ID,
                crate::blocks::kinds::chest::CHEST_ID,
                BED.id,
                crate::blocks::kinds::door::ID,
                WORKBENCH_ID,
                leaves::ID,
                glass::ID,
            ]);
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
        let block = crate::ids::block_of_item(id).unwrap_or_default();
        if WoodKind::from_id(&block).is_some() {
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
    fn every_item_of_the_item_list_has_a_picture() {
        // specification/INTERFACE.md, Inventory screen: a slot of the item list
        // shows the item's picture only.
        let items = crate::items::list::every_item(crate::scripting::content::core());
        let bare: Vec<_> = items
            .iter()
            .filter(|item| {
                let picture = icon_texture(&item.id, &item.states);
                picture.is_none_or(|name| BuiltIn::find(&name).is_none())
            })
            .collect();
        assert!(bare.is_empty(), "no picture: {bare:?}");
    }

    #[test]
    fn planks_show_the_picture_of_their_tree_type() {
        let oak = icon_texture(WoodKind::Planks.item_id(), &tree_states("oak"));
        let birch = icon_texture(WoodKind::Planks.item_id(), &tree_states("birch"));
        assert!(oak.is_some() && birch.is_some() && oak != birch);
    }

    #[test]
    fn the_four_tree_types_of_an_item_show_four_pictures() {
        // specification/BLOCKS.md, Trees: each looks like its tree, so the
        // player can tell the woods apart in the inventory.
        for &id in TREE_ITEMS {
            let pictures: BTreeSet<_> = ["oak", "birch", "beech", "pine"]
                .into_iter()
                .filter_map(|tree| icon_texture(id, &tree_states(tree)))
                .filter_map(|name| BuiltIn::find(&name))
                .collect();
            assert_eq!(pictures.len(), 4, "{id}");
        }
    }
}

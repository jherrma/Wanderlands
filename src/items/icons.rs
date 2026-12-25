//! The picture an item shows in a slot (`specification/ITEMS.md`, What an
//! item is; `specification/INTERFACE.md`, Icons): the one its definition names
//! (`data/scripts/core/items.lua`), one for each tree type for an item that has
//! one. An item whose definition names none, as that of a mod may, shows the
//! side texture of its block, and one with neither shows its name instead.

use crate::blocks::breaking::item_face_texture;
use crate::blocks::def::Face;
use crate::blocks::state::BlockStates;
use crate::scripting::content::active;

/// The logical name of the texture an item of the kind `id` in the states
/// `states` shows in a slot, if it has one.
pub fn icon_texture(id: &str, states: &BlockStates) -> Option<String> {
    match active().item(id).and_then(|item| item.picture) {
        Some(picture) => picture.of(states).map(str::to_owned),
        None => item_face_texture(id, states, Face::Side),
    }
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
            ToolClass::Lighter,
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
        kinds.extend(active().items().iter().map(|item| item.id));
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
        for id in ["log", "leaves", "sapling", "planks", "wooden_stairs"] {
            let id = &format!("wanderlands:item:{id}");
            let pictures: BTreeSet<_> = ["oak", "birch", "beech", "pine"]
                .into_iter()
                .filter_map(|tree| icon_texture(id, &tree_states(tree)))
                .filter_map(|name| BuiltIn::find(&name))
                .collect();
            assert_eq!(pictures.len(), 4, "{id}");
        }
    }
}

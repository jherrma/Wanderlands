//! Every item of the game, as the item list beside the inventory shows them
//! (`specification/ITEMS.md`, The item list): blocks first, then the other
//! items, and a kind with a tree type once for each tree type. The items of
//! the scripts, mods included, come from the content the game runs with; the
//! items the code defines are named here. The game spec gives no order within
//! the blocks and within the other items; items of mods come last in each.

use std::collections::HashSet;

use crate::blocks::kinds::bed::BED;
use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
use crate::blocks::kinds::plants::{Flower, Plant, WHEAT_SEEDS_ID};
use crate::blocks::kinds::stairs::Stairs;
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::kinds::{crops, door, furnace, glass, leaves, sapling, snow, torch, workbench};
use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::blocks::tree_type::TreeType;
use crate::crafting::recipes::{GLASS_PANE_ID, code_tree_ids};
use crate::food;
use crate::ids::{BASE_NAMESPACE, item_of_defined_block, parse_id};
use crate::items::stack::ItemStack;
use crate::scripting::content::Content;

/// The blocks with an item that the code defines, outside the scripts, but for
/// the flowers.
const CODE_BLOCKS: [&str; 16] = [
    snow::SNOW_ID,
    snow::SNOW_BLOCK_ID,
    WoodKind::Log.id(),
    leaves::ID,
    sapling::SAPLING_ID,
    WoodKind::Planks.id(),
    Stairs::WOODEN_ID,
    Stairs::STONE_ID,
    workbench::WORKBENCH_ID,
    furnace::FURNACE_ID,
    torch::ID,
    BED.id,
    door::ID,
    FENCE_ID,
    FENCE_GATE_ID,
    glass::ID,
];

/// The materials that only recipes of the scripts name.
const RAW_METALS: [&str; 3] = [
    "wanderlands:item:raw_copper",
    "wanderlands:item:raw_iron",
    "wanderlands:item:raw_gold",
];

/// One of every item of the game with the content `content`.
///
/// A block that is never placed (bedrock, clouds) or only made in the world
/// (tilled dirt) has no item. An ore has one: the game spec leaves open whether
/// it can be placed, but names the item list as the way to get it
/// (`specification/RECIPES.md`, Open questions). Grass and high grass have
/// none: it names them nowhere as items.
pub fn every_item(content: &Content) -> Vec<ItemStack> {
    let flowers = Flower::ALL.map(|flower| Plant::Flower(flower).id());
    let table = content.blocks().iter().filter(|block| block.placeable);
    let stones = content.stones().iter();
    let blocks = table
        .map(|block| block.id)
        .chain(
            stones
                .filter(|block| block.placeable != Some(false))
                .map(|block| block.id),
        )
        .chain(CODE_BLOCKS)
        .chain(flowers)
        .map(item_of_defined_block)
        // Its block is not in the game yet.
        .chain([GLASS_PANE_ID]);
    let others = RAW_METALS
        .into_iter()
        .chain(content.items().iter().map(|item| item.id))
        .chain([crops::WHEAT_ID, WHEAT_SEEDS_ID])
        .chain(food::kinds().map(|food| food.id));

    let mut seen = HashSet::new();
    let mut in_order = |ids: Vec<&'static str>| {
        let mut ids: Vec<_> = ids.into_iter().filter(|id| seen.insert(*id)).collect();
        ids.sort_by_key(|id| parse_id(id).is_none_or(|id| id.namespace != BASE_NAMESPACE));
        ids
    };
    let mut ids = in_order(blocks.collect());
    ids.extend(in_order(others.collect()));

    let has_tree = |id: &str| {
        code_tree_ids().contains(&id)
            || content
                .items()
                .iter()
                .any(|item| item.tree_type && item.id == id)
    };
    ids.into_iter()
        .flat_map(|id| {
            let one = ItemStack::new(id, 1);
            if has_tree(id) {
                TreeType::ALL
                    .into_iter()
                    .filter_map(|tree| BlockStates::new().with(TREE_TYPE, tree.state_value()).ok())
                    .map(|states| one.clone().with_states(states))
                    .collect()
            } else {
                vec![one]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::names::item_name;
    use crate::scripting::content::core;

    fn names(content: &Content) -> Vec<String> {
        every_item(content).iter().map(item_name).collect()
    }

    #[test]
    fn the_list_holds_every_mvp_item_once_with_the_blocks_first() {
        // specification/ITEMS.md, The item list and The MVP items: the names
        // of both, each tree type its own entry; the flowers are those of
        // game-mechanics/FLOWERS.md, Ids. The compass is left out: it is not in
        // the game yet. The filled buckets have no name in the spec.
        let trees = |part: &str| ["Oak", "Birch", "Beech", "Pine"].map(|t| format!("{t} {part}"));
        let mut blocks: Vec<String> = [
            "Grass block, Dirt, Stone, Cobblestone, Sand, Gravel, Coal ore, Copper ore, Iron ore",
            "Gold ore, Diamond ore, Obsidian, Snow, Snow block, Workbench, Furnace, Torch, Bed",
            "Wooden door, Fence, Fence gate, Stone stairs, Glass block, Glass pane, Dandelion",
            "Poppy, Azure bluet, Red tulip, Orange tulip, White tulip, Pink tulip, Oxeye daisy",
            "Cornflower, Pine needles",
        ]
        .join(", ")
        .split(", ")
        .map(str::to_owned)
        .collect();
        blocks.extend(
            ["wood", "planks", "sapling", "stairs"]
                .iter()
                .flat_map(|part| trees(part)),
        );
        blocks.extend(trees("leaves").into_iter().take(3));
        let mut others: Vec<String> = [
            "Stick, Coal, Charcoal, Raw copper, Raw iron, Raw gold, Copper ingot, Iron ingot",
            "Gold ingot, Diamond, Wheat, Wheat seeds, Bone, String, Bonemeal, Wool, Snowball",
            "Dough, Arrow, Wood bucket, Iron bucket, Raw beef, Raw pork, Raw chicken, Raw mutton",
            "Cooked beef, Cooked pork, Cooked chicken, Cooked mutton, Fish, Cooked fish, Egg",
            "Boiled egg, Bread, Potato, Carrot, Baked potato, Scissors, Fishing rod",
        ]
        .join(", ")
        .split(", ")
        .map(str::to_owned)
        .collect();
        for material in ["Wood", "Stone", "Copper", "Iron", "Gold", "Diamond"] {
            for tool in ["pickaxe", "shovel", "axe", "hoe", "sword"] {
                others.push(format!("{material} {tool}"));
            }
        }
        let listed = names(core());
        let (first, rest) = listed.split_at(blocks.len().min(listed.len()));
        let sorted = |names: &[String]| {
            let mut names: Vec<_> = names.to_vec();
            names.sort();
            names
        };
        assert_eq!(sorted(first), sorted(&blocks), "the blocks");
        let filled =
            |name: &String| name.ends_with("water bucket") || name.ends_with("lava bucket");
        let named: Vec<String> = rest.iter().filter(|name| !filled(name)).cloned().collect();
        assert_eq!(sorted(&named), sorted(&others), "the other items");
        assert_eq!(rest.len() - named.len(), 3, "the filled buckets");
    }

    #[test]
    fn the_list_holds_the_items_of_mods() {
        // specification/ITEMS.md, The item list: every item of the game.
        let source = r#"
            block { id = "ruby_mod:block:ruby_block", tool = "pickaxe", hardness = 1,
                    texture = "ruby_mod:block/ruby_block" }
            item { id = "ruby_mod:item:ruby" }
        "#;
        let (content, errors) = core().extended(&[("ruby_mod".to_owned(), source.to_owned())]);
        assert!(errors.is_empty(), "{errors:?}");
        let listed = names(&content);
        let place = |name: &str| listed.iter().position(|listed| listed == name);
        assert!(place("Ruby").is_some(), "the item");
        assert!(place("Ruby block").is_some(), "the block");
        assert!(place("Ruby block") < place("Stick"), "blocks come first");
    }
}

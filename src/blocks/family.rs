//! The family a block kind belongs to, found once from its full id.
//!
//! Every question the game asks of a block kind (how long it takes to
//! break, what it gives, whether it can be placed, which texture a face
//! shows, how the body collides with it, whether it burns) is answered by a
//! match over its family, so a new family is added to the lookup here and
//! then to each match, which the compiler points out.

use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::blocks::def::{self, BlockDef};
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::bed::BED;
use crate::blocks::kinds::bedrock::BEDROCK;
use crate::blocks::kinds::chest::CHEST_ID;
use crate::blocks::kinds::cloud::CLOUD;
use crate::blocks::kinds::door;
use crate::blocks::kinds::fence::{self, FenceDef};
use crate::blocks::kinds::furnace::FURNACE_ID;
use crate::blocks::kinds::glass;
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::plants::Plant;
use crate::blocks::kinds::snow;
use crate::blocks::kinds::stairs::Stairs;
use crate::blocks::kinds::stone::{self, StoneDef};
use crate::blocks::kinds::torch;
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::kinds::workbench::WORKBENCH;
use crate::blocks::shape::is_built_of_boxes;
use crate::fire::FIRE_ID;

/// The family of a block kind, with the family's own definition where it
/// has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// A kind of the block table: dirt, the grass block, sand, gravel, and
    /// the workbench, which shares its shape.
    Table(&'static BlockDef),
    /// Stone, cobblestone, the ores and obsidian.
    Stone(&'static StoneDef),
    /// The fence and the fence gate.
    Fence(&'static FenceDef),
    Furnace,
    /// The chest, a box a little smaller than its square.
    Chest,
    Bed,
    /// The wooden door, either half.
    Door,
    Glass,
    /// Snow, one to eight layers.
    Snow,
    SnowBlock,
    /// Logs and planks; the tree type is a state.
    Wood(WoodKind),
    Leaves,
    /// Grass, high grass, the flowers, the crops and the sapling.
    Plant(Plant),
    /// The torch, set on the top or a side of a block.
    Torch,
    WoodenStairs,
    StoneStairs,
    Bedrock,
    Cloud,
    Water,
    Lava,
    Fire,
    Air,
    /// An id of none of the families above, an unknown one included.
    Other,
}

/// The family of the block kind `id`. The families hold disjoint ids, so
/// the order of the checks changes no answer; the most common kinds come
/// first because drawing asks this for every face.
pub fn family(id: &str) -> Family {
    if let Some(block) = def::block(id) {
        return Family::Table(block);
    }
    if let Some(block) = stone::stone_block(id) {
        return Family::Stone(block);
    }
    if id == WORKBENCH.id {
        return Family::Table(&WORKBENCH);
    }
    if let Some(wood) = WoodKind::from_id(id) {
        return Family::Wood(wood);
    }
    if let Some(plant) = Plant::from_id(id) {
        return Family::Plant(plant);
    }
    if let Some(block) = fence::fence(id) {
        return Family::Fence(block);
    }
    match id {
        AIR_ID => Family::Air,
        WATER_ID => Family::Water,
        LAVA_ID => Family::Lava,
        FIRE_ID => Family::Fire,
        leaves::ID => Family::Leaves,
        glass::ID => Family::Glass,
        snow::SNOW_ID => Family::Snow,
        snow::SNOW_BLOCK_ID => Family::SnowBlock,
        torch::ID => Family::Torch,
        FURNACE_ID => Family::Furnace,
        CHEST_ID => Family::Chest,
        Stairs::WOODEN_ID => Family::WoodenStairs,
        Stairs::STONE_ID => Family::StoneStairs,
        _ if id == BED.id => Family::Bed,
        door::ID => Family::Door,
        _ if id == BEDROCK.id => Family::Bedrock,
        _ if id == CLOUD.id => Family::Cloud,
        _ => Family::Other,
    }
}

/// Whether the faces behind a block of the kind `id` stay visible: behind
/// water, leaves, plants, glass, the torch, the wooden door, a thin panel, and
/// the blocks built of boxes that do not fill their square
/// (`game-mechanics/BLOCKS.md`, Blocks: plants, properties and shapes). Drawing asks this of every block, so it checks the ids
/// directly rather than through [`family`]; a test holds the two to the same
/// answer.
pub fn is_see_through(id: &str) -> bool {
    id == WATER_ID
        || id == leaves::ID
        || id == glass::ID
        || id == snow::SNOW_ID
        || id == torch::ID
        || id == door::ID
        || is_built_of_boxes(id)
        || Plant::from_id(id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::fence::FENCES;
    use crate::blocks::kinds::stone::stone_blocks;

    /// Every id of a known family, with the family it must resolve to, read
    /// from each family's own table.
    fn known() -> Vec<(&'static str, Family)> {
        let mut ids: Vec<(&'static str, Family)> = def::blocks()
            .iter()
            .map(|block| (block.id, Family::Table(block)))
            .collect();
        ids.push((WORKBENCH.id, Family::Table(&WORKBENCH)));
        ids.extend(stone_blocks().iter().map(|b| (b.id, Family::Stone(b))));
        ids.extend(FENCES.iter().map(|b| (b.id, Family::Fence(b))));
        ids.extend(WoodKind::ALL.map(|w| (w.id(), Family::Wood(w))));
        ids.extend(Plant::ALL.map(|p| (p.id(), Family::Plant(p))));
        ids.extend([
            (FURNACE_ID, Family::Furnace),
            (CHEST_ID, Family::Chest),
            (BED.id, Family::Bed),
            (door::ID, Family::Door),
            (glass::ID, Family::Glass),
            (snow::SNOW_ID, Family::Snow),
            (snow::SNOW_BLOCK_ID, Family::SnowBlock),
            (leaves::ID, Family::Leaves),
            (torch::ID, Family::Torch),
            (Stairs::WOODEN_ID, Family::WoodenStairs),
            (Stairs::STONE_ID, Family::StoneStairs),
            (BEDROCK.id, Family::Bedrock),
            (CLOUD.id, Family::Cloud),
            (WATER_ID, Family::Water),
            (LAVA_ID, Family::Lava),
            (FIRE_ID, Family::Fire),
            (AIR_ID, Family::Air),
        ]);
        ids
    }

    #[test]
    fn every_known_id_resolves_to_its_own_family() {
        for (id, expected) in known() {
            assert_eq!(family(id), expected, "{id}");
        }
    }

    #[test]
    fn no_id_belongs_to_two_families() {
        // The lookup's order is free only while the families hold disjoint ids.
        let mut ids: Vec<_> = known().into_iter().map(|(id, _)| id).collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all, "an id is listed by two families");
    }

    #[test]
    fn an_unknown_id_is_of_no_family() {
        for id in ["somepack:stone", "stone", "wanderlands:no_such_block", ""] {
            assert_eq!(family(id), Family::Other, "{id}");
        }
    }

    #[test]
    fn the_blocks_with_something_to_see_behind_them_are_the_see_through_families() {
        // game-mechanics/BLOCKS.md, Blocks: plants and properties (the torch
        // is transparent); water, leaves and glass show what is behind them,
        // the door is a thin panel on one edge of its square, and the fence,
        // the gate, stairs, the bed and the chest do not fill theirs (Blocks:
        // shapes).
        for (id, family) in known() {
            let expected = matches!(
                family,
                Family::Water
                    | Family::Leaves
                    | Family::Plant(_)
                    | Family::Glass
                    | Family::Torch
                    | Family::Door
                    | Family::Snow
                    | Family::Fence(_)
                    | Family::Bed
                    | Family::Chest
                    | Family::WoodenStairs
                    | Family::StoneStairs
            );
            assert_eq!(is_see_through(id), expected, "{id}");
        }
        assert!(!is_see_through("somepack:glass"), "an unknown id hides");
    }
}

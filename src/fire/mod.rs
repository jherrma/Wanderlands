//! Fire: the fire block and which blocks burn (`specification/FIRE.md`,
//! `game-mechanics/FIRE.md`).
//!
//! So far only what lava needs to start a fire is here: the id of fire and
//! which blocks are flammable. How fire spreads, burns blocks down and goes
//! out (issues #224 and #225) is not written yet, so a fire that lava starts
//! stays where it is.

use crate::scripting::content::active;

/// The id of fire (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const FIRE_ID: &str = "wanderlands:block:fire";

/// Whether the block `id` is flammable, as the scripts define it
/// (`specification/FIRE.md`, Which blocks burn). The tree type is a state of
/// the wooden kinds, so one id covers every tree type.
pub fn is_flammable(id: &str) -> bool {
    active().block_data(id).is_some_and(|data| data.flammable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::bedrock::BEDROCK;
    use crate::blocks::kinds::chest::CHEST_ID;
    use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
    use crate::blocks::kinds::furnace::FURNACE_ID;
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
    use crate::blocks::kinds::sapling::SAPLING_ID;
    use crate::blocks::kinds::stairs::Stairs;
    use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
    use crate::blocks::kinds::workbench::WORKBENCH_ID;

    #[test]
    fn every_wooden_block_is_flammable() {
        // specification/FIRE.md, Which blocks burn: the list of wooden blocks.
        for id in [
            "wanderlands:block:log",
            "wanderlands:block:planks",
            leaves::ID,
            SAPLING_ID,
            Stairs::WOODEN_ID,
            FENCE_ID,
            FENCE_GATE_ID,
            // specification/BLOCKS.md, Wooden door: a placed door burns like
            // a fence gate.
            crate::blocks::kinds::door::ID,
            WORKBENCH_ID,
            CHEST_ID,
            BED.id,
        ] {
            assert!(is_flammable(id), "{id} burns");
        }
    }

    #[test]
    fn blocks_that_are_not_wooden_never_burn() {
        // specification/FIRE.md, Which blocks burn: stone, cobblestone,
        // bedrock, the furnace, stone stairs and obsidian never burn; nor do
        // water, lava or fire itself.
        for id in [
            STONE_ID,
            COBBLESTONE_ID,
            BEDROCK.id,
            FURNACE_ID,
            Stairs::STONE_ID,
            OBSIDIAN_ID,
            "wanderlands:block:dirt",
            "wanderlands:block:sand",
            "wanderlands:fluid:lava",
            FIRE_ID,
        ] {
            assert!(!is_flammable(id), "{id} does not burn");
        }
    }
}

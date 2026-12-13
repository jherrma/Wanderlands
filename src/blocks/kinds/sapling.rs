//! The saplings of the four tree types (issue #129): their id, tree-type state,
//! names, properties, drop, breaking time, where they can be planted, and how
//! one grows into a tree.
//!
//! A sapling is one block kind with a tree-type state (`specification/BLOCKS.md`,
//! Trees; `game-mechanics/BLOCKS.md`, Blocks: ids and states). Every value
//! comes from the game spec: `specification/BLOCKS.md` (Sapling, A tree with no
//! room), `specification/BIOMES.md` (a planted tree does not need its home
//! biome), `game-mechanics/BLOCKS.md` (properties, drops and tools) and
//! `game-mechanics/BREAKING-TIMES.md`.
//!
//! Two inputs of growth are still open in the game spec, so they are not set
//! here: the growth time and its spread (`game-mechanics/MISC.md`, Trees:
//! leaves and saplings), and the shape of each tree type (issue #67). Until
//! the growth time is decided, [`GROWTH_TIME`] is `None` and no sapling grows
//! by time; the shape is handed to [`grow_tree`] by its caller.

#![allow(
    dead_code,
    reason = "placing, breaking, the inventory and the world tick are not written yet"
)]

use std::time::Duration;

use bevy::math::IVec3;

use crate::blocks::breaking::WATER_ID;
use crate::blocks::tree_type::TreeType;
use crate::items::tools::Tool;
use crate::modes::GameMode;

/// The id of the sapling (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const SAPLING_ID: &str = "wanderlands:sapling";

/// The blocks a sapling can be planted on (`specification/BLOCKS.md`, Sapling;
/// `game-mechanics/BLOCKS.md`, Blocks: properties).
const GROUND_IDS: [&str; 2] = ["wanderlands:grass_block", "wanderlands:dirt"];

/// The blocks that are replaceable (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, column "Replaceable"). Blocks whose cell is open (leaves,
/// flowers, crops, lava, fire) are left out, so a growing tree keeps them.
const REPLACEABLE_IDS: [&str; 4] = [
    "wanderlands:air",
    "wanderlands:grass",
    "wanderlands:high_grass",
    WATER_ID,
];

/// How long a sapling takes to grow: at least `least_ticks`, plus up to
/// `spread_ticks` more that differ from one sapling to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowthTime {
    pub least_ticks: u64,
    pub spread_ticks: u64,
}

/// The growth time of the game. Open in `game-mechanics/MISC.md` (Trees: leaves
/// and saplings), so not set: until it is, no sapling grows by time.
pub const GROWTH_TIME: Option<GrowthTime> = None;

/// One sapling block, or its item: the tree-type state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sapling {
    pub tree: TreeType,
}

impl Sapling {
    /// Every sapling, one per tree type.
    pub fn all() -> impl Iterator<Item = Sapling> {
        TreeType::ALL.into_iter().map(|tree| Sapling { tree })
    }

    /// The sapling for a stored id and tree-type state; `None` if either is unknown.
    pub fn from_stored(id: &str, tree: &str) -> Option<Sapling> {
        if id != SAPLING_ID {
            return None;
        }
        Some(Sapling {
            tree: TreeType::from_state_value(tree)?,
        })
    }

    /// The name the player sees (English; `specification/BLOCKS.md`, Trees: Names).
    pub fn name(self) -> &'static str {
        match self.tree {
            TreeType::Oak => "oak sapling",
            TreeType::Birch => "birch sapling",
            TreeType::Beech => "beech sapling",
            TreeType::Pine => "pine sapling",
        }
    }

    /// A sapling is a small passable plant (`game-mechanics/BLOCKS.md`, Blocks:
    /// properties).
    pub fn is_solid(self) -> bool {
        false
    }

    /// A sapling is not replaceable: placing a block in its place is refused,
    /// and a growing tree does not remove it.
    pub fn is_replaceable(self) -> bool {
        false
    }

    /// Whether the sapling can be planted on the block with id `ground`: only
    /// on a grass block or dirt.
    pub fn can_be_planted_on(self, ground: &str) -> bool {
        GROUND_IDS.contains(&ground)
    }

    /// What breaking it gives, by hand (`None`) or with a tool: one of itself,
    /// of its own tree type (issue #129; `game-mechanics/BLOCKS.md`, Blocks:
    /// drops and tools).
    pub fn drops(self, _tool: Option<Tool>) -> Option<(Sapling, u32)> {
        Some((self, 1))
    }

    /// A sapling breaks at once, by hand and with every tool
    /// (`game-mechanics/BREAKING-TIMES.md`, row "Grass, sapling, torch").
    pub fn break_time(self, _tool: Option<Tool>, _mode: GameMode) -> Duration {
        Duration::ZERO
    }

    /// Items of the same tree type share one inventory slot
    /// (`specification/ITEMS.md`, Inventory and stacking).
    pub fn stacks_with(self, other: Sapling) -> bool {
        self == other
    }
}

/// The ticks a sapling planted now takes to grow, for one random draw from a
/// seeded stream. Each sapling takes its own draw, so saplings planted at the
/// same moment do not all grow at the same moment.
pub fn growth_ticks(growth: GrowthTime, draw: u64) -> u64 {
    let extra = match growth.spread_ticks.checked_add(1) {
        Some(range) => draw % range,
        None => draw,
    };
    growth.least_ticks.saturating_add(extra)
}

/// Whether the block with id `id` is replaceable, so a growing tree may fill
/// its place. An unknown id is not, so nothing unknown is ever removed.
pub fn is_replaceable_id(id: &str) -> bool {
    REPLACEABLE_IDS.contains(&id)
}

/// The ground a tree grows in, as far as growing needs it. The code that holds
/// the blocks of a world implements it; `Block` is whatever that code stores
/// for one block.
pub trait TreeSite {
    type Block: Copy;

    /// The block at a place, or `None` for a place outside the world.
    fn block_at(&self, pos: IVec3) -> Option<Self::Block>;

    /// Puts `block` at a place. False if the place is outside the world, so
    /// nothing was put.
    fn put(&mut self, pos: IVec3, block: Self::Block) -> bool;
}

/// Grows the sapling at `sapling_at` into a tree. `tree` is the shape of the
/// sapling's tree type: each block and its place relative to the sapling. The
/// tree is the same wherever the sapling stands; no biome is asked.
///
/// The tree fills only places that `replaceable` allows, and the sapling's own
/// place, which the tree takes over. Every other block stays as it was, and
/// places outside the world are left out. Returns how many places were filled.
pub fn grow_tree<S: TreeSite>(
    site: &mut S,
    sapling_at: IVec3,
    tree: &[(IVec3, S::Block)],
    replaceable: impl Fn(S::Block) -> bool,
) -> usize {
    let mut filled = 0;
    for &(offset, kind) in tree {
        let pos = sapling_at + offset;
        let free = offset == IVec3::ZERO || site.block_at(pos).is_some_and(&replaceable);
        if free && site.put(pos, kind) {
            filled += 1;
        }
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, ToolClass};
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const CLASSES: [ToolClass; 6] = [
        ToolClass::Pickaxe,
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];
    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];

    /// Every breaker: the hand and every tool of every class and material.
    fn breakers() -> Vec<Option<Tool>> {
        let tools = CLASSES
            .into_iter()
            .flat_map(|class| MATERIALS.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    #[test]
    fn the_sapling_has_the_id_of_the_game_spec() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states.
        assert_eq!(SAPLING_ID, "wanderlands:sapling");
        assert!(is_valid_id(SAPLING_ID));
        assert_eq!(SAPLING_ID.split(':').next(), Some(BASE_NAMESPACE));
    }

    #[test]
    fn every_sapling_round_trips_through_its_stored_id_and_state() {
        assert_eq!(Sapling::all().count(), 4, "one sapling per tree type");
        for sapling in Sapling::all() {
            assert_eq!(
                Sapling::from_stored(SAPLING_ID, sapling.tree.state_value()),
                Some(sapling)
            );
        }
    }

    #[test]
    fn an_unknown_id_or_tree_type_is_rejected_without_a_crash() {
        for (id, tree) in [
            (SAPLING_ID, "maple"),
            (SAPLING_ID, ""),
            ("wanderlands:log", "oak"),
            ("sapling", "oak"),
            ("otherpack:sapling", "oak"),
            ("", ""),
        ] {
            assert_eq!(Sapling::from_stored(id, tree), None, "{id} with {tree}");
        }
    }

    #[test]
    fn the_player_sees_the_names_of_the_spec() {
        // specification/BLOCKS.md, Trees: Names.
        let expected = [
            (TreeType::Oak, "oak sapling"),
            (TreeType::Birch, "birch sapling"),
            (TreeType::Beech, "beech sapling"),
            (TreeType::Pine, "pine sapling"),
        ];
        for (tree, name) in expected {
            assert_eq!(Sapling { tree }.name(), name);
        }
    }

    #[test]
    fn a_growing_tree_replaces_water_by_its_fluid_id() {
        // game-mechanics/BLOCKS.md: water is replaceable (Blocks: properties)
        // and its id is `wanderlands:fluid_water` (Ids).
        assert!(is_replaceable_id("wanderlands:fluid_water"));
    }

    #[test]
    fn a_sapling_is_passable_and_not_replaceable() {
        for sapling in Sapling::all() {
            assert!(!sapling.is_solid(), "{sapling:?} is passable");
            assert!(!sapling.is_replaceable(), "{sapling:?} is not replaceable");
        }
    }

    #[test]
    fn a_sapling_breaks_at_once_with_every_breaker() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass, sapling, torch".
        for sapling in Sapling::all() {
            for tool in breakers() {
                for mode in [GameMode::Survival, GameMode::Creative] {
                    assert_eq!(sapling.break_time(tool, mode), Duration::ZERO);
                }
            }
        }
    }

    #[test]
    fn a_broken_sapling_drops_itself_of_its_own_tree_type() {
        // Issue #129: "breaks at once and drops itself".
        for sapling in Sapling::all() {
            for tool in breakers() {
                assert_eq!(sapling.drops(tool), Some((sapling, 1)), "{tool:?}");
            }
        }
    }

    #[test]
    fn saplings_of_different_tree_types_never_share_a_slot() {
        for a in Sapling::all() {
            for b in Sapling::all() {
                assert_eq!(a.stacks_with(b), a == b, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn a_sapling_is_planted_only_on_a_grass_block_or_dirt() {
        // specification/BLOCKS.md, Sapling: "Placed on grass block or dirt".
        for sapling in Sapling::all() {
            assert!(sapling.can_be_planted_on("wanderlands:grass_block"));
            assert!(sapling.can_be_planted_on("wanderlands:dirt"));
            for other in [
                AIR_ID,
                STONE_ID,
                "wanderlands:sand",
                "wanderlands:tilled_dirt",
                "wanderlands:log",
                SAPLING_ID,
                "",
                "otherpack:dirt",
            ] {
                assert!(!sapling.can_be_planted_on(other), "not on {other:?}");
            }
        }
    }

    #[test]
    fn the_open_growth_time_is_not_invented() {
        // game-mechanics/MISC.md lists the growth time as open.
        assert_eq!(GROWTH_TIME, None);
    }
}

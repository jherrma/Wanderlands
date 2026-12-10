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

use crate::world::block_world::BlockWorld;

use crate::blocks::tree_type::TreeType;
use crate::items::tools::Tool;
use crate::modes::GameMode;
use crate::world::registry::BlockKind;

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
    "wanderlands:water",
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

/// Grows the sapling at `sapling_at` into a tree. `tree` is the shape of the
/// sapling's tree type: each block and its place relative to the sapling. The
/// tree is the same wherever the sapling stands; no biome is asked.
///
/// The tree fills only places that `replaceable` allows, and the sapling's own
/// place, which the tree takes over. Every other block stays as it was, and
/// places outside the world are left out. Returns how many places were filled.
pub fn grow_tree(
    world: &mut BlockWorld,
    sapling_at: IVec3,
    tree: &[(IVec3, BlockKind)],
    replaceable: impl Fn(BlockKind) -> bool,
) -> usize {
    let mut filled = 0;
    for &(offset, kind) in tree {
        let pos = sapling_at + offset;
        let free = offset == IVec3::ZERO || world.get(pos).is_ok_and(&replaceable);
        if free && world.set(pos, kind).is_ok() {
            filled += 1;
        }
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, ToolClass};
    use crate::world::block_world::HIGHEST_LEVEL;
    use crate::world::registry::{AIR, AIR_ID, BlockRegistry, STONE_ID};
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use crate::worldgen::WorldSeed;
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

    /// A growth time for the tests only: the game's own is open.
    const TEST_GROWTH: GrowthTime = GrowthTime {
        least_ticks: 100,
        spread_ticks: 50,
    };

    /// Every breaker: the hand and every tool of every class and material.
    fn breakers() -> Vec<Option<Tool>> {
        let tools = CLASSES
            .into_iter()
            .flat_map(|class| MATERIALS.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    /// A world for growth tests and the kinds it uses.
    struct Grove {
        registry: BlockRegistry,
        world: BlockWorld,
        log: BlockKind,
        leaves: BlockKind,
        sapling: BlockKind,
        stone: BlockKind,
        grass: BlockKind,
    }

    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn grove() -> Grove {
        let mut registry = BlockRegistry::bootstrap();
        let mut add = |id: &str| registry.register(id).expect("a new, valid id");
        let log = add("wanderlands:log");
        let leaves = add(crate::blocks::kinds::leaves::ID);
        let sapling = add(SAPLING_ID);
        let grass = add("wanderlands:grass");
        let stone = registry.kind(STONE_ID).expect("stone is bootstrapped");
        Grove {
            registry,
            world: BlockWorld::new(),
            log,
            leaves,
            sapling,
            stone,
            grass,
        }
    }

    impl Grove {
        fn replaceable(&self) -> impl Fn(BlockKind) -> bool + '_ {
            |kind| self.registry.id(kind).is_some_and(is_replaceable_id)
        }

        /// A test shape, the same for every tree type: a trunk of three logs
        /// and one leaves block on top and on each side of the trunk's top.
        fn shape(&self) -> Vec<(IVec3, BlockKind)> {
            let mut shape: Vec<_> = (0..3).map(|y| (IVec3::new(0, y, 0), self.log)).collect();
            for offset in [
                IVec3::new(0, 3, 0),
                IVec3::new(1, 2, 0),
                IVec3::new(-1, 2, 0),
                IVec3::new(0, 2, 1),
                IVec3::new(0, 2, -1),
            ] {
                shape.push((offset, self.leaves));
            }
            shape
        }

        fn grow(&mut self, at: IVec3) -> usize {
            let shape = self.shape();
            let registry = self.registry.clone();
            let replaceable = |kind| registry.id(kind).is_some_and(is_replaceable_id);
            grow_tree(&mut self.world, at, &shape, replaceable)
        }

        fn at(&self, pos: IVec3) -> BlockKind {
            self.world.get(pos).unwrap_or(AIR)
        }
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

    #[test]
    fn growth_takes_at_least_the_least_time_and_at_most_the_spread_more() {
        let mut stream = WorldSeed::chosen(7).stream("sapling_growth");
        for _ in 0..1000 {
            let ticks = growth_ticks(TEST_GROWTH, stream.next_u64());
            let range =
                TEST_GROWTH.least_ticks..=TEST_GROWTH.least_ticks + TEST_GROWTH.spread_ticks;
            assert!(range.contains(&ticks), "{ticks} is outside {range:?}");
        }
        assert_eq!(
            growth_ticks(TEST_GROWTH, u64::MAX),
            growth_ticks(TEST_GROWTH, u64::MAX),
            "the same draw gives the same time"
        );
        let widest = GrowthTime {
            least_ticks: u64::MAX,
            spread_ticks: u64::MAX,
        };
        assert_eq!(growth_ticks(widest, u64::MAX), u64::MAX, "no overflow");
    }

    #[test]
    fn saplings_planted_together_do_not_all_grow_at_the_same_moment() {
        // specification/BLOCKS.md, Sapling: the growth time has some randomness.
        let mut stream = WorldSeed::chosen(42).stream("sapling_growth");
        let times: std::collections::HashSet<_> = (0..16)
            .map(|_| growth_ticks(TEST_GROWTH, stream.next_u64()))
            .collect();
        assert!(times.len() > 1, "16 saplings all grew after {times:?}");
    }

    #[test]
    fn a_sapling_with_room_grows_into_the_whole_tree() {
        let mut grove = grove();
        let at = IVec3::new(3, 65, -2);
        let _ = grove.world.set(at, grove.sapling);
        let shape = grove.shape();
        assert_eq!(grove.grow(at), shape.len(), "every place was free");
        for (offset, kind) in shape {
            assert_eq!(grove.at(at + offset), kind, "at offset {offset}");
        }
        assert_eq!(grove.at(at), grove.log, "the sapling became the trunk");
    }

    #[test]
    fn a_tree_fills_only_replaceable_places_and_removes_no_other_block() {
        // specification/BLOCKS.md, A tree with no room.
        let mut grove = grove();
        let at = IVec3::new(0, 65, 0);
        let _ = grove.world.set(at, grove.sapling);
        let blocked = IVec3::new(0, 2, 0);
        let other_sapling = IVec3::new(1, 2, 0);
        let grass = IVec3::new(-1, 2, 0);
        let _ = grove.world.set(at + blocked, grove.stone);
        let _ = grove.world.set(at + other_sapling, grove.sapling);
        let _ = grove.world.set(at + grass, grove.grass);
        let before = grove.world.clone();

        let filled = grove.grow(at);

        assert_eq!(filled, grove.shape().len() - 2, "two places were taken");
        assert_eq!(grove.at(at + blocked), grove.stone, "stone stays");
        assert_eq!(
            grove.at(at + other_sapling),
            grove.sapling,
            "another sapling stays"
        );
        assert_eq!(grove.at(at + grass), grove.leaves, "grass is replaceable");
        for (offset, _) in grove.shape() {
            let pos = at + offset;
            let was = before.get(pos).unwrap_or(AIR);
            let replaceable = grove.replaceable();
            if offset != IVec3::ZERO && !replaceable(was) {
                assert_eq!(grove.at(pos), was, "{pos} was not replaceable");
            }
        }
    }

    #[test]
    fn a_tree_at_the_top_of_the_world_grows_without_a_crash() {
        let mut grove = grove();
        let at = IVec3::new(0, HIGHEST_LEVEL - 1, 0);
        let _ = grove.world.set(at, grove.sapling);
        let filled = grove.grow(at);
        assert!(
            filled < grove.shape().len(),
            "places above the top are left out"
        );
        assert_eq!(grove.at(at), grove.log);
    }

    #[test]
    fn a_sapling_grows_the_same_tree_wherever_it_is_planted() {
        // specification/BIOMES.md: a planted tree does not need its home
        // biome. Growth asks for no biome, so the same tree grows at places
        // far apart.
        let mut grove = grove();
        let shape = grove.shape();
        for at in [IVec3::new(0, 65, 0), IVec3::new(-5000, 80, 9000)] {
            let _ = grove.world.set(at, grove.sapling);
            assert_eq!(grove.grow(at), shape.len(), "at {at}");
            for &(offset, kind) in &shape {
                assert_eq!(grove.at(at + offset), kind, "at {at} offset {offset}");
            }
        }
    }
}

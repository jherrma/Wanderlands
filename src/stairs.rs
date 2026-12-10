//! Wooden stairs and stone stairs (issue #137): their ids, tree-type and
//! facing states, the facing a placed stair takes, drops, breaking times and
//! stacking.
//!
//! Wooden stairs are one block kind with a tree-type state and a facing state;
//! stone stairs are one block kind with a facing state. Their items keep the
//! tree type but not the facing (`specification/BLOCKS.md`, Stairs;
//! `specification/ITEMS.md`; `game-mechanics/BLOCKS.md`, Blocks: ids and
//! states). The block registry (issue #14) is not on `main` yet, so these kinds
//! are a small table here, beside `blocks`, `stone` and `wood`, whose tool,
//! id and tree types they share. The step shape, walking up stairs and
//! creatures climbing them are separate issues. The recipes are in `recipes`.
//!
//! Left open by the game spec, and so not here: whether light passes through
//! stairs (`game-mechanics/BLOCKS.md`, Blocks: properties) and the look of
//! stone stairs.

#![allow(
    dead_code,
    reason = "placing, breaking, drops and the inventory are not written yet"
)]

use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use crate::blocks::{GameMode, Material, Tool, ToolClass};
use crate::wood::{TreeType, WoodBlock, WoodKind};

/// One game tick lasts 0.05 s; breaking times are whole ticks
/// (`game-mechanics/BREAKING-TIMES.md`).
const TICK: Duration = Duration::from_millis(50);

/// Wooden stairs by hand, in ticks: 3 s, as planks
/// (`game-mechanics/BREAKING-TIMES.md`, row "Log, planks, wooden stairs").
const WOODEN_HAND_TICKS: u32 = 60;

/// Wooden stairs with an axe, in ticks, per material in the column order of
/// the Breaking times table: wood 1.5, stone 0.75, copper 0.6, iron 0.5,
/// gold 0.25, diamond 0.4 s.
const WOODEN_AXE_TICKS: [u32; 6] = [30, 15, 12, 10, 5, 8];

/// Stone stairs by hand, or with a tool that is not a pickaxe, in ticks:
/// 7.5 s, with no drop (`game-mechanics/BREAKING-TIMES.md`, row "Stone
/// stairs"; hardness 1.5).
const STONE_HAND_TICKS: u32 = 150;

/// Stone stairs with a pickaxe, in ticks, per material: wood 1.15, stone 0.6,
/// copper 0.45, iron 0.4, gold 0.2, diamond 0.3 s.
const STONE_PICKAXE_TICKS: [u32; 6] = [23, 12, 9, 8, 4, 6];

/// How long one wooden stairs item burns in the furnace, in ticks: 15 s
/// (`game-mechanics/FURNACE.md`, Fuel).
const WOODEN_BURN_TICKS: u32 = 300;

/// The direction a placed stair faces: one of the four horizontal directions.
/// North is -Z, east is +X, south is +Z and west is -X.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

impl Facing {
    pub const ALL: [Facing; 4] = [Facing::North, Facing::East, Facing::South, Facing::West];

    /// The value of the facing state, as saves and messages store it.
    pub fn state_value(self) -> &'static str {
        match self {
            Facing::North => "north",
            Facing::East => "east",
            Facing::South => "south",
            Facing::West => "west",
        }
    }

    /// The facing for a stored state value; `None` for an unknown value.
    pub fn from_state_value(value: &str) -> Option<Facing> {
        Facing::ALL
            .into_iter()
            .find(|facing| facing.state_value() == value)
    }

    /// The facing of a stair placed by a player whose view turns by `yaw`
    /// (`player::Body::yaw`: 0 looks along -Z, a positive turn is to the
    /// left). A placed stair faces the player who placed it
    /// (`specification/BLOCKS.md`, Stairs), so it faces against the player's
    /// view, along the nearest of the four directions. A yaw that is not a
    /// number gives south, never a crash (rule 28).
    pub fn toward_player(yaw: f32) -> Facing {
        // Quarter turns to the left from looking north: 0 north, 1 west,
        // 2 south, 3 east. Only rounding and IEEE 754 arithmetic, so every
        // target gives the same facing for the same yaw.
        let quarters = (yaw / FRAC_PI_2).round().rem_euclid(4.0);
        let looking = if quarters == 1.0 {
            Facing::West
        } else if quarters == 2.0 {
            Facing::South
        } else if quarters == 3.0 {
            Facing::East
        } else {
            // 0, 4 (a yaw just under a full turn rounds up to it) or not a
            // number: looking north, so the stair faces south.
            Facing::North
        };
        looking.opposite()
    }

    /// The direction on the other side.
    pub fn opposite(self) -> Facing {
        match self {
            Facing::North => Facing::South,
            Facing::East => Facing::West,
            Facing::South => Facing::North,
            Facing::West => Facing::East,
        }
    }
}

/// A stairs item, or a stair block without its facing: wooden stairs of one
/// tree type, or stone stairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stairs {
    Wooden(TreeType),
    Stone,
}

impl Stairs {
    pub const WOODEN_ID: &'static str = "wanderlands:wooden_stairs";
    pub const STONE_ID: &'static str = "wanderlands:stone_stairs";

    /// Every stairs item: four wooden stairs and stone stairs.
    pub fn all() -> impl Iterator<Item = Stairs> {
        TreeType::ALL
            .into_iter()
            .map(Stairs::Wooden)
            .chain([Stairs::Stone])
    }

    /// The full id, `namespace:name` (`game-mechanics/BLOCKS.md`, Blocks: ids
    /// and states). The tree type is a state, not part of the id.
    pub fn id(self) -> &'static str {
        match self {
            Stairs::Wooden(_) => Stairs::WOODEN_ID,
            Stairs::Stone => Stairs::STONE_ID,
        }
    }

    /// The stairs for a stored id and tree-type state; `None` if the id is
    /// unknown, if wooden stairs have no known tree type, or if stone stairs
    /// have one.
    pub fn from_stored(id: &str, tree: Option<&str>) -> Option<Stairs> {
        match (id, tree) {
            (Stairs::WOODEN_ID, Some(tree)) => TreeType::from_state_value(tree).map(Stairs::Wooden),
            (Stairs::STONE_ID, None) => Some(Stairs::Stone),
            _ => None,
        }
    }

    /// The name the player sees (English; `specification/BLOCKS.md`, Stairs):
    /// wooden stairs are named for their tree.
    pub fn name(self) -> &'static str {
        match self {
            Stairs::Wooden(TreeType::Oak) => "oak stairs",
            Stairs::Wooden(TreeType::Birch) => "birch stairs",
            Stairs::Wooden(TreeType::Beech) => "beech stairs",
            Stairs::Wooden(TreeType::Pine) => "pine stairs",
            Stairs::Stone => "stone stairs",
        }
    }

    /// Stairs are solid (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn is_solid(self) -> bool {
        true
    }

    /// Stairs can be placed (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn is_placeable(self) -> bool {
        true
    }

    /// Stairs give no light (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn light(self) -> u8 {
        0
    }

    /// The stair block placed by a player whose view turns by `yaw`: it faces
    /// the player (`specification/BLOCKS.md`, Stairs).
    pub fn placed(self, yaw: f32) -> StairBlock {
        StairBlock {
            stairs: self,
            facing: Facing::toward_player(yaw),
        }
    }

    /// Whether two items share one inventory slot: the same kind and the same
    /// state (`specification/ITEMS.md`, Inventory and stacking), so the wooden
    /// stairs of different tree types do not.
    pub fn stacks_with(self, other: Stairs) -> bool {
        self == other
    }

    /// How long breaking it takes, by hand (`None`) or with a tool. Wooden
    /// stairs take the times of planks, faster with the axe; stone stairs are
    /// faster with the pickaxe. A tool of another class works like the hand
    /// (`game-mechanics/BREAKING-TIMES.md`). In creative mode every block
    /// breaks at once.
    pub fn break_time(self, tool: Option<Tool>, mode: GameMode) -> Duration {
        if mode == GameMode::Creative {
            return Duration::ZERO;
        }
        let ticks = match (self, tool) {
            (
                Stairs::Wooden(_),
                Some(Tool {
                    class: ToolClass::Axe,
                    material,
                }),
            ) => WOODEN_AXE_TICKS[column(material)],
            (Stairs::Wooden(_), _) => WOODEN_HAND_TICKS,
            (
                Stairs::Stone,
                Some(Tool {
                    class: ToolClass::Pickaxe,
                    material,
                }),
            ) => STONE_PICKAXE_TICKS[column(material)],
            (Stairs::Stone, _) => STONE_HAND_TICKS,
        };
        TICK * ticks
    }

    /// How long one item burns as fuel in the furnace: wooden stairs 15 s;
    /// stone stairs are not fuel (`specification/RECIPES.md`, The furnace;
    /// `game-mechanics/FURNACE.md`, Fuel).
    pub fn burn_time(self) -> Option<Duration> {
        match self {
            Stairs::Wooden(_) => Some(TICK * WOODEN_BURN_TICKS),
            Stairs::Stone => None,
        }
    }

    /// The logical name of the face texture, for the asset lookup
    /// (`src/assets.rs`). Wooden stairs look like the planks of their tree
    /// type. `None` for stone stairs: the game spec does not say how they
    /// look.
    pub fn texture(self) -> Option<&'static str> {
        match self {
            Stairs::Wooden(tree) => Some(
                WoodBlock {
                    kind: WoodKind::Planks,
                    tree,
                }
                .texture(),
            ),
            Stairs::Stone => None,
        }
    }
}

/// A placed stair block: its kind and tree type, and its facing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StairBlock {
    pub stairs: Stairs,
    pub facing: Facing,
}

impl StairBlock {
    /// Every stair block: five stairs in four facings.
    pub fn all() -> impl Iterator<Item = StairBlock> {
        Stairs::all().flat_map(|stairs| Facing::ALL.map(|facing| StairBlock { stairs, facing }))
    }

    /// The block for a stored id, tree-type state and facing state; `None` if
    /// any of them is unknown or does not fit the id.
    pub fn from_stored(id: &str, tree: Option<&str>, facing: &str) -> Option<StairBlock> {
        Some(StairBlock {
            stairs: Stairs::from_stored(id, tree)?,
            facing: Facing::from_state_value(facing)?,
        })
    }

    /// What breaking it gives: one stairs item of its kind and tree type, or
    /// nothing. Wooden stairs drop themselves to the hand and every tool;
    /// stone stairs only to a pickaxe of any material
    /// (`specification/BLOCKS.md`, Stairs and Breaking rules). The facing is a
    /// state of the block only.
    pub fn drops(self, tool: Option<Tool>) -> Option<(Stairs, u32)> {
        let gives = match self.stairs {
            Stairs::Wooden(_) => true,
            Stairs::Stone => matches!(
                tool,
                Some(Tool {
                    class: ToolClass::Pickaxe,
                    ..
                })
            ),
        };
        gives.then_some((self.stairs, 1))
    }
}

/// The column of a material in the Breaking times table.
const fn column(material: Material) -> usize {
    match material {
        Material::Wood => 0,
        Material::Stone => 1,
        Material::Copper => 2,
        Material::Iron => 3,
        Material::Gold => 4,
        Material::Diamond => 5,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::f32::consts::PI;

    use super::*;
    use crate::assets::{AssetSource, BuiltIn};
    use crate::blocks::{BASE_NAMESPACE, is_valid_id};
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const CLASSES: [ToolClass; 6] = [
        ToolClass::Pickaxe,
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    /// Every breaker: the hand and every tool of every class and material.
    fn breakers() -> Vec<Option<Tool>> {
        let tools = CLASSES
            .into_iter()
            .flat_map(|class| MATERIALS.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    #[test]
    fn the_stairs_have_the_ids_of_the_game_spec() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states.
        assert_eq!(
            Stairs::Wooden(TreeType::Oak).id(),
            "wanderlands:wooden_stairs"
        );
        assert_eq!(Stairs::Stone.id(), "wanderlands:stone_stairs");
        for stairs in Stairs::all() {
            assert!(is_valid_id(stairs.id()), "{stairs:?} follows the id rules");
            assert_eq!(stairs.id().split(':').next(), Some(BASE_NAMESPACE));
        }
    }

    #[test]
    fn tree_type_and_facing_are_states_so_all_stairs_share_two_ids() {
        let ids: HashSet<_> = StairBlock::all().map(|b| b.stairs.id()).collect();
        assert_eq!(StairBlock::all().count(), 20, "five stairs in four facings");
        assert_eq!(ids.len(), 2, "one id for wooden and one for stone stairs");
    }

    #[test]
    fn every_stair_block_round_trips_through_its_stored_id_and_states() {
        for block in StairBlock::all() {
            let tree = match block.stairs {
                Stairs::Wooden(tree) => Some(tree.state_value()),
                Stairs::Stone => None,
            };
            assert_eq!(
                StairBlock::from_stored(block.stairs.id(), tree, block.facing.state_value()),
                Some(block)
            );
        }
    }

    #[test]
    fn unknown_or_mismatched_stored_states_are_rejected_without_a_crash() {
        for (id, tree, facing) in [
            ("wanderlands:wooden_stairs", Some("maple"), "north"),
            ("wanderlands:wooden_stairs", None, "north"),
            ("wanderlands:wooden_stairs", Some("oak"), "up"),
            ("wanderlands:wooden_stairs", Some("oak"), ""),
            ("wanderlands:stone_stairs", Some("oak"), "north"),
            ("wanderlands:stone_stairs", None, "NORTH"),
            ("wanderlands:planks", Some("oak"), "north"),
            ("otherpack:wooden_stairs", Some("oak"), "north"),
            ("", None, ""),
        ] {
            assert_eq!(
                StairBlock::from_stored(id, tree, facing),
                None,
                "{id} with {tree:?} facing {facing}"
            );
        }
    }

    #[test]
    fn a_placed_stair_faces_the_player_from_each_of_the_four_directions() {
        // specification/BLOCKS.md, Stairs: a placed stair faces the player who
        // placed it. A player looks along -Z at yaw 0 and turns left as the yaw
        // grows (player::Body), so a player standing on the +Z (south) side of
        // the block looks north at it.
        let cases = [
            (0.0, Facing::South),
            (FRAC_PI_2, Facing::East),
            (PI, Facing::North),
            (-FRAC_PI_2, Facing::West),
            (3.0 * FRAC_PI_2, Facing::West),
            (-PI, Facing::North),
        ];
        for (yaw, facing) in cases {
            assert_eq!(Stairs::Stone.placed(yaw).facing, facing, "yaw {yaw}");
        }
    }

    #[test]
    fn a_slightly_turned_view_still_gives_the_nearest_direction() {
        for (yaw, facing) in [
            (0.7, Facing::South),
            (0.9, Facing::East),
            (-0.7, Facing::South),
        ] {
            assert_eq!(Facing::toward_player(yaw), facing, "yaw {yaw}");
        }
    }

    #[test]
    fn a_yaw_that_is_not_a_number_still_gives_a_facing() {
        for yaw in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(Facing::ALL.contains(&Facing::toward_player(yaw)));
        }
    }

    #[test]
    fn a_placed_stair_keeps_its_kind_and_tree_type() {
        for stairs in Stairs::all() {
            assert_eq!(stairs.placed(0.0).stairs, stairs);
        }
    }

    fn is_pickaxe(tool: Option<Tool>) -> bool {
        matches!(tool, Some(t) if t.class == ToolClass::Pickaxe)
    }

    #[test]
    fn every_breaker_gets_wooden_stairs_back_without_the_facing() {
        // specification/BLOCKS.md, Stairs: the hand and every tool break wooden
        // stairs, and they drop themselves.
        for block in StairBlock::all().filter(|b| b.stairs != Stairs::Stone) {
            for tool in breakers() {
                assert_eq!(
                    block.drops(tool),
                    Some((block.stairs, 1)),
                    "{block:?} with {tool:?}"
                );
            }
        }
    }

    #[test]
    fn stone_stairs_drop_themselves_only_to_a_pickaxe() {
        // specification/BLOCKS.md, Stairs and Breaking rules: the hand or
        // another tool breaks them and they give nothing.
        for facing in Facing::ALL {
            let block = StairBlock {
                stairs: Stairs::Stone,
                facing,
            };
            for tool in breakers() {
                let expected = is_pickaxe(tool).then_some((Stairs::Stone, 1));
                assert_eq!(block.drops(tool), expected, "{tool:?}");
            }
        }
    }

    #[test]
    fn wooden_stairs_take_three_seconds_by_hand() {
        // game-mechanics/BREAKING-TIMES.md, row "Log, planks, wooden stairs".
        for tree in TreeType::ALL {
            assert_eq!(
                Stairs::Wooden(tree).break_time(None, GameMode::Survival),
                Duration::from_secs(3)
            );
        }
    }

    #[test]
    fn wooden_stairs_take_the_axe_times_of_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Log, planks, wooden stairs".
        let expected = [1500, 750, 600, 500, 250, 400];
        for tree in TreeType::ALL {
            for (material, millis) in MATERIALS.into_iter().zip(expected) {
                let axe = Tool {
                    class: ToolClass::Axe,
                    material,
                };
                assert_eq!(
                    Stairs::Wooden(tree).break_time(Some(axe), GameMode::Survival),
                    Duration::from_millis(millis),
                    "{tree:?} stairs with a {material:?} axe"
                );
            }
        }
    }

    #[test]
    fn wooden_stairs_break_in_the_same_time_as_planks() {
        // game-mechanics/BREAKING-TIMES.md: wooden stairs break in the same time
        // as planks.
        for tree in TreeType::ALL {
            let planks = WoodBlock {
                kind: WoodKind::Planks,
                tree,
            };
            for tool in breakers() {
                assert_eq!(
                    Stairs::Wooden(tree).break_time(tool, GameMode::Survival),
                    planks.break_time(tool, GameMode::Survival),
                    "{tree:?} with {tool:?}"
                );
            }
        }
    }

    #[test]
    fn stone_stairs_take_7_5_seconds_without_a_pickaxe() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone stairs", Hand column.
        for tool in breakers().into_iter().filter(|&t| !is_pickaxe(t)) {
            assert_eq!(
                Stairs::Stone.break_time(tool, GameMode::Survival),
                Duration::from_millis(7_500),
                "{tool:?}"
            );
        }
    }

    #[test]
    fn stone_stairs_take_the_pickaxe_times_of_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone stairs".
        let expected = [1150, 600, 450, 400, 200, 300];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            let pickaxe = Tool {
                class: ToolClass::Pickaxe,
                material,
            };
            assert_eq!(
                Stairs::Stone.break_time(Some(pickaxe), GameMode::Survival),
                Duration::from_millis(millis),
                "{material:?} pickaxe"
            );
        }
    }

    #[test]
    fn copper_is_faster_than_stone_on_both_stairs() {
        // specification/ITEMS.md, Tool tiers: copper tools are faster than
        // stone tools on every block of their class.
        for (stairs, class) in [
            (Stairs::Wooden(TreeType::Oak), ToolClass::Axe),
            (Stairs::Stone, ToolClass::Pickaxe),
        ] {
            let time =
                |material| stairs.break_time(Some(Tool { class, material }), GameMode::Survival);
            assert!(time(Material::Copper) < time(Material::Stone), "{stairs:?}");
        }
    }

    #[test]
    fn wooden_stairs_burn_for_15_seconds_and_stone_stairs_do_not_burn() {
        // game-mechanics/FURNACE.md, Fuel; specification/RECIPES.md, Fuel.
        for tree in TreeType::ALL {
            assert_eq!(
                Stairs::Wooden(tree).burn_time(),
                Some(Duration::from_secs(15))
            );
        }
        assert_eq!(Stairs::Stone.burn_time(), None);
    }

    #[test]
    fn creative_mode_breaks_every_stair_at_once() {
        for stairs in Stairs::all() {
            for tool in breakers() {
                assert_eq!(stairs.break_time(tool, GameMode::Creative), Duration::ZERO);
            }
        }
    }

    #[test]
    fn stairs_of_different_tree_types_or_kinds_never_share_a_slot() {
        // specification/BLOCKS.md, Stairs: each tree type's stairs do not stack
        // together; specification/ITEMS.md: same kind and state share one slot.
        for a in Stairs::all() {
            for b in Stairs::all() {
                assert_eq!(a.stacks_with(b), a == b, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn wooden_stairs_look_like_their_planks_and_differ_by_tree_type() {
        // specification/BLOCKS.md, Stairs: each tree type's stairs look
        // different; issue #137: they look like its planks.
        let mut seen = HashSet::new();
        for tree in TreeType::ALL {
            let texture = Stairs::Wooden(tree).texture();
            let planks = WoodBlock {
                kind: WoodKind::Planks,
                tree,
            }
            .texture();
            assert_eq!(
                texture,
                Some(planks),
                "{tree:?} stairs look like its planks"
            );
            assert!(seen.insert(planks), "{tree:?} stairs share a look");
            assert!(
                BuiltIn.bytes(planks).is_some(),
                "{planks} is a built-in asset"
            );
        }
    }

    #[test]
    fn stairs_are_solid_placeable_and_dark() {
        // game-mechanics/BLOCKS.md, Blocks: properties.
        for stairs in Stairs::all() {
            assert!(stairs.is_solid(), "{stairs:?} is solid");
            assert!(stairs.is_placeable(), "{stairs:?} is placeable");
            assert_eq!(stairs.light(), 0, "{stairs:?} gives no light");
        }
    }

    #[test]
    fn the_player_sees_the_names_of_the_spec() {
        // specification/BLOCKS.md, Stairs; FEATURE-NAMES.md.
        let expected = [
            (Stairs::Wooden(TreeType::Oak), "oak stairs"),
            (Stairs::Wooden(TreeType::Birch), "birch stairs"),
            (Stairs::Wooden(TreeType::Beech), "beech stairs"),
            (Stairs::Wooden(TreeType::Pine), "pine stairs"),
            (Stairs::Stone, "stone stairs"),
        ];
        for (stairs, name) in expected {
            assert_eq!(stairs.name(), name);
        }
    }
}

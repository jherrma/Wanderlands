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
//! id and tree types they share. Walking up stairs is in `player::movement`;
//! creatures climbing them are a separate issue. The recipes are in `recipes`.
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

use bevy::math::{IVec3, Vec3};

use crate::items::tools::{Tool, ToolClass};

use crate::blocks::kinds::wood::{WoodBlock, WoodKind};
use crate::blocks::state::{BlockStates, FACING};
use crate::blocks::times::{self, WOODEN_BLOCK_BURN_TICKS};
use crate::blocks::tree_type::TreeType;
use crate::modes::GameMode;
use crate::tick::TICK;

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

    /// The facing in the states `states`. A facing that is missing or not
    /// known, as in a damaged save, is north (rule 28: never a crash).
    pub fn from_states(states: &BlockStates) -> Facing {
        states
            .get(FACING)
            .and_then(Facing::from_state_value)
            .unwrap_or(Facing::North)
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

    /// The direction in the world it points to, one block long.
    pub fn normal(self) -> IVec3 {
        match self {
            Facing::North => IVec3::NEG_Z,
            Facing::East => IVec3::X,
            Facing::South => IVec3::Z,
            Facing::West => IVec3::NEG_X,
        }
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

/// The two boxes a stair facing `facing` is built of, each from its lowest
/// corner to its highest, from the lowest corner of its square: a base half a
/// block high over the whole square, and on it a step half a block high over
/// the half of the square further from the player who placed it, whom the
/// stair faces (`game-mechanics/BLOCKS.md`, Blocks: shapes).
pub fn boxes(facing: Facing) -> [(Vec3, Vec3); 2] {
    let away = facing.opposite().normal();
    let (mut low, mut high) = (Vec3::new(0.0, 0.5, 0.0), Vec3::ONE);
    for axis in [0, 2] {
        match away[axis] {
            1 => low[axis] = 0.5,
            -1 => high[axis] = 0.5,
            _ => {}
        }
    }
    [(Vec3::ZERO, Vec3::new(1.0, 0.5, 1.0)), (low, high)]
}

/// A stairs item, or a stair block without its facing: wooden stairs of one
/// tree type, or stone stairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stairs {
    Wooden(TreeType),
    Stone,
}

impl Stairs {
    pub const WOODEN_ID: &'static str = "wanderlands:block:wooden_stairs";
    pub const STONE_ID: &'static str = "wanderlands:block:stone_stairs";

    /// Every stairs item: four wooden stairs and stone stairs.
    pub fn all() -> impl Iterator<Item = Stairs> {
        TreeType::ALL
            .into_iter()
            .map(Stairs::Wooden)
            .chain([Stairs::Stone])
    }

    /// The full id, `namespace:kind:descriptor` (`game-mechanics/BLOCKS.md`, Blocks: ids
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
        match (self, tool) {
            (
                Stairs::Wooden(_),
                Some(Tool {
                    class: ToolClass::Axe,
                    material,
                }),
            ) => times::HARDNESS_2_0.tool_time(material, true),
            (Stairs::Wooden(_), _) => times::HARDNESS_2_0.hand_time(true),
            // Stone stairs need a pickaxe to give their drop, so only a
            // pickaxe collects them.
            (
                Stairs::Stone,
                Some(Tool {
                    class: ToolClass::Pickaxe,
                    material,
                }),
            ) => times::HARDNESS_1_5.tool_time(material, true),
            (Stairs::Stone, _) => times::HARDNESS_1_5.hand_time(false),
        }
    }

    /// How long one item burns as fuel in the furnace: wooden stairs 15 s;
    /// stone stairs are not fuel (`specification/RECIPES.md`, The furnace;
    /// `game-mechanics/FURNACE.md`, Fuel).
    pub fn burn_time(self) -> Option<Duration> {
        match self {
            Stairs::Wooden(_) => Some(TICK * WOODEN_BLOCK_BURN_TICKS),
            Stairs::Stone => None,
        }
    }

    /// The logical name of the face texture, for the asset lookup
    /// (`src/assets.rs`). Wooden stairs look like the planks of their tree
    /// type, and stone stairs like the cobblestone they are made of (issue
    /// #147: stone stairs match the stone family).
    pub fn texture(self) -> Option<&'static str> {
        match self {
            Stairs::Wooden(tree) => Some(
                WoodBlock {
                    kind: WoodKind::Planks,
                    tree,
                }
                .texture(),
            ),
            Stairs::Stone => Some(STONE_STAIRS_TEXTURE),
        }
    }
}

/// The logical name of the texture of stone stairs: the cobblestone face.
pub const STONE_STAIRS_TEXTURE: &str = "wanderlands:block/cobblestone";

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

#[cfg(test)]
mod tests {

    use std::f32::consts::PI;

    use super::*;
    use crate::items::tools::Material;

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
            ("wanderlands:block:wooden_stairs", Some("maple"), "north"),
            ("wanderlands:block:wooden_stairs", None, "north"),
            ("wanderlands:block:wooden_stairs", Some("oak"), "up"),
            ("wanderlands:block:wooden_stairs", Some("oak"), ""),
            ("wanderlands:block:stone_stairs", Some("oak"), "north"),
            ("wanderlands:block:stone_stairs", None, "NORTH"),
            ("wanderlands:block:planks", Some("oak"), "north"),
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

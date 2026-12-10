//! The bed (issue #135): a block that takes two squares in a straight line in
//! front of the player, is placed only where both squares are free, blocks the
//! full block height over both squares, breaks by hand and drops itself.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Shape and
//! collision, Crafted blocks: Bed), `game-mechanics/BLOCKS.md` (Ids,
//! properties, drops and tools, shapes) and `game-mechanics/BREAKING-TIMES.md`.
//! Setting the spawn point (#50) and sleeping (#48) are separate issues.
//!
//! Still open in the game spec, and so not decided here:
//! - whether the second square must also stand on a solid block, and whether
//!   breaking one square removes the whole bed (#93);
//! - how its direction and its two squares are stored as states
//!   (`game-mechanics/BLOCKS.md`, Blocks: ids and states).

#![allow(
    dead_code,
    reason = "placing, breaking and the inventory are not written yet"
)]

use std::time::Duration;

use bevy::math::{IVec3, ops};

use crate::items::tools::Tool;

use crate::modes::GameMode;

/// The bed block kind and its properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BedDef {
    /// The full id, `namespace:name` (`AGENTS.md`, Block and item ids).
    pub id: &'static str,
    /// The full id of the item it drops, one of it, whatever breaks it. The
    /// item ids are open in the game spec; the bed item is its own issue.
    pub drop: &'static str,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// The player and creatures cannot pass through it.
    pub solid: bool,
    /// Using it does something (spawn point and sleep, separate issues).
    pub usable: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// How many squares it takes along the direction it lies in.
    pub length: i32,
    /// The height of its model, in blocks.
    pub model_height: f32,
    /// The height its collision fills, in blocks.
    pub collision_height: f32,
}

/// The bed (`game-mechanics/BLOCKS.md`, row Bed of each table, and Blocks:
/// shapes).
pub const BED: BedDef = BedDef {
    id: "wanderlands:bed",
    drop: "wanderlands:bed",
    placeable: true,
    solid: true,
    usable: true,
    light: 0,
    length: 2,
    model_height: 0.5,
    collision_height: 1.0,
};

/// The four directions a bed can lie in, along the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Towards -Z.
    North,
    /// Towards +Z.
    South,
    /// Towards +X.
    East,
    /// Towards -X.
    West,
}

impl Direction {
    /// One step along this direction.
    pub fn step(self) -> IVec3 {
        match self {
            Direction::North => IVec3::NEG_Z,
            Direction::South => IVec3::Z,
            Direction::East => IVec3::X,
            Direction::West => IVec3::NEG_X,
        }
    }

    /// The grid direction nearest to the way a player with view turn `yaw`
    /// faces. The yaw follows the player's body: 0 looks along -Z and a
    /// positive turn is to the left, so forward is (-sin, 0, -cos).
    pub fn facing(yaw: f32) -> Direction {
        let (sin, cos) = ops::sin_cos(yaw);
        let (x, z) = (-sin, -cos);
        if x.abs() > z.abs() {
            if x > 0.0 {
                Direction::East
            } else {
                Direction::West
            }
        } else if z > 0.0 {
            Direction::South
        } else {
            Direction::North
        }
    }
}

/// The two squares a bed takes: the square the player points at, then the
/// next square farther away in the direction the player faces.
pub fn footprint(pointed: IVec3, facing: Direction) -> [IVec3; 2] {
    [pointed, pointed + facing.step()]
}

/// Why a bed cannot be placed. The item stays in the player's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceRefused {
    /// This square is not free.
    NotFree(IVec3),
    /// The block under the square the player points at is not solid.
    NoGround(IVec3),
}

/// Checks where a bed would go and returns its two squares, or why it cannot
/// be placed. `free` says whether a square can take a block, `solid` whether a
/// block is solid. The bed stands on a solid block under the square the player
/// points at.
pub fn place(
    pointed: IVec3,
    facing: Direction,
    free: impl Fn(IVec3) -> bool,
    solid: impl Fn(IVec3) -> bool,
) -> Result<[IVec3; 2], PlaceRefused> {
    let squares = footprint(pointed, facing);
    if let Some(&square) = squares.iter().find(|&&square| !free(square)) {
        return Err(PlaceRefused::NotFree(square));
    }
    let below = pointed + IVec3::NEG_Y;
    if !solid(below) {
        return Err(PlaceRefused::NoGround(below));
    }
    Ok(squares)
}

/// What breaking a bed gives: one bed, by hand and with every tool.
pub fn drops(tool: Option<Tool>) -> (&'static str, u32) {
    let _ = tool;
    (BED.drop, 1)
}

/// Breaking time in ticks, by hand and with every tool: 0.3 s
/// (`game-mechanics/BREAKING-TIMES.md`, row "Bed"; hardness 0.2). No tool
/// class is faster on a bed.
const BED_BREAK_TICKS: u32 = 6;

/// How long a bed takes to break: 0.3 s by hand and with every tool. In
/// creative mode it breaks at once (`specification/GAME-MODES.md`).
pub fn break_time(_tool: Option<Tool>, mode: GameMode) -> Duration {
    match mode {
        GameMode::Creative => Duration::ZERO,
        GameMode::Survival => Duration::from_millis(50) * BED_BREAK_TICKS,
    }
}

/// How long a bed burns as fuel: it is not a fuel, the furnace does not burn
/// it (`specification/BLOCKS.md`, Bed; `game-mechanics/FURNACE.md`).
pub fn burn_time() -> Option<Duration> {
    None
}

#[cfg(test)]
#[expect(
    clippy::assertions_on_constants,
    reason = "the bed is one constant; these tests hold its values to the game spec"
)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use std::f32::consts::{FRAC_PI_2, PI};

    use bevy::math::Vec3;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, ToolClass};
    use crate::player::movement::{Body, MoveInput, tick};

    const GROUND: i32 = 64;

    fn ground(pos: IVec3) -> bool {
        pos.y < GROUND
    }

    #[test]
    fn the_bed_has_a_valid_id_under_the_base_namespace() {
        assert!(is_valid_id(BED.id));
        assert_eq!(BED.id.split(':').next(), Some(BASE_NAMESPACE));
    }

    #[test]
    fn the_bed_is_placeable_solid_usable_and_dark() {
        assert!(BED.placeable);
        assert!(BED.solid);
        assert!(BED.usable);
        assert_eq!(BED.light, 0);
    }

    #[test]
    fn the_bed_looks_half_a_block_high_but_collides_over_the_full_block() {
        // game-mechanics/BLOCKS.md, Blocks: shapes.
        assert_eq!(BED.model_height, 0.5);
        assert_eq!(BED.collision_height, 1.0, "a block is 1 high");
        assert!(BED.model_height < BED.collision_height);
    }

    #[test]
    fn the_bed_takes_two_squares() {
        assert_eq!(BED.length, 2);
        let pointed = IVec3::new(4, GROUND, 7);
        for facing in [
            Direction::North,
            Direction::South,
            Direction::East,
            Direction::West,
        ] {
            let [first, second] = footprint(pointed, facing);
            assert_eq!(first, pointed, "the first square is the one pointed at");
            assert_eq!(
                second - first,
                facing.step(),
                "the second square is the next one farther away, facing {facing:?}"
            );
        }
    }

    #[test]
    fn the_bed_lies_in_the_direction_the_player_faces() {
        // A yaw of 0 looks along -Z, and a positive turn is to the left.
        assert_eq!(Direction::facing(0.0), Direction::North);
        assert_eq!(Direction::facing(FRAC_PI_2), Direction::West);
        assert_eq!(Direction::facing(PI), Direction::South);
        assert_eq!(Direction::facing(-FRAC_PI_2), Direction::East);
        assert_eq!(
            Direction::facing(0.3),
            Direction::North,
            "a slight turn keeps the nearest grid direction"
        );
        let pointed = IVec3::new(0, GROUND, -2);
        let [_, second] = footprint(pointed, Direction::facing(0.0));
        assert_eq!(
            second,
            IVec3::new(0, GROUND, -3),
            "the second square lies farther from a player at the origin"
        );
    }

    #[test]
    fn a_bed_is_placed_where_both_squares_are_free_on_ground() {
        let pointed = IVec3::new(0, GROUND, -2);
        let free = |pos: IVec3| !ground(pos);
        assert_eq!(
            place(pointed, Direction::North, free, ground),
            Ok([pointed, IVec3::new(0, GROUND, -3)])
        );
    }

    #[test]
    fn placing_is_refused_when_either_square_is_not_free() {
        let pointed = IVec3::new(0, GROUND, -2);
        let [first, second] = footprint(pointed, Direction::North);
        for taken in [first, second] {
            let free = |pos: IVec3| !ground(pos) && pos != taken;
            assert_eq!(
                place(pointed, Direction::North, free, ground),
                Err(PlaceRefused::NotFree(taken)),
                "{taken} is taken"
            );
        }
    }

    #[test]
    fn placing_is_refused_without_a_solid_block_below() {
        let pointed = IVec3::new(0, GROUND + 3, -2);
        let free = |pos: IVec3| !ground(pos);
        assert_eq!(
            place(pointed, Direction::North, free, ground),
            Err(PlaceRefused::NoGround(pointed + IVec3::NEG_Y))
        );
    }

    #[test]
    fn a_bed_breaks_by_hand_and_with_every_tool_and_drops_one_bed() {
        assert_eq!(drops(None), ("wanderlands:bed", 1));
        for class in [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
            ToolClass::Scissors,
        ] {
            let tool = Some(Tool {
                class,
                material: Material::Wood,
            });
            assert_eq!(drops(tool), ("wanderlands:bed", 1), "{class:?}");
        }
    }

    #[test]
    fn a_bed_takes_0_3_seconds_by_hand_and_with_every_tool() {
        // game-mechanics/BREAKING-TIMES.md, row "Bed".
        assert_eq!(
            break_time(None, GameMode::Survival),
            Duration::from_millis(300)
        );
        for class in [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
            ToolClass::Scissors,
        ] {
            for material in [Material::Wood, Material::Copper, Material::Diamond] {
                let tool = Some(Tool { class, material });
                assert_eq!(
                    break_time(tool, GameMode::Survival),
                    Duration::from_millis(300),
                    "{tool:?}"
                );
            }
        }
    }

    #[test]
    fn creative_mode_breaks_a_bed_at_once() {
        assert_eq!(break_time(None, GameMode::Creative), Duration::ZERO);
    }

    #[test]
    fn a_bed_is_not_a_fuel() {
        // specification/BLOCKS.md, Bed; game-mechanics/FURNACE.md.
        assert_eq!(burn_time(), None);
    }

    #[test]
    fn the_player_cannot_walk_through_or_step_over_a_bed() {
        // A bed lying east-west, two squares from the player.
        let free = |pos: IVec3| !ground(pos);
        let squares = match place(IVec3::new(3, GROUND, 0), Direction::East, free, ground) {
            Ok(squares) => squares,
            Err(refused) => {
                assert_eq!(Err(refused), Ok(()), "the bed can be placed");
                return;
            }
        };
        let solid = |pos: IVec3| ground(pos) || (BED.solid && squares.contains(&pos));
        let mut body = Body::at(Vec3::new(0.5, GROUND as f32, 0.5), -FRAC_PI_2);
        let forward = MoveInput {
            forward: true,
            ..MoveInput::default()
        };
        for _ in 0..60 {
            tick(&mut body, forward, solid);
        }
        assert_eq!(body.feet.y, GROUND as f32, "the player stays on the ground");
        assert!(
            body.feet.x < 3.0,
            "the bed stops the player at its side, reached x {}",
            body.feet.x
        );
    }
}

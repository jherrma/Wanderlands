//! The bed (issues #135, #593): one block over two squares in a straight line
//! in front of the player. It is placed only where both squares are free and
//! both stand on a solid block, blocks the full block height over both,
//! breaks by hand and drops itself. Breaking either square removes the whole
//! bed; it stays when the block under it goes away.
//!
//! It is one block kind with the states facing, the way the bed lies, and
//! half, the square nearer the player who placed it or the one further away.
//!
//! The space over both squares is kept free of blocks that would stop the
//! player, so that a player whose way out is blocked can return there
//! ([`is_space_over`]).
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Shape and
//! collision, Crafted blocks: Bed, Space over a bed), `game-mechanics/BLOCKS.md` (Ids,
//! properties, drops and tools, shapes) and `game-mechanics/BREAKING-TIMES.md`.
//! Using it sets the player's spawn point (`crate::player::spawn`). Sleeping
//! (#190) is a separate issue.

use std::time::Duration;

use bevy::math::{IVec3, Vec3};

use crate::blocks::access::BlockAccess;
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::state::{BlockStates, FACING, HALF};
use crate::blocks::times;
use crate::items::tools::Tool;
use crate::modes::GameMode;

/// The bed block kind and its properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BedDef {
    /// The full id, `namespace:kind:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// The full id of the item it drops, one of it, whatever breaks it. The
    /// item ids are open in the game spec; the bed item is its own issue.
    pub drop: &'static str,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// The player and creatures cannot pass through it.
    pub solid: bool,
    /// Using it sets the spawn point (`crate::player::spawn`).
    pub usable: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// The height of its model, in blocks.
    pub model_height: f32,
    /// The height its collision fills, in blocks.
    pub collision_height: f32,
}

/// The bed (`game-mechanics/BLOCKS.md`, row Bed of each table, and Blocks:
/// shapes).
pub const BED: BedDef = BedDef {
    id: "wanderlands:block:bed",
    drop: "wanderlands:item:bed",
    placeable: true,
    solid: true,
    usable: true,
    light: 0,
    model_height: 0.5,
    collision_height: 1.0,
};

/// How many blocks high the space over each square of a bed is that is kept
/// free (`game-mechanics/BLOCKS.md`, Blocks: shapes).
const SPACE_OVER: i32 = 2;

/// The logical name of the texture of the bed's top: the blanket.
pub const TOP_TEXTURE: &str = "wanderlands:block/bed_top";

/// The logical name of the texture of the bed's sides: the blanket over the
/// wooden frame. The game spec names no head and no foot, so both squares
/// look alike.
pub const SIDE_TEXTURE: &str = "wanderlands:block/bed_side";

/// Which of the bed's two squares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Half {
    /// The square nearer the player who placed it.
    Near,
    /// The square further away from that player.
    Far,
}

impl Half {
    /// The value of the half state, as saves store it.
    pub fn state_value(self) -> &'static str {
        match self {
            Half::Near => "near",
            Half::Far => "far",
        }
    }
}

/// One square of a bed: its states, read by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bed {
    /// The way the bed lies: from its near square to its far one.
    pub facing: Facing,
    pub half: Half,
}

impl Bed {
    /// The bed in the states `states`. A state that is missing or not known,
    /// as in a damaged save, is north or the near square (rule 28: never a
    /// crash).
    pub fn from_states(states: &BlockStates) -> Bed {
        Bed {
            facing: Facing::from_states(states),
            half: if states.get(HALF) == Some(Half::Far.state_value()) {
                Half::Far
            } else {
                Half::Near
            },
        }
    }

    /// The states of this square, by name.
    pub fn states(self) -> BlockStates {
        // Every name and value is a valid state part, so this cannot fail.
        BlockStates::new()
            .with(FACING, self.facing.state_value())
            .and_then(|s| s.with(HALF, self.half.state_value()))
            .unwrap_or_default()
    }

    /// From this square to the bed's other square.
    fn to_other_half(self) -> IVec3 {
        match self.half {
            Half::Near => self.facing.normal(),
            Half::Far => -self.facing.normal(),
        }
    }
}

/// The bed of the block at `pos`, if it is a bed.
pub fn bed_at(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<Bed> {
    (world.block_id(pos) == Some(BED.id)).then(|| Bed::from_states(&world.block_states(pos)))
}

/// The other square of the bed one of whose squares is at `pos`. `None` where
/// no bed is, and where the other square is not of the same bed.
pub fn other_half(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<IVec3> {
    let bed = bed_at(world, pos)?;
    let at = pos + bed.to_other_half();
    let other = bed_at(world, at)?;
    (other.facing == bed.facing && other.half != bed.half).then_some(at)
}

/// The box of the whole bed one of whose squares is at `pos`, over both
/// squares, counted from the lowest corner of the square at `pos`. `None` if
/// no bed is there.
pub fn whole_box(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<(Vec3, Vec3)> {
    bed_at(world, pos)?;
    let step = other_half(world, pos).map_or(Vec3::ZERO, |other| (other - pos).as_vec3());
    let (low, high) = (Vec3::ZERO, Vec3::new(1.0, BED.model_height, 1.0));
    Some((low.min(low + step), high.max(high + step)))
}

/// Whether `pos` is in the space kept free over a bed: nothing that would
/// stop the player is placed there and no tree grows there
/// (`specification/BLOCKS.md`, Space over a bed; A tree with no room).
pub fn is_space_over(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> bool {
    (1..=SPACE_OVER).any(|up| world.block_id(pos - IVec3::Y * up) == Some(BED.id))
}

/// Why a bed cannot be placed. The item stays in the player's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceRefused {
    /// This square is not free.
    NotFree(IVec3),
    /// The block here, under one of the two squares, is not solid.
    NoGround(IVec3),
    /// This place over one of the two squares cannot be kept free.
    NoSpaceOver(IVec3),
}

/// Where a bed goes that a player whose view turns by `yaw` places at
/// `pointed`: its near square there and its far square next to it, further
/// away in the direction the player faces, or why it cannot be placed. `free`
/// says whether a square can take a block, `solid` whether a block is solid,
/// `open` whether a place is in the world and holds nothing that would stop
/// the player.
pub fn place(
    pointed: IVec3,
    yaw: f32,
    free: impl Fn(IVec3) -> bool,
    solid: impl Fn(IVec3) -> bool,
    open: impl Fn(IVec3) -> bool,
) -> Result<[(IVec3, Bed); 2], PlaceRefused> {
    let facing = Facing::toward_player(yaw).opposite();
    let squares = [pointed, pointed + facing.normal()];
    if let Some(&taken) = squares.iter().find(|&&square| !free(square)) {
        return Err(PlaceRefused::NotFree(taken));
    }
    if let Some(below) = squares
        .map(|square| square + IVec3::NEG_Y)
        .into_iter()
        .find(|&below| !solid(below))
    {
        return Err(PlaceRefused::NoGround(below));
    }
    if let Some(blocked) = squares
        .into_iter()
        .flat_map(|square| (1..=SPACE_OVER).map(move |up| square + IVec3::Y * up))
        .find(|&over| !open(over))
    {
        return Err(PlaceRefused::NoSpaceOver(blocked));
    }
    let [near, far] = squares;
    Ok([
        (
            near,
            Bed {
                facing,
                half: Half::Near,
            },
        ),
        (
            far,
            Bed {
                facing,
                half: Half::Far,
            },
        ),
    ])
}

/// What breaking a bed gives: one bed, by hand and with every tool.
pub fn drops(tool: Option<Tool>) -> (&'static str, u32) {
    let _ = tool;
    (BED.drop, 1)
}

/// How long a bed takes to break: the hand time of its hardness, for the hand
/// and for every tool. In creative mode it breaks at once
/// (`specification/GAME-MODES.md`).
pub fn break_time(tool: Option<Tool>, mode: GameMode) -> Duration {
    times::HARDNESS_0_2.break_time(None, true, tool, mode)
}

#[cfg(test)]
#[expect(
    clippy::assertions_on_constants,
    reason = "the bed is one constant; these tests hold its values to the game spec"
)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use bevy::math::IVec2;

    use super::*;
    use crate::items::tools::{Material, ToolClass};
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    const GROUND: i32 = 64;

    fn ground(pos: IVec3) -> bool {
        pos.y < GROUND
    }

    #[test]
    fn the_bed_looks_half_a_block_high_but_collides_over_the_full_block() {
        // game-mechanics/BLOCKS.md, Blocks: shapes.
        assert_eq!(BED.model_height, 0.5);
        assert_eq!(BED.collision_height, 1.0, "a block is 1 high");
        assert!(BED.model_height < BED.collision_height);
    }

    /// Where a bed lies that is placed at `pointed` on free, solid ground by a
    /// player whose view turns by `yaw`.
    fn placed(pointed: IVec3, yaw: f32) -> Result<[(IVec3, Bed); 2], PlaceRefused> {
        place(pointed, yaw, |pos| !ground(pos), ground, |_| true)
    }

    #[test]
    fn a_bed_goes_from_the_pointed_square_to_the_next_one_the_way_the_player_faces() {
        // specification/BLOCKS.md, Bed; game-mechanics/BLOCKS.md, Blocks: ids
        // and states: facing is the way the bed lies, near the square nearer
        // the player. A yaw of 0 looks along -Z, a positive turn is to the
        // left, and a slight turn keeps the nearest direction.
        let pointed = IVec3::new(4, GROUND, 7);
        for (yaw, step, facing) in [
            (0.0, IVec3::NEG_Z, "north"),
            (0.3, IVec3::NEG_Z, "north"),
            (FRAC_PI_2, IVec3::NEG_X, "west"),
            (PI, IVec3::Z, "south"),
            (-FRAC_PI_2, IVec3::X, "east"),
        ] {
            let squares = placed(pointed, yaw).map(|squares| {
                squares.map(|(pos, bed)| {
                    let states = bed.states();
                    let [facing, half] = [FACING, HALF].map(|name| states.get(name));
                    (pos, facing.map(str::to_owned), half.map(str::to_owned))
                })
            });
            let square = |pos, half: &str| (pos, Some(facing.to_owned()), Some(half.to_owned()));
            assert_eq!(
                squares,
                Ok([square(pointed, "near"), square(pointed + step, "far")]),
                "yaw {yaw}"
            );
        }
    }

    #[test]
    fn placing_is_refused_when_either_square_is_not_free() {
        let pointed = IVec3::new(0, GROUND, -2);
        for taken in [pointed, pointed + IVec3::NEG_Z] {
            let free = |pos: IVec3| !ground(pos) && pos != taken;
            assert_eq!(
                place(pointed, 0.0, free, ground, |_| true),
                Err(PlaceRefused::NotFree(taken)),
                "{taken} is taken"
            );
        }
    }

    #[test]
    fn placing_is_refused_when_either_square_has_no_solid_block_below() {
        // specification/BLOCKS.md, Bed: both squares stand on a solid block.
        let pointed = IVec3::new(0, GROUND, -2);
        for square in [pointed, pointed + IVec3::NEG_Z] {
            let hole = square + IVec3::NEG_Y;
            let solid = |pos: IVec3| ground(pos) && pos != hole;
            assert_eq!(
                place(pointed, 0.0, |pos| !ground(pos), solid, |_| true),
                Err(PlaceRefused::NoGround(hole)),
                "nothing solid at {hole}"
            );
        }
    }

    #[test]
    fn the_other_square_of_a_bed_is_never_one_of_another_bed() {
        // Two beds in one line, and three squares alone, as in a damaged save:
        // one behind the second bed, and two beside each other that lie
        // different ways.
        let mut world = MadeWorld::new(WorldSeed::chosen(1));
        world.make_chunk(IVec2::ZERO);
        let at = |z| IVec3::new(8, 200, z);
        for (z, facing, half) in [
            (4, Facing::South, Half::Near),
            (5, Facing::South, Half::Far),
            (6, Facing::South, Half::Near),
            (7, Facing::South, Half::Far),
            (8, Facing::South, Half::Far),
            (10, Facing::South, Half::Near),
            (11, Facing::East, Half::Far),
        ] {
            let states = Bed { facing, half }.states();
            assert_eq!(world.set_block_with_states(at(z), BED.id, &states), Ok(()));
        }
        for (z, other) in [
            (4, Some(5)),
            (5, Some(4)),
            (6, Some(7)),
            (7, Some(6)),
            (8, None),
            (10, None),
            (11, None),
        ] {
            assert_eq!(other_half(&world, at(z)), other.map(at), "the square {z}");
        }
    }

    #[test]
    fn a_bed_breaks_by_hand_and_with_every_tool_and_drops_one_bed() {
        assert_eq!(drops(None), ("wanderlands:item:bed", 1));
        for class in [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
            ToolClass::Scissors,
            ToolClass::Lighter,
        ] {
            let tool = Some(Tool {
                class,
                material: Material::Wood,
            });
            assert_eq!(drops(tool), ("wanderlands:item:bed", 1), "{class:?}");
        }
    }
}

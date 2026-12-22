//! The fence and the fence gate (issue #136): their ids, the gate's open state,
//! their collision, how a fence joins to the blocks beside it, and their drops.
//!
//! There is one fence and one fence gate, whatever wood they are made from, so
//! neither kind has a tree-type state. The gate is one kind with an open state
//! (`specification/BLOCKS.md`, What a block is). The block registry (issue #14)
//! is not on `main` yet, so these kinds are a small table here, beside the
//! tables of `blocks`, `stone` and `wood`. Every value comes from the game
//! spec: `specification/BLOCKS.md` (Crafted blocks: Fence, Fence gate),
//! `game-mechanics/BLOCKS.md` (Ids, properties, drops and tools, Blocks:
//! shapes) and `game-mechanics/BREAKING-TIMES.md`.
//!
//! Open in the game spec (issue #93): which way a gate faces and opens, and
//! whether a fence joins to a fence gate. Until it says, a gate's line follows
//! the blocks beside it ([`gate_runs_along_z`]), its rails swing to the south
//! or the east, and a fence joins to a gate as to any solid block. The recipes are in
//! `recipes`.

#![allow(
    dead_code,
    reason = "placing, using, breaking, collision and drawing do not read these kinds yet"
)]

use std::time::Duration;

use bevy::math::{Vec3, Vec3Swizzles};

use crate::items::tools::{Tool, ToolClass};

use crate::blocks::state::{BlockStates, OPEN, YES};
use crate::blocks::times::{self, Hardness, WOODEN_BLOCK_BURN_TICKS};

use crate::modes::GameMode;
use crate::tick::TICK;

// Each kind breaks in the times its hardness gives (`blocks::times`):
// `game-mechanics/BREAKING-TIMES.md`, rows "Fence" and "Fence gate".

// Both burn for `WOODEN_BLOCK_BURN_TICKS` (`game-mechanics/FURNACE.md`, Fuel).

/// The fence's id (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const FENCE_ID: &str = "wanderlands:block:fence";
/// The fence gate's id; open and closed are states of this one kind.
pub const FENCE_GATE_ID: &str = "wanderlands:block:fence_gate";

/// The height of the fence's model, in blocks (`game-mechanics/BLOCKS.md`,
/// Blocks: shapes).
pub const MODEL_HEIGHT: f32 = 1.0;
/// The height of the fence's collision, and of a closed gate's, in blocks
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes). It is higher than one block,
/// so neither the player nor any creature can jump over it.
pub const COLLISION_HEIGHT: f32 = 1.5;

/// One block kind of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FenceDef {
    /// The full block id, `namespace:block:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// The player can place it from the inventory, on a solid block.
    pub placeable: bool,
    /// Using it with the right mouse button does something.
    pub usable: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// The full id of the item it drops, one of it, whatever breaks it.
    pub drop: &'static str,
    /// Its hardness, which gives its breaking times (`blocks::times`).
    pub hardness: Hardness,
    /// The logical name of the texture that stands for the block where it is
    /// drawn as a full block, as its item lying on the ground: posts and
    /// rails on a dark ground. Placed, its boxes show [`WOOD_TEXTURE`].
    pub texture: &'static str,
}

/// The fence (`game-mechanics/BLOCKS.md`, row Fence of each table).
pub const FENCE: FenceDef = FenceDef {
    id: FENCE_ID,
    placeable: true,
    usable: false,
    light: 0,
    drop: FENCE_ID,
    hardness: times::HARDNESS_2_0,
    texture: "wanderlands:block/fence",
};

/// The fence gate (`game-mechanics/BLOCKS.md`, row Fence gate of each table).
pub const FENCE_GATE: FenceDef = FenceDef {
    id: FENCE_GATE_ID,
    placeable: true,
    usable: true,
    light: 0,
    drop: FENCE_GATE_ID,
    hardness: times::HARDNESS_2_0,
    texture: "wanderlands:block/fence_gate",
};

/// The logical name of the texture on the posts and rails of a placed fence
/// or gate: both look like oak (`specification/BLOCKS.md`, Fence, Fence gate).
pub const WOOD_TEXTURE: &str = "wanderlands:block/oak_planks";

/// The kinds of this module.
pub const FENCES: &[FenceDef] = &[FENCE, FENCE_GATE];

/// The definition of a kind of this module, by its full id.
pub fn fence(id: &str) -> Option<&'static FenceDef> {
    FENCES.iter().find(|def| def.id == id)
}

/// What breaking `def` gives: the item's full id and the count. Both kinds are
/// soft blocks that drop themselves by hand and with every tool
/// (`specification/BLOCKS.md`, Breaking rules).
pub fn drops(def: &FenceDef, tool: Option<Tool>) -> (&'static str, u32) {
    let _ = tool;
    (def.drop, 1)
}

/// How long breaking either kind takes, by hand (`None`) or with a tool. The
/// axe is faster; a tool of another class works like the hand
/// (`specification/ITEMS.md`, Tools). In creative mode every block breaks at
/// once.
pub fn break_time(def: &FenceDef, tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    match tool {
        Some(Tool {
            class: ToolClass::Axe,
            material,
        }) => def.hardness.tool_time(material, true),
        _ => def.hardness.hand_time(true),
    }
}

/// How long one item of either kind burns as fuel in the furnace: 15 s
/// (`specification/BLOCKS.md`, Fence and Fence gate; `game-mechanics/FURNACE.md`).
pub fn burn_time(_def: &FenceDef) -> Duration {
    TICK * WOODEN_BLOCK_BURN_TICKS
}

/// A fence gate's state: open or closed. A placed gate starts closed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct GateState {
    pub open: bool,
}

impl GateState {
    /// The gate in the states `states`: closed unless they say it is open.
    pub fn from_states(states: &BlockStates) -> GateState {
        GateState {
            open: states.get(OPEN) == Some(YES),
        }
    }

    /// Using the gate with the right mouse button: a closed gate opens and an
    /// open gate closes.
    pub fn used(self) -> GateState {
        GateState { open: !self.open }
    }

    /// The player and creatures can walk through it.
    pub fn passable(self) -> bool {
        self.open
    }

    /// How high its collision reaches, in blocks, from the bottom of its
    /// square: none while open, as high as the fence's while closed.
    pub fn collision_height(self) -> f32 {
        if self.open { 0.0 } else { COLLISION_HEIGHT }
    }
}

/// What stands in the square beside a fence, as far as joining goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Neighbour {
    /// Another fence.
    Fence,
    /// Any other solid block, such as dirt, stone or planks.
    Solid,
    /// A block that is not solid, such as air, a torch or a plant.
    NotSolid,
}

/// Whether a fence joins to `neighbour`: to fences and other solid blocks,
/// never to blocks that are not solid (`specification/BLOCKS.md`, Fence).
pub fn joins_to(neighbour: Neighbour) -> bool {
    match neighbour {
        Neighbour::Fence | Neighbour::Solid => true,
        Neighbour::NotSolid => false,
    }
}

/// The four sides of a fence, and whether it joins on each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Joins {
    /// Towards negative z.
    pub north: bool,
    /// Towards positive x.
    pub east: bool,
    /// Towards positive z.
    pub south: bool,
    /// Towards negative x.
    pub west: bool,
}

/// The joins of the fence at `(x, y, z)`, read from the world as it is now.
/// `neighbour_at` names what stands at a position. Joins are never stored, so
/// when a block beside a fence changes, such as a fence in a row breaking, the
/// fence's joins follow at once.
pub fn joins_at(
    x: i32,
    y: i32,
    z: i32,
    neighbour_at: impl Fn(i32, i32, i32) -> Neighbour,
) -> Joins {
    let side = |dx: i32, dz: i32| match (x.checked_add(dx), z.checked_add(dz)) {
        (Some(nx), Some(nz)) => joins_to(neighbour_at(nx, y, nz)),
        // Beyond the integer range there is no block to join to.
        _ => false,
    };
    Joins {
        north: side(0, -1),
        east: side(1, 0),
        south: side(0, 1),
        west: side(-1, 0),
    }
}

// The shapes below are in blocks, from the lowest corner of the square
// (`game-mechanics/BLOCKS.md`, Blocks: shapes).

/// How wide and deep a post is.
const POST: f32 = 0.25;
/// How wide a rail is.
const RAIL_WIDTH: f32 = 0.125;
/// Where the two rails start and end above the bottom of the square: each is
/// 3/16 high, with its top at 9/16 or 15/16.
const RAILS: [(f32, f32); 2] = [(0.375, 0.5625), (0.75, 0.9375)];

/// The two rails that run along x (or, with `along_z`, along z) from `from`
/// to `to`, their middle at `middle` on the other axis.
fn rails(along_z: bool, from: f32, to: f32, middle: f32) -> [(Vec3, Vec3); 2] {
    let half = RAIL_WIDTH / 2.0;
    RAILS.map(|(bottom, top)| {
        turned(
            along_z,
            Vec3::new(from, bottom, middle - half),
            Vec3::new(to, top, middle + half),
        )
    })
}

/// A post, its middle at `along` on the x axis (or, with `along_z`, the z
/// axis) and in the middle of the square on the other.
fn post(along_z: bool, along: f32) -> (Vec3, Vec3) {
    let half = POST / 2.0;
    turned(
        along_z,
        Vec3::new(along - half, 0.0, 0.5 - half),
        Vec3::new(along + half, MODEL_HEIGHT, 0.5 + half),
    )
}

/// A box, with its x and z axes changed over if `over` says so.
fn turned(over: bool, low: Vec3, high: Vec3) -> (Vec3, Vec3) {
    if over {
        (low.zyx(), high.zyx())
    } else {
        (low, high)
    }
}

/// The boxes a fence is built of: its post in the middle of its square, and
/// two rails from the post to the edge on each side it joins on.
pub fn fence_boxes(joins: Joins) -> Vec<(Vec3, Vec3)> {
    let (near, far) = (0.5 - POST / 2.0, 0.5 + POST / 2.0);
    let mut boxes = vec![post(false, 0.5)];
    for (joined, along_z, from, to) in [
        (joins.north, true, 0.0, near),
        (joins.east, false, far, 1.0),
        (joins.south, true, far, 1.0),
        (joins.west, false, 0.0, near),
    ] {
        if joined {
            boxes.extend(rails(along_z, from, to, 0.5));
        }
    }
    boxes
}

/// Whether the line of a gate runs along z, from north to south, rather than
/// along x, given the sides of it a fence would join on: along the line with
/// more to join to, and along x where neither has more. No state of the gate
/// holds its direction yet: it is open in the game spec
/// (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub fn gate_runs_along_z(joins: Joins) -> bool {
    let count = |a: bool, b: bool| u8::from(a) + u8::from(b);
    count(joins.north, joins.south) > count(joins.east, joins.west)
}

/// The boxes a gate is built of: a post at each end of its line; closed, two
/// rails between them; open, the half of the rails at each post swung aside,
/// out from that post.
pub fn gate_boxes(along_z: bool, state: GateState) -> Vec<(Vec3, Vec3)> {
    let ends = [POST / 2.0, 1.0 - POST / 2.0];
    let mut boxes = ends.map(|end| post(along_z, end)).to_vec();
    if state.open {
        let side = 0.5 + POST / 2.0;
        let long = (1.0 - 2.0 * POST) / 2.0;
        for end in ends {
            boxes.extend(rails(!along_z, side, side + long, end));
        }
    } else {
        boxes.extend(rails(along_z, POST, 1.0 - POST, 0.5));
    }
    boxes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::tools::Material;
    use std::collections::HashMap;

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

    /// A small world of fences and other blocks; every other square is air.
    fn world(blocks: &[((i32, i32, i32), Neighbour)]) -> HashMap<(i32, i32, i32), Neighbour> {
        blocks.iter().copied().collect()
    }

    fn lookup(world: &HashMap<(i32, i32, i32), Neighbour>) -> impl Fn(i32, i32, i32) -> Neighbour {
        |x, y, z| {
            world
                .get(&(x, y, z))
                .copied()
                .unwrap_or(Neighbour::NotSolid)
        }
    }

    #[test]
    fn both_break_by_hand_and_drop_themselves() {
        for def in FENCES {
            assert_eq!(drops(def, None), (def.id, 1), "{} by hand", def.id);
            for class in CLASSES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(drops(def, tool), (def.id, 1), "{class:?} on {}", def.id);
                }
            }
        }
    }

    #[test]
    #[expect(
        clippy::assertions_on_constants,
        reason = "the kinds are constants; this test holds them to the game spec"
    )]
    fn only_the_gate_is_usable() {
        assert!(FENCE_GATE.usable);
        assert!(!FENCE.usable);
    }

    #[test]
    #[expect(
        clippy::assertions_on_constants,
        reason = "the heights are constants; this test holds them to the game spec"
    )]
    fn the_fence_cannot_be_jumped_over() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: collision higher than the
        // one-block model, so more than a block's height must be cleared.
        assert!(COLLISION_HEIGHT > MODEL_HEIGHT);
        assert!(COLLISION_HEIGHT > 1.0, "higher than one block");
    }

    #[test]
    fn a_placed_gate_starts_closed() {
        assert!(!GateState::default().open);
    }

    #[test]
    fn right_click_opens_a_closed_gate_and_closes_an_open_one() {
        let closed = GateState { open: false };
        let open = GateState { open: true };
        assert_eq!(closed.used(), open);
        assert_eq!(open.used(), closed);
    }

    #[test]
    fn an_open_gate_can_be_walked_through() {
        let open = GateState { open: true };
        assert!(open.passable());
        assert_eq!(open.collision_height(), 0.0, "nothing to bump into");
    }

    #[test]
    fn a_fence_joins_to_fences_and_solid_blocks_only() {
        assert!(joins_to(Neighbour::Fence));
        assert!(joins_to(Neighbour::Solid));
        assert!(!joins_to(Neighbour::NotSolid), "not to a torch or a plant");
    }

    #[test]
    fn a_fence_joins_on_each_side_to_what_stands_there() {
        let w = world(&[
            ((0, 0, -1), Neighbour::Fence),
            ((1, 0, 0), Neighbour::Solid),
            // A torch or a plant to the south; air to the west.
            ((0, 0, 1), Neighbour::NotSolid),
        ]);
        let joins = joins_at(0, 0, 0, lookup(&w));
        assert_eq!(
            joins,
            Joins {
                north: true,
                east: true,
                south: false,
                west: false
            }
        );
    }

    #[test]
    fn a_fence_ignores_blocks_above_and_below() {
        let w = world(&[
            ((0, 1, 0), Neighbour::Solid),
            ((0, -1, 0), Neighbour::Solid),
        ]);
        assert_eq!(joins_at(0, 0, 0, lookup(&w)), Joins::default());
    }

    #[test]
    fn breaking_a_fence_in_a_row_updates_its_neighbours() {
        let mut w = world(&[
            ((0, 0, 0), Neighbour::Fence),
            ((1, 0, 0), Neighbour::Fence),
            ((2, 0, 0), Neighbour::Fence),
        ]);
        assert!(joins_at(0, 0, 0, lookup(&w)).east, "a row forms one fence");
        assert!(joins_at(2, 0, 0, lookup(&w)).west);

        w.remove(&(1, 0, 0));
        assert!(!joins_at(0, 0, 0, lookup(&w)).east, "the gap is not joined");
        assert!(!joins_at(2, 0, 0, lookup(&w)).west, "the gap is not joined");
    }

    #[test]
    fn a_fence_at_the_edge_of_the_coordinates_does_not_overflow() {
        let joins = joins_at(i32::MAX, 0, i32::MIN, |_, _, _| Neighbour::Solid);
        assert!(!joins.east && !joins.north, "nothing beyond the range");
        assert!(joins.west && joins.south);
    }
}

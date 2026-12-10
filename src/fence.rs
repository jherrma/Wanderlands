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
//! Open in the game spec and so not here: which way a gate faces and opens,
//! and whether a fence joins to a fence gate (issue #93). The recipes are in
//! `recipes`.

#![allow(
    dead_code,
    reason = "placing, using, breaking, collision and drawing do not read these kinds yet"
)]

use std::time::Duration;

use crate::blocks::{GameMode, Material, Tool, ToolClass};

/// One game tick lasts 0.05 s; breaking times are whole ticks
/// (`game-mechanics/BREAKING-TIMES.md`).
const TICK: Duration = Duration::from_millis(50);

/// Both kinds by hand, or with a tool that is not an axe, in ticks: 3 s
/// (`game-mechanics/BREAKING-TIMES.md`, rows "Fence" and "Fence gate";
/// hardness 2).
const HAND_TICKS: u32 = 60;

/// Both kinds with an axe, in ticks, per material in the column order of the
/// Breaking times table: wood 1.5, stone 0.75, copper 0.6, iron 0.5, gold
/// 0.25, diamond 0.4 s.
const AXE_TICKS: [u32; 6] = [30, 15, 12, 10, 5, 8];

/// How long one fence or fence gate burns in the furnace, in ticks: 15 s
/// (`game-mechanics/FURNACE.md`, Fuel).
const BURN_TICKS: u32 = 300;

/// The fence's id (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const FENCE_ID: &str = "wanderlands:fence";
/// The fence gate's id; open and closed are states of this one kind.
pub const FENCE_GATE_ID: &str = "wanderlands:fence_gate";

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
    /// The full block id, `namespace:name` (`AGENTS.md`, Block and item ids).
    pub id: &'static str,
    /// The player can place it from the inventory, on a solid block.
    pub placeable: bool,
    /// Using it with the right mouse button does something.
    pub usable: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// The full id of the item it drops, one of it, whatever breaks it.
    pub drop: &'static str,
}

/// The fence (`game-mechanics/BLOCKS.md`, row Fence of each table).
pub const FENCE: FenceDef = FenceDef {
    id: FENCE_ID,
    placeable: true,
    usable: false,
    light: 0,
    drop: FENCE_ID,
};

/// The fence gate (`game-mechanics/BLOCKS.md`, row Fence gate of each table).
pub const FENCE_GATE: FenceDef = FenceDef {
    id: FENCE_GATE_ID,
    placeable: true,
    usable: true,
    light: 0,
    drop: FENCE_GATE_ID,
};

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
pub fn break_time(_def: &FenceDef, tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    let ticks = match tool {
        Some(Tool {
            class: ToolClass::Axe,
            material,
        }) => AXE_TICKS[column(material)],
        _ => HAND_TICKS,
    };
    TICK * ticks
}

/// How long one item of either kind burns as fuel in the furnace: 15 s
/// (`specification/BLOCKS.md`, Fence and Fence gate; `game-mechanics/FURNACE.md`).
pub fn burn_time(_def: &FenceDef) -> Duration {
    TICK * BURN_TICKS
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

/// A fence gate's state: open or closed. A placed gate starts closed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct GateState {
    pub open: bool,
}

impl GateState {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{BASE_NAMESPACE, is_valid_id};
    use std::collections::HashMap;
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
    fn both_kinds_have_valid_ids_under_the_base_namespace() {
        for def in FENCES {
            assert!(is_valid_id(def.id), "{} follows the id rules", def.id);
            assert_eq!(def.id.split(':').next(), Some(BASE_NAMESPACE));
        }
        assert_ne!(
            FENCE.id, FENCE_GATE.id,
            "the fence and the gate are two kinds"
        );
    }

    #[test]
    fn one_fence_and_one_gate_whatever_the_wood() {
        // specification/BLOCKS.md, Fence and Fence gate: one kind each, so
        // fences of different planks share one id and one inventory slot.
        assert_eq!(fence(FENCE_ID), Some(&FENCE));
        assert_eq!(fence(FENCE_GATE_ID), Some(&FENCE_GATE));
        assert_eq!(FENCES.len(), 2, "no kind per tree type");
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
    fn both_can_be_placed_and_give_no_light() {
        for def in FENCES {
            assert!(def.placeable, "{} can be placed", def.id);
            assert_eq!(def.light, 0, "{} gives no light", def.id);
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
    fn both_take_3_seconds_by_hand_and_with_tools_that_are_not_axes() {
        // game-mechanics/BREAKING-TIMES.md, rows "Fence" and "Fence gate".
        for def in FENCES {
            assert_eq!(
                break_time(def, None, GameMode::Survival),
                Duration::from_secs(3)
            );
            for class in CLASSES.into_iter().filter(|&c| c != ToolClass::Axe) {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(
                        break_time(def, tool, GameMode::Survival),
                        Duration::from_secs(3),
                        "{tool:?} on {}",
                        def.id
                    );
                }
            }
        }
    }

    #[test]
    fn the_axe_breaks_both_faster_in_the_times_of_the_table() {
        // game-mechanics/BREAKING-TIMES.md, rows "Fence" and "Fence gate".
        let expected = [1500, 750, 600, 500, 250, 400];
        for def in FENCES {
            for (material, millis) in MATERIALS.into_iter().zip(expected) {
                let axe = Some(Tool {
                    class: ToolClass::Axe,
                    material,
                });
                assert_eq!(
                    break_time(def, axe, GameMode::Survival),
                    Duration::from_millis(millis),
                    "{material:?} axe on {}",
                    def.id
                );
            }
        }
    }

    #[test]
    fn creative_mode_breaks_both_at_once() {
        for def in FENCES {
            assert_eq!(break_time(def, None, GameMode::Creative), Duration::ZERO);
        }
    }

    #[test]
    fn both_burn_for_15_seconds() {
        // game-mechanics/FURNACE.md, Fuel.
        for def in FENCES {
            assert_eq!(burn_time(def), Duration::from_secs(15), "{}", def.id);
        }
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
    fn a_closed_gate_blocks_as_high_as_the_fence() {
        let closed = GateState { open: false };
        assert!(!closed.passable());
        assert_eq!(closed.collision_height(), COLLISION_HEIGHT);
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

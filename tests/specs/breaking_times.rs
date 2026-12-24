//! Every block kind breaks in the times of the Breaking times table
//! (`game-mechanics/BREAKING-TIMES.md`), by hand, with the faster tool of
//! each material, and with a tool of another class (which counts as the hand).
//!
//! The expected times are the cells of that table, written here in
//! milliseconds in its column order: hand, wood, stone, copper, iron, gold,
//! diamond. They are read from the table, not from the code.

use std::time::Duration;

use wanderlands::blocks::breaking;
use wanderlands::blocks::def::{self, BlockDef};
use wanderlands::blocks::kinds::chest::CHEST;
use wanderlands::blocks::kinds::fence::{self, FENCE, FENCE_GATE};
use wanderlands::blocks::kinds::leaves::Leaves;
use wanderlands::blocks::kinds::stairs::Stairs;
use wanderlands::blocks::kinds::stone::{self, StoneDef};
use wanderlands::blocks::kinds::wood::{WoodBlock, WoodKind};
use wanderlands::blocks::kinds::workbench::WORKBENCH_ID;
use wanderlands::blocks::kinds::{bed, door, furnace};
use wanderlands::blocks::tree_type::TreeType;
use wanderlands::items::tools::{Material, Tool, ToolClass};
use wanderlands::modes::GameMode;

/// The tool materials in the column order of the table.
const MATERIALS: [Material; 6] = [
    Material::Wood,
    Material::Stone,
    Material::Copper,
    Material::Iron,
    Material::Gold,
    Material::Diamond,
];

const CLASSES: [ToolClass; 7] = [
    ToolClass::Pickaxe,
    ToolClass::Axe,
    ToolClass::Shovel,
    ToolClass::Hoe,
    ToolClass::Sword,
    ToolClass::Scissors,
    ToolClass::Lighter,
];

/// One row of the table: the hand time and the time with the faster tool of
/// each material, in milliseconds.
type Row = [u64; 7];

const DIRT_SAND: Row = [750, 400, 200, 150, 150, 100, 100];
const GRASS_BLOCK_GRAVEL: Row = [900, 450, 250, 200, 150, 100, 150];
const LEAVES: Row = [300, 300, 300, 300, 300, 300, 300];
const LOG_PLANKS_WOODEN_STAIRS: Row = [3000, 1500, 750, 600, 500, 250, 400];
const WORKBENCH_ROW: Row = [3750, 1900, 950, 750, 650, 350, 500];
const FURNACE_ROW: Row = [5250, 2650, 1350, 1050, 900, 450, 700];
const STONE_ROW: Row = [7500, 1150, 600, 450, 400, 200, 300];
const COBBLESTONE: Row = [10000, 1500, 750, 600, 500, 250, 400];
const COAL_COPPER_IRON_ORE: Row = [15000, 2250, 1150, 900, 750, 400, 600];
const GOLD_DIAMOND_ORE: Row = [15000, 7500, 3750, 3000, 750, 400, 600];
const STONE_STAIRS: Row = [7500, 1150, 600, 450, 400, 200, 300];
const BED: Row = [300, 300, 300, 300, 300, 300, 300];
const FENCE_GATE_ROW: Row = [3000, 1500, 750, 600, 500, 250, 400];
const WOODEN_DOOR_ROW: Row = [4500, 2250, 1150, 900, 750, 400, 600];
const FENCE_ROW: Row = [3000, 1500, 750, 600, 500, 250, 400];
const OBSIDIAN: Row = [250000, 125000, 62500, 50000, 41700, 20850, 9400];

/// Checks one block kind against its row. `faster` is the class whose speed
/// counts, `None` where no class is faster; every other class takes the hand
/// time.
fn check(name: &str, faster: Option<ToolClass>, row: Row, time: impl Fn(Option<Tool>) -> Duration) {
    assert_eq!(time(None), Duration::from_millis(row[0]), "{name} by hand");
    for (column, material) in MATERIALS.into_iter().enumerate() {
        for class in CLASSES {
            // With no faster class, the table gives every tool its column.
            let expected = if faster.is_none() || Some(class) == faster {
                row[column + 1]
            } else {
                row[0]
            };
            assert_eq!(
                time(Some(Tool { class, material })),
                Duration::from_millis(expected),
                "{name} with the {material:?} {class:?}"
            );
        }
    }
}

fn block_def(id: &str) -> &'static BlockDef {
    let Some(def) = def::block(id) else {
        unreachable!("{id} is in the block table");
    };
    def
}

fn stone_def(id: &str) -> &'static StoneDef {
    let Some(def) = stone::stone_block(id) else {
        unreachable!("{id} is in the stone table");
    };
    def
}

const SURVIVAL: GameMode = GameMode::Survival;

#[test]
fn dirt_and_sand_break_in_the_times_of_their_row() {
    for id in ["wanderlands:block:dirt", "wanderlands:block:sand"] {
        let d = block_def(id);
        check(id, Some(ToolClass::Shovel), DIRT_SAND, |tool| {
            def::break_time(d, tool, SURVIVAL)
        });
    }
}

#[test]
fn the_grass_block_and_gravel_break_in_the_times_of_their_row() {
    for id in ["wanderlands:block:grass_block", "wanderlands:block:gravel"] {
        let d = block_def(id);
        check(id, Some(ToolClass::Shovel), GRASS_BLOCK_GRAVEL, |tool| {
            def::break_time(d, tool, SURVIVAL)
        });
    }
}

#[test]
fn leaves_break_in_the_times_of_their_row() {
    for leaves in Leaves::all() {
        check(&format!("{leaves:?}"), None, LEAVES, |tool| {
            leaves.break_time(tool, SURVIVAL)
        });
    }
}

#[test]
fn logs_planks_and_wooden_stairs_break_in_the_times_of_their_row() {
    for kind in WoodKind::ALL {
        for tree in TreeType::ALL {
            let block = WoodBlock { kind, tree };
            check(
                &format!("{block:?}"),
                Some(ToolClass::Axe),
                LOG_PLANKS_WOODEN_STAIRS,
                |tool| block.break_time(tool, SURVIVAL),
            );
        }
    }
    for tree in TreeType::ALL {
        let stairs = Stairs::Wooden(tree);
        check(
            &format!("{stairs:?}"),
            Some(ToolClass::Axe),
            LOG_PLANKS_WOODEN_STAIRS,
            |tool| stairs.break_time(tool, SURVIVAL),
        );
    }
}

#[test]
fn the_workbench_breaks_in_the_times_of_its_row() {
    check("workbench", Some(ToolClass::Axe), WORKBENCH_ROW, |tool| {
        breaking::break_time(WORKBENCH_ID, tool, SURVIVAL).unwrap_or_default()
    });
}

#[test]
fn the_chest_breaks_in_the_times_of_the_workbench() {
    // The table has no row for the chest. game-mechanics/BLOCKS.md, Blocks:
    // drops and tools, gives it the hardness, faster tool and hand time of
    // the workbench, so the formula gives it the same times.
    check("chest", Some(ToolClass::Axe), WORKBENCH_ROW, |tool| {
        def::break_time(&CHEST, tool, SURVIVAL)
    });
}

#[test]
fn the_furnace_breaks_in_the_times_of_its_row() {
    check("furnace", Some(ToolClass::Pickaxe), FURNACE_ROW, |tool| {
        furnace::break_time(tool, SURVIVAL)
    });
}

#[test]
fn stone_breaks_in_the_times_of_its_row() {
    let d = stone_def("wanderlands:block:stone");
    check("stone", Some(ToolClass::Pickaxe), STONE_ROW, |tool| {
        stone::break_time(d, tool, SURVIVAL)
    });
}

#[test]
fn cobblestone_breaks_in_the_times_of_its_row() {
    let d = stone_def("wanderlands:block:cobblestone");
    check(
        "cobblestone",
        Some(ToolClass::Pickaxe),
        COBBLESTONE,
        |tool| stone::break_time(d, tool, SURVIVAL),
    );
}

#[test]
fn coal_copper_and_iron_ore_break_in_the_times_of_their_row() {
    for id in [
        "wanderlands:block:coal_ore",
        "wanderlands:block:copper_ore",
        "wanderlands:block:iron_ore",
    ] {
        let d = stone_def(id);
        check(id, Some(ToolClass::Pickaxe), COAL_COPPER_IRON_ORE, |tool| {
            stone::break_time(d, tool, SURVIVAL)
        });
    }
}

#[test]
fn gold_and_diamond_ore_break_in_the_times_of_their_row() {
    for id in [
        "wanderlands:block:gold_ore",
        "wanderlands:block:diamond_ore",
    ] {
        let d = stone_def(id);
        check(id, Some(ToolClass::Pickaxe), GOLD_DIAMOND_ORE, |tool| {
            stone::break_time(d, tool, SURVIVAL)
        });
    }
}

#[test]
fn stone_stairs_break_in_the_times_of_their_row() {
    check(
        "stone stairs",
        Some(ToolClass::Pickaxe),
        STONE_STAIRS,
        |tool| Stairs::Stone.break_time(tool, SURVIVAL),
    );
}

#[test]
fn a_bed_breaks_in_the_times_of_its_row() {
    check("bed", None, BED, |tool| bed::break_time(tool, SURVIVAL));
}

#[test]
fn the_fence_gate_breaks_in_the_times_of_its_row() {
    check("fence gate", Some(ToolClass::Axe), FENCE_GATE_ROW, |tool| {
        fence::break_time(&FENCE_GATE, tool, SURVIVAL)
    });
}

#[test]
fn the_wooden_door_breaks_in_the_times_of_its_row() {
    check(
        "wooden door",
        Some(ToolClass::Axe),
        WOODEN_DOOR_ROW,
        |tool| door::break_time(tool, SURVIVAL),
    );
}

#[test]
fn the_fence_breaks_in_the_times_of_its_row() {
    check("fence", Some(ToolClass::Axe), FENCE_ROW, |tool| {
        fence::break_time(&FENCE, tool, SURVIVAL)
    });
}

#[test]
fn obsidian_breaks_in_the_times_of_its_row() {
    let d = stone_def("wanderlands:block:obsidian");
    check("obsidian", Some(ToolClass::Pickaxe), OBSIDIAN, |tool| {
        stone::break_time(d, tool, SURVIVAL)
    });
}

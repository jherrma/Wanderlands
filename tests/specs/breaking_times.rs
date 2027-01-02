//! Every block kind breaks in the times of the Breaking times table
//! (`game-mechanics/BREAKING-TIMES.md`), by hand, with the faster tool of
//! each material, and with a tool of another class (which counts as the hand).
//!
//! The expected times are the cells of that table, written here in
//! milliseconds in its column order: hand, wood, stone, copper, iron, gold,
//! diamond. They are read from the table, not from the code.

use std::time::Duration;

use wanderlands::blocks::breaking;
use wanderlands::blocks::times::Hindered;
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

/// Checks the block kinds `names` against their row, in survival mode. `faster` is the class whose
/// speed counts, `None` where no class is faster; every other class takes the hand time.
fn check(names: &[&str], faster: Option<ToolClass>, row: Row) {
    for name in names {
        let id = format!("wanderlands:block:{name}");
        let time = |tool| breaking::break_time(&id, tool, GameMode::Survival);
        let ms = |millis| Some(Duration::from_millis(millis));
        assert_eq!(time(None), ms(row[0]), "{name} by hand");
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
                    ms(expected),
                    "{name} with the {material:?} {class:?}"
                );
            }
        }
    }
}

#[test]
fn dirt_and_sand_break_in_the_times_of_their_row() {
    check(&["dirt", "sand"], Some(ToolClass::Shovel), DIRT_SAND);
}

#[test]
fn the_grass_block_and_gravel_break_in_the_times_of_their_row() {
    check(
        &["grass_block", "gravel"],
        Some(ToolClass::Shovel),
        GRASS_BLOCK_GRAVEL,
    );
}

#[test]
fn leaves_break_in_the_times_of_their_row() {
    check(&["leaves"], None, LEAVES);
}

#[test]
fn logs_planks_and_wooden_stairs_break_in_the_times_of_their_row() {
    check(
        &["log", "planks", "wooden_stairs"],
        Some(ToolClass::Axe),
        LOG_PLANKS_WOODEN_STAIRS,
    );
}

#[test]
fn the_workbench_breaks_in_the_times_of_its_row() {
    check(&["workbench"], Some(ToolClass::Axe), WORKBENCH_ROW);
}

#[test]
fn the_chest_breaks_in_the_times_of_the_workbench() {
    // The table has no row for the chest. game-mechanics/BLOCKS.md, Blocks:
    // drops and tools, gives it the hardness, faster tool and hand time of
    // the workbench, so the formula gives it the same times.
    check(&["chest"], Some(ToolClass::Axe), WORKBENCH_ROW);
}

#[test]
fn the_furnace_breaks_in_the_times_of_its_row() {
    check(&["furnace"], Some(ToolClass::Pickaxe), FURNACE_ROW);
}

#[test]
fn stone_breaks_in_the_times_of_its_row() {
    check(&["stone"], Some(ToolClass::Pickaxe), STONE_ROW);
}

#[test]
fn cobblestone_breaks_in_the_times_of_its_row() {
    check(&["cobblestone"], Some(ToolClass::Pickaxe), COBBLESTONE);
}

#[test]
fn coal_copper_and_iron_ore_break_in_the_times_of_their_row() {
    check(
        &["coal_ore", "copper_ore", "iron_ore"],
        Some(ToolClass::Pickaxe),
        COAL_COPPER_IRON_ORE,
    );
}

#[test]
fn gold_and_diamond_ore_break_in_the_times_of_their_row() {
    check(
        &["gold_ore", "diamond_ore"],
        Some(ToolClass::Pickaxe),
        GOLD_DIAMOND_ORE,
    );
}

#[test]
fn stone_stairs_break_in_the_times_of_their_row() {
    check(&["stone_stairs"], Some(ToolClass::Pickaxe), STONE_STAIRS);
}

#[test]
fn a_bed_breaks_in_the_times_of_its_row() {
    check(&["bed"], None, BED);
}

#[test]
fn the_fence_gate_breaks_in_the_times_of_its_row() {
    check(&["fence_gate"], Some(ToolClass::Axe), FENCE_GATE_ROW);
}

#[test]
fn the_wooden_door_breaks_in_the_times_of_its_row() {
    check(&["wooden_door"], Some(ToolClass::Axe), WOODEN_DOOR_ROW);
}

#[test]
fn the_fence_breaks_in_the_times_of_its_row() {
    check(&["fence"], Some(ToolClass::Axe), FENCE_ROW);
}

#[test]
fn obsidian_breaks_in_the_times_of_its_row() {
    check(&["obsidian"], Some(ToolClass::Pickaxe), OBSIDIAN);
}

#[test]
fn breaking_takes_longer_with_the_feet_off_the_ground_and_the_head_under_water() {
    // game-mechanics/BREAKING-TIMES.md, Pause and slowdown: 5 times as long for each, 25 times
    // for both, before the time is rounded up to a tick. Dirt by hand takes 0.75 s. Stone with a
    // diamond pickaxe takes 1.5 * 1.5 / 8 = 0.28125 s before it is rounded: 5 times that is
    // 1.40625 s, and 25 times that is 7.03125 s.
    let pickaxe = Tool {
        class: ToolClass::Pickaxe,
        material: Material::Diamond,
    };
    for (block, tool, one, both) in [
        ("dirt", None, 3750, 18750),
        ("stone", Some(pickaxe), 1450, 7050),
    ] {
        let id = format!("wanderlands:block:{block}");
        for (off_ground, under_water, slow) in
            [(true, false, one), (false, true, one), (true, true, both)]
        {
            let hindered = Hindered {
                off_ground,
                under_water,
            };
            let time = |mode| breaking::break_time_hindered(&id, tool, mode, hindered);
            let slow = Duration::from_millis(slow);
            assert_eq!(time(GameMode::Survival), Some(slow), "{id} {hindered:?}");
            let creative = time(GameMode::Creative);
            assert_eq!(creative, Some(Duration::ZERO), "{id} {hindered:?}");
        }
    }
}

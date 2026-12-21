//! The draws of a seeded stream, as the block kinds use them: each test here
//! hands draws of a named stream of a world seed to a rule of a block kind.

use crate::blocks::kinds::plants::{Plant, PlantDrop, WHEAT_SEEDS_ID};
use crate::blocks::kinds::sapling::{GrowthTime, growth_ticks};
use crate::items::tools::{Material, Tool, ToolClass};
use crate::worldgen::WorldSeed;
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

/// A growth time for the tests only: the game's own is open.
const TEST_GROWTH: GrowthTime = GrowthTime {
    least_ticks: 100,
    spread_ticks: 50,
};

#[test]
fn growth_takes_at_least_the_least_time_and_at_most_the_spread_more() {
    let mut stream = WorldSeed::chosen(7).stream("sapling_growth");
    for _ in 0..1000 {
        let ticks = growth_ticks(TEST_GROWTH, stream.next_u64());
        let range = TEST_GROWTH.least_ticks..=TEST_GROWTH.least_ticks + TEST_GROWTH.spread_ticks;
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
fn high_grass_drops_one_wheat_seeds_or_nothing_alike_for_every_breaker() {
    // game-mechanics/CROPS.md, Crops: 1 wheat seeds or nothing.
    let mut stream = WorldSeed::chosen(7).stream("high grass drops");
    for _ in 0..256 {
        let roll = stream.next_u64();
        let by_hand = Plant::HighGrass.drops(None, roll);
        assert!(
            matches!(
                by_hand,
                PlantDrop::Nothing | PlantDrop::Item(WHEAT_SEEDS_ID, 1)
            ),
            "high grass never drops anything else: {by_hand:?}"
        );
        for tool in breakers() {
            assert_eq!(Plant::HighGrass.drops(tool, roll), by_hand, "{tool:?}");
        }
    }
}

#[test]
fn about_half_of_broken_high_grass_drops_wheat_seeds() {
    // game-mechanics/CROPS.md, Crops: a chance of 50 percent.
    let mut stream = WorldSeed::chosen(130).stream("high grass drops");
    let breaks = 4096;
    let seeds = (0..breaks)
        .filter(|_| {
            Plant::HighGrass.drops(None, stream.next_u64()) == PlantDrop::Item(WHEAT_SEEDS_ID, 1)
        })
        .count();
    // Five standard deviations (32 for 4096 breaks) either side of half.
    assert!(
        (breaks / 2 - 160..=breaks / 2 + 160).contains(&seeds),
        "{seeds} of {breaks} breaks dropped wheat seeds"
    );
}

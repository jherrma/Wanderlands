//! The draws of a seeded stream, as the block kinds use them: each test here
//! hands draws of a named stream of a world seed to a rule of a block kind.

use std::collections::HashMap;

use bevy::math::IVec3;

use crate::blocks::kinds::leaves::{Holds, decay_tick, decays};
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

/// A small world: the given places hold logs or leaves, every other place
/// holds something else.
fn world(logs: &[IVec3], leaves: &[IVec3]) -> impl Fn(IVec3) -> Holds {
    let mut map = HashMap::new();
    for &pos in leaves {
        map.insert(pos, Holds::Leaves);
    }
    for &pos in logs {
        map.insert(pos, Holds::Log);
    }
    move |pos| map.get(&pos).copied().unwrap_or(Holds::Other)
}

/// A row of leaves from x = 1 to x = `len`, with a log at x = 0.
fn row(len: i32) -> (Vec<IVec3>, Vec<IVec3>) {
    let leaves = (1..=len).map(|x| IVec3::new(x, 0, 0)).collect();
    (vec![IVec3::ZERO], leaves)
}

/// A cube of leaves, `side` blocks on each edge, with no log.
fn crown(side: i32) -> Vec<IVec3> {
    (0..side)
        .flat_map(|x| (0..side).flat_map(move |y| (0..side).map(move |z| IVec3::new(x, y, z))))
        .collect()
}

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
fn saplings_planted_together_do_not_all_grow_at_the_same_moment() {
    // specification/BLOCKS.md, Sapling: the growth time has some randomness.
    let mut stream = WorldSeed::chosen(42).stream("sapling_growth");
    let times: std::collections::HashSet<_> = (0..16)
        .map(|_| growth_ticks(TEST_GROWTH, stream.next_u64()))
        .collect();
    assert!(times.len() > 1, "16 saplings all grew after {times:?}");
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

#[test]
fn connected_leaves_never_decay() {
    assert!((0..4096u64).all(|d| !decays(true, d)));
    let (logs, leaves) = row(6);
    let at = world(&logs, &leaves);
    let mut stream = WorldSeed::chosen(7).stream("leaves_decay");
    for _ in 0..2000 {
        assert!(decay_tick(&leaves, &at, || stream.next_u64()).is_empty());
    }
}

#[test]
fn after_the_last_log_goes_the_leaves_decay_one_after_another() {
    let leaves = crown(4);
    let at = world(&[], &leaves);
    let mut stream = WorldSeed::chosen(42).stream("leaves_decay");
    let mut left: Vec<IVec3> = leaves.clone();
    let mut ticks_with_decay = 0;
    let mut most_at_once = 0;
    for _ in 0..100_000 {
        if left.is_empty() {
            break;
        }
        let gone = decay_tick(&left, &at, || stream.next_u64());
        if !gone.is_empty() {
            ticks_with_decay += 1;
            most_at_once = most_at_once.max(gone.len());
        }
        left.retain(|place| !gone.contains(place));
    }
    assert!(left.is_empty(), "every unconnected leaves block decays");
    assert!(
        most_at_once < leaves.len() / 4,
        "not all at the same moment: at most {most_at_once} in one tick"
    );
    assert!(
        ticks_with_decay > leaves.len() / 2,
        "they go one after another"
    );
}

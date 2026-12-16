//! Grass, high grass and flowers: where world generation grows them
//! (`specification/BIOMES.md`, The MVP biomes; `game-mechanics/BIOMES.md`,
//! Grass per biome; `game-mechanics/FLOWERS.md`, Where flowers grow; issue
//! #512).
//!
//! A plant stands one level above the top of a grass block on dry land, at
//! a place no cave has opened. Whether a place holds grass or high grass is
//! drawn from a stream of the seed named for its column alone, so every
//! chunk works out the same plants. Flowers grow in round patches: the land
//! is split into squares of [`PATCH_SQUARE`] columns, and whether a square
//! holds a patch, of which kind and where its middle lies, is drawn from a
//! stream named for that square alone.

use bevy::math::{IVec2, IVec3};

use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::plants::{Flower, Plant};

use super::super::biome::Biome;
use super::super::caves::Caves;
use super::super::seed::WorldSeed;
use super::super::terrain::Terrain;
use super::super::tuning::Tuning;

/// The highest level of the world (`game-mechanics/WORLD.md`, World height).
const HIGHEST_LEVEL: i32 = 255;

/// The side of the squares the land is split into for flower patches, in
/// columns (`game-mechanics/FLOWERS.md`, Where flowers grow).
pub const PATCH_SQUARE: i32 = 8;
/// How far a patch reaches from its middle, in columns.
pub const PATCH_RADIUS: i32 = 3;
/// One square in this many holds a patch.
const PATCH_ONE_IN: u64 = 2;
/// One patch in this many is of tulips.
const TULIP_ONE_IN: u64 = 8;
/// One place in this many of a patch holds a flower.
const FLOWER_ONE_IN: u64 = 4;

/// How many places in eight hold grass and high grass in a biome
/// (`game-mechanics/BIOMES.md`, Grass per biome): (grass, high grass).
pub fn grass_eighths(biome: Biome) -> (u64, u64) {
    match biome {
        Biome::Plains => (2, 1),
        Biome::Forest => (1, 0),
        Biome::Desert | Biome::Ocean | Biome::Mountains | Biome::ConiferForest => (0, 0),
    }
}

/// Whether flowers grow in a biome: only in the plains
/// (`game-mechanics/FLOWERS.md`, Flower kinds).
pub fn grows_flowers(biome: Biome) -> bool {
    biome == Biome::Plains
}

/// A flower patch: its middle column and its flower kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patch {
    pub middle: IVec2,
    pub flower: Flower,
}

impl Patch {
    /// Whether `column` lies in the patch: within [`PATCH_RADIUS`] of its
    /// middle.
    pub fn covers(self, column: IVec2) -> bool {
        let d = column - self.middle;
        d.x * d.x + d.y * d.y <= PATCH_RADIUS * PATCH_RADIUS
    }
}

/// The square of [`PATCH_SQUARE`] columns that holds `column`.
pub fn square_of(column: IVec2) -> IVec2 {
    column.div_euclid(IVec2::splat(PATCH_SQUARE))
}

/// The flower patch of a square, if it holds one. Its middle lies so that
/// the whole patch stays inside the square.
pub fn patch_in(seed: WorldSeed, square: IVec2) -> Option<Patch> {
    let mut stream = seed.stream_at("flower_patches", square.x, square.y);
    let [has, kind, dx, dz] = [(); 4].map(|_| stream.next_u64());
    if !has.is_multiple_of(PATCH_ONE_IN) {
        return None;
    }
    let pick = kind / TULIP_ONE_IN;
    let flower = if kind.is_multiple_of(TULIP_ONE_IN) {
        Flower::TULIPS[(pick % Flower::TULIPS.len() as u64) as usize]
    } else {
        Flower::COMMON[(pick % Flower::COMMON.len() as u64) as usize]
    };
    // The middle is PATCH_RADIUS to PATCH_SQUARE - 1 - PATCH_RADIUS columns
    // into the square, so the patch never crosses its edge.
    let room = (PATCH_SQUARE - 2 * PATCH_RADIUS) as u64;
    let offset = |draw: u64| PATCH_RADIUS + (draw % room) as i32;
    Some(Patch {
        middle: square * PATCH_SQUARE + IVec2::new(offset(dx), offset(dz)),
        flower,
    })
}

/// The plant world generation grows at `column` of `biome`, if the place
/// above its ground can hold one: drawn from the column's own stream.
pub fn plant_at(seed: WorldSeed, column: IVec2, biome: Biome) -> Option<Plant> {
    let mut stream = seed.stream_at("plants", column.x, column.y);
    let [grass_draw, flower_draw] = [(); 2].map(|_| stream.next_u64());
    if grows_flowers(biome)
        && flower_draw.is_multiple_of(FLOWER_ONE_IN)
        && let Some(patch) = patch_in(seed, square_of(column)).filter(|p| p.covers(column))
    {
        return Some(Plant::Flower(patch.flower));
    }
    let (grass, high) = grass_eighths(biome);
    match grass_draw % 8 {
        roll if roll < high => Some(Plant::HighGrass),
        roll if roll < high + grass => Some(Plant::Grass),
        _ => None,
    }
}

/// Writes the plants of the given columns: hands `put` each plant's place,
/// one level above the grass block it stands on, and its id.
pub fn write_plants(seed: WorldSeed, columns: &[IVec2], put: impl FnMut(IVec3, &'static str)) {
    write_plants_tuned(seed, Tuning::default(), columns, put);
}

/// Writes the plants as [`write_plants`] does, in the world made with
/// `tuning`.
pub fn write_plants_tuned(
    seed: WorldSeed,
    tuning: Tuning,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str),
) {
    let terrain = Terrain::tuned(seed, tuning);
    let mut caves = Caves::tuned(seed, tuning, columns);
    for &column in columns {
        let land = terrain.column(column);
        if !land.is_dry() || land.surface >= HIGHEST_LEVEL {
            continue;
        }
        let Some(plant) = plant_at(seed, column, land.biome) else {
            continue;
        };
        if terrain.surface_blocks(column, land).0 != GRASS_BLOCK_ID {
            continue;
        }
        let ground = IVec3::new(column.x, land.surface, column.y);
        if caves.carves(ground, land) {
            continue;
        }
        put(ground + IVec3::Y, plant.id());
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::*;
    use crate::worldgen::generate::generate;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The lowest level (`game-mechanics/WORLD.md`, World height).
    const LEVEL_0: i32 = 0;

    /// The blocks world generation makes for the given columns, the last
    /// block at each place winning.
    fn generated(seed: WorldSeed, columns: &[IVec2]) -> HashMap<IVec3, &'static str> {
        let mut blocks = HashMap::new();
        generate(seed, columns, LEVEL_0, |pos, id| {
            blocks.insert(pos, id);
        });
        blocks
    }

    /// The columns of a square of `side` by `side` from `corner`.
    fn square(corner: IVec2, side: i32) -> Vec<IVec2> {
        (0..side)
            .flat_map(|z| (0..side).map(move |x| corner + IVec2::new(x, z)))
            .collect()
    }

    /// A square of 64 by 64 columns near the origin of which at least nine
    /// in ten columns, sampled on a grid, are dry grass of `biome`.
    fn area_of(seed: WorldSeed, biome: Biome) -> Option<IVec2> {
        let terrain = Terrain::new(seed);
        let fits = |column: IVec2| {
            let land = terrain.column(column);
            land.biome == biome
                && land.is_dry()
                && terrain.surface_blocks(column, land).0 == GRASS_BLOCK_ID
        };
        (0..96).find_map(|ring| {
            (-ring..=ring)
                .flat_map(|x| (-ring..=ring).map(move |z| IVec2::new(x, z)))
                .filter(|c| c.x.abs().max(c.y.abs()) == ring)
                .map(|c| c * 64)
                .find(|corner| {
                    let hits = (0..8)
                        .flat_map(|x| {
                            (0..8).map(move |z| *corner + IVec2::new(x * 8 + 4, z * 8 + 4))
                        })
                        .filter(|&c| fits(c))
                        .count();
                    hits >= 58
                })
        })
    }

    /// How many of each plant world generation grows in `columns`.
    fn count(blocks: &HashMap<IVec3, &'static str>) -> BTreeMap<Plant, usize> {
        let mut counts = BTreeMap::new();
        for id in blocks.values() {
            if let Some(plant) = Plant::from_id(id) {
                *counts.entry(plant).or_default() += 1;
            }
        }
        counts
    }

    #[test]
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn the_plains_grow_grass_high_grass_and_flowers_of_several_kinds() {
        // specification/BIOMES.md, Plains: grass scattered over the ground;
        // high grass and flowers of several kinds grow in the grass.
        let seed = WorldSeed::chosen(2024);
        let Some(corner) = area_of(seed, Biome::Plains) else {
            panic!("plains near the origin");
        };
        let counts = count(&generated(seed, &square(corner, 64)));
        let of = |plant| counts.get(&plant).copied().unwrap_or(0);
        assert!(of(Plant::Grass) > 0, "grass: {counts:?}");
        assert!(of(Plant::HighGrass) > 0, "high grass: {counts:?}");
        let kinds = counts
            .keys()
            .filter(|plant| matches!(plant, Plant::Flower(_)))
            .count();
        assert!(kinds >= 2, "flowers of several kinds: {counts:?}");
    }

    #[test]
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn the_forest_grows_grass_but_no_high_grass_and_no_flowers() {
        // specification/BIOMES.md: grass grows between the trunks of the
        // forest; the plains are the only biome with high grass and flowers.
        let seed = WorldSeed::chosen(2024);
        let Some(corner) = area_of(seed, Biome::Forest) else {
            panic!("a forest near the origin");
        };
        let columns = square(corner, 64);
        let terrain = Terrain::new(seed);
        let blocks = generated(seed, &columns);
        let mut grass = 0;
        for (pos, id) in &blocks {
            let Some(plant) = Plant::from_id(id) else {
                continue;
            };
            let biome = terrain.column(IVec2::new(pos.x, pos.z)).biome;
            if biome == Biome::Forest {
                assert_eq!(plant, Plant::Grass, "only grass in the forest at {pos}");
                grass += 1;
            }
        }
        assert!(grass > 0, "the forest grows grass");
    }

    #[test]
    fn high_grass_and_flowers_grow_only_in_the_plains_and_grass_only_in_the_green_biomes() {
        // specification/BIOMES.md: the plains are the only biome with high
        // grass and flowers; game-mechanics/BIOMES.md, Grass per biome.
        let seed = WorldSeed::chosen(77);
        let terrain = Terrain::new(seed);
        for corner in [IVec2::new(-640, 0), IVec2::new(0, 0), IVec2::new(512, -900)] {
            for (pos, id) in generated(seed, &square(corner, 48)) {
                let Some(plant) = Plant::from_id(id) else {
                    continue;
                };
                let biome = terrain.column(IVec2::new(pos.x, pos.z)).biome;
                match plant {
                    Plant::Grass => assert!(
                        matches!(biome, Biome::Plains | Biome::Forest),
                        "grass in {biome:?} at {pos}"
                    ),
                    _ => assert_eq!(biome, Biome::Plains, "{plant:?} at {pos}"),
                }
            }
        }
    }

    #[test]
    fn every_plant_stands_on_a_grass_block() {
        // specification/BLOCKS.md, Plants: grass grows on a grass block; a
        // flower stands on soil. game-mechanics/BIOMES.md, Grass per biome:
        // never under water.
        let seed = WorldSeed::chosen(2024);
        let corners = [Biome::Plains, Biome::Forest].map(|biome| area_of(seed, biome));
        assert!(corners.iter().all(Option::is_some), "plains and a forest");
        for corner in corners.into_iter().flatten() {
            let blocks = generated(seed, &square(corner, 64));
            let mut plants = 0;
            for (pos, id) in &blocks {
                if Plant::from_id(id).is_none() {
                    continue;
                }
                plants += 1;
                assert_eq!(
                    blocks.get(&(*pos - IVec3::Y)).copied(),
                    Some(GRASS_BLOCK_ID),
                    "the block under the plant at {pos}"
                );
            }
            assert!(plants > 0, "some plants around {corner}");
        }
    }

    #[test]
    fn the_flowers_of_one_patch_are_of_one_kind_and_stay_in_their_square() {
        // game-mechanics/FLOWERS.md, Where flowers grow: a patch is one
        // flower kind, round, inside its square.
        let seed = WorldSeed::chosen(5);
        for x in -20..20 {
            for z in -20..20 {
                let own = IVec2::new(x, z);
                let Some(patch) = patch_in(seed, own) else {
                    continue;
                };
                for column in square(own * PATCH_SQUARE - 4, PATCH_SQUARE + 8) {
                    if patch.covers(column) {
                        assert_eq!(square_of(column), own, "{patch:?} leaves its square");
                    }
                    if let Some(Plant::Flower(flower)) = plant_at(seed, column, Biome::Plains)
                        && square_of(column) == own
                    {
                        assert_eq!(flower, patch.flower, "{column}");
                        assert!(patch.covers(column), "{column} outside {patch:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn tulip_patches_are_rare_and_every_plains_flower_has_patches() {
        // specification/BIOMES.md: some flowers grow only rarely; issue
        // #512: tulips in rare patches. game-mechanics/FLOWERS.md, Where
        // flowers grow: one patch in 8 is of tulips.
        let seed = WorldSeed::chosen(9);
        let mut kinds: BTreeMap<Flower, usize> = BTreeMap::new();
        let mut patches = 0;
        for x in -40..40 {
            for z in -40..40 {
                if let Some(patch) = patch_in(seed, IVec2::new(x, z)) {
                    *kinds.entry(patch.flower).or_default() += 1;
                    patches += 1;
                }
            }
        }
        for flower in Flower::ALL {
            assert!(kinds.contains_key(&flower), "{flower:?} has patches");
        }
        let tulips: usize = Flower::TULIPS.iter().map(|f| kinds[f]).sum();
        let common: usize = Flower::COMMON.iter().map(|f| kinds[f]).sum();
        assert_eq!(tulips + common, patches);
        assert!(tulips * 4 < common, "tulips {tulips}, others {common}");
        for flower in Flower::COMMON {
            assert!(
                kinds[&flower] > tulips / Flower::TULIPS.len(),
                "{flower:?} is more common than a tulip colour: {kinds:?}"
            );
        }
    }
}

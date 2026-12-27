//! Grass, high grass and flowers: where world generation grows them
//! (`specification/BIOMES.md`, The MVP biomes; `game-mechanics/BIOMES.md`,
//! Grass per biome; `game-mechanics/FLOWERS.md`, Where flowers grow; issue
//! #512).
//!
//! A plant stands one level above the top of a grass block on dry land, at
//! a place no cave has opened. Whether a place holds grass or high grass is
//! drawn from a stream of the seed named for its column alone, so every
//! chunk works out the same plants. Flowers grow in round patches: the land
//! is split into squares, and whether a square
//! holds a patch, of which kind and where its middle lies, is drawn from a
//! stream named for that square alone.
//!
//! What grows in which biome and how much of it is in
//! `data/scripts/core/plants.lua` ([`PlantRules`]).

use bevy::math::{IVec2, IVec3};

use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::plants::{Flower, Plant};

use crate::scripting::world_rules::vegetation::{PatchRules, PlantRules};

use super::super::biome::Biome;
use super::super::caves::Caves;
use super::super::seed::WorldSeed;
use super::super::terrain::{Cover, Terrain};

/// The highest level of the world (`game-mechanics/WORLD.md`, World height).
const HIGHEST_LEVEL: i32 = 255;

/// A flower patch: its middle column, how far it reaches and its flower kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patch {
    pub middle: IVec2,
    radius: i32,
    pub flower: Flower,
}

impl Patch {
    /// Whether `column` lies in the patch: within its
    /// radius.
    pub fn covers(self, column: IVec2) -> bool {
        let d = column - self.middle;
        d.x * d.x + d.y * d.y <= self.radius * self.radius
    }
}

impl PatchRules {
    /// The square that holds `column`.
    fn square_of(&self, column: IVec2) -> IVec2 {
        column.div_euclid(IVec2::splat(self.square))
    }

    /// The flower patch of a square, if it holds one. Its middle lies so that
    /// the whole patch stays inside the square.
    fn patch_in(&self, seed: WorldSeed, square: IVec2) -> Option<Patch> {
        let mut stream = seed.stream_at("flower_patches", square.x, square.y);
        let [has, kind, dx, dz] = [(); 4].map(|_| stream.next_u64());
        if !has.is_multiple_of(self.patch_one_in) {
            return None;
        }
        let kinds = if kind.is_multiple_of(self.rare_one_in) {
            &self.rare
        } else {
            &self.common
        };
        let pick = (kind / self.rare_one_in) % (kinds.len() as u64).max(1);
        // The middle is at least the radius away from every edge of the square,
        // so the patch never crosses it.
        let room = (self.square - 2 * self.radius) as u64;
        let offset = |draw: u64| self.radius + (draw % room) as i32;
        Some(Patch {
            middle: square * self.square + IVec2::new(offset(dx), offset(dz)),
            radius: self.radius,
            flower: *kinds.get(pick as usize)?,
        })
    }
}

impl PlantRules {
    /// The plant world generation grows at `column` of `biome`, if the place
    /// above its ground can hold one: drawn from the column's own stream.
    fn plant_at(&self, seed: WorldSeed, column: IVec2, biome: Biome) -> Option<Plant> {
        let mut stream = seed.stream_at("plants", column.x, column.y);
        let [grass_draw, flower_draw] = [(); 2].map(|_| stream.next_u64());
        let (own, patches) = (self.of(biome), &self.patches);
        if own.flowers
            && flower_draw.is_multiple_of(patches.flower_one_in)
            && let Some(patch) =
                (patches.patch_in(seed, patches.square_of(column))).filter(|p| p.covers(column))
        {
            return Some(Plant::Flower(patch.flower));
        }
        match grass_draw % 8 {
            roll if roll < own.high_grass => Some(Plant::HighGrass),
            roll if roll < own.high_grass + own.grass => Some(Plant::Grass),
            _ => None,
        }
    }

    /// The grass world generation grows at `column` in the green ring of an
    /// oasis, if any.
    fn oasis_grass(&self, seed: WorldSeed, column: IVec2) -> Option<Plant> {
        let mut stream = seed.stream_at("oasis_grass", column.x, column.y);
        stream
            .next_u64()
            .is_multiple_of(self.oasis_grass_one_in)
            .then_some(Plant::Grass)
    }
}

/// Writes the plants of the given columns: hands `put` each plant's place,
/// one level above the grass block it stands on, and its id. `caves` are the
/// caves around the columns. There are none where the script of the plants
/// failed.
pub fn write_plants(
    terrain: &Terrain,
    caves: &mut Caves,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str),
) {
    let Some(rules) = &terrain.rules().plants else {
        return;
    };
    for &column in columns {
        let land = terrain.column(column);
        if !land.is_dry() || land.surface >= HIGHEST_LEVEL {
            continue;
        }
        let plant = if land.cover == Cover::Oasis {
            rules.oasis_grass(terrain.seed(), column)
        } else {
            rules.plant_at(terrain.seed(), column, land.biome)
        };
        let Some(plant) = plant else {
            continue;
        };
        if terrain.surface_blocks(column, land).0 != GRASS_BLOCK_ID {
            continue;
        }
        let ground = IVec3::new(column.x, land.surface, column.y);
        if caves.opens(terrain, column) {
            continue;
        }
        put(ground + IVec3::Y, plant.id());
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::*;
    use crate::scripting::content::world_rules;
    use crate::worldgen::generate::generate_blocks;

    /// The lowest level (`game-mechanics/WORLD.md`, World height).
    const LEVEL_0: i32 = 0;

    /// The blocks world generation makes for the given columns, the last
    /// block at each place winning.
    fn generated(seed: WorldSeed, columns: &[IVec2]) -> HashMap<IVec3, &'static str> {
        let mut blocks = HashMap::new();
        generate_blocks(seed, columns, LEVEL_0, |pos, block| {
            blocks.insert(pos, block.id);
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
    fn the_flower_groups_split_the_flowers_of_the_plains() {
        // game-mechanics/FLOWERS.md, Where flowers grow: tulips and the five
        // other plains flowers.
        let patches = world_rules().plants.as_ref().map(|rules| &rules.patches);
        let both = patches.map(|patches| {
            let mut both = [patches.common.as_slice(), &patches.rare].concat();
            both.sort();
            both
        });
        let mut all = Flower::ALL.to_vec();
        all.sort();
        assert_eq!(both, Some(all));
    }

    #[test]
    fn the_flowers_of_one_patch_are_of_one_kind_and_stay_in_their_square() {
        // game-mechanics/FLOWERS.md, Where flowers grow: a patch is one
        // flower kind, round, inside its square.
        let seed = WorldSeed::chosen(5);
        let rules = world_rules().plants.as_ref();
        assert!(rules.is_some(), "the script of the plants loads");
        let Some(rules) = rules else {
            return;
        };
        let patches = &rules.patches;
        for x in -20..20 {
            for z in -20..20 {
                let own = IVec2::new(x, z);
                let Some(patch) = patches.patch_in(seed, own) else {
                    continue;
                };
                for column in square(own * patches.square - 4, patches.square + 8) {
                    if patch.covers(column) {
                        assert_eq!(
                            patches.square_of(column),
                            own,
                            "{patch:?} leaves its square"
                        );
                    }
                    if let Some(Plant::Flower(flower)) = rules.plant_at(seed, column, Biome::Plains)
                        && patches.square_of(column) == own
                    {
                        assert_eq!(flower, patch.flower, "{column}");
                        assert!(patch.covers(column), "{column} outside {patch:?}");
                    }
                }
            }
        }
    }
}

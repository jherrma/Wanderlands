//! What `plants.lua` says: the grass, high grass and flowers.

use super::super::Script;
use super::super::content::bad;
use super::biome_named;
use super::read::Part;
use crate::blocks::kinds::plants::{Flower, Plant};
use crate::worldgen::Biome;

/// The most of anything that is one in so many.
const MOST_ONE_IN: i32 = 1_000_000;

/// The plants of one biome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BiomePlants {
    /// On how many places in eight grass and high grass grow.
    pub grass: u64,
    pub high_grass: u64,
    pub flowers: bool,
}

/// The patches of flowers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchRules {
    pub square: i32,
    pub radius: i32,
    pub patch_one_in: u64,
    pub flower_one_in: u64,
    pub rare_one_in: u64,
    /// Never empty, as `rare`.
    pub common: Vec<Flower>,
    pub rare: Vec<Flower>,
}

/// The plants of new land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlantRules {
    /// By the biome's place in [`Biome::ALL`].
    biomes: [BiomePlants; Biome::ALL.len()],
    pub patches: PatchRules,
    pub oasis_grass_one_in: u64,
}

fn flowers(part: &Part, key: &str) -> mlua::Result<Vec<Flower>> {
    (part.blocks(key)?.into_iter())
        .map(|id| match Plant::from_id(id) {
            Some(Plant::Flower(flower)) => Ok(flower),
            _ => Err(bad(format!("`{id}` is not a flower"))),
        })
        .collect()
}

impl PlantRules {
    pub(super) fn read(_: &Script, given: &Part) -> mlua::Result<PlantRules> {
        let mut biomes = [BiomePlants::default(); Biome::ALL.len()];
        let of_biomes = given.part("biomes")?;
        for name in of_biomes.keys()? {
            let part = of_biomes.part(&name)?;
            let eighths =
                |key| Ok::<_, mlua::Error>(part.optional_count(key, (0, 8))?.unwrap_or(0));
            let plants = BiomePlants {
                grass: eighths("grass")?,
                high_grass: eighths("high_grass")?,
                flowers: part.flag("flowers")?,
            };
            if plants.grass + plants.high_grass > 8 {
                return Err(bad(format!("{name} has plants on more than all places")));
            }
            biomes[biome_named(&name)? as usize] = plants;
        }
        let patches = given.part("flowers")?;
        let one_in = |part: &Part, key: &str| part.count(key, (1, MOST_ONE_IN));
        let square = patches.count("square", (1, 256))?;
        Ok(PlantRules {
            biomes,
            patches: PatchRules {
                square,
                // The patch lies inside its square.
                radius: patches.count("radius", (0, (square - 1) / 2))?,
                patch_one_in: one_in(&patches, "patch_one_in")?,
                flower_one_in: one_in(&patches, "flower_one_in")?,
                rare_one_in: one_in(&patches, "rare_one_in")?,
                common: flowers(&patches, "common")?,
                rare: flowers(&patches, "rare")?,
            },
            oasis_grass_one_in: one_in(given, "oasis_grass_one_in")?,
        })
    }

    /// The plants of `biome`.
    pub fn of(&self, biome: Biome) -> BiomePlants {
        self.biomes[biome as usize]
    }
}

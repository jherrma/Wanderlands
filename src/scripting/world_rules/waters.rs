//! What `waters.lua` says: the rivers, lakes and oases.

use super::super::Script;
use super::super::content::bad;
use super::land::{FACTOR, MOST_CYCLE, NOISE, SHARE};
use super::read::Part;
use crate::worldgen::rivers;

/// The bounds of a distance or depth, in blocks.
const BLOCKS: (f64, f64) = (0.0, 200.0);
/// The same for one that is divided by.
const SOME_BLOCKS: (f64, f64) = (0.01, 200.0);
/// The bounds of the side of a square of the map.
const SQUARE: (i32, i32) = (32, 4096);
/// The most places tried in a square, and the most points counted along a river.
const MOST_PLACES: i32 = 256;
const MOST_POINTS: i32 = 16;

/// The rivers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiverRules {
    pub square: u32,
    pub spread: f64,
    /// From how many points above it a point carries a river, and the widest one.
    pub points_above: (u32, u32),
    pub half_width: (f64, f64),
    pub spring_half_width: f64,
    pub spring_widens_over: f64,
    pub end_lake: (u64, u64),
    /// How far a bend moves the river, and its cycle.
    pub bends: (f64, u32),
    pub small_bends: (f64, u32),
    pub depth: f64,
    pub above_water: f64,
    pub rise: f64,
    pub weirdness: f64,
    pub valley: f64,
    pub away_from_ranges: f64,
    pub beside: f64,
}

/// What lakes and oases have in common.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoolRules {
    pub square: i32,
    pub places: u64,
    pub radius: (f64, f64),
    pub stretch: f64,
    pub depth: (f64, f64),
    pub uneven: f64,
}

impl PoolRules {
    fn read(part: &Part) -> mlua::Result<PoolRules> {
        Ok(PoolRules {
            square: part.count("square", SQUARE)?,
            places: part.count("places", (0, MOST_PLACES))?,
            radius: part.range("radius", (1.0, 128.0))?,
            stretch: part.number("stretch", (1.0, 8.0))?,
            depth: part.range("depth", (1.0, 64.0))?,
            uneven: part.number("uneven", BLOCKS)?,
        })
    }
}

/// The rivers, lakes and oases.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterRules {
    pub rivers: RiverRules,
    pub lakes: PoolRules,
    pub lake_deeper_every: f64,
    pub lake_slope: f64,
    pub lake_slope_high: f64,
    pub lake_high: f64,
    pub oases: PoolRules,
    pub ring: (f64, f64),
    pub ring_cycle: u32,
    pub lakes_below_temperature: f64,
    pub apart: f64,
    pub from_river: f64,
    pub shore: f64,
    pub bend_least: f64,
    pub bend_each: f64,
    pub bend_most: f64,
    pub above_water: f64,
    pub deeper_every: f64,
    pub outline_share: f64,
    pub outline_cycle: u32,
    pub sandy_above: f64,
}

impl WaterRules {
    pub(super) fn read(_: &Script, given: &Part) -> mlua::Result<WaterRules> {
        let cycle = |part: &Part, key: &str| part.count(key, (1, MOST_CYCLE));
        let bends = |key: &str| {
            let part = given.part("rivers")?.part(key)?;
            Ok::<_, mlua::Error>((part.number("by", BLOCKS)?, cycle(&part, "cycle")?))
        };
        let (rivers, lakes) = (given.part("rivers")?, given.part("lakes")?);
        let (oases, outline) = (given.part("oases")?, given.part("outline")?);
        let spring = rivers.part("spring")?;
        let points_above = rivers.count_range("points_above", (1, MOST_POINTS))?;
        if points_above.0 == points_above.1 {
            return Err(bad("the two of rivers.points_above are equal"));
        }
        Ok(WaterRules {
            rivers: RiverRules {
                square: rivers.count("square", SQUARE)?,
                spread: rivers.number("spread", (0.0, 0.5))?,
                points_above,
                half_width: rivers.range("half_width", (1.0, 64.0))?,
                spring_half_width: spring.number("half_width", (1.0, 64.0))?,
                spring_widens_over: spring.number("widens_over", SHARE)?,
                end_lake: rivers.count_range("end_lake", (1, 128))?,
                bends: bends("bends")?,
                small_bends: bends("small_bends")?,
                depth: rivers.number("depth", BLOCKS)?,
                above_water: rivers.number("above_water", SHARE)?,
                rise: rivers.number("rise", SOME_BLOCKS)?,
                weirdness: rivers.number("weirdness", SHARE)?,
                // A river farther away than this is not known of.
                valley: rivers.number("valley", (1.0, rivers::REACH))?,
                away_from_ranges: rivers.number("away_from_ranges", FACTOR)?,
                beside: rivers.number("beside", BLOCKS)?,
            },
            lakes: PoolRules::read(&lakes)?,
            lake_deeper_every: lakes.number("deeper_every", SOME_BLOCKS)?,
            lake_slope: lakes.number("slope", FACTOR)?,
            lake_slope_high: lakes.number("slope_high", FACTOR)?,
            lake_high: lakes.number("high", (0.0, 255.0))?,
            oases: PoolRules::read(&oases)?,
            ring: oases.range("ring", BLOCKS)?,
            ring_cycle: cycle(&oases, "ring_cycle")?,
            lakes_below_temperature: given.number("lakes_below_temperature", NOISE)?,
            apart: given.number("apart", BLOCKS)?,
            from_river: given.number("from_river", SOME_BLOCKS)?,
            shore: given.number("shore", BLOCKS)?,
            bend_least: given.number("bend_least", SOME_BLOCKS)?,
            bend_each: given.number("bend_each", FACTOR)?,
            bend_most: given.number("bend_most", SOME_BLOCKS)?,
            above_water: given.number("above_water", SHARE)?,
            deeper_every: given.number("deeper_every", SOME_BLOCKS)?,
            outline_share: outline.number("share", SHARE)?,
            outline_cycle: cycle(&outline, "cycle")?,
            sandy_above: outline.number("sandy_above", NOISE)?,
        })
    }
}

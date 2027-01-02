//! What `caves.lua` says: the tunnels, ravines, caverns and mouths.

use super::super::Script;
use super::super::content::bad;
use super::land::{NOISE, SHARE};
use super::read::Part;
use crate::worldgen::caves::{MOST_LEVEL, MOST_PATH, MOST_STEPS_A_TURN, MOST_TURNS};

/// The most of anything that is one in so many.
const MOST_ONE_IN: i32 = 1_000_000;
/// The bounds of half a width or height, in blocks.
const HALF: (i32, i32) = (1, 64);
/// The levels in which something may be carved.
const LEVELS: (i32, i32) = (1, MOST_LEVEL);
/// The bounds of the sides of a box of cave noise.
const BOX: (i32, i32) = (1, 4096);

/// How a ravine winds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Winding {
    pub turns_one_in: u64,
    pub climbs_one_in: u64,
    pub steepest: i64,
}

impl Winding {
    fn read(part: &Part) -> mlua::Result<Winding> {
        Ok(Winding {
            turns_one_in: part.count("turns_one_in", (1, MOST_ONE_IN))?,
            climbs_one_in: part.count("climbs_one_in", (1, MOST_ONE_IN))?,
            steepest: part.count("steepest", (0, 8))?,
        })
    }
}

/// The bends of a tunnel or a mouth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bends {
    /// The sixteenths of a full turn in one bend.
    pub turns: (u64, u64),
    pub turns_for_half_width: f64,
    /// The steps from one of them to the next.
    pub steps: (u64, u64),
    pub steps_for_half_width: f64,
}

impl Bends {
    fn read(part: &Part) -> mlua::Result<Bends> {
        Ok(Bends {
            turns: part.count_range("turns", (1, MOST_TURNS))?,
            turns_for_half_width: part.number("turns_for_half_width", (0.0, 4.0))?,
            steps: part.count_range("steps", (1, MOST_STEPS_A_TURN))?,
            steps_for_half_width: part.number("steps_for_half_width", (0.0, 4.0))?,
        })
    }
}

/// The carved tunnels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TunnelRules {
    pub one_in_chunks: u64,
    pub length: (u64, u64),
    pub levels: (u64, u64),
    pub other_levels: (u64, u64),
    pub other_one_in: u64,
    pub half_width: (u64, u64),
    pub wide_half_width: (u64, u64),
    pub wide_one_in: u64,
    pub height_quarters: (u64, u64),
    pub most_half_height: f64,
    pub ends: f64,
    pub room_one_in: u64,
    pub room_across: (u64, u64),
    pub room_high: (u64, u64),
    pub bends: Bends,
    pub changes_after: (u64, u64),
    pub steepest: u64,
    pub swells: (f64, f64),
}

/// The ravines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RavineRules {
    pub one_in_chunks: u64,
    pub length: (u64, u64),
    pub levels: (u64, u64),
    pub half_width: (u64, u64),
    pub half_depth: (u64, u64),
    pub ends_width: f64,
    pub ends_depth: f64,
    pub winding: Winding,
    pub opens_within: f64,
    pub opens_least_depth: f64,
    pub opens_least_half_width: f64,
    pub opens_least_steps: usize,
    pub opens_from_water: f64,
}

/// The caverns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CavernRules {
    /// The sides of a box of its noise: across and up.
    pub cell: (u32, u32),
    pub levels: (i32, i32),
    pub above: f64,
    pub roof: i32,
}

/// The long thin caves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinRules {
    pub cell: (u32, u32),
    pub levels: (i32, i32),
    pub near: f64,
}

/// The mouths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouthRules {
    pub square: i32,
    pub tries: u32,
    pub radius: f64,
    pub falls: f64,
    pub bends: Bends,
    pub open_steps: i32,
    pub most_steps: i32,
    pub roof: i32,
    pub cave_size: usize,
}

/// The caves and ravines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaveRules {
    pub tunnels: TunnelRules,
    pub ravines: RavineRules,
    pub path_levels: (f64, f64),
    pub caverns: CavernRules,
    pub thin: ThinRules,
    pub mouths: MouthRules,
    pub roof: i32,
    pub lava_up_to: i32,
}

impl CaveRules {
    pub(super) fn read(_: &Script, given: &Part) -> mlua::Result<CaveRules> {
        let one_in = (1, MOST_ONE_IN);
        let length = (1, MOST_PATH);
        let (tunnels, ravines) = (given.part("tunnels")?, given.part("ravines")?);
        let (caverns, thin) = (given.part("caverns")?, given.part("thin_caves")?);
        let (mouths, opens) = (given.part("mouths")?, ravines.part("opens")?);
        let cell = |part: &Part| {
            Ok::<_, mlua::Error>((part.count("wide", BOX)?, part.count("high", BOX)?))
        };
        let rules = CaveRules {
            tunnels: TunnelRules {
                one_in_chunks: tunnels.count("one_in_chunks", one_in)?,
                length: tunnels.count_range("length", length)?,
                levels: tunnels.count_range("levels", LEVELS)?,
                other_levels: tunnels.count_range("other_levels", LEVELS)?,
                other_one_in: tunnels.count("other_one_in", one_in)?,
                half_width: tunnels.count_range("half_width", HALF)?,
                wide_half_width: tunnels.count_range("wide_half_width", HALF)?,
                wide_one_in: tunnels.count("wide_one_in", one_in)?,
                height_quarters: tunnels.count_range("height_quarters", (1, 16))?,
                most_half_height: tunnels.number("most_half_height", (1.0, 64.0))?,
                ends: tunnels.number("ends", SHARE)?,
                room_one_in: tunnels.count("room_one_in", one_in)?,
                room_across: tunnels.count_range("room_across", HALF)?,
                room_high: tunnels.count_range("room_high", HALF)?,
                bends: Bends::read(&tunnels.part("bends")?)?,
                changes_after: tunnels.count_range("changes_after", length)?,
                steepest: tunnels.count("steepest", (1, 8))?,
                swells: {
                    let swells = tunnels.part("swells")?;
                    (
                        swells.number("least", (0.1, 1.0))?,
                        swells.number("most", (1.0, 4.0))?,
                    )
                },
            },
            ravines: RavineRules {
                one_in_chunks: ravines.count("one_in_chunks", one_in)?,
                length: ravines.count_range("length", length)?,
                levels: ravines.count_range("levels", LEVELS)?,
                half_width: ravines.count_range("half_width", HALF)?,
                half_depth: ravines.count_range("half_depth", HALF)?,
                ends_width: ravines.number("ends_width", SHARE)?,
                ends_depth: ravines.number("ends_depth", SHARE)?,
                winding: Winding::read(&ravines)?,
                opens_within: opens.number("within", (0.0, 255.0))?,
                opens_least_depth: opens.number("least_depth", (0.0, 255.0))?,
                opens_least_half_width: opens.number("least_half_width", (0.0, 64.0))?,
                opens_least_steps: opens.count("least_steps", (1, MOST_PATH))?,
                opens_from_water: opens.number("from_water", (0.0, 64.0))?,
            },
            path_levels: given.range("path_levels", (1.0, f64::from(MOST_LEVEL)))?,
            caverns: CavernRules {
                cell: cell(&caverns)?,
                levels: caverns.count_range("levels", LEVELS)?,
                above: caverns.number("above", NOISE)?,
                roof: caverns.count("roof", (0, 255))?,
            },
            thin: ThinRules {
                cell: cell(&thin)?,
                levels: thin.count_range("levels", LEVELS)?,
                near: thin.number("near", SHARE)?,
            },
            mouths: MouthRules {
                square: mouths.count("square", (16, 4096))?,
                tries: mouths.count("tries", (0, 1024))?,
                // As far as the squares around a chunk are looked through for it.
                radius: mouths.number("radius", (1.0, 3.0))?,
                falls: mouths.number("falls", (0.0, 4.0))?,
                bends: Bends::read(&mouths.part("bends")?)?,
                open_steps: mouths.count("open_steps", (0, MOST_PATH))?,
                most_steps: mouths.count("most_steps", (1, MOST_PATH))?,
                roof: mouths.count("roof", (0, 64))?,
                cave_size: mouths.count("cave_size", (1, 4096))?,
            },
            roof: given.count("roof", (0, 255))?,
            lava_up_to: given.count("lava_up_to", (0, MOST_LEVEL))?,
        };
        // Each chunk looks for paths only so many chunks away.
        let (tunnels, ravines) = (&rules.tunnels, &rules.ravines);
        for (name, long, wide) in [
            (
                "tunnels",
                tunnels.length.1,
                tunnels.half_width.1.max(tunnels.wide_half_width.1),
            ),
            ("ravines", ravines.length.1, ravines.half_width.1),
        ] {
            if long + wide > MOST_PATH as u64 {
                return Err(bad(format!(
                    "the longest and widest of {name} reach farther than {MOST_PATH} blocks"
                )));
            }
        }
        Ok(rules)
    }
}

//! What `trees.lua` says: how trees are shaped and where they grow. The crown of every shape, with
//! each height its trunk can have, is asked for once.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use mlua::Table;

use super::super::Script;
use super::super::content::bad;
use super::biome_named;
use super::land::{MOST_CYCLE, NOISE, SHARE};
use super::read::Part;
use crate::blocks::tree_type::TreeType;
use crate::worldgen::Biome;
use crate::worldgen::features::trees::{SHAPES, Shape};

/// The most of anything that is one in so many.
const MOST_ONE_IN: i32 = 1_000_000;
/// The highest trunk and the widest crown.
const MOST_TRUNK: i32 = 64;
const MOST_CROWN: i32 = 12;
/// The most trees in a chunk of open land.
const MOST_TREES: f64 = 256.0;

/// One layer of a crown: its level above the lowest log, and four times the square of how far from
/// the middle of the trunk its leaves are at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layer {
    pub level: i32,
    pub within: i32,
}

/// How the trees of a biome grow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grow {
    /// A wood with dense parts, thin parts and clearings.
    Wood,
    /// Single trees and small groups, about so many in a chunk.
    Open(f64),
}

/// The trees of one biome.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiomeTrees {
    /// `None` where no tree grows.
    pub grow: Option<Grow>,
    /// The share of each tree type, in eighths, in the order of [`TreeType::ALL`]; they add up to
    /// 8, or are all 0.
    pub eighths: [u32; TreeType::ALL.len()],
    pub towering_one_in: Option<u64>,
    /// Trees grow only on ground below this level.
    pub line: Option<i32>,
    /// From this level up to the line, trees grow ever fewer.
    pub thin_from: Option<i32>,
}

impl BiomeTrees {
    const NONE: BiomeTrees = BiomeTrees {
        grow: None,
        eighths: [0; TreeType::ALL.len()],
        towering_one_in: None,
        line: None,
        thin_from: None,
    };

    fn read(part: &Part) -> mlua::Result<BiomeTrees> {
        let grow = match part.text("grow")?.as_str() {
            "wood" => Grow::Wood,
            "open" => Grow::Open(part.number("per_chunk", (0.0, MOST_TREES))?),
            other => return Err(bad(format!("`{other}` is not a way trees grow"))),
        };
        let mix = part.part("mix")?;
        for name in mix.keys()? {
            tree_named(&name)?;
        }
        let mut eighths = [0; TreeType::ALL.len()];
        for (tree, share) in TreeType::ALL.into_iter().zip(&mut eighths) {
            *share = (mix.optional_count(tree.state_value(), (0, 8))?).unwrap_or(0);
        }
        if eighths.iter().sum::<u32>() != 8 {
            return Err(bad("a mix of trees must add up to 8"));
        }
        let levels = (1, 255);
        let trees = BiomeTrees {
            grow: Some(grow),
            eighths,
            towering_one_in: part.optional_count("towering_one_in", (1, MOST_ONE_IN))?,
            line: part.optional_count("line", levels)?,
            thin_from: part.optional_count("thin_from", levels)?,
        };
        match (trees.thin_from, trees.line) {
            (Some(_), None) => Err(bad("trees that thin out need a line")),
            (Some(from), Some(line)) if from >= line => {
                Err(bad("trees must thin out below their line"))
            }
            _ => Ok(trees),
        }
    }

    /// How much of its trees the biome keeps on ground at the level `surface`: all of them, or ever
    /// fewer up to the line and none from there on.
    pub fn share_at_height(&self, surface: i32) -> f64 {
        match (self.line, self.thin_from) {
            (Some(line), _) if surface >= line => 0.0,
            (Some(line), Some(from)) if surface > from => {
                f64::from(line - surface) / f64::from(line - from)
            }
            _ => 1.0,
        }
    }
}

/// The dense and thin parts of a wood.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WoodRules {
    /// The chance of a column to start a tree in the thinnest and in the densest part.
    pub chance: (f64, f64),
    pub density: (f64, f64),
    pub cycle: u32,
    pub clearing: (f64, f64),
    pub clearing_cycle: u32,
}

/// The single trees and groups of open land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenRules {
    pub single: f64,
    pub group: f64,
    pub groups: (f64, f64),
    pub cycle: u32,
}

/// The trees.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeRules {
    shapes: [[Shape; SHAPES]; TreeType::ALL.len()],
    /// The layers of each crown, by the tree with the height its trunk has.
    crowns: HashMap<(TreeType, Shape), Vec<Layer>>,
    /// The logs a trunk is shorter or longer than its shape.
    pub trunk_varies: (i32, i32),
    /// For the thin side of a crown and its full side.
    pub missing_one_in: (u64, u64),
    pub extra_one_in: (u64, u64),
    pub towering_logs: i32,
    /// By the biome's place in [`Biome::ALL`].
    biomes: [BiomeTrees; Biome::ALL.len()],
    pub wood: WoodRules,
    pub open: OpenRules,
    pub border: i32,
    pub too_close: i32,
    pub too_close_thick: i32,
    pub ground: Vec<&'static str>,
}

/// The tree type the scripts call `name`.
fn tree_named(name: &str) -> mlua::Result<TreeType> {
    TreeType::from_state_value(name).ok_or_else(|| bad(format!("`{name}` is not a tree type")))
}

fn shapes_of(shapes: &Part, tree: TreeType) -> mlua::Result<[Shape; SHAPES]> {
    let name = tree.state_value();
    let mut all = Vec::with_capacity(SHAPES);
    for shape in shapes.list(name, (SHAPES, SHAPES))? {
        all.push(Shape {
            trunk: shape.count("trunk", (2, MOST_TRUNK))?,
            crown: shape.count("crown", (1, MOST_CROWN))?,
            thick: shape.flag("thick")?,
        });
    }
    if all.iter().all(|shape| shape.thick) {
        return Err(bad(format!("{name} needs a shape that is not thick")));
    }
    // The list has this many.
    all.try_into()
        .map_err(|_| bad(format!("{name} needs {SHAPES} shapes")))
}

/// The layers of the crown of a tree with the trunk and crown `shape`.
fn crown(script: &Script, tree: TreeType, shape: Shape, rules: &Part) -> mlua::Result<Vec<Layer>> {
    let asked = (tree.state_value(), shape.trunk, shape.crown, shape.thick);
    let given: Table = (script.call("crown", asked)).map_err(|error| bad(error.message))?;
    let highest = shape.trunk + shape.crown;
    // Four times the square of the distance to the farthest corner.
    let farthest = 8 * (shape.crown + 1) * (shape.crown + 1);
    (rules.beside(given, "crown").items((1, 128))?.iter())
        .map(|layer| {
            Ok(Layer {
                level: layer.count("level", (1, highest))?,
                within: layer.count("within", (0, 2 * farthest))?,
            })
        })
        .collect()
}

impl TreeRules {
    pub(super) fn read(script: &Script, given: &Part) -> mlua::Result<TreeRules> {
        let mut shapes = [[Shape::default(); SHAPES]; TreeType::ALL.len()];
        let of_trees = given.part("shapes")?;
        for (tree, own) in TreeType::ALL.into_iter().zip(&mut shapes) {
            *own = shapes_of(&of_trees, tree)?;
        }
        let varies = given.part("varies")?;
        let trunk_varies: (i32, i32) = varies.count_range("trunk", (-1, 8))?;
        let towering_logs = given.count("towering_logs", (0, 32))?;
        let mut crowns = HashMap::new();
        for (tree, own) in TreeType::ALL.into_iter().zip(shapes) {
            for shape in own {
                for more in (trunk_varies.0..=trunk_varies.1).chain([0, towering_logs]) {
                    let trunk = shape.trunk + more;
                    let shape = Shape { trunk, ..shape };
                    if let Entry::Vacant(place) = crowns.entry((tree, shape)) {
                        place.insert(crown(script, tree, shape, given)?);
                    }
                }
            }
        }
        let mut biomes = [BiomeTrees::NONE; Biome::ALL.len()];
        let of_biomes = given.part("biomes")?;
        for name in of_biomes.keys()? {
            biomes[biome_named(&name)? as usize] = BiomeTrees::read(&of_biomes.part(&name)?)?;
        }
        let one_in = (1, MOST_ONE_IN);
        let cycle = (1, MOST_CYCLE);
        let (wood, open) = (given.part("wood")?, given.part("open")?);
        let (too_close, too_close_thick) = given.count_range("too_close", (0, 64))?;
        Ok(TreeRules {
            shapes,
            crowns,
            trunk_varies,
            missing_one_in: varies.counts("missing_one_in", one_in)?,
            extra_one_in: varies.counts("extra_one_in", one_in)?,
            towering_logs,
            biomes,
            wood: WoodRules {
                chance: wood.range("chance", SHARE)?,
                density: wood.rise("density", NOISE)?,
                cycle: wood.count("cycle", cycle)?,
                clearing: wood.rise("clearing", NOISE)?,
                clearing_cycle: wood.count("clearing_cycle", cycle)?,
            },
            open: OpenRules {
                single: open.number("single", SHARE)?,
                group: open.number("group", SHARE)?,
                groups: open.rise("groups", NOISE)?,
                cycle: open.count("cycle", cycle)?,
            },
            border: given.count("border", (0, 256))?,
            too_close,
            too_close_thick,
            ground: given.blocks("ground")?,
        })
    }

    /// The four shapes of `tree`, from small to large.
    pub fn shapes(&self, tree: TreeType) -> [Shape; SHAPES] {
        self.shapes[tree as usize]
    }

    /// The layers of the crown of a tree of the shape `shape`, whose trunk is as high as this tree's.
    pub fn crown(&self, tree: TreeType, shape: Shape) -> &[Layer] {
        self.crowns.get(&(tree, shape)).map_or(&[], Vec::as_slice)
    }

    /// The trees of `biome`.
    pub fn of(&self, biome: Biome) -> &BiomeTrees {
        &self.biomes[biome as usize]
    }

    /// The greatest chance any column has to start a tree.
    pub fn most_chance(&self) -> f64 {
        let most_open = self.open.single + self.open.group;
        (self.biomes.iter().filter_map(|trees| trees.grow))
            .map(|grow| match grow {
                Grow::Wood => self.wood.chance.1,
                Grow::Open(per_chunk) => most_open * per_chunk,
            })
            .fold(0.0, f64::max)
    }

    /// How far the widest crown of any shape reaches from the column of its foot, with a leaf that
    /// stands out, and so how far around a chunk its trees are looked for.
    pub fn widest_crown(&self) -> i32 {
        let shapes = self.shapes.iter().flatten();
        shapes
            .map(|shape| shape.crown + i32::from(shape.thick) + 1)
            .max()
            .unwrap_or(0)
    }
}

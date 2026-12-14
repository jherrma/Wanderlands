//! Trees: their shapes, and where world generation grows them
//! (`specification/BIOMES.md`, Tree types; `game-mechanics/BIOMES.md`, Tree
//! types, Trees per biome; issue #67).
//!
//! Each tree type has four shapes that differ in trunk height and crown
//! size. A sapling grows into one of the four shapes of its own type; the
//! shape asks for no biome, so a sapling grows wherever it is planted on
//! suitable ground (`specification/BIOMES.md`: a planted tree does not need
//! its home biome).
//!
//! Where trees stand: the land is split into cells of [`CELL`] by [`CELL`]
//! columns. Each cell holds at most one tree, at a column of the cell, and
//! whether it does is drawn from a stream of the seed named for that cell
//! alone, with the chance its biome's row of [`biome_trees`] gives. So a
//! tree depends only on the seed and its cell, and every chunk that a tree
//! reaches into works out the same tree. Each chunk looks at the cells
//! around it, as far as the widest crown reaches, and writes only its own
//! columns and only into air, so a tree crossing a chunk border is the same
//! from both chunks.

use std::collections::{HashMap, HashSet};

use bevy::math::{IVec2, IVec3};

use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::tree_type::TreeType;

use super::super::biome::Biome;
use super::super::caves::Caves;
use super::super::seed::WorldSeed;
use super::super::terrain::{SEA_LEVEL, Terrain};

/// The dirt id (`game-mechanics/BLOCKS.md`, Ids).
const DIRT_ID: &str = "wanderlands:dirt";

/// The blocks a tree stands on: grass block or dirt (issue #67; a sapling
/// can be planted on the same, `specification/BLOCKS.md`, Sapling).
pub const GROUND_IDS: [&str; 2] = [GRASS_BLOCK_ID, DIRT_ID];

/// The side of a placement cell, in columns: a chunk of 16 by 16 holds 16
/// cells. Default chosen.
pub const CELL: i32 = 4;
/// A tree stands at one of the first `SPOTS` columns of its cell along each
/// axis, so two trunks always have at least one column between them.
/// Default chosen.
const SPOTS: i32 = CELL - 1;

/// The highest level of the world (`game-mechanics/WORLD.md`, World height).
const HIGHEST_LEVEL: i32 = 255;

/// One block of a tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Log,
    Leaves,
}

impl Part {
    /// The block id of the part.
    pub fn id(self) -> &'static str {
        match self {
            Part::Log => WoodKind::Log.id(),
            Part::Leaves => leaves::ID,
        }
    }
}

/// How a tree type's crown is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Crown {
    /// A round ball around the top of the trunk (the oak).
    Round,
    /// A narrow, tall crown (the birch).
    Narrow,
    /// A wide, flat dome (the beech).
    Broad,
    /// A cone of rings that grow wider downwards (the pine).
    Cone,
}

/// One shape of a tree type: the height of its trunk and the radius of its
/// crown, both in blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub trunk: i32,
    pub crown: i32,
}

const fn shape(trunk: i32, crown: i32) -> Shape {
    Shape { trunk, crown }
}

/// The four shapes of each tree type, from small to large (issue #67: four
/// shapes per tree type that vary in trunk height and crown size). Defaults
/// chosen: the game spec gives no sizes.
pub fn shapes(tree: TreeType) -> [Shape; 4] {
    match tree {
        TreeType::Oak => [shape(4, 2), shape(5, 2), shape(6, 3), shape(7, 3)],
        TreeType::Birch => [shape(5, 1), shape(6, 1), shape(7, 2), shape(8, 2)],
        TreeType::Beech => [shape(4, 2), shape(5, 3), shape(6, 3), shape(7, 4)],
        TreeType::Pine => [shape(6, 2), shape(7, 2), shape(9, 3), shape(11, 3)],
    }
}

fn crown_of(tree: TreeType) -> Crown {
    match tree {
        TreeType::Oak => Crown::Round,
        TreeType::Birch => Crown::Narrow,
        TreeType::Beech => Crown::Broad,
        TreeType::Pine => Crown::Cone,
    }
}

/// The widest crown radius of any shape: how far a tree reaches from its
/// trunk, and so how far around a chunk its trees are looked for.
pub fn widest_crown() -> i32 {
    TreeType::ALL
        .iter()
        .flat_map(|&tree| shapes(tree))
        .map(|shape| shape.crown)
        .max()
        .unwrap_or(0)
}

/// The blocks of one tree, each with its place relative to the trunk's
/// lowest log, which stands at (0, 0, 0) on the ground. The leaves come
/// first and the logs last, and a log takes the place of a leaf.
pub fn tree_blocks(tree: TreeType, shape: Shape) -> Vec<(IVec3, Part)> {
    let Shape { trunk, crown: r } = shape;
    let top = trunk - 1;
    let mut leaves: Vec<IVec3> = Vec::new();
    let mut disc = |y: i32, inside: &dyn Fn(i32, i32) -> bool| {
        for dz in -r..=r {
            for dx in -r..=r {
                if inside(dx, dz) {
                    leaves.push(IVec3::new(dx, y, dz));
                }
            }
        }
    };
    match crown_of(tree) {
        Crown::Round => {
            // A ball around the top of the trunk, its lowest layer cut off.
            for dy in (1 - r)..=r {
                disc(top + dy, &|dx, dz| dx * dx + dz * dz + dy * dy <= r * r + 1);
            }
        }
        Crown::Narrow => {
            // Taller than wide: r across, r + 2 up and down.
            let up = r + 2;
            for dy in (1 - up)..=1 {
                disc(top + dy, &|dx, dz| {
                    (dx * dx + dz * dz) * up * up + dy * dy * r * r <= r * r * up * up + r
                });
            }
        }
        Crown::Broad => {
            // A flat dome: two layers at full width, narrower above.
            for dy in -1..=2 {
                let radius = if dy <= 0 { r } else { r - dy };
                disc(top + dy, &|dx, dz| {
                    dx * dx + dz * dz <= radius * radius + radius / 2
                });
            }
        }
        Crown::Cone => {
            // Rings from a tip above the trunk down to near the ground,
            // wider downwards, every third ring set back.
            let lowest = (trunk - 2 * r - 4).max(2);
            for (depth, y) in (lowest..=trunk).rev().enumerate() {
                let depth = depth as i32;
                let mut radius = ((depth + 1) / 2).min(r);
                if depth >= 3 && depth % 3 == 0 {
                    radius -= 1;
                }
                disc(y, &|dx, dz| {
                    dx * dx + dz * dz <= radius * radius + radius / 2
                });
            }
        }
    }
    let logs = (0..trunk).map(|y| IVec3::new(0, y, 0));
    let mut blocks: Vec<(IVec3, Part)> = leaves
        .into_iter()
        .filter(|pos| !(pos.x == 0 && pos.z == 0 && pos.y < trunk))
        .map(|pos| (pos, Part::Leaves))
        .collect();
    blocks.extend(logs.map(|pos| (pos, Part::Log)));
    blocks
}

/// The tree a sapling of type `tree` grows into, for one random draw: one of
/// the four shapes of its type. No biome is asked.
pub fn sapling_tree(tree: TreeType, draw: u64) -> Vec<(IVec3, Part)> {
    let all = shapes(tree);
    let shape = all[(draw % all.len() as u64) as usize];
    tree_blocks(tree, shape)
}

/// The trees of one biome when the world is made (`game-mechanics/BIOMES.md`,
/// Trees per biome).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BiomeTrees {
    /// Trees per chunk of 16 by 16 columns, in quarters of a tree.
    pub quarters_per_chunk: u32,
    /// The share of each tree type, in eighths, in the order oak, birch,
    /// beech, pine; the shares add up to 8, or are all 0.
    pub eighths: [u32; 4],
    /// Trees grow only on ground below this level; `None` for no limit.
    pub tree_line: Option<i32>,
    /// From this level up to the tree line, trees grow ever fewer, down to
    /// none at the tree line; `None` for no thinning.
    pub thin_from: Option<i32>,
}

/// The level at and above which no tree grows in the mountains: below the
/// snow line, the low slopes (`game-mechanics/BIOMES.md`, Trees per biome).
pub const MOUNTAIN_TREE_LINE: i32 = 112;
/// The level from which mountain trees grow fewer with height, down to none
/// at the tree line (issue #67: mountain trees thin out with height and
/// stop). Default chosen: the game spec gives only the tree line.
pub const MOUNTAIN_THIN_FROM: i32 = 80;

/// The trees of each biome. Plains: oak, birch and beech (issue #67, which
/// adds the beech to the game spec's oak and birch); forest: oak, beech and
/// birch; conifer forest and the low mountain slopes: pine only; desert and
/// ocean: none. Numbers from `game-mechanics/BIOMES.md`, Trees per biome;
/// the plains' share of beech is a default chosen.
pub fn biome_trees(biome: Biome) -> BiomeTrees {
    const NONE: BiomeTrees = BiomeTrees {
        quarters_per_chunk: 0,
        eighths: [0; 4],
        tree_line: None,
        thin_from: None,
    };
    match biome {
        Biome::Plains => BiomeTrees {
            quarters_per_chunk: 1,
            eighths: [4, 2, 2, 0],
            ..NONE
        },
        Biome::Forest => BiomeTrees {
            quarters_per_chunk: 32,
            eighths: [3, 2, 3, 0],
            ..NONE
        },
        Biome::ConiferForest => BiomeTrees {
            quarters_per_chunk: 32,
            eighths: [0, 0, 0, 8],
            ..NONE
        },
        Biome::Mountains => BiomeTrees {
            quarters_per_chunk: 4,
            eighths: [0, 0, 0, 8],
            tree_line: Some(MOUNTAIN_TREE_LINE),
            thin_from: Some(MOUNTAIN_THIN_FROM),
        },
        Biome::Desert | Biome::Ocean => NONE,
    }
}

/// The order of the tree types in [`BiomeTrees::eighths`].
const MIX_ORDER: [TreeType; 4] = [
    TreeType::Oak,
    TreeType::Birch,
    TreeType::Beech,
    TreeType::Pine,
];

/// The chance that a cell of biome `biome` whose spot lies at level
/// `surface` holds a tree, as (numerator, denominator).
pub fn cell_chance(biome: Biome, surface: i32) -> (u64, u64) {
    let rule = biome_trees(biome);
    let cells_per_chunk = (16 / CELL * 16 / CELL) as u64;
    let per_cell = (u64::from(rule.quarters_per_chunk), 4 * cells_per_chunk);
    match (rule.tree_line, rule.thin_from) {
        (Some(line), _) if surface >= line => (0, 1),
        (Some(line), Some(from)) if surface > from => {
            let span = (line - from) as u64;
            let left = (line - surface) as u64;
            (per_cell.0 * left, per_cell.1 * span)
        }
        _ => per_cell,
    }
}

/// A tree that world generation grows: where its trunk stands, its type and
/// its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacedTree {
    /// The place of the lowest log, one above the ground.
    pub foot: IVec3,
    pub tree: TreeType,
    pub shape: Shape,
}

/// The cell that holds a column.
pub fn cell_of(column: IVec2) -> IVec2 {
    column.div_euclid(IVec2::splat(CELL))
}

/// Finds the trees of the world: one look at each cell.
pub struct Grove<'a> {
    seed: WorldSeed,
    terrain: &'a Terrain,
    caves: Caves,
}

impl<'a> Grove<'a> {
    /// The trees of the world with seed `seed`, around the given cells. The
    /// caves are worked out for these cells, so a cave that opens at a
    /// tree's foot keeps the tree away.
    pub fn new(seed: WorldSeed, terrain: &'a Terrain, cells: &[IVec2]) -> Self {
        let spots: Vec<IVec2> = cells
            .iter()
            .flat_map(|&cell| [cell * CELL, cell * CELL + IVec2::splat(SPOTS - 1)])
            .collect();
        Self {
            seed,
            terrain,
            caves: Caves::new(seed, &spots),
        }
    }

    /// The column a cell's tree would stand at, and the random numbers for
    /// the tree, drawn from the cell's own stream.
    fn draws(&self, cell: IVec2) -> (IVec2, [u64; 3]) {
        let mut stream = self.seed.stream_at("trees", cell.x, cell.y);
        let dx = (stream.next_u64() % SPOTS as u64) as i32;
        let dz = (stream.next_u64() % SPOTS as u64) as i32;
        let draws = [stream.next_u64(), stream.next_u64(), stream.next_u64()];
        (cell * CELL + IVec2::new(dx, dz), draws)
    }

    /// The column a cell's tree would stand at and the biome there, whether
    /// or not a tree grows.
    pub fn spot(&self, cell: IVec2) -> (IVec2, Biome) {
        let (column, _) = self.draws(cell);
        (column, self.terrain.column(column).biome)
    }

    /// The tree that grows in a cell, if one does.
    pub fn tree_in(&mut self, cell: IVec2) -> Option<PlacedTree> {
        let (column, [chance, kind, form]) = self.draws(cell);
        let land = self.terrain.column(column);
        let (numerator, denominator) = cell_chance(land.biome, land.surface);
        if numerator == 0 || chance % denominator >= numerator {
            return None;
        }
        // On dry ground of grass block or dirt only: never on sand, so never
        // on the shore, and never under water.
        let (top, _) = self.terrain.surface_blocks(column, land);
        if !land.is_dry() || !GROUND_IDS.contains(&top) {
            return None;
        }
        let rule = biome_trees(land.biome);
        let mut pick = (kind % 8) as u32;
        let tree = MIX_ORDER
            .iter()
            .zip(rule.eighths)
            .find_map(|(&tree, share)| {
                if pick < share {
                    Some(tree)
                } else {
                    pick -= share;
                    None
                }
            })?;
        let all = shapes(tree);
        let shape = all[(form % all.len() as u64) as usize];
        let foot = IVec3::new(column.x, land.surface + 1, column.y);
        let tallest = tree_blocks(tree, shape)
            .iter()
            .map(|(pos, _)| pos.y)
            .max()
            .unwrap_or(0);
        if foot.y + tallest > HIGHEST_LEVEL {
            return None;
        }
        // A cave that opened the ground under the trunk leaves no ground.
        if self
            .caves
            .carves(IVec3::new(column.x, land.surface, column.y), land)
        {
            return None;
        }
        Some(PlacedTree { foot, tree, shape })
    }
}

/// Writes the trees that reach the given columns: hands `put` each log and
/// leaves block that falls in one of the columns and in air there (above
/// the land and above the water), with its tree type. All leaves come before
/// all logs, and the trees in a fixed order of their cells, so where two
/// trees meet the result is the same whichever chunk writes it.
pub fn write_trees(
    seed: WorldSeed,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str, TreeType),
) {
    let (Some(min), Some(max)) = (
        columns.iter().copied().reduce(IVec2::min),
        columns.iter().copied().reduce(IVec2::max),
    ) else {
        return;
    };
    let reach = widest_crown();
    let first = cell_of(min.saturating_sub(IVec2::splat(reach)));
    let last = cell_of(max.saturating_add(IVec2::splat(reach)));
    let cells: Vec<IVec2> = (first.y..=last.y)
        .flat_map(|z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
        .collect();
    let terrain = Terrain::new(seed);
    let mut grove = Grove::new(seed, &terrain, &cells);
    let wanted: HashSet<IVec2> = columns.iter().copied().collect();
    let mut surfaces: HashMap<IVec2, i32> = HashMap::new();
    let mut leaves = Vec::new();
    let mut logs = Vec::new();
    for cell in cells {
        let Some(placed) = grove.tree_in(cell) else {
            continue;
        };
        for (offset, part) in tree_blocks(placed.tree, placed.shape) {
            // A block beyond the end of the coordinates is left out.
            let (Some(x), Some(y), Some(z)) = (
                placed.foot.x.checked_add(offset.x),
                placed.foot.y.checked_add(offset.y),
                placed.foot.z.checked_add(offset.z),
            ) else {
                continue;
            };
            let pos = IVec3::new(x, y, z);
            let column = IVec2::new(pos.x, pos.z);
            if !wanted.contains(&column) {
                continue;
            }
            let surface = *surfaces
                .entry(column)
                .or_insert_with(|| terrain.column(column).surface);
            if pos.y <= surface || pos.y <= SEA_LEVEL || pos.y > HIGHEST_LEVEL {
                continue;
            }
            match part {
                Part::Leaves => leaves.push((pos, placed.tree)),
                Part::Log => logs.push((pos, placed.tree)),
            }
        }
    }
    for (pos, tree) in leaves {
        put(pos, Part::Leaves.id(), tree);
    }
    for (pos, tree) in logs {
        put(pos, Part::Log.id(), tree);
    }
}

#[cfg(test)]
mod tests;

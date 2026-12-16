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
use super::super::terrain::{Column, Terrain};
use super::super::tuning::{AS_SPEC, Tuning};
use super::plants::write_plants_tuned;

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
/// crown, both in blocks, and whether its trunk is two logs wide and two
/// deep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub trunk: i32,
    pub crown: i32,
    pub thick: bool,
}

const fn shape(trunk: i32, crown: i32) -> Shape {
    Shape {
        trunk,
        crown,
        thick: false,
    }
}

const fn thick(trunk: i32, crown: i32) -> Shape {
    Shape {
        trunk,
        crown,
        thick: true,
    }
}

/// The four shapes of each tree type, from small to large (issue #67: four
/// shapes per tree type that vary in trunk height and crown size; issue
/// #521: fuller crowns, and a trunk two by two for the largest oak, beech
/// and pine). Starting values from `game-mechanics/BIOMES.md`, Tree shapes.
pub fn shapes(tree: TreeType) -> [Shape; 4] {
    match tree {
        TreeType::Oak => [shape(5, 2), shape(6, 3), shape(7, 3), thick(9, 4)],
        TreeType::Birch => [shape(6, 2), shape(7, 2), shape(8, 3), shape(9, 3)],
        TreeType::Beech => [shape(5, 3), shape(6, 3), shape(7, 4), thick(8, 4)],
        TreeType::Pine => [shape(7, 2), shape(9, 3), shape(11, 3), thick(13, 4)],
    }
}

/// The columns of a shape's trunk, relative to the column of its foot: one,
/// or two by two towards +x and +z.
pub fn trunk_columns(shape: Shape) -> &'static [IVec2] {
    const ONE: [IVec2; 1] = [IVec2::ZERO];
    const FOUR: [IVec2; 4] = [
        IVec2::new(0, 0),
        IVec2::new(1, 0),
        IVec2::new(0, 1),
        IVec2::new(1, 1),
    ];
    if shape.thick { &FOUR } else { &ONE }
}

fn crown_of(tree: TreeType) -> Crown {
    match tree {
        TreeType::Oak => Crown::Round,
        TreeType::Birch => Crown::Narrow,
        TreeType::Beech => Crown::Broad,
        TreeType::Pine => Crown::Cone,
    }
}

/// How far the widest crown of any shape reaches from the column of its
/// foot, and so how far around a chunk its trees are looked for.
pub fn widest_crown() -> i32 {
    TreeType::ALL
        .iter()
        .flat_map(|&tree| shapes(tree))
        .map(|shape| shape.crown + i32::from(shape.thick))
        .max()
        .unwrap_or(0)
}

/// The blocks of one tree, each with its place relative to the trunk's
/// lowest log, which stands at (0, 0, 0) on the ground; a trunk two by two
/// reaches towards +x and +z, and its crown is centred on it. The trunk runs
/// up into the crown. The leaves come first and the logs last, and a log
/// takes the place of a leaf.
pub fn tree_blocks(tree: TreeType, shape: Shape) -> Vec<(IVec3, Part)> {
    let Shape {
        trunk, crown: r, ..
    } = shape;
    let t = i32::from(shape.thick);
    let top = trunk - 1;
    let mut leaves: Vec<IVec3> = Vec::new();
    // A layer of leaves at level `y`: `inside` gets four times the squared
    // horizontal distance from the trunk's axis, so that the axis of a trunk
    // two by two, between four columns, has whole coordinates. A trunk two by
    // two always keeps the four columns around its axis.
    let mut disc = |y: i32, inside: &dyn Fn(i32) -> bool| {
        for dz in -r..=r + t {
            for dx in -r..=r + t {
                let (ex, ez) = (2 * dx - t, 2 * dz - t);
                let d4 = ex * ex + ez * ez;
                if inside(d4) || d4 <= 2 * t {
                    leaves.push(IVec3::new(dx, y, dz));
                }
            }
        }
    };
    // Four times the squared distance from the axis that a layer of radius
    // `radius` reaches; around a trunk two by two, half a block more, so
    // that the layer reaches `radius` out from the trunk on every side.
    let full = |radius: i32| 4 * (radius * radius + radius) + t * (4 * radius + 3);
    match crown_of(tree) {
        Crown::Round => {
            // A ball around the upper trunk, its lowest layer cut off.
            let centre = if r <= 2 { top } else { top - 1 };
            for dy in (1 - r)..=r {
                disc(centre + dy, &|d4| d4 + 4 * dy * dy <= full(r));
            }
        }
        Crown::Narrow => {
            // Taller than wide: r across, r + 2 up and down.
            let up = r + 2;
            let centre = top - 1;
            for dy in (3 - up)..=2 {
                disc(centre + dy, &|d4| {
                    d4 * up * up + 4 * dy * dy * r * r <= 4 * (r * r * up * up + r * up)
                });
            }
        }
        Crown::Broad => {
            // A wide, flat dome: two layers at full width, narrower below
            // and above.
            for dy in -2..=2 {
                let radius = match dy {
                    -1 | 0 => r,
                    -2 | 1 => r - 1,
                    _ => (r - 2).max(1),
                };
                disc(top + dy, &|d4| d4 <= full(radius));
            }
        }
        Crown::Cone => {
            // Rings from a tip above the trunk down low on the trunk, wider
            // downwards, every third ring set back.
            let lowest = (trunk - 3 * r).max(2);
            for (depth, y) in (lowest..=trunk + 1).rev().enumerate() {
                let depth = depth as i32;
                let mut radius = ((depth + 1) / 2).min(r);
                if depth >= 3 && depth % 3 == 0 {
                    radius -= 1;
                }
                disc(y, &|d4| d4 <= full(radius));
            }
        }
    }
    let columns = trunk_columns(shape);
    let in_trunk = |pos: IVec3| pos.y < trunk && columns.contains(&IVec2::new(pos.x, pos.z));
    let mut blocks: Vec<(IVec3, Part)> = leaves
        .into_iter()
        .filter(|&pos| !in_trunk(pos))
        .map(|pos| (pos, Part::Leaves))
        .collect();
    blocks.extend(
        (0..trunk)
            .flat_map(|y| columns.iter().map(move |c| IVec3::new(c.x, y, c.y)))
            .map(|pos| (pos, Part::Log)),
    );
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
            quarters_per_chunk: 4,
            eighths: [4, 2, 2, 0],
            ..NONE
        },
        Biome::Forest => BiomeTrees {
            quarters_per_chunk: 48,
            eighths: [3, 2, 3, 0],
            ..NONE
        },
        Biome::ConiferForest => BiomeTrees {
            quarters_per_chunk: 48,
            eighths: [0, 0, 0, 8],
            ..NONE
        },
        Biome::Mountains => BiomeTrees {
            quarters_per_chunk: 8,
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
            caves: Caves::tuned(seed, terrain.tuning(), &spots),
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

    /// Whether a trunk two by two with its foot column at `column` fits in
    /// `cell`: its far columns stay inside the spots of the cell, and each of
    /// its other three columns is dry ground of grass block or dirt at the
    /// same level, `surface`, not opened by a cave.
    fn room_for_thick_trunk(&mut self, cell: IVec2, column: IVec2, surface: i32) -> bool {
        let offset = column - cell * CELL;
        if offset.x + 1 >= SPOTS || offset.y + 1 >= SPOTS {
            return false;
        }
        trunk_columns(thick(1, 0))
            .iter()
            .filter(|&&step| step != IVec2::ZERO)
            .all(|&step| {
                let at = column + step;
                let land = self.terrain.column(at);
                let (top, _) = self.terrain.surface_blocks(at, land);
                land.surface == surface
                    && land.is_dry()
                    && GROUND_IDS.contains(&top)
                    && !self.caves.carves(IVec3::new(at.x, surface, at.y), land)
            })
    }

    /// The tree that grows in a cell, if one does.
    pub fn tree_in(&mut self, cell: IVec2) -> Option<PlacedTree> {
        let (column, [chance, kind, form]) = self.draws(cell);
        let land = self.terrain.column(column);
        let (numerator, denominator) = cell_chance(land.biome, land.surface);
        // The tree share scales the chance, at most to a tree in every
        // cell; the spec's share leaves it as it is.
        let quarters = self.terrain.tuning().trees;
        let numerator = if quarters == AS_SPEC {
            numerator
        } else {
            (numerator.saturating_mul(u64::from(quarters)) / u64::from(AS_SPEC)).min(denominator)
        };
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
        let mut shape = all[(form % all.len() as u64) as usize];
        // A trunk two by two needs the same ground under all four columns,
        // and room in its cell, so that one column stays free between it and
        // the next trunk; otherwise the largest one-log shape grows.
        if shape.thick && !self.room_for_thick_trunk(cell, column, land.surface) {
            shape = *all.iter().rev().find(|s| !s.thick)?;
        }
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
    put: impl FnMut(IVec3, &'static str, TreeType),
) {
    write_trees_tuned(seed, Tuning::default(), columns, put);
}

/// Writes the trees as [`write_trees`] does, in the world made with
/// `tuning`.
pub fn write_trees_tuned(
    seed: WorldSeed,
    tuning: Tuning,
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
    let terrain = Terrain::tuned(seed, tuning);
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
            if pos.y <= surface || pos.y <= terrain.sea_level() || pos.y > HIGHEST_LEVEL {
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

/// How far from the start column a column clear of trees is looked for.
const CLEAR_START_REACH: i32 = 8;

/// Where a new world's player first stands, clear of trees: the column
/// nearest `column`, out to [`CLEAR_START_REACH`] columns, that is dry land
/// with no log or leaves anywhere above it, so the player never starts
/// inside a trunk or a crown, and no plant on it, so the player starts in
/// the open air; `column` itself when none is found. Default chosen: the
/// spec does not say where a new world's player starts.
pub fn clear_of_trees(seed: WorldSeed, column: IVec2) -> (IVec2, Column) {
    clear_of_trees_tuned(seed, Tuning::default(), column)
}

/// The column nearest `column` that is clear of trees, as
/// [`clear_of_trees`] finds it, in the world made with `tuning`.
pub fn clear_of_trees_tuned(seed: WorldSeed, tuning: Tuning, column: IVec2) -> (IVec2, Column) {
    let terrain = Terrain::tuned(seed, tuning);
    let reach = CLEAR_START_REACH;
    let around: Vec<IVec2> = (-reach..=reach)
        .flat_map(|dz| (-reach..=reach).map(move |dx| column + IVec2::new(dx, dz)))
        .collect();
    let mut wooded = HashSet::new();
    write_trees_tuned(seed, tuning, &around, |pos, _, _| {
        wooded.insert(IVec2::new(pos.x, pos.z));
    });
    write_plants_tuned(seed, tuning, &around, |pos, _| {
        wooded.insert(IVec2::new(pos.x, pos.z));
    });
    // The step aside stays on the kind of land the start was chosen for:
    // the same biome and the same top block (`specification/PLAYER.md`,
    // Spawn point).
    let start = terrain.column(column);
    let start_top = terrain.surface_blocks(column, start).0;
    around
        .into_iter()
        .filter(|c| !wooded.contains(c))
        .map(|c| (c, terrain.column(c)))
        .filter(|(c, land)| {
            land.is_dry()
                && land.biome == start.biome
                && terrain.surface_blocks(*c, *land).0 == start_top
        })
        .min_by_key(|(c, _)| {
            let d = *c - column;
            (d.x * d.x + d.y * d.y, d.y, d.x)
        })
        .unwrap_or_else(|| (column, terrain.column(column)))
}

#[cfg(test)]
mod tests;

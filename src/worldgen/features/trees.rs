//! Trees: their shapes, and where world generation grows them
//! (`specification/BIOMES.md`, Tree types; `game-mechanics/BIOMES.md`, Tree
//! types, Trees per biome; issue #67).
//!
//! Each tree type has four shapes that differ in trunk height and crown
//! size, and no two trees of one shape are quite alike: the trunk is a log
//! shorter or longer, and the outline of the crown is uneven. A sapling grows
//! into one of the four shapes of its own type; the
//! shape asks for no biome, so a sapling grows wherever it is planted on
//! suitable ground (`specification/BIOMES.md`: a planted tree does not need
//! its home biome).
//!
//! Where trees stand: every column draws, from a stream of the seed named
//! for that column alone, whether a tree would start there, with a chance
//! that follows from the biomes around it and from how dense the wood is
//! there. Of trees that would start too close together only one grows, by a
//! second draw. So no grid lies behind the trees, a tree depends only on the
//! seed and the columns next to it, and every chunk that a tree reaches into
//! works out the same tree. Each chunk looks at the columns around it, as far
//! as the widest crown reaches, and writes only its own columns and only into
//! air, so a tree crossing a chunk border is the same from both chunks.

use std::collections::HashSet;

use bevy::math::{IVec2, IVec3};

use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::wood::{LogAxis, WoodKind};
use crate::blocks::state::{BlockStates, GROWN, ORIENTATION, StateError, TREE_TYPE, YES};
use crate::blocks::tree_type::TreeType;
use crate::faces::FACES;

use super::super::biome::Biome;
use super::super::caves::Caves;
use super::super::noise::Noise;
use super::super::seed::{WorldSeed, mix};
use super::super::terrain::{Column, Terrain, dry_columns, is_plains_grass};
use super::super::tuning::{AS_SPEC, Tuning};
use super::plants::write_plants;

/// The dirt id (`game-mechanics/BLOCKS.md`, Ids).
const DIRT_ID: &str = "wanderlands:block:dirt";

/// The blocks a tree stands on: grass block or dirt (issue #67; a sapling
/// can be planted on the same, `specification/BLOCKS.md`, Sapling).
pub const GROUND_IDS: [&str; 2] = [GRASS_BLOCK_ID, DIRT_ID];

/// How far apart two trunks stand at least, as the squared distance between
/// their feet that is still too close: at least one column lies between two
/// trunks one log wide. Default chosen.
const TOO_CLOSE: i32 = 4;
/// ... and when one of the two is two logs wide. Default chosen.
const TOO_CLOSE_THICK: i32 = 9;
/// The columns around a foot that can be too close.
const LOOK_AROUND: i32 = 3;

/// No column starts a tree with a greater chance than this, so most columns
/// are done after one draw.
const MOST_CHANCE: f64 = 0.28;
/// The chance of a column to start a tree in the densest wood and in the
/// thinnest part that is not a clearing. Defaults chosen, so that the forest
/// has about the trees per chunk and the canopy of
/// `game-mechanics/BIOMES.md`, Trees per biome.
const DENSE: f64 = 0.28;
const THIN: f64 = 0.015;
/// Blocks per cycle of the noise that makes a wood dense and thin, and of
/// the noise that opens clearings; where that one is above the first value
/// the wood thins, above the second no tree starts. Defaults chosen.
const DENSITY_CYCLE: u32 = 80;
const CLEARING_CYCLE: u32 = 88;
const CLEARING: (f64, f64) = (0.25, 0.5);
/// In open land: the chance of a single tree, the chance inside a small
/// group, and where the noise of the groups makes one. Defaults chosen.
const SINGLE: f64 = 0.001;
const GROUP: f64 = 0.02;
const GROUP_CYCLE: u32 = 56;
const GROUP_FROM: (f64, f64) = (0.65, 0.9);
/// How far away the biome that sets a column's trees may lie, in blocks: the
/// width over which woods thin out or mix at a border, to either side
/// (`specification/BIOMES.md`, Tree types: some tens of blocks). Default
/// chosen.
const BORDER: i32 = 24;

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

/// The states of the log or leaves block `id` of a grown tree of type `tree`:
/// the tree type, and for a log the upright orientation of a grown tree and
/// that it grew (`specification/BLOCKS.md`, Trees, Log orientation and
/// Felling a tree).
pub fn grown_states(id: &str, tree: TreeType) -> Result<BlockStates, StateError> {
    let states = BlockStates::new().with(TREE_TYPE, tree.state_value())?;
    if id == WoodKind::Log.id() {
        states
            .with(ORIENTATION, LogAxis::Y.state_value())?
            .with(GROWN, YES)
    } else {
        Ok(states)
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
/// foot, with a leaf that stands out, and so how far around a chunk its trees are looked for.
pub fn widest_crown() -> i32 {
    TreeType::ALL
        .iter()
        .flat_map(|&tree| shapes(tree))
        .map(|shape| shape.crown + i32::from(shape.thick) + 1)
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

/// One tree of the shape `shape`, as `roll` makes it (`game-mechanics/BIOMES.md`,
/// Tree shapes: Variation between trees of one shape). The trunk is the
/// shape's height, one log less or one log more. Some of the outer leaves of
/// the crown are missing, more of them on one side, and a few stand out by a
/// block, more of them on the other. The leaves on top of the trunk stay, and
/// every leaves block keeps its connection to a log.
pub fn grown_tree(tree: TreeType, shape: Shape, roll: u64) -> Vec<(IVec3, Part)> {
    let shape = Shape {
        trunk: shape.trunk + (mix(roll) % 3) as i32 - 1,
        ..shape
    };
    vary_crown(tree, shape, roll)
}

/// One missing outer leaf in this many places, and one that stands out, on
/// the thin side of a crown and on its full side. Defaults chosen.
const MISSING_ONE_IN: (u64, u64) = (3, 8);
const EXTRA_ONE_IN: (u64, u64) = (32, 6);

/// The blocks of a tree whose crown differs from that of [`tree_blocks`] as
/// `roll` says.
fn vary_crown(tree: TreeType, shape: Shape, roll: u64) -> Vec<(IVec3, Part)> {
    // The place of a block in a box around the whole tree, with one free
    // block on every side.
    let out = shape.crown + 2;
    let wide = 2 * out + 1 + i32::from(shape.thick);
    let high = shape.trunk + shape.crown + 5;
    let size = IVec3::new(wide, high, wide);
    let index = |pos: IVec3| {
        let at = pos + IVec3::new(out, 1, out);
        (at.cmpge(IVec3::ZERO).all() && at.cmplt(size).all())
            .then_some(((at.y * wide + at.z) * wide + at.x) as usize)
    };
    #[derive(Clone, Copy, PartialEq)]
    enum Cell {
        Free,
        Log,
        /// Leaves whose connection to a log is not known yet.
        Loose,
        Leaves,
    }
    let mut cells = vec![Cell::Free; (wide * wide * high) as usize];
    let plain = tree_blocks(tree, shape);
    for &(pos, part) in &plain {
        if let Some(i) = index(pos) {
            cells[i] = match part {
                Part::Log => Cell::Log,
                Part::Leaves => Cell::Loose,
            };
        }
    }
    let at = |cells: &[Cell], pos: IVec3| index(pos).map_or(Cell::Free, |i| cells[i]);
    // The thin side lies towards one of eight directions.
    let towards = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ][(mix(roll ^ 1) % 8) as usize];
    let thin_side = |pos: IVec3| pos.x * towards.0 + pos.z * towards.1 > 0;
    let draw = |pos: IVec3| {
        let place = (pos.x as u32 as u64) | ((pos.z as u32 as u64) << 16) | ((pos.y as u64) << 32);
        mix(roll ^ mix(place))
    };
    let trunk = trunk_columns(shape);
    let before = cells.clone();
    let leaves = plain.iter().filter(|(_, part)| *part == Part::Leaves);
    for &(pos, _) in leaves {
        for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let next = pos + side;
            let one_in = if thin_side(next) {
                EXTRA_ONE_IN.0
            } else {
                EXTRA_ONE_IN.1
            };
            if at(&before, next) == Cell::Free
                && next.y > 0
                && draw(next).is_multiple_of(one_in)
                && let Some(i) = index(next)
            {
                cells[i] = Cell::Loose;
            }
        }
        let outer = FACES
            .iter()
            .any(|&face| at(&before, pos + face) == Cell::Free);
        let on_trunk = trunk.contains(&IVec2::new(pos.x, pos.z));
        let one_in = if thin_side(pos) {
            MISSING_ONE_IN.0
        } else {
            MISSING_ONE_IN.1
        };
        if outer
            && !on_trunk
            && draw(pos).is_multiple_of(one_in)
            && let Some(i) = index(pos)
        {
            cells[i] = Cell::Free;
        }
    }
    // Only leaves that a log reaches through leaves within the connection
    // distance stay, so the tree loses none after it has grown.
    let mut blocks = Vec::with_capacity(plain.len());
    let logs = plain.iter().filter(|(_, part)| *part == Part::Log);
    let mut edge: Vec<IVec3> = logs.clone().map(|&(pos, _)| pos).collect();
    for _ in 0..leaves::CONNECTION_DISTANCE {
        let mut next_edge = Vec::new();
        for pos in edge {
            for face in FACES {
                let next = pos + face;
                if let Some(i) = index(next)
                    && cells[i] == Cell::Loose
                {
                    cells[i] = Cell::Leaves;
                    blocks.push((next, Part::Leaves));
                    next_edge.push(next);
                }
            }
        }
        edge = next_edge;
    }
    blocks.extend(logs);
    blocks
}

/// How many logs longer the trunk of a towering tree is than that of the
/// largest shape, and one tree in how many of a forest is towering
/// (`game-mechanics/BIOMES.md`, Tree shapes).
const TOWERING_LOGS: i32 = 3;
const TOWERING_ONE_IN: u64 = 32;

/// The tree a sapling of type `tree` grows into, for one random draw: one of
/// the four shapes of its type. No biome is asked.
pub fn sapling_tree(tree: TreeType, draw: u64) -> Vec<(IVec3, Part)> {
    let all = shapes(tree);
    let shape = all[(draw % all.len() as u64) as usize];
    grown_tree(tree, shape, draw)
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

/// How much of its trees a biome keeps at level `surface`: all of them, or
/// ever fewer up to the tree line and none above it.
pub fn share_at_height(biome: Biome, surface: i32) -> f64 {
    let rule = biome_trees(biome);
    match (rule.tree_line, rule.thin_from) {
        (Some(line), _) if surface >= line => 0.0,
        (Some(line), Some(from)) if surface > from => {
            f64::from(line - surface) / f64::from(line - from)
        }
        _ => 1.0,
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
    /// Whether the tree towers over the others.
    pub towering: bool,
    /// The draw that makes the tree differ from others of its shape.
    pub roll: u64,
}

impl PlacedTree {
    /// The blocks of the tree, each with its place relative to its foot.
    pub fn blocks(&self) -> Vec<(IVec3, Part)> {
        if self.towering {
            let shape = Shape {
                trunk: self.shape.trunk + TOWERING_LOGS,
                ..self.shape
            };
            vary_crown(self.tree, shape, self.roll)
        } else {
            grown_tree(self.tree, self.shape, self.roll)
        }
    }
}

/// What one column drew: a tree that would start there.
#[derive(Debug, Clone, Copy)]
struct Start {
    /// The one with the lower number grows, of two too close together.
    order: u64,
    tree: TreeType,
    shape: Shape,
    towering: bool,
    roll: u64,
}

/// Finds the trees of the world: one look at each column.
pub struct Grove<'a> {
    terrain: &'a Terrain,
    caves: &'a mut Caves,
    density: Noise,
    clearings: Noise,
    groups: Noise,
}

/// A draw as a number from 0 to 1, 1 not included.
fn unit(draw: u64) -> f64 {
    (draw >> 11) as f64 / (1u64 << 53) as f64
}

/// How far `value` has come from `range.0` to `range.1`, from 0 to 1.
fn between(value: f64, range: (f64, f64)) -> f64 {
    ((value - range.0) / (range.1 - range.0)).clamp(0.0, 1.0)
}

impl<'a> Grove<'a> {
    /// The trees of the land `terrain`. `caves` are the caves around the
    /// places that are looked at, so a cave that opens at a tree's foot keeps
    /// the tree away.
    pub fn new(terrain: &'a Terrain, caves: &'a mut Caves) -> Self {
        let noise = |name, cycle| Noise::new(terrain.seed(), name, cycle);
        Self {
            terrain,
            caves,
            density: noise("trees/density", DENSITY_CYCLE),
            clearings: noise("trees/clearings", CLEARING_CYCLE),
            groups: noise("trees/groups", GROUP_CYCLE),
        }
    }

    /// The chance of a column to start a tree of the land of `biome`. A wood
    /// has dense parts, thin parts and clearings; open land has single trees
    /// and small groups.
    fn chance(&self, column: IVec2, biome: Biome) -> f64 {
        let quarters = f64::from(biome_trees(biome).quarters_per_chunk);
        match biome {
            Biome::Forest | Biome::ConiferForest => {
                let dense = between(self.density.broad(column, 1), (-0.45, 0.75));
                let open = between(self.clearings.broad(column, 1), CLEARING);
                (THIN + (DENSE - THIN) * dense) * (1.0 - open)
            }
            Biome::Plains | Biome::Mountains => {
                let group = between(self.groups.broad(column, 0), GROUP_FROM);
                // The numbers are for one tree per chunk.
                (SINGLE + GROUP * group) * quarters / 4.0
            }
            Biome::Desert | Biome::Ocean => 0.0,
        }
    }

    /// The tree that would start at a column if no other stood too close.
    fn start(&self, column: IVec2) -> Option<Start> {
        let mut stream = self.terrain.seed().stream_at("trees", column.x, column.y);
        // The tree share scales the chance; the spec's share leaves it as it
        // is.
        let quarters = f64::from(self.terrain.tuning().trees) / f64::from(AS_SPEC);
        let roll = unit(stream.next_u64());
        if roll >= MOST_CHANCE * quarters {
            return None;
        }
        let [order, kind, form, aside_x, aside_z] = [(); 5].map(|()| stream.next_u64());
        let land = self.terrain.column(column);
        let own = biome_trees(land.biome);
        // The biome of a place some way off, near more often than far, sets
        // how many trees grow: so the woods thin out or mix towards a border.
        // Trees of a kind that does not grow here do not reach over it.
        let aside = |draw: u64| {
            let [a, b] = [draw >> 32, draw & 0xffff_ffff].map(|d| (d % (BORDER as u64 + 1)) as i32);
            a - b
        };
        let near = column.saturating_add(IVec2::new(aside(aside_x), aside(aside_z)));
        let from = self.terrain.biome(near);
        let shared = own
            .eighths
            .iter()
            .zip(biome_trees(from).eighths)
            .any(|(&here, there)| here > 0 && there > 0);
        if !shared {
            return None;
        }
        let chance = self.chance(column, from) * share_at_height(land.biome, land.surface);
        if roll >= chance * quarters {
            return None;
        }
        let mut pick = (kind % 8) as u32;
        let tree = MIX_ORDER
            .iter()
            .zip(own.eighths)
            .find_map(|(&tree, share)| {
                if pick < share {
                    Some(tree)
                } else {
                    pick -= share;
                    None
                }
            })?;
        let all = shapes(tree);
        let roll = mix(form);
        let forest = matches!(land.biome, Biome::Forest | Biome::ConiferForest);
        let towering = forest && roll.is_multiple_of(TOWERING_ONE_IN);
        let pick = if towering { 3 } else { form % all.len() as u64 };
        Some(Start {
            order,
            tree,
            shape: all[pick as usize],
            towering,
            roll,
        })
    }

    /// Whether a tree too close to the one that starts at `column` grows in
    /// its place.
    fn gives_way(&self, column: IVec2, own: Start) -> bool {
        let look = LOOK_AROUND;
        (-look..=look)
            .flat_map(|dz| (-look..=look).map(move |dx| IVec2::new(dx, dz)))
            .filter(|step| (1..=TOO_CLOSE_THICK).contains(&step.length_squared()))
            .any(|step| {
                let other = column.saturating_add(step);
                self.start(other).is_some_and(|start| {
                    let close = if own.shape.thick || start.shape.thick {
                        TOO_CLOSE_THICK
                    } else {
                        TOO_CLOSE
                    };
                    step.length_squared() <= close
                        && (start.order, other.x, other.y) < (own.order, column.x, column.y)
                })
            })
    }

    /// Whether a trunk can stand on a column at level `surface`: dry ground
    /// of grass block or dirt at that level, not opened by a cave.
    fn carries_trunk(&mut self, column: IVec2, surface: i32) -> bool {
        let land = self.terrain.column(column);
        let (top, _) = self.terrain.surface_blocks(column, land);
        land.surface == surface
            && land.is_dry()
            && GROUND_IDS.contains(&top)
            && !self.caves.opens(self.terrain, column)
    }

    /// The tree whose foot stands on a column, if one grows there.
    pub fn tree_at(&mut self, column: IVec2) -> Option<PlacedTree> {
        let start = self.start(column)?;
        if self.gives_way(column, start) {
            return None;
        }
        // On dry ground of grass block or dirt only: never on sand, so never
        // on the shore, and never under water.
        let surface = self.terrain.column(column).surface;
        if !self.carries_trunk(column, surface) {
            return None;
        }
        // A trunk two by two needs the same ground under all four columns;
        // otherwise the largest one-log shape grows.
        let Start {
            tree,
            mut shape,
            mut towering,
            roll,
            ..
        } = start;
        let room = trunk_columns(shape)
            .iter()
            .all(|&step| self.carries_trunk(column.saturating_add(step), surface));
        if !room {
            shape = *shapes(tree).iter().rev().find(|s| !s.thick)?;
            towering = false;
        }
        let foot = IVec3::new(column.x, surface + 1, column.y);
        let highest = foot.y + shape.trunk + TOWERING_LOGS + shape.crown;
        (highest <= HIGHEST_LEVEL).then_some(PlacedTree {
            foot,
            tree,
            shape,
            towering,
            roll,
        })
    }
}

/// Writes the trees that reach the given columns: hands `put` each log and
/// leaves block that falls in one of the columns and in air there (above the
/// land and above the water), with its tree type. All leaves come before all logs, and the trees in a
/// fixed order of their feet, so where two trees meet the result is the same
/// whichever chunk writes it.
pub fn write_trees(
    terrain: &Terrain,
    caves: &mut Caves,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str, TreeType),
) {
    let (Some(min), Some(max)) = (
        columns.iter().copied().reduce(IVec2::min),
        columns.iter().copied().reduce(IVec2::max),
    ) else {
        return;
    };
    let reach = IVec2::splat(widest_crown());
    let (min, max) = (min.saturating_sub(reach), max.saturating_add(reach));
    let mut grove = Grove::new(terrain, caves);
    let wanted: HashSet<IVec2> = columns.iter().copied().collect();
    let mut leaves = Vec::new();
    let mut logs = Vec::new();
    let feet = (min.y..=max.y).flat_map(|z| (min.x..=max.x).map(move |x| IVec2::new(x, z)));
    for foot in feet {
        let Some(placed) = grove.tree_at(foot) else {
            continue;
        };
        for (offset, part) in placed.blocks() {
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
            let land = terrain.column(column);
            if pos.y <= land.surface.max(land.water_level) || pos.y > HIGHEST_LEVEL {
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

/// Where a new world's player first stands, in the world made with
/// `tuning` (`specification/PLAYER.md`, Spawn point): the clear column
/// nearest the first of the [`dry_columns`] that is grass land in the plains
/// and has one near it. Should there be none, dry land of any biome is taken
/// the same way, and the origin when the world has none either.
pub fn start_column_tuned(seed: WorldSeed, tuning: Tuning) -> (IVec2, Column) {
    let terrain = Terrain::tuned(seed, tuning);
    let mut caves = Caves::new(&terrain);
    let mut elsewhere = Vec::new();
    let column = dry_columns(&terrain)
        .filter(|&column| {
            let plains = is_plains_grass(&terrain, column);
            if !plains {
                elsewhere.push(column);
            }
            plains
        })
        .find_map(|column| clear_near(&terrain, &mut caves, column));
    let column = column
        .or_else(|| {
            let mut elsewhere = elsewhere.into_iter();
            elsewhere.find_map(|column| clear_near(&terrain, &mut caves, column))
        })
        .unwrap_or_default();
    (column, terrain.column(column))
}

/// The column nearest `column`, out to [`CLEAR_START_REACH`] columns, where
/// a player can start: dry land that no cave opens, so the player stands on
/// ground, with no log or leaves anywhere above it, so the player never
/// starts inside a trunk or a crown, and no plant on it, so the player
/// starts in the open air. `None` when there is none. Default chosen: the
/// spec does not say how the start keeps clear of these.
fn clear_near(terrain: &Terrain, caves: &mut Caves, column: IVec2) -> Option<IVec2> {
    let reach = CLEAR_START_REACH;
    let around: Vec<IVec2> = (-reach..=reach)
        .flat_map(|dz| (-reach..=reach).map(move |dx| column + IVec2::new(dx, dz)))
        .collect();
    let mut covered = HashSet::new();
    write_trees(terrain, caves, &around, |pos, _, _| {
        covered.insert(IVec2::new(pos.x, pos.z));
    });
    write_plants(terrain, caves, &around, |pos, _| {
        covered.insert(IVec2::new(pos.x, pos.z));
    });
    // The step aside stays on the kind of land the start was chosen for:
    // the same biome and the same top block (`specification/PLAYER.md`,
    // Spawn point).
    let start = terrain.column(column);
    let start_top = terrain.surface_blocks(column, start).0;
    around
        .into_iter()
        .filter(|c| !covered.contains(c))
        .filter(|&c| {
            let land = terrain.column(c);
            land.is_dry()
                && land.biome == start.biome
                && terrain.surface_blocks(c, land).0 == start_top
                && !caves.opens(terrain, c)
        })
        .min_by_key(|c| {
            let d = *c - column;
            (d.x * d.x + d.y * d.y, d.y, d.x)
        })
}

#[cfg(test)]
mod tests;

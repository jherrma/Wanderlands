//! Pointing: the block, creature or other player at the centre of the screen, within reach
//! (issue #43).
//!
//! The centre of the screen points along the player's view, starting at the
//! eyes (`specification/CONTROLS.md`, Block highlight and crosshair). The
//! player points at whatever that line meets first: a block within the reach
//! for blocks, or a creature within the reach for hitting. Reach is measured
//! along the line, from the eyes to the face where it enters the block or the
//! creature. Another player is pointed at as a creature is. The two reaches are
//! separate values for each game mode (`game-mechanics/PLAYER.md`, Reach).
//!
//! The line passes through air and through water to the block behind
//! (`specification/FLUIDS.md`, The player and water), but while the player
//! holds an empty bucket it stops at still water (Buckets). Every other block
//! stops it where the line meets the block's own shape
//! ([`Part`]): past a door's panel, a torch or the blades of a plant, what lies
//! behind is pointed at. So no creature behind a block can be pointed at
//! (`specification/TOOLS-AND-WEAPONS.md`, Fighting). A creature beyond the
//! reach for hitting is not pointed at and does not stop the line.

use std::sync::Arc;

use bevy::math::ops;
use bevy::prelude::*;

use crate::blocks::blades::{Blades, PlantPictures};
use crate::blocks::crossed_faces::{meets_face, plant_faces};
use crate::blocks::kinds::torch::{self, Mount};
use crate::blocks::shape::Shape;
use crate::creatures::arrows::body_box;
use crate::creatures::body::{CreatureBody, CreatureBox, HitBox};
use crate::creatures::health::Dying;
use crate::inventory::Inventory;
use crate::modes::GameMode;
use crate::player::ground::Ground;
use crate::player::item_use::points_at_fluid;
use crate::player::movement::Body;

/// Reach for breaking and placing blocks in survival mode, in blocks
/// (`game-mechanics/PLAYER.md`, Reach).
const BLOCK_REACH_SURVIVAL: f32 = 4.5;
/// Reach for breaking and placing blocks in creative mode, in blocks
/// (`game-mechanics/PLAYER.md`, Reach).
const BLOCK_REACH_CREATIVE: f32 = 5.0;
/// Reach for hitting creatures in survival mode, in blocks
/// (`game-mechanics/PLAYER.md`, Reach).
const HIT_REACH_SURVIVAL: f32 = 3.0;
/// Reach for hitting creatures in creative mode, in blocks
/// (`game-mechanics/PLAYER.md`, Reach).
const HIT_REACH_CREATIVE: f32 = 5.0;

/// How far the player reaches blocks in `mode`, in blocks.
pub fn block_reach(mode: GameMode) -> f32 {
    match mode {
        GameMode::Survival => BLOCK_REACH_SURVIVAL,
        GameMode::Creative => BLOCK_REACH_CREATIVE,
    }
}

/// Whether a player in `mode` with this `body` reaches the block place `block`,
/// wherever they look and whatever is in between.
pub(crate) fn reaches_block(body: &Body, mode: GameMode, block: IVec3) -> bool {
    let (eye, _) = eye_and_view(body);
    let low = block.as_vec3();
    eye.distance(eye.clamp(low, low + Vec3::ONE)) <= block_reach(mode)
}

/// How far the player reaches to hit a creature in `mode`, in blocks.
pub fn hit_reach(mode: GameMode) -> f32 {
    match mode {
        GameMode::Survival => HIT_REACH_SURVIVAL,
        GameMode::Creative => HIT_REACH_CREATIVE,
    }
}

/// What a block position does to the line of pointing.
#[derive(Debug, Clone, PartialEq)]
pub enum Sight {
    /// Nothing there: the line passes.
    Empty,
    /// Water: the line passes to the block behind.
    Water,
    /// A block that can be pointed at; it stops the line anywhere in its square.
    Block,
    /// A block that can be pointed at and does not fill its square: it stops the
    /// line where the line meets it.
    Part(Part),
}

/// The shape of a block that does not fill its square, as the line of pointing
/// meets it ([`Shape`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// These boxes, counted from the lowest corner of the square.
    Boxes(Vec<(Vec3, Vec3)>),
    /// The torch's stick.
    Stick(Mount),
    /// The blades of a plant, on its two crossed faces.
    Blades(Arc<Blades>),
}

/// How much nearer or further than it is a line may seem to meet the side of a
/// square, in blocks, by the rounding of the numbers.
const ROUNDING: f32 = 1.0e-4;

impl Part {
    /// How far along the line from `eye` along the unit vector `direction` this
    /// part of the square `pos` is met, where the line is in the square `from`
    /// one distance `to` another; `None` if the line goes past it.
    fn met(
        &self,
        pos: IVec3,
        (eye, direction): (Vec3, Vec3),
        (from, to): (f32, f32),
    ) -> Option<f32> {
        // A shape may reach into the next square, whose block is the one met
        // there.
        let in_square = |met: f32| (met <= to + ROUNDING).then_some(met.max(from));
        let eye = eye - pos.as_vec3();
        match self {
            Part::Boxes(boxes) => boxes
                .iter()
                .filter_map(|&(min, max)| {
                    let (enter, leave) = crossing(eye, direction, CreatureBox { min, max })?;
                    (leave >= from - ROUNDING)
                        .then(|| in_square(enter))
                        .flatten()
                })
                .min_by(f32::total_cmp),
            Part::Stick(mount) => {
                let (eye, direction) = (
                    torch::upright(*mount, eye),
                    torch::upright(*mount, eye + direction) - torch::upright(*mount, eye),
                );
                let (min, max) = torch::stick();
                let (enter, _) = crossing(eye, direction, CreatureBox { min, max })?;
                in_square(enter)
            }
            Part::Blades(blades) => plant_faces(pos)
                .into_iter()
                .filter_map(|face| {
                    let face = face.map(|corner| corner - pos.as_vec3());
                    let (met, at) = meets_face(face, eye, direction)?;
                    blades.drawn_at(at).then(|| in_square(met)).flatten()
                })
                .min_by(f32::total_cmp),
        }
    }

    /// Places on this part of the square `pos`, spread over it.
    fn places(&self, pos: IVec3) -> Vec<Vec3> {
        const SPREAD: [f32; 3] = [0.05, 0.5, 0.95];
        let over = |at: &dyn Fn(Vec3) -> Vec3| {
            let along = |x| SPREAD.map(|y| SPREAD.map(|z| at(Vec3::new(x, y, z))));
            SPREAD.map(along).into_iter().flatten().flatten().collect()
        };
        let places: Vec<Vec3> = match self {
            Part::Boxes(boxes) => boxes
                .iter()
                .flat_map(|(low, high)| {
                    let (low, high) = (low.max(Vec3::ZERO), high.min(Vec3::ONE));
                    over(&|at| low + (high - low) * at)
                })
                .collect(),
            Part::Stick(mount) => over(&|at| {
                let along = |x, z| {
                    torch::shape_corner(IVec3::ZERO, *mount, IVec3::new(x, at.y.round() as i32, z))
                };
                along(0, 0).midpoint(along(1, 1))
            }),
            Part::Blades(_) => plant_faces(IVec3::ZERO)
                .into_iter()
                .flat_map(|[low, _, high, _]| over(&|at| low + (high - low) * at))
                .collect(),
        };
        places
            .into_iter()
            .map(|place| pos.as_vec3() + place)
            .collect()
    }
}

/// What the player points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointed<T> {
    Nothing,
    /// The block at this position.
    Block(IVec3),
    /// This creature or other player.
    Creature(T),
}

/// What the player points at from `eye`, looking along `direction`, in
/// `mode`. `sight` says what each block position holds; `creatures` gives
/// each creature with its hit box.
pub fn point<T>(
    eye: Vec3,
    direction: Vec3,
    mode: GameMode,
    sight: impl Fn(IVec3) -> Sight,
    creatures: impl IntoIterator<Item = (T, HitBox)>,
) -> Pointed<T> {
    let direction = direction.normalize_or_zero();
    if !eye.is_finite() || direction == Vec3::ZERO {
        return Pointed::Nothing;
    }
    let block = first_block(eye, direction, block_reach(mode), sight);
    let block_distance = block.map_or(f32::INFINITY, |(_, distance)| distance);
    let reach = hit_reach(mode);
    let creature = creatures
        .into_iter()
        .filter_map(|(creature, area)| {
            let (eye, direction, area) = area.from_inside(eye, direction);
            entry_distance(eye, direction, area).map(|distance| (creature, distance))
        })
        .filter(|&(_, distance)| distance <= reach && distance <= block_distance)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match (creature, block) {
        (Some((creature, _)), _) => Pointed::Creature(creature),
        (None, Some((pos, _))) => Pointed::Block(pos),
        (None, None) => Pointed::Nothing,
    }
}

/// The first block that stops the line from `eye` along the unit vector
/// `direction`, within `reach`, with the distance at which the line enters
/// it. Visits the block positions the line crosses, in order.
pub(crate) fn first_block(
    eye: Vec3,
    direction: Vec3,
    reach: f32,
    sight: impl Fn(IVec3) -> Sight,
) -> Option<(IVec3, f32)> {
    let mut cell = eye.floor().as_ivec3();
    let mut step = [0_i32; 3];
    // Distance along the line to the next block face on each axis, and
    // between two faces on that axis.
    let mut next = [f32::INFINITY; 3];
    let mut between = [f32::INFINITY; 3];
    for axis in 0..3 {
        let d = direction[axis];
        if d > 0.0 {
            step[axis] = 1;
            between[axis] = 1.0 / d;
            next[axis] = (cell[axis] as f32 + 1.0 - eye[axis]) / d;
        } else if d < 0.0 {
            step[axis] = -1;
            between[axis] = -1.0 / d;
            next[axis] = (eye[axis] - cell[axis] as f32) / -d;
        }
    }
    // Within `reach` the line crosses at most `reach + 1` faces on each axis;
    // the bound keeps the walk finite whatever the input.
    let most_cells = 3 * (reach.ceil().max(0.0) as usize + 2);
    let mut distance = 0.0;
    for _ in 0..most_cells {
        if distance > reach {
            return None;
        }
        let met = match sight(cell) {
            Sight::Block => Some(distance),
            Sight::Part(part) => {
                let leaves = next[0].min(next[1]).min(next[2]);
                part.met(cell, (eye, direction), (distance, leaves))
                    .filter(|met| *met <= reach)
            }
            Sight::Empty | Sight::Water => None,
        };
        if let Some(met) = met {
            return Some((cell, met));
        }
        let axis = if next[0] <= next[1] && next[0] <= next[2] {
            0
        } else if next[1] <= next[2] {
            1
        } else {
            2
        };
        distance = next[axis];
        cell[axis] = cell[axis].saturating_add(step[axis]);
        next[axis] += between[axis];
    }
    None
}

/// The unit vector along `direction` and the distance along it at which the
/// line from `eye` enters `block`; `None` if the line misses the block or
/// starts inside it.
fn entry(eye: Vec3, direction: Vec3, block: IVec3) -> Option<(Vec3, f32)> {
    let direction = direction.normalize_or_zero();
    if !eye.is_finite() || direction == Vec3::ZERO {
        return None;
    }
    let min = block.as_vec3();
    let area = CreatureBox {
        min,
        max: min + Vec3::ONE,
    };
    let distance = entry_distance(eye, direction, area)?;
    (distance > 0.0).then_some((direction, distance))
}

/// The face through which the line from `eye` along `direction` enters
/// `block`, as the direction out of the block through that face (one of
/// [`crate::faces::FACES`]); `None` if the line misses the block or starts
/// inside it.
pub fn entered_face(eye: Vec3, direction: Vec3, block: IVec3) -> Option<IVec3> {
    let (direction, _) = entry(eye, direction, block)?;
    // The face entered is on the axis whose faces the line reaches last.
    let mut face = None;
    let mut latest = f32::NEG_INFINITY;
    for axis in 0..3 {
        let d = direction[axis];
        if d == 0.0 {
            continue;
        }
        let near = block[axis] as f32 + if d > 0.0 { 0.0 } else { 1.0 };
        let reached = (near - eye[axis]) / d;
        if reached > latest {
            latest = reached;
            let mut out = IVec3::ZERO;
            out[axis] = if d > 0.0 { -1 } else { 1 };
            face = Some(out);
        }
    }
    face
}

/// The point where the line from `eye` along `direction` enters `block`;
/// `None` if the line misses the block or starts inside it.
pub fn entry_point(eye: Vec3, direction: Vec3, block: IVec3) -> Option<Vec3> {
    let (direction, distance) = entry(eye, direction, block)?;
    Some(eye + direction * distance)
}

/// A block, and a face of it as the direction out of it.
pub type BlockFace = (IVec3, IVec3);

/// The block that a player with `body` points at, and the face of it they see. From
/// inside a block any face will do.
pub fn pointed_face(pointed: &PointedAt, body: &Body) -> Option<BlockFace> {
    let Pointed::Block(block) = pointed.0 else {
        return None;
    };
    let (eye, view) = eye_and_view(body);
    let face = entered_face(eye, view, block);
    Some((block, face.unwrap_or(IVec3::Y)))
}

/// The player's eyes and the direction they look in.
pub fn eye_and_view(body: &Body) -> (Vec3, Vec3) {
    let eye = body.feet + Vec3::Y * body.eye_height();
    let direction = Quat::from_euler(EulerRot::YXZ, body.yaw, body.pitch, 0.0) * Vec3::NEG_Z;
    (eye, direction)
}

/// The distance along the line from `eye` along `direction` at which it
/// enters `area`, or 0 if `eye` is inside it; `None` if it misses.
pub(crate) fn entry_distance(eye: Vec3, direction: Vec3, area: CreatureBox) -> Option<f32> {
    crossing(eye, direction, area).map(|(enter, _)| enter)
}

/// The distances along the line from `eye` along `direction` at which it enters
/// `area`, or 0 if `eye` is inside it, and leaves it; `None` if it misses.
fn crossing(eye: Vec3, direction: Vec3, area: CreatureBox) -> Option<(f32, f32)> {
    let mut enter = 0.0_f32;
    let mut leave = f32::INFINITY;
    for axis in 0..3 {
        let (from, d) = (eye[axis], direction[axis]);
        let (low, high) = (area.min[axis], area.max[axis]);
        if d == 0.0 {
            if from < low || from > high {
                return None;
            }
            continue;
        }
        let (a, b) = ((low - from) / d, (high - from) / d);
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (enter <= leave).then_some((enter, leave))
}

/// What a player points at now; `update_pointed` keeps it up to date. Creatures and
/// other players are entities.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointedAt(pub Pointed<Entity>);

impl Default for PointedAt {
    fn default() -> Self {
        Self(Pointed::Nothing)
    }
}

/// The block that a player whose game is on another computer says they break, and
/// the face of it they see, as the direction out of it. Without it they break what
/// they look at.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Breaks {
    pub block: Option<BlockFace>,
    /// They let go of it after the next tick.
    pub lets_go: bool,
}

/// `body` turned so that it looks at `face` of `block`, if a player in `mode` can
/// do so from where they are: they reach it, and nothing `sight` stops at is in
/// between. They look there as they are, at the middle of the face, or at some place
/// on a block that does not fill its square: what a player on another computer does
/// comes another way than where they look. The plants in between do not count, as
/// between whose blades that player sees is not known here.
pub(crate) fn turned_to(
    body: &Body,
    mode: GameMode,
    (block, face): BlockFace,
    sight: impl Fn(IVec3) -> Sight,
) -> Option<Body> {
    let (eye, _) = eye_and_view(body);
    let towards = |place: Vec3| {
        let to = place - eye;
        Body {
            yaw: ops::atan2(-to.x, -to.z),
            pitch: ops::atan2(to.y, to.xz().length()),
            ..*body
        }
    };
    let middle = block.as_vec3() + (Vec3::ONE + face.as_vec3()) / 2.0;
    let on_it = match sight(block) {
        Sight::Part(part) => part.places(block),
        _ => Vec::new(),
    };
    let places = [middle].into_iter().chain(on_it);
    let sight = |pos| match sight(pos) {
        Sight::Part(Part::Blades(_)) if pos != block => Sight::Empty,
        sight => sight,
    };
    [*body].into_iter().chain(places.map(towards)).find(|body| {
        let (eye, view) = eye_and_view(body);
        let first = first_block(eye, view, block_reach(mode), sight);
        // From inside a block no face of it is seen.
        first.is_some_and(|(found, _)| found == block)
            && entered_face(eye, view, block).is_none_or(|seen| seen == face)
    })
}

/// Whether a player with `body` in `mode` can hit what has the hit box `area` from
/// where they are: they reach it, and nothing `sight` stops at is between them and some
/// part of it. They may look anywhere, and plants do not count, as for [`turned_to`].
pub(crate) fn reaches_to_hit(
    body: &Body,
    mode: GameMode,
    area: HitBox,
    sight: impl Fn(IVec3) -> Sight,
) -> bool {
    let (eye, view) = eye_and_view(body);
    let nearest = area.nearest_to(eye);
    let (from, along, inside) = area.from_inside(eye, view);
    let seen = entry_distance(from, along, inside).map(|distance| eye + view * distance);
    let sight = |pos| match sight(pos) {
        Sight::Part(Part::Blades(_)) => Sight::Empty,
        sight => sight,
    };
    let corners = (0..8).map(|at| area.corner(IVec3::new(at & 1, at >> 1 & 1, at >> 2)));
    eye.distance(nearest) <= hit_reach(mode)
        && (seen.into_iter())
            .chain([nearest, area.middle()])
            .chain(corners)
            .any(|place| {
                let (way, far) = ((place - eye).normalize_or_zero(), eye.distance(place));
                first_block(eye, way, far, sight).is_none()
            })
}

/// What stops the line of pointing in the world `shown` of a player with this
/// `inventory`: each block where its shape is, a plant where its `blades` on the
/// picture with a name are, and still water and lava too while an empty bucket is
/// in hand.
pub(crate) fn sight_in<G: Ground>(
    shown: &G,
    inventory: &Inventory,
    blades: impl Fn(&str) -> Arc<Blades>,
) -> impl Fn(IVec3) -> Sight {
    let fills = points_at_fluid(inventory);
    move |pos| {
        if fills && shown.is_still_fluid(pos) {
            return Sight::Block;
        }
        match shown.sight(pos) {
            Sight::Block => match shown.shape(pos) {
                Shape::Full => Sight::Block,
                Shape::Boxes(boxes) => Sight::Part(Part::Boxes(boxes)),
                Shape::Stick(mount) => Sight::Part(Part::Stick(mount)),
                Shape::Crossed(picture) => Sight::Part(Part::Blades(blades(&picture))),
            },
            sight => sight,
        }
    }
}

/// The blades of a plant whose picture is not looked at: its whole faces.
pub(crate) fn whole_plants(_picture: &str) -> Arc<Blades> {
    Arc::new(Blades::whole())
}

/// What pointing reads and changes of a player.
type Pointing = (
    Entity,
    &'static GameMode,
    &'static Body,
    &'static Inventory,
    Option<&'static Breaks>,
    &'static mut PointedAt,
);

/// Points from each player's eyes along their view, at the blocks of the
/// world and at every creature and other player that is not dying, with the reaches of the
/// player's game mode. The line passes through water, but for still water while an empty
/// bucket is in hand.
pub(crate) fn update_pointed<G: Ground>(
    shown: Res<G>,
    creatures: Query<(Entity, &CreatureBody), Without<Dying>>,
    others: Query<(Entity, &Body), Without<Dying>>,
    pictures: PlantPictures,
    mut players: Query<Pointing>,
) {
    for (player, &mode, body, inventory, breaks, mut pointed) in &mut players {
        if let Some(at) = breaks.and_then(|breaks| breaks.block) {
            let sight = sight_in(&*shown, inventory, whole_plants);
            let sees = turned_to(body, mode, at, sight).is_some();
            pointed.0 = if sees {
                Pointed::Block(at.0)
            } else {
                Pointed::Nothing
            };
            continue;
        }
        let sight = sight_in(&*shown, inventory, |picture| pictures.blades(picture));
        let (eye, direction) = eye_and_view(body);
        let creatures = creatures
            .iter()
            .map(|(creature, body)| (creature, body.hit_box()));
        let others = others
            .iter()
            .map(|(other, body)| (other, body_box(body)))
            // Players pass through each other: who stands in another sees past them.
            .filter(|(other, area)| *other != player && eye.clamp(area.min, area.max) != eye)
            .map(|(other, area)| (other, area.into()));
        pointed.0 = point(eye, direction, mode, sight, creatures.chain(others));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::state::BlockStates;
    use crate::creatures::kinds::COW;
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// The eyes on the west face of a block, looking along +X.
    const EYE: Vec3 = Vec3::new(0.0, 10.5, 0.5);
    const EAST: Vec3 = Vec3::X;

    /// A world of air with blocks at `blocks` and water at `water`.
    fn world(blocks: &[IVec3], water: &[IVec3]) -> impl Fn(IVec3) -> Sight + use<> {
        let blocks = blocks.to_vec();
        let water = water.to_vec();
        move |pos| {
            if blocks.contains(&pos) {
                Sight::Block
            } else if water.contains(&pos) {
                Sight::Water
            } else {
                Sight::Empty
            }
        }
    }

    // specification/MOBS.md, Pointing at a creature: at any part of its body that is
    // seen, so a player on another computer can hit it there too.
    #[test]
    fn a_creature_is_hit_by_whatever_part_of_it_is_seen() {
        let cow = CreatureBody::at(COW.grown, Vec3::new(0.9, 0.0, -1.6), 0.0);
        let wall = [IVec3::new(0, 0, -1), IVec3::new(0, 1, -1)];
        for (x, more, sees) in [(0.9, None, true), (0.9, Some(1), false), (0.1, None, false)] {
            let body = Body::at(Vec3::new(x, 0.0, 0.5), 0.0);
            let beside = more.map(|x| wall.map(|at| at.with_x(x)));
            let blocks = [&wall[..], beside.as_ref().map_or(&[], |it| &it[..])].concat();
            let reaches = reaches_to_hit(
                &body,
                GameMode::Survival,
                cow.hit_box(),
                world(&blocks, &[]),
            );
            assert_eq!(reaches, sees, "from {x}, {more:?}");
        }
    }

    // specification/CONTROLS.md, Block highlight and crosshair: who points at a creature
    // hits it, also when all they see of it is where they look.
    #[test]
    fn a_creature_is_hit_through_a_gap_that_shows_only_where_the_player_looks() {
        let area = HitBox::from(CreatureBox {
            min: Vec3::new(-3.0, 0.0, -1.5),
            max: Vec3::new(3.0, 3.0, -1.2),
        });
        let gap = IVec3::new(1, 1, -1);
        let wall = (-5..=5).flat_map(|x| (-1..=4).map(move |y| IVec3::new(x, y, -1)));
        let wall: Vec<IVec3> = wall.filter(|at| *at != gap).collect();
        let feet = Vec3::new(0.95, 0.0, 0.1);
        for (yaw, hits) in [(-0.75_f32.atan(), true), (0.0, false)] {
            let body = Body::at(feet, yaw);
            let reaches = reaches_to_hit(&body, GameMode::Survival, area, world(&wall, &[]));
            assert_eq!(reaches, hits, "looking to {yaw}");
        }
    }

    /// The block east of the eyes whose near face is `distance` blocks away;
    /// `distance` is a whole number, since the eyes are on a block face.
    fn block_east(distance: f32) -> IVec3 {
        IVec3::new((EYE.x + distance) as i32, EYE.y as i32, EYE.z as i32)
    }

    /// A creature box east of the eyes, its near face `distance` blocks away.
    fn creature_east(distance: f32) -> HitBox {
        let near = EYE.x + distance;
        HitBox::from(CreatureBox {
            min: Vec3::new(near, EYE.y - 1.0, EYE.z - 0.3),
            max: Vec3::new(near + 0.6, EYE.y + 0.5, EYE.z + 0.3),
        })
    }

    fn no_creatures() -> Vec<(u32, HitBox)> {
        Vec::new()
    }

    #[test]
    fn in_survival_a_block_4_blocks_away_is_pointed_at() {
        let target = block_east(4.0);
        let pointed = point(
            EYE,
            EAST,
            GameMode::Survival,
            world(&[target], &[]),
            no_creatures(),
        );
        assert_eq!(pointed, Pointed::Block(target));
    }

    #[test]
    fn in_survival_a_creature_4_blocks_away_is_not_pointed_at() {
        let pointed = point(
            EYE,
            EAST,
            GameMode::Survival,
            world(&[], &[]),
            [(1, creature_east(4.0))],
        );
        assert_eq!(pointed, Pointed::Nothing);
    }

    #[test]
    fn in_survival_a_creature_within_the_reach_for_hitting_is_pointed_at() {
        let pointed = point(
            EYE,
            EAST,
            GameMode::Survival,
            world(&[], &[]),
            [(1, creature_east(2.5))],
        );
        assert_eq!(pointed, Pointed::Creature(1));
    }

    #[test]
    fn in_creative_a_creature_4_blocks_away_is_pointed_at() {
        let pointed = point(
            EYE,
            EAST,
            GameMode::Creative,
            world(&[], &[]),
            [(1, creature_east(4.0))],
        );
        assert_eq!(pointed, Pointed::Creature(1));
    }

    #[test]
    fn no_block_beyond_the_reach_for_blocks_is_pointed_at() {
        for mode in [GameMode::Survival, GameMode::Creative] {
            let beyond = block_east(block_reach(mode).floor() + 1.0);
            let pointed = point(EYE, EAST, mode, world(&[beyond], &[]), no_creatures());
            assert_eq!(pointed, Pointed::Nothing, "{mode:?}");
        }
    }

    #[test]
    fn in_creative_a_block_beyond_the_survival_reach_is_pointed_at() {
        // 4.75 blocks: beyond survival's 4.5, within creative's 5.
        let eye = EYE + Vec3::X * 0.25;
        let target = block_east(5.0);
        let blocks = world(&[target], &[]);
        assert_eq!(
            point(eye, EAST, GameMode::Creative, &blocks, no_creatures()),
            Pointed::Block(target)
        );
        assert_eq!(
            point(eye, EAST, GameMode::Survival, &blocks, no_creatures()),
            Pointed::Nothing
        );
    }

    #[test]
    fn the_nearest_of_two_creatures_is_pointed_at() {
        let pointed = point(
            EYE,
            EAST,
            GameMode::Survival,
            world(&[], &[]),
            [(2, creature_east(2.0)), (1, creature_east(1.0))],
        );
        assert_eq!(pointed, Pointed::Creature(1));
    }

    #[test]
    fn a_creature_in_front_of_a_block_is_pointed_at() {
        let pointed = point(
            EYE,
            EAST,
            GameMode::Survival,
            world(&[block_east(3.0)], &[]),
            [(1, creature_east(1.0))],
        );
        assert_eq!(pointed, Pointed::Creature(1));
    }

    #[test]
    fn pointing_does_not_reach_through_a_block_to_a_creature() {
        let wall = block_east(1.0);
        let pointed = point(
            EYE,
            EAST,
            GameMode::Survival,
            world(&[wall], &[]),
            [(1, creature_east(2.0))],
        );
        assert_eq!(pointed, Pointed::Block(wall));
    }

    #[test]
    fn a_creature_beside_the_line_is_not_pointed_at() {
        let mut beside = creature_east(1.0);
        beside.feet.z += 1.0;
        let pointed = point(
            EYE,
            EAST,
            GameMode::Survival,
            world(&[], &[]),
            [(1, beside)],
        );
        assert_eq!(pointed, Pointed::Nothing);
    }

    #[test]
    fn the_line_meets_the_head_of_a_long_creature_only_where_it_faces() {
        // game-mechanics/CREATURES.md, Creatures: hit boxes: the box turns
        // with the creature. A wolf is 1.79 long and 0.55 wide.
        use crate::creatures::kinds::WOLF;
        let feet = EYE + Vec3::new(2.0, -0.4, 0.0);
        let pointed = |yaw: f32| {
            let wolf = CreatureBody::at(WOLF.grown, feet, yaw).hit_box();
            let aside = EYE + Vec3::Z * 0.7;
            point(
                aside,
                EAST,
                GameMode::Survival,
                world(&[], &[]),
                [(1, wolf)],
            )
        };
        assert_eq!(pointed(0.0), Pointed::Creature(1), "it stands across");
        let along = std::f32::consts::FRAC_PI_2;
        assert_eq!(pointed(along), Pointed::Nothing, "it stands along the line");
    }

    /// The first block along the line, found by stepping along it in tiny
    /// steps: slow, but plainly right away from block edges.
    fn first_block_by_small_steps(
        eye: Vec3,
        direction: Vec3,
        reach: f32,
        sight: impl Fn(IVec3) -> Sight,
    ) -> Option<IVec3> {
        let direction = direction.normalize();
        let steps = (reach / 1.0e-3) as u32;
        (0..=steps)
            .map(|i| (eye + direction * (i as f32 * 1.0e-3)).floor().as_ivec3())
            .find(|&pos| sight(pos) == Sight::Block)
    }

    #[test]
    fn the_pointed_block_matches_stepping_along_the_line_in_every_direction() {
        // A ball of scattered blocks around the eyes, some water among them.
        let sight = |pos: IVec3| {
            let hash = (pos.x * 73 + pos.y * 151 + pos.z * 283).rem_euclid(7);
            match hash {
                0 => Sight::Block,
                1 => Sight::Water,
                _ => Sight::Empty,
            }
        };
        let eye = Vec3::new(0.37, 0.61, 0.53);
        for yaw_step in 0..24 {
            for pitch_step in 1..12 {
                let yaw = yaw_step as f32 * std::f32::consts::TAU / 24.0 + 0.01;
                let pitch =
                    pitch_step as f32 * std::f32::consts::PI / 12.0 - std::f32::consts::FRAC_PI_2;
                let direction = Vec3::new(
                    yaw.cos() * pitch.cos(),
                    pitch.sin(),
                    yaw.sin() * pitch.cos(),
                );
                let expected = first_block_by_small_steps(
                    eye,
                    direction,
                    block_reach(GameMode::Survival),
                    sight,
                )
                .map_or(Pointed::Nothing, Pointed::Block);
                let pointed = point(eye, direction, GameMode::Survival, sight, no_creatures());
                assert_eq!(pointed, expected, "looking along {direction}");
            }
        }
    }

    #[test]
    fn the_entered_face_leads_to_the_place_the_line_crosses_just_before_the_block() {
        // The place next to the block through the entered face is the one the
        // line passes through just before it reaches the block. The place of
        // the eyes is empty.
        let sight = |pos: IVec3| {
            if pos != IVec3::ZERO && (pos.x * 73 + pos.y * 151 + pos.z * 283).rem_euclid(5) == 0 {
                Sight::Block
            } else {
                Sight::Empty
            }
        };
        let eye = Vec3::new(0.37, 0.61, 0.53);
        let mut checked = 0;
        for yaw_step in 0..24 {
            for pitch_step in 1..12 {
                let yaw = yaw_step as f32 * std::f32::consts::TAU / 24.0 + 0.01;
                let pitch =
                    pitch_step as f32 * std::f32::consts::PI / 12.0 - std::f32::consts::FRAC_PI_2;
                let direction = Vec3::new(
                    yaw.cos() * pitch.cos(),
                    pitch.sin(),
                    yaw.sin() * pitch.cos(),
                );
                let Pointed::Block(block) =
                    point(eye, direction, GameMode::Survival, sight, no_creatures())
                else {
                    continue;
                };
                let step = 1.0e-3;
                let unit = direction.normalize();
                let before = (0..10_000)
                    .map(|i| (eye + unit * (i as f32 * step)).floor().as_ivec3())
                    .take_while(|&pos| pos != block)
                    .last();
                let Some(before) = before else {
                    continue;
                };
                assert_eq!(
                    entered_face(eye, direction, block).map(|face| block + face),
                    Some(before),
                    "looking along {direction} at {block}"
                );
                checked += 1;
            }
        }
        assert!(checked > 100, "most directions meet a block, got {checked}");
    }

    #[test]
    fn a_direction_that_is_not_a_number_points_at_nothing() {
        let pointed = point(
            EYE,
            Vec3::NAN,
            GameMode::Survival,
            world(&[block_east(1.0)], &[]),
            no_creatures(),
        );
        assert_eq!(pointed, Pointed::Nothing);
    }

    /// A new world with the blocks `blocks`, as ids with states, high over its land,
    /// each at a place counted from a place in the open there.
    fn open_air(blocks: &[(IVec3, &str, &BlockStates)]) -> (MadeWorld, IVec3) {
        let mut world = MadeWorld::new(WorldSeed::chosen(1425));
        let feet = world.start_feet().floor().as_ivec3();
        let chunk = crate::world::streaming::chunk_of_feet(feet.as_vec3());
        world.follow(&[chunk].into_iter().collect());
        let middle = IVec3::new(chunk.x * 16 + 8, feet.y + 20, chunk.y * 16 + 8);
        for (at, id, states) in blocks {
            let put = world.set_block_with_states(middle + *at, id, states);
            assert_eq!(put, Ok(()), "{id}");
        }
        (world, middle)
    }

    /// Each state of `states` and its value.
    fn states(states: &[(&str, &str)]) -> BlockStates {
        states
            .iter()
            .try_fold(BlockStates::new(), |all, (name, value)| {
                all.with(name, value)
            })
            .unwrap_or_default()
    }

    // Issue #1425; specification/CONTROLS.md, Block highlight and crosshair: a block
    // that does not fill its square is pointed at only where the line meets the block
    // itself. The shapes are those of game-mechanics/BLOCKS.md, Blocks: shapes.
    #[test]
    fn past_a_block_smaller_than_its_square_the_one_behind_is_pointed_at() {
        let door = |open| {
            let on_the_north = [("facing", "north"), ("half", "lower"), ("hinge", "left")];
            states(&[&on_the_north[..], &[("open", open)]].concat())
        };
        let (shut, open) = (door("no"), door("yes"));
        let on_the_wall = states(&[("facing", "south")]);
        let none = BlockStates::new();
        let layer = crate::blocks::kinds::snow::layer_states(2);
        // Looking north from the south: a place across and up on the block, and one
        // past it, in its square's south side.
        let cases = [
            // The hinge is on the left of who looks at the door from the north.
            ("wooden_door", &open, (0.94, 0.5), (0.5, 0.5)),
            ("torch", &none, (0.5, 0.5), (0.3, 0.5)),
            ("torch", &on_the_wall, (0.5, 0.5), (0.7, 0.5)),
            ("fence", &none, (0.5, 0.5), (0.2, 0.2)),
            // It runs on to the stone behind it.
            ("fence_gate", &none, (0.5, 0.5), (0.1, 0.5)),
            ("chest", &none, (0.5, 0.5), (0.5, 0.95)),
            ("bed", &none, (0.5, 0.3), (0.5, 0.8)),
            ("snow", &layer, (0.5, 0.1), (0.5, 0.6)),
            ("wooden_stairs", &none, (0.5, 0.3), (0.5, 0.3)),
        ];
        let look = |world: &MadeWorld, middle: IVec3, from: Vec3, at: Vec3| {
            let eye = middle.as_vec3() + from;
            let way = middle.as_vec3() + at - eye;
            let empty_hands = Inventory::default();
            let sight = sight_in(world, &empty_hands, whole_plants);
            match point(eye, way, GameMode::Survival, sight, no_creatures()) {
                Pointed::Block(block) => Some(block - middle),
                _ => None,
            }
        };
        let (here, behind) = (IVec3::ZERO, IVec3::NEG_Z);
        for (name, states, on_it, past) in cases {
            let id = format!("wanderlands:block:{name}");
            let (world, middle) = open_air(&[
                (here, &id, states),
                (behind, "wanderlands:block:stone", &none),
            ]);
            // Straight ahead, so that the line stays as far across and as high.
            let straight = |(x, y): (f32, f32)| {
                look(&world, middle, Vec3::new(x, y, 2.5), Vec3::new(x, y, 0.5))
            };
            assert_eq!(straight(on_it), Some(here), "at {name}, {states:?}");
            if past != on_it {
                assert_eq!(straight(past), Some(behind), "past {name}, {states:?}");
            }
        }
        // A shut door stands along the north of its square: a line from the south side
        // to the west goes past it.
        let west = IVec3::NEG_X;
        let (world, middle) = open_air(&[
            (here, "wanderlands:block:wooden_door", &shut),
            (west, "wanderlands:block:stone", &none),
        ]);
        let from = Vec3::new(1.5, 0.5, 1.2);
        let past = look(&world, middle, from, Vec3::new(0.0, 0.5, 0.6));
        assert_eq!(past, Some(west), "past a shut door");
        let at_it = look(&world, middle, from, Vec3::new(0.5, 0.5, 0.1));
        assert_eq!(at_it, Some(here), "at a shut door");
    }

    // specification/CONTROLS.md, Block highlight and crosshair; game-mechanics/BLOCKS.md,
    // Blocks: plants: the pictures have clear parts, through which what is behind shows.
    #[test]
    fn a_plant_is_pointed_at_at_its_blades_only() {
        // The lower half of the picture shows the plant.
        let low = Arc::new(Blades::new(IVec2::new(1, 2), vec![false, true]));
        let plant = IVec3::new(2, 10, 0);
        let sight = |pos| {
            if pos == plant {
                Sight::Part(Part::Blades(low.clone()))
            } else if pos == plant + IVec3::X {
                Sight::Block
            } else {
                Sight::Empty
            }
        };
        for (height, block) in [(10.25, plant), (10.75, plant + IVec3::X)] {
            let eye = EYE.with_y(height);
            let pointed = point(eye, EAST, GameMode::Survival, sight, no_creatures());
            assert_eq!(pointed, Pointed::Block(block), "{height} high");
        }
    }

    #[test]
    fn what_is_pointed_at_among_steps_and_posts_matches_stepping_along_the_line() {
        let step = vec![
            (Vec3::ZERO, Vec3::new(1.0, 0.5, 1.0)),
            (Vec3::new(0.0, 0.5, 0.0), Vec3::new(1.0, 1.0, 0.5)),
        ];
        let post = vec![(Vec3::new(0.375, 0.0, 0.375), Vec3::new(0.625, 1.0, 0.625))];
        // It reaches into the square above, as a door's panel does.
        let panel = vec![(Vec3::ZERO, Vec3::new(0.125, 2.0, 1.0))];
        let boxes = |pos: IVec3| match (pos.x * 73 + pos.y * 151 + pos.z * 283).rem_euclid(9) {
            0 => Some(&step),
            1 => Some(&post),
            2 => Some(&panel),
            _ => None,
        };
        let sight = |pos| {
            boxes(pos).map_or(Sight::Empty, |boxes| {
                Sight::Part(Part::Boxes(boxes.clone()))
            })
        };
        let eye = Vec3::new(0.37, 0.61, 0.53);
        let reach = block_reach(GameMode::Survival);
        let (mut met, mut missed) = (0, 0);
        for yaw_step in 0..40 {
            for pitch_step in 1..20 {
                let yaw = yaw_step as f32 * std::f32::consts::TAU / 40.0 + 0.01;
                let pitch = pitch_step as f32 * std::f32::consts::PI / 20.0 - 1.56;
                let direction = Vec3::new(
                    yaw.cos() * pitch.cos(),
                    pitch.sin(),
                    yaw.sin() * pitch.cos(),
                );
                let expected = (0..=(reach / 1.0e-3) as u32)
                    .map(|i| eye + direction * (i as f32 * 1.0e-3))
                    .find(|at| {
                        let square = at.floor();
                        boxes(square.as_ivec3()).is_some_and(|boxes| {
                            boxes.iter().any(|(low, high)| {
                                let at = *at - square;
                                at.cmpge(*low).all() && at.cmple(*high).all()
                            })
                        })
                    })
                    .map(|at| at.floor().as_ivec3());
                let found = first_block(eye, direction, reach, sight).map(|(pos, _)| pos);
                assert_eq!(found, expected, "looking along {direction}");
                *(if found.is_some() {
                    &mut met
                } else {
                    &mut missed
                }) += 1;
            }
        }
        assert!(met > 50 && missed > 50, "{met} met, {missed} missed");
    }

    // What a player on another computer breaks or uses comes another way than where they
    // look (PROTOCOL.md), so the thin blocks they see have to be found from any look.
    #[test]
    fn a_player_who_looks_elsewhere_can_be_turned_to_every_thin_block() {
        let none = BlockStates::new();
        for name in [
            "wooden_door",
            "torch",
            "fence",
            "fence_gate",
            "high_grass",
            "snow",
        ] {
            let id = format!("wanderlands:block:{name}");
            let (world, middle) = open_air(&[(IVec3::ZERO, &id, &none)]);
            let feet = middle.as_vec3() + Vec3::new(0.5, 0.0, 2.5);
            let away = Body::at(feet, 2.0);
            let empty_hands = Inventory::default();
            let sight = sight_in(&world, &empty_hands, whole_plants);
            let turned = turned_to(&away, GameMode::Survival, (middle, IVec3::Y), &sight)
                .or_else(|| turned_to(&away, GameMode::Survival, (middle, IVec3::Z), &sight));
            assert!(turned.is_some(), "{name}");
        }
    }
}

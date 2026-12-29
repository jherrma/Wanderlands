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
//! stops it, so no creature behind a block can be pointed at
//! (`specification/TOOLS-AND-WEAPONS.md`, Fighting). A creature beyond the
//! reach for hitting is not pointed at and does not stop the line.

use bevy::math::ops;
use bevy::prelude::*;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sight {
    /// Nothing there: the line passes.
    Empty,
    /// Water: the line passes to the block behind.
    Water,
    /// A block that can be pointed at; it stops the line.
    Block,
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
        if sight(cell) == Sight::Block {
            return Some((cell, distance));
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
    (enter <= leave).then_some(enter)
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
/// between. They look there as they are, or at the middle of the face: what a
/// player on another computer does comes another way than where they look.
pub(crate) fn turned_to(
    body: &Body,
    mode: GameMode,
    (block, face): BlockFace,
    sight: impl Fn(IVec3) -> Sight,
) -> Option<Body> {
    let (eye, _) = eye_and_view(body);
    let to = block.as_vec3() + (Vec3::ONE + face.as_vec3()) / 2.0 - eye;
    let turned = Body {
        yaw: ops::atan2(-to.x, -to.z),
        pitch: ops::atan2(to.y, to.xz().length()),
        ..*body
    };
    [*body, turned].into_iter().find(|body| {
        let (eye, view) = eye_and_view(body);
        let first = first_block(eye, view, block_reach(mode), &sight);
        // From inside a block no face of it is seen.
        first.is_some_and(|(found, _)| found == block)
            && entered_face(eye, view, block).is_none_or(|seen| seen == face)
    })
}

/// Whether a player with `body` in `mode` can hit what has the hit box `area` from
/// where they are: they reach it, and nothing `sight` stops at is between them and some
/// part of it. They may look anywhere, as for [`turned_to`].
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
    let corners = (0..8).map(|at| area.corner(IVec3::new(at & 1, at >> 1 & 1, at >> 2)));
    eye.distance(nearest) <= hit_reach(mode)
        && (seen.into_iter())
            .chain([nearest, area.middle()])
            .chain(corners)
            .any(|place| {
                let (way, far) = ((place - eye).normalize_or_zero(), eye.distance(place));
                first_block(eye, way, far, &sight).is_none()
            })
}

/// What stops the line of pointing in the world `shown` of a player with this
/// `inventory`: still water and lava too while an empty bucket is in hand.
pub(crate) fn sight_in<G: Ground>(shown: &G, inventory: &Inventory) -> impl Fn(IVec3) -> Sight {
    let fills = points_at_fluid(inventory);
    move |pos| {
        if fills && shown.is_still_fluid(pos) {
            Sight::Block
        } else {
            shown.sight(pos)
        }
    }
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
    mut players: Query<Pointing>,
) {
    for (player, &mode, body, inventory, breaks, mut pointed) in &mut players {
        let sight = sight_in(&*shown, inventory);
        if let Some(at) = breaks.and_then(|breaks| breaks.block) {
            let sees = turned_to(body, mode, at, sight).is_some();
            pointed.0 = if sees {
                Pointed::Block(at.0)
            } else {
                Pointed::Nothing
            };
            continue;
        }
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
    use crate::creatures::kinds::COW;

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
}

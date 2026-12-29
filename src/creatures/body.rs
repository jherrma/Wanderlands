//! A creature's body: where it stands, the box it fills as it moves and
//! stands, and the box in which the player points at it and hits it
//! (`game-mechanics/CREATURES.md`, Creatures: sizes, Creatures: hit boxes).

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::ops;
use bevy::prelude::*;

use super::kinds::Form;
use crate::player::ground::Collision;
use crate::player::movement::{
    Axis, CONTACT, FASTEST_FALL, GRAVITY, JUMP_SPEED, TOP_SINK_PER_TICK, WATER_GRAVITY,
    move_box_along, move_up,
};
use crate::tick::TICKS_PER_SECOND;

/// The highest rise a creature climbs, in blocks (`specification/MOBS.md`,
/// How creatures move: a one-block step).
pub const HIGHEST_STEP: f32 = 1.0;

/// How much of the way between level and upright a creature raises or lowers
/// itself in a tick as it gets onto a wall or off it. No spec says how fast: it is
/// part of the look.
const RAISED_PER_TICK: f32 = 0.25;

/// An upright box square to the axes of the world, from its lowest corner to
/// its highest: the room something takes among the blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreatureBox {
    pub min: Vec3,
    pub max: Vec3,
}

/// An upright box that is turned with a creature: its hit box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitBox {
    /// The centre of the bottom of the box.
    pub feet: Vec3,
    /// The sine and cosine of its turn about the upright axis.
    turn: (f32, f32),
    /// From its middle to its right side, and from its middle to its front.
    half: Vec2,
    height: f32,
}

impl HitBox {
    /// The place in the world of `at`, a place seen from the box: from the
    /// feet, unturned.
    fn to_world(self, at: Vec3) -> Vec3 {
        let (sin, cos) = self.turn;
        self.feet + Vec3::new(at.x * cos + at.z * sin, at.y, at.z * cos - at.x * sin)
    }

    /// The direction `along` of the world, as seen from the box.
    fn seen(self, along: Vec3) -> Vec3 {
        let (sin, cos) = self.turn;
        Vec3::new(
            along.x * cos - along.z * sin,
            along.y,
            along.x * sin + along.z * cos,
        )
    }

    /// Where the corner `unit` of the box is, each part of it 0 at the one
    /// end of the box and 1 at the other.
    pub fn corner(self, unit: IVec3) -> Vec3 {
        let unit = unit.as_vec3();
        self.to_world(Vec3::new(
            (unit.x * 2.0 - 1.0) * self.half.x,
            unit.y * self.height,
            (unit.z * 2.0 - 1.0) * self.half.y,
        ))
    }

    /// `point` and `direction` as seen from the box, and the box as it sees
    /// itself: a line meets the box at the same distance either way.
    pub fn from_inside(self, point: Vec3, direction: Vec3) -> (Vec3, Vec3, CreatureBox) {
        let half = Vec3::new(self.half.x, 0.0, self.half.y);
        let area = CreatureBox {
            min: -half,
            max: half + Vec3::Y * self.height,
        };
        (self.seen(point - self.feet), self.seen(direction), area)
    }

    /// The place in the box that is nearest to `point`.
    pub fn nearest_to(self, point: Vec3) -> Vec3 {
        let (seen, _, area) = self.from_inside(point, Vec3::ZERO);
        self.to_world(seen.clamp(area.min, area.max))
    }

    /// The middle of the box.
    pub fn middle(self) -> Vec3 {
        self.feet + Vec3::Y * self.height / 2.0
    }

    /// How far it is from `area`, in blocks; 0 where they reach into each other.
    pub fn distance_to(self, area: CreatureBox) -> f32 {
        let across = |x: f32, z: f32, half: Vec2| {
            Vec2::new((x.abs() - half.x).max(0.0), (z.abs() - half.y).max(0.0)).length_squared()
        };
        // Across the ground the nearest point of one of the two is a corner.
        let (middle, half) = ((area.min + area.max) / 2.0, (area.max - area.min) / 2.0);
        let corners = [(0, 0), (0, 1), (1, 0), (1, 1)];
        let nearest = corners
            .into_iter()
            .flat_map(|(x, z)| {
                let theirs = Vec3::new(
                    middle.x + (x * 2 - 1) as f32 * half.x,
                    self.feet.y,
                    middle.z + (z * 2 - 1) as f32 * half.z,
                );
                let theirs = self.seen(theirs - self.feet);
                let own = self.corner(IVec3::new(x, 0, z)) - middle;
                [
                    across(theirs.x, theirs.z, self.half),
                    across(own.x, own.z, half.xz()),
                ]
            })
            .fold(f32::INFINITY, f32::min);
        let above = (area.min.y - self.feet.y - self.height)
            .max(self.feet.y - area.max.y)
            .max(0.0);
        (nearest + above * above).sqrt()
    }

    /// The smallest box square to the axes of the world that takes it in.
    pub fn around(self) -> CreatureBox {
        let (sin, cos) = (self.turn.0.abs(), self.turn.1.abs());
        let half = Vec3::new(
            self.half.x * cos + self.half.y * sin,
            0.0,
            self.half.x * sin + self.half.y * cos,
        );
        CreatureBox {
            min: self.feet - half,
            max: self.feet + half + Vec3::Y * self.height,
        }
    }
}

/// The hit box of the tests: the box itself, unturned.
#[cfg(test)]
impl From<CreatureBox> for HitBox {
    fn from(area: CreatureBox) -> Self {
        let size = area.max - area.min;
        let middle = (area.min + area.max) / 2.0;
        Self {
            feet: middle.with_y(area.min.y),
            turn: (0.0, 1.0),
            half: Vec2::new(size.x, size.z) / 2.0,
            height: size.y,
        }
    }
}

/// Where a creature wants to go: whatever decides for it sets this, and its
/// body walks that way at every tick until it is set again. It starts at rest.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Steering {
    /// The direction across the ground, x and z of the world. Only where it
    /// points counts, not how long it is; zero is standing still.
    pub towards: Vec2,
    /// How fast, in blocks per second.
    pub speed: f32,
    /// Set while it climbs: then nothing but this and blocks holds it.
    pub climb: Option<Climb>,
}

/// One tick of climbing a wall (`specification/MOBS.md`, Climbing).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Climb {
    /// How far up it goes in this tick, in blocks; 0 as it gets over the top.
    pub rise: f32,
    /// The direction of the wall across the ground, which it faces.
    pub wall: Vec2,
}

impl Steering {
    /// Walking towards `towards` at `speed` blocks per second.
    pub fn walk(towards: Vec2, speed: f32) -> Self {
        Self {
            towards,
            speed,
            climb: None,
        }
    }

    /// The direction and the distance of the walk of one tick, or `None` for a
    /// creature that stands still. A direction or a speed that is no number is
    /// standing still too, and so is an endless speed, whose walk would never
    /// be done.
    fn of_one_tick(self) -> Option<(Vec2, f32)> {
        let towards = self.towards.try_normalize()?;
        let distance = self.speed / TICKS_PER_SECOND as f32;
        (distance > 0.0 && distance.is_finite()).then_some((towards, distance))
    }
}

/// The turn about the upright axis that faces along `towards` (x and z), a
/// direction one block long: 0 faces -Z and a positive turn is to the left.
/// It is worked out from the basic operations alone, so that it is the same
/// to the bit on every platform; it is off by less than a millionth.
pub(super) fn yaw_along(towards: Vec2) -> f32 {
    let (ahead, left) = (-towards.y, -towards.x);
    let (least, most) = (
        ahead.abs().min(left.abs()),
        ahead.abs().max(left.abs()).max(f32::MIN_POSITIVE),
    );
    // The angle from the nearer axis, at most an eighth of a turn, as the
    // series of the arc tangent, its last terms fitted to end there.
    let slope = least / most;
    let square = slope * slope;
    let series = [
        0.002_866_226,
        -0.016_165_737,
        0.042_909_61,
        -0.075_289_64,
        0.106_562_64,
        -0.142_089,
        0.199_935_51,
        -0.333_331_45,
        1.0,
    ];
    let angle = slope * series.iter().fold(0.0, |sum, term| sum * square + term);
    let angle = if left.abs() > ahead.abs() {
        FRAC_PI_2 - angle
    } else {
        angle
    };
    let angle = if ahead < 0.0 { PI - angle } else { angle };
    if left < 0.0 { -angle } else { angle }
}

/// A creature's body: an upright box standing on its feet, which does not
/// turn, and the hit box, which turns with the creature.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CreatureBody {
    /// The centre of the bottom of the box.
    pub feet: Vec3,
    /// Where the feet were before the last tick, to draw the creature
    /// between ticks.
    pub before: Vec3,
    /// Upward speed in blocks per tick; negative while falling.
    pub vertical_speed: f32,
    /// The creature's turn about the upright axis, in radians; 0 faces -Z
    /// and a positive turn is to the left, as the player's.
    pub yaw: f32,
    /// Its turn before the last tick, to draw the creature between ticks.
    pub yaw_before: f32,
    /// Whether it stood on a block at the end of the last tick's fall.
    pub on_ground: bool,
    /// Whether it climbed in the last tick, or got over the top of a wall.
    pub climbing: bool,
    /// How far it is raised against a wall, before the last tick and now: 0
    /// level, 1 upright.
    pub raised: (f32, f32),
    /// Its sizes.
    pub form: Form,
}

impl CreatureBody {
    /// A body of the sizes `form` at rest at `feet`, facing `yaw`.
    pub fn at(form: Form, feet: Vec3, yaw: f32) -> Self {
        Self {
            feet,
            before: feet,
            vertical_speed: 0.0,
            yaw,
            yaw_before: yaw,
            on_ground: false,
            climbing: false,
            raised: (0.0, 0.0),
            form,
        }
    }

    /// The box the body fills as it moves and stands.
    pub fn creature_box(&self) -> CreatureBox {
        let half = Vec3::new(self.form.width / 2.0, 0.0, self.form.width / 2.0);
        CreatureBox {
            min: self.feet - half,
            max: self.feet + half + Vec3::Y * self.form.height,
        }
    }

    /// The box in which the crosshair points at it and a blow hits it. It takes
    /// in the body as it is seen, so that of one that is upright against a wall
    /// is as high as the creature is long.
    pub fn hit_box(&self) -> HitBox {
        let hit = self.form.hit;
        let (length, height) = if self.raised.1 > 0.5 {
            (hit.height, hit.length)
        } else {
            (hit.length, hit.height)
        };
        HitBox {
            feet: self.feet,
            turn: ops::sin_cos(self.yaw),
            half: Vec2::new(hit.width, length) / 2.0,
            height,
        }
    }

    /// One tick of getting `upright` against a wall, or level again.
    pub(super) fn raise(&mut self, upright: bool) {
        let by = if upright {
            RAISED_PER_TICK
        } else {
            -RAISED_PER_TICK
        };
        self.raised = (self.raised.1, (self.raised.1 + by).clamp(0.0, 1.0));
    }

    /// One tick of climbing as `steering` says: it goes up, then across,
    /// as far as blocks let it, and faces the wall.
    fn climb(&mut self, climb: Climb, steering: Steering, collision: impl Fn(IVec3) -> Collision) {
        self.vertical_speed = 0.0;
        self.on_ground = false;
        self.yaw = yaw_along(climb.wall);
        let (width, height) = (self.form.width, self.form.height);
        (self.feet, _) = move_up(self.feet, width, height, climb.rise, &collision);
        if let Some((towards, distance)) = steering.of_one_tick() {
            self.walk(towards * distance, collision);
        }
    }

    /// One tick: the body falls as the player does until a block of
    /// `collision` holds it, then it walks where `steering` says, facing that
    /// way (`specification/MOBS.md`, How creatures move). Blocks stop it as
    /// they stop the player. A creature on the ground that meets a rise of at
    /// most [`HIGHEST_STEP`] jumps up as the player does, if there is room for
    /// it up there.
    ///
    /// In `water` it sinks as slowly as a player who does nothing, and a
    /// creature that `swims` stays at its level; out of the water a creature
    /// that swims does not walk. One that climbs is held by the wall instead.
    /// Gives whether it landed on a block or stood on one.
    pub fn tick(
        &mut self,
        steering: Steering,
        swims: bool,
        in_water: bool,
        collision: impl Fn(IVec3) -> Collision,
    ) -> bool {
        self.before = self.feet;
        self.yaw_before = self.yaw;
        self.climbing = steering.climb.is_some();
        self.raise(steering.climb.is_some_and(|climb| climb.rise != 0.0));
        if let Some(climb) = steering.climb {
            self.climb(climb, steering, collision);
            return false;
        }
        self.vertical_speed = if !in_water {
            (self.vertical_speed - GRAVITY).max(-FASTEST_FALL)
        } else if swims {
            0.0
        } else {
            (self.vertical_speed - WATER_GRAVITY).max(-TOP_SINK_PER_TICK)
        };
        let downward = self.vertical_speed < 0.0;
        let (width, height) = (self.form.width, self.form.height);
        let (feet, stopped) = move_up(self.feet, width, height, self.vertical_speed, &collision);
        self.feet = feet;
        if stopped {
            self.vertical_speed = 0.0;
        }
        self.on_ground = downward && stopped;
        if (in_water || !swims)
            && let Some((towards, distance)) = steering.of_one_tick()
        {
            self.yaw = yaw_along(towards);
            let climbs = self.walk(towards * distance, collision);
            if climbs && self.on_ground && !in_water {
                self.vertical_speed = JUMP_SPEED;
            }
        }
        self.on_ground
    }

    /// Moves the body by `by` (x and z) across the ground, as far as
    /// `collision` lets it, along one axis after the other, so that it slides
    /// along a wall it meets at an angle. Gives whether it met a rise it can
    /// climb.
    fn walk(&mut self, by: Vec2, collision: impl Fn(IVec3) -> Collision) -> bool {
        let size = (self.form.width / 2.0, self.form.height);
        let mut climbs = false;
        for (axis, distance) in [(Axis::X, by.x), (Axis::Z, by.y)] {
            let from = self.feet;
            if let Some(stop) = move_box_along(&mut self.feet, axis, distance, size, &collision) {
                climbs |= self.has_way_up(from, stop.top, axis, distance, &collision);
            }
        }
        climbs
    }

    /// Whether the body can climb from `from` onto a rise whose top is at the
    /// level `top`: it is no higher than a step, and nothing is in the way
    /// above it.
    fn has_way_up(
        &self,
        from: Vec3,
        top: f32,
        axis: Axis,
        distance: f32,
        collision: impl Fn(IVec3) -> Collision,
    ) -> bool {
        let (width, height) = (self.form.width, self.form.height);
        let rise = top - from.y;
        if !(rise > 0.0 && rise <= HIGHEST_STEP + CONTACT) {
            return false;
        }
        let (up, stopped) = move_up(from, width, height, rise, &collision);
        let mut up = up.with_y(top);
        !stopped
            && move_box_along(&mut up, axis, distance, (width / 2.0, height), &collision).is_none()
    }
}

/// The squares `area` reaches into. Touching a side of a square is not
/// reaching into it.
pub fn squares_in(area: CreatureBox) -> impl Iterator<Item = IVec3> {
    let low = area.min.floor().as_ivec3();
    let high = area.max.ceil().as_ivec3();
    (low.y..high.y).flat_map(move |y| {
        (low.z..high.z).flat_map(move |z| (low.x..high.x).map(move |x| IVec3::new(x, y, z)))
    })
}

/// Whether `area` is free of the blocks of `collision`: none reaches into it.
pub fn has_room(area: CreatureBox, collision: impl Fn(IVec3) -> Collision) -> bool {
    // One square lower too: a fence reaches higher than its square.
    let lower = CreatureBox {
        min: area.min - Vec3::Y,
        ..area
    };
    squares_in(lower).all(|pos| is_clear(area, pos, collision(pos)))
}

/// Whether `area` is free of the block of `collision` in the square `pos`.
pub(super) fn is_clear(area: CreatureBox, pos: IVec3, collision: Collision) -> bool {
    collision.boxes().all(|(low, high)| {
        let (low, high) = (pos.as_vec3() + low, pos.as_vec3() + high);
        (0..3).any(|axis| area.min[axis] >= high[axis] || area.max[axis] <= low[axis])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creatures::kinds::{Hit, kind};

    const FORM: Form = Form {
        width: 0.8,
        height: 1.25,
        hit: Hit {
            width: 0.5,
            length: 2.0,
            height: 1.5,
        },
        model: "",
    };

    #[test]
    fn the_box_stands_on_the_feet_and_is_as_wide_and_high_as_the_body() {
        let body = CreatureBody::at(FORM, Vec3::new(3.5, 65.0, -2.0), 0.7);
        let area = body.creature_box();
        let size = area.max - area.min;
        assert!((size - Vec3::new(0.8, 1.25, 0.8)).abs().max_element() < 1.0e-5);
        assert_eq!(
            area.min.y, body.feet.y,
            "the bottom of the box is at the feet"
        );
        let bottom_centre = Vec3::new(
            (area.min.x + area.max.x) / 2.0,
            area.min.y,
            (area.min.z + area.max.z) / 2.0,
        );
        assert!((bottom_centre - body.feet).abs().max_element() < 1.0e-5);
    }

    #[test]
    fn the_hit_box_turns_with_the_creature_and_the_room_it_takes_does_not() {
        // game-mechanics/CREATURES.md, Creatures: hit boxes.
        let north = CreatureBody::at(FORM, Vec3::ZERO, 0.0);
        let west = CreatureBody::at(FORM, Vec3::ZERO, FRAC_PI_2);
        let size = |body: &CreatureBody| {
            let area = body.hit_box().around();
            area.max - area.min
        };
        assert!((size(&north) - Vec3::new(0.5, 1.5, 2.0)).length() < 1.0e-5);
        assert!((size(&west) - Vec3::new(2.0, 1.5, 0.5)).length() < 1.0e-5);
        assert_eq!(north.creature_box(), west.creature_box());
    }

    /// Ground up to level 64.
    fn ground(pos: IVec3) -> Collision {
        if pos.y <= 64 {
            Collision::FULL
        } else {
            Collision::Passable
        }
    }

    #[test]
    fn a_creature_falls_until_it_lands_on_a_block_and_then_stays() {
        // Issue #182: with nothing below, it falls until it lands.
        let mut body = CreatureBody::at(FORM, Vec3::new(0.5, 70.0, 0.5), 0.0);
        let mut last = body.feet.y;
        for _ in 0..60 {
            body.tick(Steering::default(), false, false, ground);
            assert!(body.feet.y <= last, "it never rises");
            last = body.feet.y;
        }
        assert_eq!(
            body.feet,
            Vec3::new(0.5, 65.0, 0.5),
            "it lies on the ground"
        );
        assert!(body.tick(Steering::default(), false, false, ground));
        assert_eq!(body.before, body.feet, "it stays");
    }

    #[test]
    fn only_a_creature_of_the_water_stays_where_it_is_in_the_water() {
        // specification/MOBS.md, How creatures move: the fish stays in it.
        let start = Vec3::new(0.5, 70.0, 0.5);
        let mut fish = CreatureBody::at(FORM, start, 0.0);
        let mut cow = fish;
        fish.tick(Steering::default(), true, true, ground);
        cow.tick(Steering::default(), false, true, ground);
        assert_eq!(fish.feet, start);
        assert!(cow.feet.y < start.y, "a creature of the land sinks");
    }

    #[test]
    fn a_cow_has_no_room_under_a_gap_one_block_high_and_a_chicken_has() {
        // Issue #182: a cow is 1.4 high, a chicken 0.7.
        let gap = |pos: IVec3| {
            if pos.y == 65 {
                Collision::Passable
            } else {
                Collision::FULL
            }
        };
        let fits = |id: &str| {
            kind(id).map(|kind| {
                let body = CreatureBody::at(kind.grown, Vec3::new(0.5, 65.0, 0.5), 0.0);
                has_room(body.creature_box(), gap)
            })
        };
        assert_eq!(fits("wanderlands:creature:cow"), Some(false));
        assert_eq!(fits("wanderlands:creature:chicken"), Some(true));
    }

    /// The grown body of the kind with the full id `id`, at `feet`.
    fn grown(id: &str, feet: Vec3) -> CreatureBody {
        let form = kind(id).map_or(FORM, |kind| kind.grown);
        CreatureBody::at(form, feet, 0.0)
    }

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// Where the body is after `ticks` ticks of walking to +X at `speed`, and
    /// the highest its feet were. At no tick is it inside a block of `blocks`.
    fn walk_east(
        body: &mut CreatureBody,
        speed: f32,
        ticks: u32,
        blocks: impl Fn(IVec3) -> Collision,
    ) -> (Vec3, f32) {
        let mut highest = body.feet.y;
        for _ in 0..ticks {
            body.tick(Steering::walk(Vec2::X, speed), false, false, &blocks);
            highest = highest.max(body.feet.y);
            // A hair less than the body, for the rounding of touching.
            let area = body.creature_box();
            let inner = CreatureBox {
                min: area.min + CONTACT,
                max: area.max - CONTACT,
            };
            assert!(has_room(inner, &blocks), "inside a block at {}", body.feet);
        }
        (body.feet, highest)
    }

    /// The ground, and from x = 3 on `wall` blocks more on top of it.
    fn rise(wall: i32) -> impl Fn(IVec3) -> Collision {
        move |pos| {
            if pos.x >= 3 {
                ground(pos - IVec3::Y * wall)
            } else {
                ground(pos)
            }
        }
    }

    const COW: &str = "wanderlands:creature:cow";
    const CHICKEN: &str = "wanderlands:creature:chicken";

    #[test]
    fn a_creature_walks_where_it_is_steered_at_its_speed_and_faces_that_way() {
        let mut body = grown(COW, START);
        let (feet, _) = walk_east(&mut body, 1.0, 40, ground);
        assert!((feet - START - Vec3::X * 2.0).length() < 1.0e-4, "{feet}");
        let faces = Quat::from_rotation_y(body.yaw) * Vec3::NEG_Z;
        assert!((faces - Vec3::X).length() < 1.0e-5, "{faces}");
    }

    #[test]
    fn a_creature_faces_every_way_it_is_steered() {
        for step in 0..64 {
            let (z, x) = ops::sin_cos(step as f32 / 64.0 * std::f32::consts::TAU);
            let faces = Quat::from_rotation_y(yaw_along(Vec2::new(x, z))) * Vec3::NEG_Z;
            assert!((faces - Vec3::new(x, 0.0, z)).length() < 1.0e-5, "{x} {z}");
        }
    }

    #[test]
    fn a_direction_or_speed_that_is_no_number_leaves_a_creature_where_it_is() {
        for steering in [
            Steering::walk(Vec2::NAN, 1.0),
            Steering::walk(Vec2::INFINITY, 1.0),
            Steering::walk(Vec2::X, f32::NAN),
            Steering::walk(Vec2::X, f32::INFINITY),
            Steering::walk(Vec2::ZERO, 1.0),
        ] {
            let mut body = grown(COW, START);
            body.tick(steering, false, false, ground);
            assert_eq!(body.feet, START, "{steering:?}");
        }
    }

    #[test]
    fn a_creature_climbs_a_rise_of_one_block_and_is_stopped_by_one_of_two() {
        // Issue #182; specification/MOBS.md, How creatures move. At the
        // slowest and the fastest speeds of game-mechanics/CREATURES.md.
        for id in [COW, CHICKEN] {
            for speed in [1.0, 7.0] {
                let ticks = (6.0 / speed * 20.0) as u32;
                let (feet, _) = walk_east(&mut grown(id, START), speed, ticks, rise(1));
                assert_eq!(feet.y, 66.0, "{id} at {speed} is up");
                assert!(feet.x > 4.0, "{id} at {speed} walks on: {feet}");
                let mut body = grown(id, START);
                let (feet, highest) = walk_east(&mut body, speed, ticks, rise(2));
                assert_eq!(highest, 65.0, "{id} does not even jump");
                assert!((feet.x + body.form.width / 2.0 - 3.0).abs() < 1.0e-4);
            }
        }
    }

    #[test]
    fn a_creature_does_not_jump_at_a_step_with_no_room_above_it() {
        // A cow is 1.4 high: one block over the step is too low for it.
        let low = |pos: IVec3| match pos.y {
            67 if pos.x >= 3 => Collision::FULL,
            _ => rise(1)(pos),
        };
        let (_, highest) = walk_east(&mut grown(COW, START), 1.0, 120, low);
        assert_eq!(highest, 65.0);
        let (feet, _) = walk_east(&mut grown(CHICKEN, START), 1.0, 120, low);
        assert_eq!(feet.y, 66.0, "a chicken fits");
    }

    #[test]
    fn a_cow_is_stopped_by_a_gap_one_block_high_and_a_chicken_walks_through() {
        // Issue #182: a cow is 1.4 high, a chicken 0.7.
        let gap = |pos: IVec3| match pos.y {
            66.. if pos.x == 3 => Collision::FULL,
            _ => ground(pos),
        };
        assert!(walk_east(&mut grown(COW, START), 1.0, 120, gap).0.x < 3.0);
        assert!(walk_east(&mut grown(CHICKEN, START), 1.0, 120, gap).0.x > 4.0);
    }

    #[test]
    fn a_creature_that_walks_off_an_edge_falls_until_it_lands() {
        let (feet, _) = walk_east(&mut grown(COW, START), 1.0, 120, |pos| rise(-3)(pos));
        assert_eq!(feet.y, 62.0);
    }

    #[test]
    fn the_same_steering_gives_the_same_place_on_every_target() {
        // specification/MOBS.md, Rules: the same on every platform.
        let mut body = grown(COW, START);
        for tick in 0..400 {
            let towards = Vec2::new(1.0, (tick / 40) as f32 * 0.3 - 1.0);
            let steering = Steering::walk(towards, 2.5);
            body.tick(steering, false, false, rise(1));
        }
        let place = [body.feet.x, body.feet.y, body.feet.z, body.yaw].map(f32::to_bits);
        assert_eq!(
            place,
            [1109261487, 1115947008, 1092784832, 3223783447],
            "feet at {}: this target moves the creature differently. No spec gives these \
             exact bits; they are a baseline recorded on Linux and reviewed",
            body.feet
        );
    }

    #[test]
    fn a_fence_below_reaches_into_the_room_above_it() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: a fence stops as a box
        // 1.5 blocks high.
        let fence = |pos: IVec3| {
            Collision::of_height(if pos == IVec3::new(0, 64, 0) {
                1.5
            } else {
                0.0
            })
        };
        let on_it = |y| {
            let body = CreatureBody::at(FORM, Vec3::new(0.5, y, 0.5), 0.0);
            has_room(body.creature_box(), fence)
        };
        assert!(!on_it(65.0));
        assert!(on_it(65.5));
    }

    #[test]
    fn the_distance_from_a_turned_hit_box_is_that_of_the_nearest_points() {
        // Against a search over many points of the other box.
        let kind = kind("wanderlands:creature:murkling").copied();
        let Some(form) = kind.map(|kind| kind.grown) else {
            return assert!(kind.is_some());
        };
        for turn in 0..12 {
            let yaw = turn as f32 * 0.55;
            let at = Vec3::new(yaw.sin(), 0.3 * yaw - 1.0, yaw.cos()) * (0.4 * yaw);
            let hit = CreatureBody::at(form, Vec3::ZERO, yaw).hit_box();
            let area = CreatureBox {
                min: at - Vec3::new(0.3, 0.0, 0.3),
                max: at + Vec3::new(0.3, 1.8, 0.3),
            };
            let steps = 30;
            let mut nearest = f32::INFINITY;
            for (x, y, z) in (0..=steps)
                .flat_map(|x| (0..=steps).map(move |y| (x, y)))
                .flat_map(|(x, y)| (0..=steps).map(move |z| (x, y, z)))
            {
                let share = Vec3::new(x as f32, y as f32, z as f32) / steps as f32;
                let point = area.min + (area.max - area.min) * share;
                let (seen, _, own) = hit.from_inside(point, Vec3::X);
                nearest = nearest.min(seen.distance(seen.clamp(own.min, own.max)));
            }
            let distance = hit.distance_to(area);
            assert!(
                (distance - nearest).abs() < 0.05,
                "turned by {yaw}: {distance}, not {nearest}"
            );
        }
    }
}

//! A creature's body: where it stands, the box it fills as it moves and
//! stands, and the box in which the player points at it and hits it
//! (`game-mechanics/CREATURES.md`, Creatures: sizes, Creatures: hit boxes).

use bevy::math::ops;
use bevy::prelude::*;

use super::kinds::Form;
use crate::player::ground::Collision;
use crate::player::movement::{FASTEST_FALL, GRAVITY, TOP_SINK_PER_TICK, WATER_GRAVITY, move_up};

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

    /// The box in which the crosshair points at it and a blow hits it.
    pub fn hit_box(&self) -> HitBox {
        let hit = self.form.hit;
        HitBox {
            feet: self.feet,
            turn: ops::sin_cos(self.yaw),
            half: Vec2::new(hit.width, hit.length) / 2.0,
            height: hit.height,
        }
    }

    /// One tick at rest: the body falls as the player does until a block of
    /// `collision` holds it (`specification/MOBS.md`, How creatures move),
    /// and in `water` it sinks as slowly as a player who does nothing. A
    /// creature that `swims` stays where it is in the water. Gives whether it
    /// landed on a block or stood on one.
    pub fn tick(
        &mut self,
        swims: bool,
        in_water: bool,
        collision: impl Fn(IVec3) -> Collision,
    ) -> bool {
        self.before = self.feet;
        self.vertical_speed = if !in_water {
            (self.vertical_speed - GRAVITY).max(-FASTEST_FALL)
        } else if swims {
            0.0
        } else {
            (self.vertical_speed - WATER_GRAVITY).max(-TOP_SINK_PER_TICK)
        };
        let (width, height) = (self.form.width, self.form.height);
        let (feet, stopped) = move_up(self.feet, width, height, self.vertical_speed, collision);
        self.feet = feet;
        if stopped {
            self.vertical_speed = 0.0;
        }
        stopped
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
    squares_in(lower).all(|pos| {
        collision(pos).boxes().all(|(low, high)| {
            let (low, high) = (pos.as_vec3() + low, pos.as_vec3() + high);
            (0..3).any(|axis| area.min[axis] >= high[axis] || area.max[axis] <= low[axis])
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creatures::kinds::{Hit, kind};
    use std::f32::consts::FRAC_PI_2;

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
            body.tick(false, false, ground);
            assert!(body.feet.y <= last, "it never rises");
            last = body.feet.y;
        }
        assert_eq!(
            body.feet,
            Vec3::new(0.5, 65.0, 0.5),
            "it lies on the ground"
        );
        assert!(body.tick(false, false, ground));
        assert_eq!(body.before, body.feet, "it stays");
    }

    #[test]
    fn only_a_creature_of_the_water_stays_where_it_is_in_the_water() {
        // specification/MOBS.md, How creatures move: the fish stays in it.
        let start = Vec3::new(0.5, 70.0, 0.5);
        let mut fish = CreatureBody::at(FORM, start, 0.0);
        let mut cow = fish;
        fish.tick(true, true, ground);
        cow.tick(false, true, ground);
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
}

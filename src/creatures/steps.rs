//! Where a creature can go from a square it stands in (`specification/
//! MOBS.md`, How creatures move): the squares beside it that hold its body and
//! that it gets to as its body moves ([`super::body`]).
//!
//! Every creature is narrower than a block, so one that stands in the middle
//! of a column stands on the blocks of that column alone. A place is the
//! middle of a column at the level of its feet.
//!
//! A creature that climbs (`specification/MOBS.md`, Climbing) also gets straight
//! up the side of a wall onto its top, and jumps down from any height.

use std::cell::RefCell;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::body::{CreatureBody, CreatureBox, HIGHEST_STEP, has_room, is_clear, squares_in};
use super::ground::CreatureWorld;
use super::kinds::Form;
use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::fire::FIRE_ID;
use crate::player::ground::Collision;
use crate::player::movement::CONTACT;

/// The highest drop a creature walks off, in blocks (`game-mechanics/
/// CREATURES.md`, Friendly creatures and wolves, Moving). The game spec says
/// so of friendly creatures; it says nothing of the others, which keep to it
/// too, as a longer fall hurts. Only one that climbs jumps down farther
/// (`specification/MOBS.md`, Climbing).
pub const DEEPEST_DROP: f32 = 3.0;

/// How near to the side of its square a block has to come to be a wall for a
/// creature that climbs in the square beside it, in blocks. No rule of the game:
/// a chest is a little smaller than its square, and the panel of a door at the
/// far side of its square is out of reach.
const WALL_WITHIN: f32 = 0.2;

/// What decides where a creature gets to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mover {
    pub form: Form,
    pub swims: bool,
    /// Whether it climbs walls now.
    pub climbs: bool,
}

/// Whether a creature gets from the place `from` to the place `to` beside it by
/// climbing: a jump does not take it there.
pub fn is_climb(from: Vec3, to: Vec3) -> bool {
    to.y - from.y > HIGHEST_STEP + CONTACT
}

/// Whether the way from the place `from` to the place `to` beside it is a drop
/// that only a creature that climbs jumps down.
pub fn is_deep(from: Vec3, to: Vec3) -> bool {
    from.y - to.y > DEEPEST_DROP + CONTACT
}

/// Whether two places are the same, but for a rounding.
pub fn is_same(a: Vec3, b: Vec3) -> bool {
    a.distance_squared(b) < 1.0e-4
}

/// What a creature minds in a square beside its blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Within {
    Nothing,
    Water,
    /// Lava or fire.
    Harm,
}

/// The squares of the world as creatures look at them. Each is read from the
/// world once and then remembered, so one view serves the searches of one
/// tick, during which no block changes.
pub struct Squares<'w, W> {
    world: &'w W,
    seen: RefCell<HashMap<IVec3, (Collision, Within)>>,
}

impl<'w, W: CreatureWorld> Squares<'w, W> {
    pub fn of(world: &'w W) -> Self {
        Self {
            world,
            seen: RefCell::default(),
        }
    }

    /// The square at `pos`. One that is not loaded is taken for a block.
    fn at(&self, pos: IVec3) -> (Collision, Within) {
        *self.seen.borrow_mut().entry(pos).or_insert_with(|| {
            if !self.world.is_loaded(pos) {
                return (Collision::FULL, Within::Nothing);
            }
            let within = match self.world.block_id(pos) {
                None => return (Collision::Passable, Within::Nothing),
                Some(WATER_ID) => Within::Water,
                Some(LAVA_ID | FIRE_ID) => Within::Harm,
                Some(_) => Within::Nothing,
            };
            (self.world.collision(pos), within)
        })
    }

    /// Whether a creature can be in `area`: no block reaches into it, nor lava
    /// or fire, and water only for one that is `wet` already.
    fn is_open(&self, area: CreatureBox, wet: bool) -> bool {
        // One square lower too: a fence reaches higher than its square.
        let lower = CreatureBox {
            min: area.min - Vec3::Y,
            ..area
        };
        let lowest = area.min.y.floor() as i32;
        squares_in(lower).all(|pos| {
            let (collision, within) = self.at(pos);
            let minds = match within {
                Within::Nothing => false,
                Within::Water => !wet,
                Within::Harm => true,
            };
            !(minds && pos.y >= lowest) && is_clear(area, pos, collision)
        })
    }

    fn is_in_water(&self, area: CreatureBox) -> bool {
        squares_in(area).any(|pos| self.at(pos).1 == Within::Water)
    }

    /// What stops a body in the square at `pos`; a block where it is not loaded.
    pub fn collision(&self, pos: IVec3) -> Collision {
        self.at(pos).0
    }

    /// Whether `area` is dry and free of lava and fire.
    pub fn is_harmless(&self, area: CreatureBox) -> bool {
        squares_in(area).all(|pos| self.at(pos).1 == Within::Nothing)
    }

    /// The level on which a body `width` wide stands in the middle of
    /// `column` when it comes from the level `from`: that of the highest block
    /// no more than a step above it. `None` where that is too deep a drop, or
    /// a fence or a closed fence gate, which nothing stands on.
    fn floor(&self, column: IVec2, width: f32, from: f32) -> Option<f32> {
        self.top(column, width, from, from - DEEPEST_DROP)
            .and_then(|(top, fence)| (!fence).then_some(top))
    }

    /// [`Self::floor`] with the fences and the closed fence gates, and whether
    /// it is one of them, down to the level `deepest`.
    fn top(&self, column: IVec2, width: f32, from: f32, deepest: f32) -> Option<(f32, bool)> {
        let highest = from + HIGHEST_STEP + CONTACT;
        let deepest = deepest - CONTACT;
        let (low, high) = (0.5 - width / 2.0, 0.5 + width / 2.0);
        let mut floor: Option<(f32, bool)> = None;
        for y in (deepest.floor() as i32 - 1..=highest.floor() as i32).rev() {
            // A block reaches at most half a block above its square, so only
            // the square below the first one found can reach higher.
            if floor.is_some_and(|(top, _)| top >= y as f32 + 2.0) {
                break;
            }
            let collision = self.at(IVec3::new(column.x, y, column.y)).0;
            let fence = matches!(collision, Collision::Box { height } if height > 1.0);
            for (least, most) in collision.boxes() {
                let under = least.x < high && most.x > low && least.z < high && most.z > low;
                let top = y as f32 + most.y;
                if under && top <= highest && floor.is_none_or(|(best, _)| top > best) {
                    floor = Some((top, fence));
                }
            }
        }
        floor.filter(|&(top, _)| top >= deepest)
    }

    /// The place in the column beside that of the place `from`, `by` columns
    /// along x and z (each -1, 0 or 1), that `mover` gets to: by a step
    /// ([`Self::step`]), or up a wall or down from any height if it climbs. It
    /// comes down on a fence too, which it climbs over. `None` where there is
    /// none.
    pub fn next(&self, mover: Mover, from: Vec3, by: IVec2) -> Option<Vec3> {
        let Mover {
            form,
            swims,
            climbs,
        } = mover;
        if !climbs || swims {
            return self.step(form, swims, from, by);
        }
        let lowest = self.world.lowest() as f32;
        self.top(column_of(from) + by, form.width, from.y, lowest)
            .and_then(|(floor, _)| self.walk(form, from, by, floor))
            .or_else(|| {
                let straight = by.x == 0 || by.y == 0;
                straight.then(|| self.climb_up(form, from, by)).flatten()
            })
    }

    /// The place on top of the wall in the column `by` columns beside that of
    /// `from`, which a creature of the sizes `form` that climbs gets to straight
    /// up its side, from `from` on: the first top with room for it. A fence and a
    /// closed fence gate are such a wall. `None` where there is no wall, where it
    /// has a hole on the way or where something is in the way above.
    pub fn climb_up(&self, form: Form, from: Vec3, by: IVec2) -> Option<Vec3> {
        let column = column_of(from) + by;
        let to = from + Vec3::new(by.x as f32, 0.0, by.y as f32);
        let wet = self.is_in_water(body_box(form, from));
        let open = |a: Vec3, b: Vec3| {
            let area = around(body_box(form, a), body_box(form, b));
            self.is_open(area, wet)
        };
        let mut level = from.y;
        // A fence in the square below may still reach up here.
        let first = (from.y + CONTACT).floor() as i32;
        for y in first - 1.. {
            let pos = IVec3::new(column.x, y, column.y);
            if !self.world.is_loaded(pos) {
                return None;
            }
            let collision = self.at(pos).0;
            let is_wall = collision.boxes().any(|(least, most)| {
                let (near, far) = (WALL_WITHIN, 1.0 - WALL_WITHIN);
                (by.x <= 0 || least.x <= near)
                    && (by.x >= 0 || most.x >= far)
                    && (by.y <= 0 || least.z <= near)
                    && (by.y >= 0 || most.z >= far)
            });
            if y >= first && !is_wall {
                return None;
            }
            let tops = collision.boxes().map(|(_, most)| y as f32 + most.y);
            let top = tops.fold(level, f32::max);
            if !is_wall || top <= level + CONTACT {
                continue;
            }
            if !open(from.with_y(level), from.with_y(top)) {
                return None;
            }
            level = top;
            if open(from.with_y(top), to.with_y(top)) {
                return Some(to.with_y(top));
            }
        }
        None
    }

    /// The place in the column beside that of the place `from`, `by` columns
    /// along x and z (each -1, 0 or 1), that a creature of the sizes `form`
    /// can walk to; for one that `swims`, swim to at its level. `None` where
    /// there is none.
    pub fn step(&self, form: Form, swims: bool, from: Vec3, by: IVec2) -> Option<Vec3> {
        if swims {
            let to = from + Vec3::new(by.x as f32, 0.0, by.y as f32);
            let area = around(body_box(form, from), body_box(form, to));
            let water = squares_in(area).all(|pos| self.at(pos).1 == Within::Water);
            return (water && has_room(area, |pos| self.at(pos).0)).then_some(to);
        }
        let floor = self.floor(column_of(from) + by, form.width, from.y)?;
        self.walk(form, from, by, floor)
    }

    /// The place on the level `floor` in the column `by` columns beside that of
    /// `from`, if nothing is in the way of a creature of the sizes `form` that
    /// walks there and jumps up or falls down to it.
    fn walk(&self, form: Form, from: Vec3, by: IVec2, floor: f32) -> Option<Vec3> {
        if by.x != 0 && by.y != 0 && floor != from.y {
            return None;
        }
        let to = Vec3::new(from.x + by.x as f32, floor, from.z + by.y as f32);
        let across = |level: f32| {
            let (from, to) = (from.with_y(level), to.with_y(level));
            around(body_box(form, from), body_box(form, to))
        };
        let wet = self.is_in_water(body_box(form, from));
        // Up where it stands, across, and down where it goes.
        let top = from.y.max(floor);
        let open = |area| self.is_open(area, wet);
        let fits = open(across(top))
            && (floor <= from.y
                || open(around(
                    body_box(form, from),
                    body_box(form, from.with_y(top)),
                )))
            && (floor >= from.y
                || open(around(body_box(form, to), body_box(form, to.with_y(top)))));
        fits.then_some(to)
    }

    /// The place a creature of the sizes `form` with its feet at `feet`
    /// stands in: the middle of the nearest column under it that holds it up,
    /// or that it is in, if it `swims`.
    pub fn place_of(&self, form: Form, swims: bool, feet: Vec3) -> Option<Vec3> {
        let middle =
            |column: IVec2| Vec3::new(column.x as f32 + 0.5, feet.y, column.y as f32 + 0.5);
        if swims {
            return Some(middle(column_of(feet)));
        }
        let area = body_box(form, feet);
        let (low, high) = (area.min.floor().as_ivec3(), area.max.ceil().as_ivec3());
        (low.z..high.z)
            .flat_map(|z| (low.x..high.x).map(move |x| IVec2::new(x, z)))
            .filter_map(|column| {
                // One that climbed onto a fence stands there.
                let (floor, _) = self.top(column, form.width, feet.y, feet.y - DEEPEST_DROP)?;
                let holds = (floor - feet.y).abs() < 0.01;
                holds.then(|| middle(column).with_y(floor))
            })
            .min_by(|a, b| {
                a.distance_squared(feet)
                    .total_cmp(&b.distance_squared(feet))
            })
    }

    /// The place on the ground at or below `feet`, for something `width` wide:
    /// under the feet, or the middle of the column beside them that holds it up.
    /// `None` where there is none that a creature could stand on.
    pub fn ground_under(&self, feet: Vec3, width: f32) -> Option<Vec3> {
        let half = Vec2::splat(width / 2.0);
        let (low, high) = ((feet.xz() - half).floor(), (feet.xz() + half).ceil());
        let own = column_of(feet);
        (low.y as i32..high.y as i32)
            .flat_map(|z| (low.x as i32..high.x as i32).map(move |x| IVec2::new(x, z)))
            .filter_map(|column| {
                // No step up from here.
                let floor = self.floor(column, width, feet.y - HIGHEST_STEP)?;
                let middle = Vec3::new(column.x as f32 + 0.5, floor, column.y as f32 + 0.5);
                Some(if column == own {
                    feet.with_y(floor)
                } else {
                    middle
                })
            })
            .max_by(|a, b| {
                let near = |place: &Vec3| -place.xz().distance_squared(feet.xz());
                a.y.total_cmp(&b.y).then(near(a).total_cmp(&near(b)))
            })
    }

    /// Where a creature of the sizes `form` can stand in the column of `place`,
    /// at most some 8 blocks above or below it, the nearest levels first. One
    /// that `swims` can be in the water at that very level only.
    pub fn standing_near(&self, form: Form, swims: bool, place: Vec3) -> Option<Vec3> {
        let column = column_of(place);
        let middle = Vec3::new(column.x as f32 + 0.5, place.y, column.y as f32 + 0.5);
        if swims {
            let mut room = squares_in(body_box(form, middle));
            let water = room.all(|pos| self.at(pos).1 == Within::Water);
            return water.then_some(place);
        }
        // Each look at the ground reaches from a step up to the deepest drop.
        [0.0, 4.0, -4.0, 8.0].into_iter().find_map(|up| {
            let floor = self.floor(column, form.width, place.y + up)?;
            let room = body_box(form, middle.with_y(floor));
            self.is_open(room, false).then(|| place.with_y(floor))
        })
    }

    /// Whether the ground all around the way from `feet` to `to` is at the level
    /// of the feet, with room for a creature of the sizes `form`.
    pub fn is_even(&self, form: Form, feet: Vec3, to: Vec3) -> bool {
        let area = around(body_box(form, feet), body_box(form, to));
        let (low, high) = (area.min.floor().as_ivec3(), area.max.ceil().as_ivec3());
        (feet.y - to.y).abs() < 0.01
            && self.is_open(area, false)
            && (low.z..high.z)
                .flat_map(|z| (low.x..high.x).map(move |x| IVec2::new(x, z)))
                .all(|column| self.floor(column, 1.0, feet.y) == Some(feet.y))
    }

    /// Whether a creature of the sizes `form` can go straight from `feet` to
    /// the place `to` at the same level.
    pub fn is_straight(&self, form: Form, feet: Vec3, to: Vec3) -> bool {
        let (from, to) = (body_box(form, feet.with_y(to.y)), body_box(form, to));
        self.is_open(around(from, to), self.is_in_water(from))
    }
}

/// The column (x and z) of `place`.
pub fn column_of(place: Vec3) -> IVec2 {
    place.floor().as_ivec3().xz()
}

/// The room a creature needs to stand or walk at `feet`: that of its body, and
/// a little above its head, so that it takes only a gap higher than itself.
fn body_box(form: Form, feet: Vec3) -> CreatureBox {
    let body = CreatureBody::at(form, feet, 0.0).creature_box();
    CreatureBox {
        max: body.max + Vec3::Y * CONTACT,
        ..body
    }
}

/// The smallest box that takes in both.
fn around(a: CreatureBox, b: CreatureBox) -> CreatureBox {
    CreatureBox {
        min: a.min.min(b.min),
        max: a.max.max(b.max),
    }
}

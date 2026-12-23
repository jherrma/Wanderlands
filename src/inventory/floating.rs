//! How a lying item moves in water: it floats up to the surface and stays
//! there, flowing water carries it along its flow, and falling water carries
//! it down (`specification/FLUIDS.md`, The player and water;
//! `game-mechanics/MISC.md`, Items in water). Still water and lava carry
//! nothing along.
//!
//! An item is carried by the water of the one block it is in, or by the
//! water it floats on. No spec says how deep a floating item sits: its
//! bottom comes to lie on the surface, as it lies on a block.

use bevy::prelude::*;

use crate::fluids::water::FALLING;
use crate::player::ground::Collision;
use crate::player::movement::{FLOW_PUSH_PER_TICK, flow_of};
use crate::render::dropped::ITEM_SIZE;
use crate::render::flat_world::water_height_of;
use crate::tick::TICKS_PER_SECOND;
use crate::world::block_world::BlockWorld;

use super::drops::{LyingItem, RESTING, fall, top_of};

/// How fast an item in water rises to the surface, in blocks per second
/// (`game-mechanics/MISC.md`, Items in water).
const RISE_SPEED: f32 = 1.39;

/// The rise in one tick.
const RISE_PER_TICK: f32 = RISE_SPEED / TICKS_PER_SECOND as f32;

/// One tick of the movement of an item: carried by the water it is in or
/// floats on, where `water` gives the level of the water in a block, or else
/// falling ([`fall`]). An item that falls onto water stays on its surface. An
/// item in a part of the world that is not loaded waits, and none is carried
/// into such a part.
pub fn fall_or_float(
    item: &mut LyingItem,
    collision: impl Fn(IVec3) -> Collision,
    holds: impl Fn(IVec3) -> bool,
    water: impl Fn(IVec3) -> Option<u8>,
) {
    let place = item.position.floor().as_ivec3();
    if !holds(place) {
        return;
    }
    let Some(carrier) = carrier(item.position, &water) else {
        fall_onto_water(item, &collision, &holds, &water);
        return;
    };
    if water(carrier) == Some(FALLING) {
        carry_down(item, carrier, &collision, &water);
    } else {
        let surface = surface_of(carrier, &water);
        if item.position.y > surface {
            fall_onto_water(item, &collision, &holds, &water);
        } else {
            float(item, surface, &collision);
        }
    }
    let (flow, _) = flow_of([carrier], &water);
    for (axis, part) in [(Vec3::X, flow.x), (Vec3::Z, flow.z)] {
        carry_along(item, axis, part, &collision, &holds);
    }
    item.chunk = BlockWorld::chunk_of(item.position.floor().as_ivec3());
}

/// How high the water in the block at `pos` stands in it, 0 to 1; `None`
/// where there is none.
fn height_in(pos: IVec3, water: impl Fn(IVec3) -> Option<u8>) -> Option<f32> {
    water_height_of(|at| water(at).map(Some), pos)
}

/// The water block that carries an item at `position`: the one it is in, or
/// the full one below it on whose surface it floats.
fn carrier(position: Vec3, water: impl Fn(IVec3) -> Option<u8>) -> Option<IVec3> {
    let place = position.floor().as_ivec3();
    if water(place).is_some() {
        return Some(place);
    }
    let below = place.saturating_sub(IVec3::Y);
    let afloat = position.y - place.y as f32 <= RESTING && height_in(below, &water) == Some(1.0);
    afloat.then_some(below)
}

/// The level up to which an item in the block `carrier` can rise in one
/// tick: the surface of the water, or the top of the water block above. It
/// ends below water that falls, which would carry the item down again.
fn surface_of(carrier: IVec3, water: impl Fn(IVec3) -> Option<u8>) -> f32 {
    let above = carrier.saturating_add(IVec3::Y);
    let top = match water(above) {
        Some(level) if level != FALLING => above,
        _ => carrier,
    };
    top.y as f32 + height_in(top, water).unwrap_or(0.0)
}

/// Lets an item under the surface at the level `surface` rise towards it,
/// or as far as a block above leaves it room. An item that has too little
/// room under a block sinks at the same speed until it has.
fn float(item: &mut LyingItem, surface: f32, collision: impl Fn(IVec3) -> Collision) {
    // The highest water block an item can rise to is at most one above its
    // own, so a block over that water is the only one in its way.
    let over = surface.ceil() as i32;
    let within = item.position - item.position.floor();
    let room = collision(item.position.floor().as_ivec3().with_y(over))
        .boxes()
        .filter(|(low, high)| covers_ground(*low, *high, within))
        .map(|(low, _)| over as f32 + low.y - ITEM_SIZE)
        .fold(surface, f32::min);
    let y = item.position.y;
    item.position.y = if y < room {
        (y + RISE_PER_TICK).min(room)
    } else {
        (y - RISE_PER_TICK).max(room)
    };
    item.velocity = Vec3::ZERO;
}

/// Carries an item in the falling water of `carrier` down, until a block or
/// water that does not fall ends the fall.
fn carry_down(
    item: &mut LyingItem,
    carrier: IVec3,
    collision: impl Fn(IVec3) -> Collision,
    water: impl Fn(IVec3) -> Option<u8>,
) {
    let y = item.position.y;
    let below = carrier.saturating_sub(IVec3::Y);
    let end = match water(below) {
        Some(FALLING) => None,
        Some(_) => Some(carrier.y as f32),
        None => top_of(collision(below), below.y, item.position),
    };
    let down = y - FLOW_PUSH_PER_TICK;
    match end.filter(|&end| end >= down) {
        Some(end) => {
            item.position.y = end.min(y);
            item.velocity = Vec3::ZERO;
        }
        None => {
            item.position.y = down;
            item.velocity = Vec3::NEG_Y * FLOW_PUSH_PER_TICK;
        }
    }
}

/// [`fall`], ended by the surface of the first water on the way.
fn fall_onto_water(
    item: &mut LyingItem,
    collision: impl Fn(IVec3) -> Collision,
    holds: impl Fn(IVec3) -> bool,
    water: impl Fn(IVec3) -> Option<u8>,
) {
    let from = item.position;
    fall(item, collision, holds);
    let place = from.floor().as_ivec3();
    let surface = (item.position.y.floor() as i32..=place.y)
        .rev()
        .filter_map(|y| height_in(place.with_y(y), &water).map(|height| y as f32 + height))
        .find(|&surface| surface <= from.y && surface >= item.position.y);
    if let Some(surface) = surface {
        item.position.y = surface;
        item.velocity = Vec3::ZERO;
    }
}

/// Carries an item one tick along `axis`, at `part` of the speed of flowing
/// water, against the axis where `part` is negative. A block in the way of
/// the item's edge stops it.
fn carry_along(
    item: &mut LyingItem,
    axis: Vec3,
    part: f32,
    collision: impl Fn(IVec3) -> Collision,
    holds: impl Fn(IVec3) -> bool,
) {
    if part == 0.0 {
        return;
    }
    let to = item.position + axis * (part * FLOW_PUSH_PER_TICK);
    let edge = to + axis * (ITEM_SIZE / 2.0).copysign(part);
    let place = edge.floor().as_ivec3();
    // A block may reach up into the place above its own, as a fence does.
    let stopped = [place, place.saturating_sub(IVec3::Y)]
        .into_iter()
        .any(|at| {
            let within = edge - at.as_vec3();
            collision(at).boxes().any(|(low, high)| {
                covers_ground(low, high, within) && low.y <= within.y && within.y < high.y - RESTING
            })
        });
    if !stopped && holds(to.floor().as_ivec3()) {
        item.position = to;
    }
}

/// Whether a box from `low` to `high` stands on the point `within` of its
/// block's square, seen from above.
fn covers_ground(low: Vec3, high: Vec3, within: Vec3) -> bool {
    [0, 2]
        .into_iter()
        .all(|i| low[i] <= within[i] && within[i] < high[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fluids::water::STILL;
    use crate::items::stack::ItemStack;
    use crate::world::block_world::CHUNK_WIDTH;

    /// The level of the lowest place above the ground of the tests, and the
    /// height of the ground's top.
    const BED: i32 = 65;

    /// How far from a wanted place an item may be for rounding, in blocks.
    const NEAR: f32 = 1.0e-3;

    fn item_at(position: Vec3) -> LyingItem {
        LyingItem {
            key: 1,
            chunk: IVec2::ZERO,
            stack: ItemStack::new("wanderlands:item:dirt", 1),
            position,
            velocity: Vec3::ZERO,
            ticks_lying: 0,
            can_pick_up: true,
        }
    }

    fn on_the_bed() -> LyingItem {
        item_at(Vec3::new(0.5, BED as f32, 0.5))
    }

    fn ground(pos: IVec3) -> Collision {
        if pos.y < BED {
            Collision::FULL
        } else {
            Collision::Passable
        }
    }

    /// The ground with full blocks where `placed` says.
    fn ground_and(placed: impl Fn(IVec3) -> bool) -> impl Fn(IVec3) -> Collision {
        move |pos| {
            if placed(pos) {
                Collision::FULL
            } else {
                ground(pos)
            }
        }
    }

    /// Still water `deep` blocks deep on the ground.
    fn still(deep: i32) -> impl Fn(IVec3) -> Option<u8> {
        move |pos| (BED..BED + deep).contains(&pos.y).then_some(STILL)
    }

    /// Water one block deep that flows towards +X, one level more for each
    /// block, from the still water at x = 0 on; dry behind its last level.
    fn towards_x(pos: IVec3) -> Option<u8> {
        (pos.y == BED && (0..=7).contains(&pos.x)).then_some(pos.x as u8)
    }

    /// Runs `ticks` ticks and returns the item's place after each.
    fn run(
        item: &mut LyingItem,
        ticks: u32,
        collision: impl Fn(IVec3) -> Collision,
        water: impl Fn(IVec3) -> Option<u8>,
    ) -> Vec<Vec3> {
        (0..ticks)
            .map(|_| {
                fall_or_float(item, &collision, |_| true, &water);
                item.position
            })
            .collect()
    }

    #[test]
    fn an_item_in_still_water_rises_straight_up_at_its_speed() {
        // game-mechanics/MISC.md, Items in water: 1.39 blocks per second,
        // which is 20 ticks; still water does not push (issue #258).
        let mut item = on_the_bed();
        run(&mut item, 20, ground, still(3));
        let rose = item.position - on_the_bed().position;
        assert!(rose.abs_diff_eq(Vec3::Y * 1.39, NEAR), "moved by {rose}");
    }

    #[test]
    fn an_item_stays_on_the_surface_of_still_water() {
        // specification/FLUIDS.md, The player and water: it rises to the
        // surface and stays there; also when it falls into the water.
        let surface = Vec3::new(0.5, (BED + 3) as f32, 0.5);
        for start in [on_the_bed().position, surface + Vec3::Y * 10.0] {
            let mut item = item_at(start);
            let places = run(&mut item, 120, ground, still(3));
            assert_eq!(places[80..], [surface; 40], "started at {start}");
            let highest = start.y.max(surface.y);
            assert!(places.iter().all(|at| at.y <= highest), "never above it");
        }
    }

    #[test]
    fn flowing_water_carries_an_item_along_its_flow_at_its_speed() {
        // game-mechanics/MISC.md, Items in water: 1.39 blocks per second,
        // whatever its level, also from one level to the next.
        for start in [1.1, 4.1] {
            let mut item = item_at(Vec3::new(start, BED as f32, 0.5));
            run(&mut item, 40, ground, towards_x);
            let went = item.position - Vec3::new(start, item.position.y, 0.5);
            assert!(
                went.abs_diff_eq(Vec3::X * 2.0 * 1.39, NEAR),
                "from {start} by {went}"
            );
        }
    }

    #[test]
    fn an_item_carried_out_of_the_water_comes_to_rest_on_the_ground() {
        // specification/ITEMS.md: it falls to the ground below.
        let mut item = item_at(Vec3::new(6.5, BED as f32, 0.5));
        let places = run(&mut item, 100, ground, towards_x);
        assert!(item.position.x >= 8.0, "past the last water");
        assert_eq!(item.position.y, BED as f32, "on the ground");
        assert_eq!(places[60..], [item.position; 40], "at rest");
    }

    #[test]
    fn a_block_stops_an_item_carried_by_the_water() {
        // specification/ITEMS.md: an item is never left inside a block.
        let wall = |pos: IVec3| pos.x == 3 && pos.y == BED;
        let mut item = item_at(Vec3::new(1.5, BED as f32, 0.5));
        run(&mut item, 100, ground_and(wall), |pos| {
            towards_x(pos).filter(|_| pos.x < 3)
        });
        assert!(
            (2.5..3.0).contains(&item.position.x),
            "in front of the wall, at {}",
            item.position
        );
    }

    #[test]
    fn falling_water_carries_an_item_down_at_its_speed() {
        // game-mechanics/MISC.md, Items in water: at the speed of flowing
        // water, 1.39 blocks per second.
        let column = |pos: IVec3| (pos.y >= BED).then_some(FALLING);
        let mut item = item_at(Vec3::new(0.5, (BED + 5) as f32, 0.5));
        run(&mut item, 20, ground, column);
        let sank = (BED + 5) as f32 - item.position.y;
        assert!((sank - 1.39).abs() < NEAR, "sank {sank}");
        run(&mut item, 100, ground, column);
        assert_eq!(item.position.y, BED as f32, "never into the ground");
    }

    #[test]
    fn an_item_lies_still_where_falling_water_meets_still_water() {
        // specification/FLUIDS.md, The player and water: it floats in the
        // still water and is carried down by the falling water above it. No
        // spec says how the two meet; the item must not jitter between them.
        let water = |pos: IVec3| match pos.y {
            y if y < BED => None,
            y if y < BED + 2 => Some(STILL),
            _ => Some(FALLING),
        };
        for start in [BED, BED + 5] {
            let mut item = item_at(Vec3::new(0.5, start as f32, 0.5));
            let places = run(&mut item, 100, ground, water);
            let meeting = Vec3::new(0.5, (BED + 2) as f32, 0.5);
            assert_eq!(places[80..], [meeting; 20], "started at {start}");
            let highest = meeting.y.max(start as f32);
            assert!(places.iter().all(|at| at.y <= highest), "no hop");
        }
    }

    #[test]
    fn an_item_rising_under_a_block_stays_in_the_water_below_it() {
        // specification/ITEMS.md: an item is never left inside a block.
        let roof = |pos: IVec3| pos.y == BED + 2;
        let mut item = on_the_bed();
        let places = run(&mut item, 100, ground_and(roof), still(2));
        assert!(places.iter().all(|at| at.y < (BED + 2) as f32));
        assert!(item.position.y > (BED + 1) as f32, "it rose");
        assert_eq!(places[60..], [item.position; 40], "at rest");
    }

    #[test]
    fn an_item_carried_over_a_chunk_border_belongs_to_the_chunk_it_lies_in() {
        // specification/ITEMS.md, Inventory and stacking: an item's time
        // runs, and it waits, with the chunk it lies in. A part of the
        // world that is not loaded takes no item.
        let border = CHUNK_WIDTH;
        let water = |pos: IVec3| towards_x(pos - IVec3::X * (border - 3));
        let start = Vec3::new(border as f32 - 0.5, BED as f32, 0.5);
        for loaded in [true, false] {
            let mut item = item_at(start);
            for _ in 0..20 {
                let holds = |pos: IVec3| loaded || pos.x < border;
                fall_or_float(&mut item, ground, holds, water);
            }
            assert_eq!(item.position.x >= border as f32, loaded);
            assert_eq!(item.chunk, IVec2::X * i32::from(loaded));
        }
    }
}

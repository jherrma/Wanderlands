//! The search for a creature's way: the shortest one over the places it can
//! get to ([`Squares::next`]), nearest to the goal first (A*).
//!
//! It works in whole numbers and looks at places in a fixed order, so the
//! same blocks give the same way on every platform.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::ground::CreatureWorld;
use super::steps::{Mover, Squares, column_of, is_climb, is_deep};

/// The most places one search goes on from. No rule of the game: it reaches
/// some 16 blocks around in the open, as far as any creature sees, and much
/// farther where the way is clear.
pub const MOST_PLACES: usize = 1024;

/// The cost of a step to the side, of one across a corner, and what a step up
/// or down costs more.
const STRAIGHT: u32 = 10;
const ACROSS: u32 = 14;
const UP_OR_DOWN: u32 = 5;
/// What climbing one block up a wall costs: a murkling gets 2.4 blocks along the
/// ground in that time (`game-mechanics/CREATURES.md`, Hostile creatures: speeds
/// and sight). A block of a drop that hurts costs as much. That is no rule of the
/// game: it lets a murkling take a short way around instead.
const CLIMB: u32 = 24;
/// The most one climb costs. No rule of the game: the search looks at every
/// place that costs less first, so with this a wall of any height is climbed
/// before the search ends, unless there is a way around it of some 16 blocks.
const LONGEST_CLIMB: u32 = 160;

/// The steps, first those to the sides, then those across the corners.
const STEPS: [(IVec2, u32); 8] = [
    (IVec2::new(1, 0), STRAIGHT),
    (IVec2::new(-1, 0), STRAIGHT),
    (IVec2::new(0, 1), STRAIGHT),
    (IVec2::new(0, -1), STRAIGHT),
    (IVec2::new(1, 1), ACROSS),
    (IVec2::new(1, -1), ACROSS),
    (IVec2::new(-1, 1), ACROSS),
    (IVec2::new(-1, -1), ACROSS),
];

/// What a search found: the places of the way, the start first.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    /// The way to the goal.
    Way(Vec<Vec3>),
    /// The search ended before it was through. This is the way to the place
    /// nearest to the goal, from where another search gets farther.
    Part(Vec<Vec3>),
    /// There is no way, or none nearer.
    Nothing,
}

struct Node {
    place: Vec3,
    cost: u32,
    /// The least it costs from here to the goal.
    left: u32,
    from: Option<usize>,
    done: bool,
}

/// What it costs to climb `blocks` blocks.
fn climb_cost(blocks: f32) -> u32 {
    ((blocks * CLIMB as f32) as u32).min(LONGEST_CLIMB)
}

/// About what it costs from `place` to `goal`: along the ground the least there
/// is, and for one that `climbs` the climb to a goal more than a step above.
fn cost_left(place: Vec3, goal: Vec3, climbs: bool) -> u32 {
    let apart = column_of(place)
        .as_i64vec2()
        .wrapping_sub(column_of(goal).as_i64vec2())
        .abs();
    let most = u32::try_from(apart.max_element()).unwrap_or(u32::MAX);
    let least = u32::try_from(apart.min_element()).unwrap_or(u32::MAX);
    most.saturating_mul(STRAIGHT)
        .saturating_add(least.saturating_mul(ACROSS - STRAIGHT))
        .saturating_add(if climbs {
            climb_cost(goal.y - place.y - 1.0)
        } else {
            0
        })
}

/// Which place this is: its column and its level, in steps far smaller than
/// any two floors of a column are apart.
fn key(place: Vec3) -> IVec3 {
    let column = column_of(place);
    IVec3::new(column.x, (place.y * 16.0).round() as i32, column.y)
}

/// The way of `mover` from the place `start` to a place that `is_goal`,
/// towards `goal`. Adds the places it went on from to `looked_at`.
pub fn search<W: CreatureWorld>(
    squares: &Squares<W>,
    mover: Mover,
    start: Vec3,
    goal: Vec3,
    is_goal: impl Fn(Vec3) -> bool,
    looked_at: &mut usize,
) -> Found {
    let mut nodes = vec![Node {
        place: start,
        cost: 0,
        left: cost_left(start, goal, mover.climbs),
        from: None,
        done: false,
    }];
    let mut known: HashMap<IVec3, usize> = HashMap::default();
    known.insert(key(start), 0);
    // The cheapest first; of equal ones the nearest to the goal, then the
    // first found.
    let mut open = BinaryHeap::from([Reverse((nodes[0].left, nodes[0].left, 0))]);
    let mut nearest = 0;
    let mut done = 0;
    while let Some(Reverse((_, _, at))) = open.pop() {
        if nodes[at].done {
            continue;
        }
        nodes[at].done = true;
        let (place, cost, left) = (nodes[at].place, nodes[at].cost, nodes[at].left);
        if is_goal(place) {
            return Found::Way(way_to(&nodes, at));
        }
        if left < nodes[nearest].left {
            nearest = at;
        }
        if done == MOST_PLACES {
            // Only a way that gets clearly nearer: so a creature that goes on
            // from its end comes to an end.
            let gets_nearer = nodes[nearest].left + STRAIGHT <= nodes[0].left;
            return if gets_nearer {
                Found::Part(way_to(&nodes, nearest))
            } else {
                Found::Nothing
            };
        }
        done += 1;
        *looked_at += 1;
        for (by, price) in STEPS {
            let Some(next) = squares.next(mover, place, by) else {
                continue;
            };
            let level = if is_climb(place, next) || is_deep(place, next) {
                climb_cost((next.y - place.y).abs())
            } else if next.y == place.y {
                0
            } else {
                UP_OR_DOWN
            };
            let cost = cost + price + level;
            let index = *known.entry(key(next)).or_insert(nodes.len());
            if index == nodes.len() {
                nodes.push(Node {
                    place: next,
                    cost,
                    left: cost_left(next, goal, mover.climbs),
                    from: Some(at),
                    done: false,
                });
            } else if cost < nodes[index].cost && !nodes[index].done {
                nodes[index].cost = cost;
                nodes[index].from = Some(at);
            } else {
                continue;
            }
            let left = nodes[index].left;
            open.push(Reverse((cost.saturating_add(left), left, index)));
        }
    }
    Found::Nothing
}

/// The places from the start to the node `at`.
fn way_to(nodes: &[Node], at: usize) -> Vec<Vec3> {
    let mut way: Vec<Vec3> = std::iter::successors(Some(at), |&at| nodes[at].from)
        .map(|at| nodes[at].place)
        .collect();
    way.reverse();
    way
}

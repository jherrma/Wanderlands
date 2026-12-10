//! The player's body: its size, walking, falling and collision with blocks
//! (issue #35), and the first-person view that the mouse turns (issue #41).
//!
//! The values come from the game spec: the size from
//! `game-mechanics/CREATURES.md` (Creatures: sizes, standing), the walking
//! speed and eye height from `game-mechanics/PLAYER.md` (Player: movement),
//! gravity and the fastest fall from `game-mechanics/PLAYER.md` (Player: falls,
//! air and drowning). The rules come from `specification/PLAYER.md` and
//! `specification/CONTROLS.md` (Movement): solid blocks stop the player, the
//! player falls when nothing is below, a one-block rise is not stepped up, and
//! holding shift keeps the player from walking off an edge (issue #37).
//!
//! Movement runs in game ticks of 0.05 s, 20 per second
//! (`game-mechanics/BREAKING-TIMES.md`), independent of the frame rate. The
//! camera is drawn between the last two ticks, so it moves smoothly.
//!
//! The mouse turns the view every frame, not in ticks, so turning feels
//! immediate; a tick walks in the direction the view faces at that tick.
//! Looking up and down stops at straight up and straight down. While the
//! player plays, the mouse pointer is hidden and held in the window, so
//! turning never stops at the edge of the screen. A browser can end the hold
//! on its own (Escape, another tab), so a click asks for it again.
//!
//! The same input gives the same movement on every platform
//! (`specification/PLATFORMS.md`): a tick uses only addition, subtraction,
//! multiplication, division, square root, rounding, comparison and the next
//! number up or down of `f32`, which IEEE 754 defines to the bit, and sine and
//! cosine from `bevy::math::ops`, which Bevy's `libm` feature makes the same
//! software routine on every target.

use bevy::math::ops;
use bevy::prelude::*;

use crate::tick::TICKS_PER_SECOND;

/// The player's width across the ground, in both directions, in blocks.
pub const WIDTH: f32 = 0.6;
/// The player's height while standing, in blocks.
pub const HEIGHT: f32 = 1.8;
/// The height of the eyes above the feet while standing, in blocks.
pub const EYE_HEIGHT: f32 = 1.62;
/// Walking speed, in blocks per second.
pub const WALK_SPEED: f32 = 4.317;
/// How much the downward speed grows each tick, in blocks per tick.
pub const GRAVITY: f32 = 0.08;
/// The fastest fall, in blocks per tick (78.4 blocks per second).
pub const FASTEST_FALL: f32 = 3.92;

/// Half the width: the distance from the centre of the feet to each side.
const HALF_WIDTH: f32 = WIDTH / 2.0;
/// Walking distance in one tick.
const WALK_PER_TICK: f32 = WALK_SPEED / TICKS_PER_SECOND as f32;
/// Faces closer than this count as touching. It absorbs the rounding of
/// placing the player exactly against a block, so a player standing on the
/// ground or pressed to a wall is not taken to be inside it. Far below
/// anything a player sees: a ten-thousandth of a block.
const CONTACT: f32 = 1.0e-4;

/// The movement keys held during one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MoveInput {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    /// Shift: keep the player from walking off an edge.
    pub keep_footing: bool,
}

/// The player's body.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// The centre of the bottom of the player's box.
    pub feet: Vec3,
    /// Upward speed in blocks per tick; negative while falling.
    pub vertical_speed: f32,
    /// The view's turn about the vertical axis, in radians; 0 looks along -Z
    /// and a positive turn is to the left.
    pub yaw: f32,
    /// The view's tilt up or down, in radians; 0 looks level, a positive tilt
    /// looks up, and it stays between straight down and straight up.
    pub pitch: f32,
}

impl Body {
    /// A body standing still with its feet at `feet`, looking level along
    /// `yaw`.
    pub fn at(feet: Vec3, yaw: f32) -> Self {
        Self {
            feet,
            vertical_speed: 0.0,
            yaw,
            pitch: 0.0,
        }
    }
}

/// Advances `body` by one tick with the keys of `input` held; `solid` says
/// whether the block at a position stops the player.
///
/// Gravity first, then the move: up or down, then along X, then along Z.
/// Moving one axis at a time lets a player who walks into a wall at an angle
/// slide along it. A block in the way stops the move on that axis at the
/// block's face; landing on a block or hitting one overhead ends the vertical
/// speed. Nothing lifts the player onto a higher block. A player on the
/// ground who keeps their footing walks along each axis only as far as some
/// block is still under them, so they stop at an edge and can still walk
/// along it.
pub fn tick(body: &mut Body, input: MoveInput, solid: impl Fn(IVec3) -> bool) {
    body.vertical_speed = (body.vertical_speed - GRAVITY).max(-FASTEST_FALL);
    let walk = walk_step(body.yaw, input);
    let downward = body.vertical_speed < 0.0;
    let stopped = move_along(&mut body.feet, Axis::Y, body.vertical_speed, &solid);
    if stopped {
        body.vertical_speed = 0.0;
    }
    let keep_footing = input.keep_footing && downward && stopped;
    for (axis, distance) in [(Axis::X, walk.x), (Axis::Z, walk.z)] {
        let distance = if keep_footing {
            within_footing(body.feet, axis, distance, &solid)
        } else {
            distance
        };
        move_along(&mut body.feet, axis, distance, &solid);
    }
}

/// The part of a walk of `distance` along the horizontal `axis` after which a
/// solid block is still under some part of the player's feet, for a player
/// standing on the ground at `feet`. The player stops with the feet still a
/// hair over the last block, so they keep standing on it.
fn within_footing(feet: Vec3, axis: Axis, distance: f32, solid: impl Fn(IVec3) -> bool) -> f32 {
    if distance == 0.0 {
        return 0.0;
    }
    let a = axis.index();
    let o = if axis == Axis::X { 2 } else { 0 };
    let below = (feet.y - CONTACT).floor() as i32;
    // The block columns the feet cover across the walk, leaving out blocks
    // they only touch.
    let across = (feet[o] - HALF_WIDTH + CONTACT).floor() as i32
        ..=(feet[o] + HALF_WIDTH - CONTACT).ceil() as i32 - 1;
    let column_is_solid = |column: i32| {
        across.clone().any(|k| {
            let mut pos = IVec3::new(0, below, 0);
            pos[a] = column;
            pos[o] = k;
            solid(pos)
        })
    };
    // Walk the columns ahead, nearest first. A solid column the feet can
    // reach without losing the ground extends how far they can go; the first
    // column out of reach ends the search.
    let x = feet[a];
    let mut reach = x;
    // Far from the world's centre a coordinate is coarser than the hair the
    // stop keeps over the last block, so rounding can carry the feet past its
    // edge. Where the walk ends is checked as the ground check counts it, and
    // pulled back one representable step at a time until the feet are over
    // that block again.
    if distance > 0.0 {
        let first = (x - HALF_WIDTH + CONTACT).floor() as i32;
        let last = (x + distance + HALF_WIDTH).ceil() as i32;
        let mut furthest = None;
        for column in first..=last {
            if column as f32 - HALF_WIDTH + CONTACT > reach {
                break;
            }
            if column_is_solid(column) {
                reach = reach.max((column + 1) as f32 + HALF_WIDTH - 2.0 * CONTACT);
                furthest = Some(column);
            }
        }
        let mut walk = distance.min((reach - x).max(0.0));
        if let Some(column) = furthest {
            let mut to = x + walk;
            while walk > 0.0 && (x + walk - HALF_WIDTH + CONTACT).floor() as i32 > column {
                to = to.next_down();
                walk = (to - x).max(0.0);
            }
        }
        walk
    } else {
        let first = (x + HALF_WIDTH - CONTACT).ceil() as i32 - 1;
        let last = (x + distance - HALF_WIDTH).floor() as i32;
        let mut furthest = None;
        for column in (last..=first).rev() {
            if (column + 1) as f32 + HALF_WIDTH - CONTACT < reach {
                break;
            }
            if column_is_solid(column) {
                reach = reach.min(column as f32 - HALF_WIDTH + 2.0 * CONTACT);
                furthest = Some(column);
            }
        }
        let mut walk = distance.max((reach - x).min(0.0));
        if let Some(column) = furthest {
            let mut to = x + walk;
            while walk < 0.0 && (x + walk + HALF_WIDTH - CONTACT).ceil() as i32 - 1 < column {
                to = to.next_up();
                walk = (to - x).min(0.0);
            }
        }
        walk
    }
}

/// The walk of one tick: walking speed in the direction of the keys, turned
/// with the view. Two keys at once are no faster than one.
fn walk_step(yaw: f32, input: MoveInput) -> Vec3 {
    let ahead = f32::from(u8::from(input.forward)) - f32::from(u8::from(input.back));
    let aside = f32::from(u8::from(input.right)) - f32::from(u8::from(input.left));
    let length = (ahead * ahead + aside * aside).sqrt();
    if length == 0.0 {
        return Vec3::ZERO;
    }
    let ahead = ahead / length * WALK_PER_TICK;
    let aside = aside / length * WALK_PER_TICK;
    // Forward is (-sin, 0, -cos) of the yaw and right is (cos, 0, -sin).
    let (sin, cos) = ops::sin_cos(yaw);
    Vec3::new(-ahead * sin + aside * cos, 0.0, -ahead * cos - aside * sin)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }
}

/// Moves `feet` by `distance` along `axis`, stopping at the face of the first
/// solid block the player's box would enter. Returns whether a block stopped
/// the move.
fn move_along(feet: &mut Vec3, axis: Axis, distance: f32, solid: impl Fn(IVec3) -> bool) -> bool {
    if distance == 0.0 {
        return false;
    }
    // How far the box reaches from the feet, towards lower and higher
    // coordinates.
    let (below, above) = match axis {
        Axis::Y => (0.0, HEIGHT),
        Axis::X | Axis::Z => (HALF_WIDTH, HALF_WIDTH),
    };
    let low = *feet - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH);
    let high = *feet + Vec3::new(HALF_WIDTH, HEIGHT, HALF_WIDTH);
    let a = axis.index();
    // The block columns the box covers across the move, leaving out blocks
    // it only touches.
    let across =
        |i: usize| (low[i] + CONTACT).floor() as i32..=(high[i] - CONTACT).ceil() as i32 - 1;
    let others = [0, 1, 2].map(|i| if i == a { 0..=0 } else { across(i) });
    let layer_is_solid = |layer: i32| {
        others[0].clone().any(|x| {
            others[1].clone().any(|y| {
                others[2].clone().any(|z| {
                    let mut pos = IVec3::new(x, y, z);
                    pos[a] = layer;
                    solid(pos)
                })
            })
        })
    };
    // The layers of blocks the leading face passes, nearest first. A block
    // whose near face is already touching counts.
    if distance > 0.0 {
        let first = (high[a] - CONTACT).ceil() as i32;
        let last = (high[a] + distance).ceil() as i32 - 1;
        for layer in first..=last {
            if layer_is_solid(layer) {
                feet[a] = layer as f32 - above;
                return true;
            }
        }
    } else {
        let first = (low[a] + CONTACT).floor() as i32 - 1;
        let last = (low[a] + distance).floor() as i32;
        for layer in (last..=first).rev() {
            if layer_is_solid(layer) {
                feet[a] = (layer + 1) as f32 + below;
                return true;
            }
        }
    }
    feet[a] += distance;
    false
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::kinds::bed::{BED, Direction, place};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Movement is compared with the spec's speeds to this many blocks.
    const NEAR: f32 = 1.0e-3;

    /// Level 64 is the ground's top face: every block below it is solid.
    const GROUND: f32 = 64.0;

    fn ground(pos: IVec3) -> bool {
        pos.y < GROUND as i32
    }

    fn keys(forward: bool, back: bool, left: bool, right: bool) -> MoveInput {
        MoveInput {
            forward,
            back,
            left,
            right,
            keep_footing: false,
        }
    }

    fn with_shift(input: MoveInput) -> MoveInput {
        MoveInput {
            keep_footing: true,
            ..input
        }
    }

    const W: MoveInput = MoveInput {
        forward: true,
        back: false,
        left: false,
        right: false,
        keep_footing: false,
    };
    const S: MoveInput = MoveInput {
        forward: false,
        back: true,
        left: false,
        right: false,
        keep_footing: false,
    };
    const A: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: true,
        right: false,
        keep_footing: false,
    };
    const D: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: false,
        right: true,
        keep_footing: false,
    };

    fn run(body: &mut Body, input: MoveInput, ticks: u32, solid: impl Fn(IVec3) -> bool) {
        for _ in 0..ticks {
            tick(body, input, &solid);
        }
    }

    /// Where the player stands after walking one second on flat ground.
    fn walked_one_second(yaw: f32, input: MoveInput) -> Vec3 {
        let start = Vec3::new(0.5, GROUND, 0.5);
        let mut body = Body::at(start, yaw);
        run(&mut body, input, 20, ground);
        body.feet - start
    }

    fn assert_near(actual: Vec3, expected: Vec3, what: &str) {
        assert!(
            (actual - expected).abs().max_element() < NEAR,
            "{what}: moved {actual}, expected {expected}"
        );
    }

    #[test]
    fn w_a_s_and_d_walk_forward_left_back_and_right_at_walking_speed() {
        // Looking along -Z (yaw 0): forward is -Z, right is +X.
        assert_near(walked_one_second(0.0, W), Vec3::new(0.0, 0.0, -4.317), "W");
        assert_near(walked_one_second(0.0, S), Vec3::new(0.0, 0.0, 4.317), "S");
        assert_near(walked_one_second(0.0, A), Vec3::new(-4.317, 0.0, 0.0), "A");
        assert_near(walked_one_second(0.0, D), Vec3::new(4.317, 0.0, 0.0), "D");
    }

    #[test]
    fn walking_follows_the_view() {
        // Turned a quarter to the left the view looks along -X: forward is -X
        // and right is -Z.
        let yaw = FRAC_PI_2;
        assert_near(walked_one_second(yaw, W), Vec3::new(-4.317, 0.0, 0.0), "W");
        assert_near(walked_one_second(yaw, S), Vec3::new(4.317, 0.0, 0.0), "S");
        assert_near(walked_one_second(yaw, A), Vec3::new(0.0, 0.0, 4.317), "A");
        assert_near(walked_one_second(yaw, D), Vec3::new(0.0, 0.0, -4.317), "D");
    }

    #[test]
    fn two_keys_at_once_walk_no_faster() {
        let moved = walked_one_second(0.0, keys(true, false, true, false));
        assert!(
            (moved.length() - 4.317).abs() < NEAR,
            "W and A together moved {} blocks in a second",
            moved.length()
        );
        assert!(moved.x < 0.0 && moved.z < 0.0, "W and A go forward-left");
    }

    #[test]
    fn opposite_keys_and_no_keys_stand_still() {
        assert_eq!(walked_one_second(0.0, MoveInput::default()), Vec3::ZERO);
        assert_eq!(
            walked_one_second(0.0, keys(true, true, true, true)),
            Vec3::ZERO
        );
    }

    #[test]
    fn with_nothing_below_the_player_falls_ever_faster() {
        let mut body = Body::at(Vec3::new(0.5, 300.0, 0.5), 0.0);
        let mut fallen = 0.0;
        for n in 1..=10 {
            tick(&mut body, MoveInput::default(), |_| false);
            // After n ticks the downward speed is n times the gravity, and
            // the player has fallen the sum of the first n speeds.
            fallen += GRAVITY * n as f32;
            assert!(
                (300.0 - body.feet.y - fallen).abs() < NEAR,
                "after {n} ticks fell {}, expected {fallen}",
                300.0 - body.feet.y
            );
        }
    }

    #[test]
    fn a_fall_never_gets_faster_than_the_fastest_fall() {
        let mut body = Body::at(Vec3::new(0.5, 500.0, 0.5), 0.0);
        let mut fastest = 0.0_f32;
        for _ in 0..80 {
            let before = body.feet.y;
            tick(&mut body, MoveInput::default(), |_| false);
            fastest = fastest.max(before - body.feet.y);
        }
        assert!(
            (fastest - FASTEST_FALL).abs() < NEAR,
            "fastest fall per tick was {fastest}"
        );
    }

    #[test]
    fn the_ground_stops_a_fall_on_its_top_face() {
        let mut body = Body::at(Vec3::new(0.5, GROUND + 7.3, 0.5), 0.0);
        run(&mut body, MoveInput::default(), 40, ground);
        assert_eq!(body.feet.y, GROUND, "the feet rest on the top face");
        assert_eq!(body.vertical_speed, 0.0, "landing stops the fall");
    }

    #[test]
    fn a_block_overhead_stops_the_player_going_up() {
        let ceiling = 70;
        let solid = |pos: IVec3| pos.y < GROUND as i32 || pos.y == ceiling;
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        body.vertical_speed = 1.0;
        let mut highest = body.feet.y;
        for _ in 0..40 {
            tick(&mut body, MoveInput::default(), solid);
            highest = highest.max(body.feet.y);
        }
        let head = highest + HEIGHT;
        assert!(
            head <= ceiling as f32 + CONTACT && head > ceiling as f32 - NEAR,
            "the head stopped at {head}, the ceiling is at {ceiling}"
        );
        assert_eq!(body.feet.y, GROUND, "the player fell back to the ground");
    }

    /// Walks with `input` at yaw 0 towards a wall of blocks that is
    /// `distance` blocks away, and returns where the player's side ended.
    fn walk_into_wall(input: MoveInput, wall: impl Fn(IVec3) -> bool) -> Body {
        let solid = |pos: IVec3| ground(pos) || (pos.y < GROUND as i32 + 3 && wall(pos));
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run(&mut body, input, 40, solid);
        body
    }

    #[test]
    fn solid_blocks_stop_the_player_on_every_side() {
        let body = walk_into_wall(D, |pos| pos.x == 3);
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "right side at {}",
            body.feet.x + HALF_WIDTH
        );
        let body = walk_into_wall(A, |pos| pos.x == -3);
        assert!(
            (body.feet.x - HALF_WIDTH + 2.0).abs() < NEAR,
            "left side at {}",
            body.feet.x - HALF_WIDTH
        );
        let body = walk_into_wall(S, |pos| pos.z == 3);
        assert!(
            (body.feet.z + HALF_WIDTH - 3.0).abs() < NEAR,
            "back at {}",
            body.feet.z + HALF_WIDTH
        );
        let body = walk_into_wall(W, |pos| pos.z == -3);
        assert!(
            (body.feet.z - HALF_WIDTH + 2.0).abs() < NEAR,
            "front at {}",
            body.feet.z - HALF_WIDTH
        );
    }

    #[test]
    fn walking_at_a_wall_slides_along_it() {
        // Forward and right at once, into a wall on the right.
        let body = walk_into_wall(keys(true, false, false, true), |pos| pos.x == 3);
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "the wall stops the move to the right"
        );
        assert!(
            body.feet.z < 0.5 - 3.0,
            "the forward part goes on along the wall, reached z {}",
            body.feet.z
        );
    }

    #[test]
    fn a_one_block_rise_is_not_stepped_up() {
        let rise = |pos: IVec3| pos.x >= 3 && pos.y == GROUND as i32;
        let solid = |pos: IVec3| ground(pos) || rise(pos);
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run(&mut body, D, 40, solid);
        assert_eq!(body.feet.y, GROUND, "the player stays on the lower level");
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "the rise stops the player at its side, reached {}",
            body.feet.x + HALF_WIDTH
        );
    }

    // The checks below use single blocks that touch only part of the body,
    // 0.6 blocks wide and 1.8 tall (game spec, creatures), so that they fail
    // for a body treated as a single point at the feet.

    /// The only block in the world, with its top face at the ground level.
    fn lone_block(pos: IVec3) -> bool {
        pos == IVec3::new(0, GROUND as i32 - 1, 0)
    }

    /// Spots for the feet where a tenth of a block of the feet is over the
    /// lone block, on each side and at two corners, and the centre is over
    /// air.
    const PARTLY_OVER_THE_BLOCK: [(f32, f32); 6] = [
        (1.2, 0.5),
        (-0.2, 0.5),
        (0.5, 1.2),
        (0.5, -0.2),
        (1.2, 1.2),
        (-0.2, -0.2),
    ];

    #[test]
    fn a_block_under_only_part_of_the_feet_holds_the_player_up() {
        for (x, z) in PARTLY_OVER_THE_BLOCK {
            let mut body = Body::at(Vec3::new(x, GROUND + 2.0, z), 0.0);
            run(&mut body, MoveInput::default(), 40, lone_block);
            assert_eq!(
                body.feet.y, GROUND,
                "feet at ({x}, {z}) rest on the block's top face"
            );
        }
    }

    #[test]
    fn a_fall_at_the_fastest_speed_onto_a_single_block_stops_on_it() {
        // Starting heights a hundredth of a block apart, so the last tick
        // before the block ends at every point of the fall's step.
        for (x, z) in PARTLY_OVER_THE_BLOCK {
            for step in 0..400 {
                let start = GROUND + 20.0 + step as f32 / 100.0;
                let mut body = Body::at(Vec3::new(x, start, z), 0.0);
                body.vertical_speed = -FASTEST_FALL;
                run(&mut body, MoveInput::default(), 20, lone_block);
                assert_eq!(
                    body.feet.y, GROUND,
                    "fell from {start} at ({x}, {z}) and stopped on the block's top face"
                );
            }
        }
    }

    #[test]
    fn a_block_overlapping_only_the_edge_of_the_body_stops_a_walk() {
        // Walking right along a lane whose centre is clear; a block on
        // the ground overlaps a tenth of a block of the body's side.
        for z in [1.2, -0.2] {
            let block = |pos: IVec3| pos == IVec3::new(3, GROUND as i32, 0);
            let solid = |pos: IVec3| ground(pos) || block(pos);
            let mut body = Body::at(Vec3::new(0.5, GROUND, z), 0.0);
            run(&mut body, D, 40, solid);
            assert!(
                (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
                "in the lane at z {z} the block stops the right side at its face, reached {}",
                body.feet.x + HALF_WIDTH
            );
        }
    }

    #[test]
    fn a_block_at_head_height_only_stops_a_walk() {
        // Air at foot level, a block one level up, where the upper part of
        // the body is.
        let block = |pos: IVec3| pos == IVec3::new(3, GROUND as i32 + 1, 0);
        let solid = |pos: IVec3| ground(pos) || block(pos);
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run(&mut body, D, 40, solid);
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "the block stops the right side at its face, reached {}",
            body.feet.x + HALF_WIDTH
        );
    }

    #[test]
    fn a_block_above_only_part_of_the_head_stops_a_rise() {
        let ceiling = GROUND as i32 + 4;
        let block = |pos: IVec3| pos == IVec3::new(0, ceiling, 0);
        let solid = |pos: IVec3| ground(pos) || block(pos);
        for (x, z) in PARTLY_OVER_THE_BLOCK {
            let mut body = Body::at(Vec3::new(x, GROUND, z), 0.0);
            body.vertical_speed = 1.0;
            let mut highest = body.feet.y;
            for _ in 0..40 {
                tick(&mut body, MoveInput::default(), solid);
                highest = highest.max(body.feet.y);
            }
            let head = highest + HEIGHT;
            assert!(
                head <= ceiling as f32 + CONTACT && head > ceiling as f32 - NEAR,
                "under ({x}, {z}) the head stopped at {head}, the block's underside is at {ceiling}"
            );
        }
    }

    /// A platform three blocks wide in both directions, its top at the
    /// ground level, with nothing around it.
    fn platform(pos: IVec3) -> bool {
        pos.y < GROUND as i32 && (0..3).contains(&pos.x) && (0..3).contains(&pos.z)
    }

    #[test]
    fn holding_shift_the_player_stops_at_the_edge_of_a_block() {
        // From the middle of the platform, two seconds towards each edge.
        for (input, edge) in [
            (D, Vec3::new(3.0 + HALF_WIDTH, GROUND, 1.5)),
            (A, Vec3::new(-HALF_WIDTH, GROUND, 1.5)),
            (S, Vec3::new(1.5, GROUND, 3.0 + HALF_WIDTH)),
            (W, Vec3::new(1.5, GROUND, -HALF_WIDTH)),
        ] {
            let mut body = Body::at(Vec3::new(1.5, GROUND, 1.5), 0.0);
            run(&mut body, with_shift(input), 40, platform);
            // The feet stop where their far side is over the platform's edge.
            assert_near(body.feet, edge, "stopped at the edge");
        }
    }

    #[test]
    fn holding_shift_the_player_stops_at_the_edge_far_from_the_centre() {
        // The same platform, 20000 blocks out on each side of the centre
        // along both axes: the stop must hold there as it does near the centre.
        const FAR: i32 = 20_000;
        // Out there a position is stored to 1/512 of a block, so the stop
        // is compared with the edge to a few of those steps.
        const FAR_NEAR: f32 = 1.0e-2;
        for (x0, z0) in [(FAR, FAR), (-FAR - 3, -FAR - 3)] {
            let solid = |pos: IVec3| platform(pos - IVec3::new(x0, 0, z0));
            let (x, z) = (x0 as f32, z0 as f32);
            for (input, edge) in [
                (D, Vec3::new(x + 3.0 + HALF_WIDTH, GROUND, z + 1.5)),
                (A, Vec3::new(x - HALF_WIDTH, GROUND, z + 1.5)),
                (S, Vec3::new(x + 1.5, GROUND, z + 3.0 + HALF_WIDTH)),
                (W, Vec3::new(x + 1.5, GROUND, z - HALF_WIDTH)),
            ] {
                let mut body = Body::at(Vec3::new(x + 1.5, GROUND, z + 1.5), 0.0);
                run(&mut body, with_shift(input), 40, solid);
                assert_eq!(body.feet.y, GROUND, "kept the footing, at {}", body.feet);
                assert!(
                    (body.feet - edge).abs().max_element() < FAR_NEAR,
                    "stopped at {}, expected the edge at {edge}",
                    body.feet
                );
            }
        }
    }

    #[test]
    fn with_shift_released_the_player_walks_off_and_falls() {
        let mut body = Body::at(Vec3::new(1.5, GROUND, 1.5), 0.0);
        run(&mut body, D, 40, platform);
        assert!(body.feet.y < GROUND, "still at {}", body.feet);
        assert!(
            body.feet.x > 3.0 + HALF_WIDTH,
            "walked off, at {}",
            body.feet
        );
    }

    #[test]
    fn holding_shift_the_player_walks_along_an_edge() {
        // A strip three blocks wide along Z; forward and right at once at
        // yaw 0 presses against its right edge while walking along it.
        let strip = |pos: IVec3| pos.y < GROUND as i32 && (0..3).contains(&pos.x);
        let mut body = Body::at(Vec3::new(1.5, GROUND, 0.5), 0.0);
        run(
            &mut body,
            with_shift(keys(true, false, false, true)),
            40,
            strip,
        );
        assert_eq!(body.feet.y, GROUND, "still on the strip");
        assert!(
            (body.feet.x - HALF_WIDTH - 3.0).abs() < NEAR,
            "held at the right edge, at {}",
            body.feet
        );
        assert!(
            body.feet.z < 0.5 - 3.0,
            "went on along the edge, at {}",
            body.feet
        );
    }

    #[test]
    fn shift_does_not_stop_a_player_in_the_air() {
        // Falling past the platform's side with shift held: nothing is under
        // the player, so there is no footing to keep and the walk goes on.
        let mut body = Body::at(Vec3::new(3.0 + HALF_WIDTH + 0.5, GROUND + 5.0, 1.5), 0.0);
        run(&mut body, with_shift(D), 10, platform);
        assert!(
            body.feet.x > 3.0 + HALF_WIDTH + 0.5 + 1.0,
            "walked on in the air, at {}",
            body.feet
        );
    }

    /// The same inputs must give this position on every target. No spec
    /// gives the exact bits of a position after many ticks, so the expected
    /// value is a baseline recorded on Linux and reviewed (rule 57); the test
    /// exists to catch a target that computes anything differently.
    #[test]
    fn the_same_inputs_give_the_same_position_on_every_target() {
        let solid = |pos: IVec3| ground(pos) || (pos.x == 4 && pos.y < GROUND as i32 + 2);
        let mut body = Body::at(Vec3::new(0.5, GROUND + 2.0, 0.5), 0.7);
        let inputs = [
            keys(true, false, false, false),
            keys(true, false, true, false),
            keys(false, false, false, true),
            keys(true, false, false, true),
            keys(false, true, true, false),
        ];
        for n in 0..400_u32 {
            body.yaw += 0.013;
            tick(&mut body, inputs[(n / 17) as usize % inputs.len()], solid);
        }
        let bits = body.feet.to_array().map(f32::to_bits);
        // Feet at (0.63172054, 64, 4.0756536).
        assert_eq!(
            bits,
            [1059174512, 1115684864, 1082289089],
            "feet at {}: this target moves the player differently. No spec gives these \
             exact bits; they are a baseline recorded on Linux and reviewed",
            body.feet
        );
    }

    /// The same as above for a walk with shift held along the edges and
    /// corners of a platform, so that the step that keeps the player on
    /// their footing is replayed too. The expected bits are a baseline
    /// recorded on Linux and reviewed (rule 57); no spec gives them.
    #[test]
    fn holding_shift_at_the_edges_the_same_inputs_give_the_same_position_on_every_target() {
        let mut body = Body::at(Vec3::new(1.5, GROUND, 1.5), 0.7);
        let inputs = [
            with_shift(keys(true, false, false, false)),
            with_shift(keys(true, false, true, false)),
            with_shift(keys(false, false, false, true)),
            with_shift(keys(true, false, false, true)),
            with_shift(keys(false, true, true, false)),
        ];
        let over_platform = |v: f32| (0.0..=3.0).contains(&v);
        let mut out_over_an_edge = false;
        for n in 0..400_u32 {
            body.yaw += 0.013;
            let input = inputs[(n / 17) as usize % inputs.len()];
            tick(&mut body, input, platform);
            assert_eq!(body.feet.y, GROUND, "kept the footing, at {}", body.feet);
            out_over_an_edge |= !over_platform(body.feet.x) || !over_platform(body.feet.z);
        }
        assert!(
            out_over_an_edge,
            "the walk reached an edge and stood out over it"
        );
        let bits = body.feet.to_array().map(f32::to_bits);
        // Feet at (3.2998, 64, 1.1143955).
        assert_eq!(
            bits,
            [1079193580, 1115684864, 1066312835],
            "feet at {}: this target moves the player differently. No spec gives these \
             exact bits; they are a baseline recorded on Linux and reviewed",
            body.feet
        );
    }

    #[test]
    fn the_player_cannot_walk_through_or_step_over_a_bed() {
        // A bed lying east-west, two squares from the player.
        let free = |pos: IVec3| !ground(pos);
        let squares = match place(
            IVec3::new(3, GROUND as i32, 0),
            Direction::East,
            free,
            ground,
        ) {
            Ok(squares) => squares,
            Err(refused) => {
                assert_eq!(Err(refused), Ok(()), "the bed can be placed");
                return;
            }
        };
        let solid = |pos: IVec3| ground(pos) || (BED.solid && squares.contains(&pos));
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), -FRAC_PI_2);
        let forward = MoveInput {
            forward: true,
            ..MoveInput::default()
        };
        for _ in 0..60 {
            tick(&mut body, forward, solid);
        }
        assert_eq!(body.feet.y, GROUND, "the player stays on the ground");
        assert!(
            body.feet.x < 3.0,
            "the bed stops the player at its side, reached x {}",
            body.feet.x
        );
    }
}

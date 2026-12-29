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
//! Running and ducking (issues #39 and #38): W pressed twice quickly runs at
//! the running speed, and control ducks: the player moves at the ducking
//! speed, is as high as the ducking size of `game-mechanics/CREATURES.md` and
//! sees from the ducking eye height. Running ends when W is let go, when the
//! player ducks and when the hunger bar is too low to run
//! (`specification/FOOD-AND-HUNGER.md`). A ducking player stands up again
//! only where a standing body has room.
//!
//! Jumping and the shapes of blocks (issue #36): space jumps when the player
//! stands on something, as high as the jump height of
//! `game-mechanics/PLAYER.md` (Player: movement). A block stops the body where
//! its collision is (`player::ground::Collision`): the fence and a closed
//! fence gate reach higher than a jump (`game-mechanics/BLOCKS.md`, Blocks:
//! shapes). The only rise the player walks up is a stair; the step height in
//! `game-mechanics/PLAYER.md` is reference only and is not used.
//!
//! Swimming (issue #49): a body with any part in water swims
//! (`specification/FLUIDS.md`, The player and water), at the numbers of
//! `game-mechanics/PLAYER.md` (Player: swimming). It moves more slowly than
//! on land: with the eyes out of the water at the speed on the surface, with
//! the eyes under it at the speed partly under water, and running at the
//! speed of running in water. It sinks with half the gravity, never faster
//! than the top sinking speed in water. Space never jumps in water: it swims
//! up at a steady speed, and at the surface keeps the player afloat with the
//! eyes out of the water; at the surface, space held while moving against a
//! block at most one step above the water climbs out onto it
//! (`specification/CONTROLS.md`, Movement). Control in water does not duck:
//! it sinks faster, by a steady speed added to the sinking. Flowing water
//! pushes the body along its flow, and falling water pushes it down; under
//! water, swimming with or against the flow moves at the speeds the game
//! spec gives for it. Running in water with the whole body under water takes
//! the swimming pose, as low as the swimming size of
//! `game-mechanics/CREATURES.md`, until running stops or the eyes reach the
//! surface, and where a standing body has room.
//!
//! Lava (issue #214): a body with any part in lava moves as in water, but
//! more slowly (`specification/FLUIDS.md`, Lava and the player), at the
//! numbers of `game-mechanics/FLUIDS.md` (Lava): half the walking speed to
//! the sides, and a slower sinking, swimming up and sinking faster. It never
//! runs. Flowing lava pushes it along its flow and falling lava pushes it down,
//! as water does, but more slowly.
//!
//! Movement runs in game ticks (`crate::tick`)
//! (`game-mechanics/BREAKING-TIMES.md`), independent of the frame rate. The
//! camera is drawn between the last two ticks, so it moves smoothly.
//!
//! The mouse turns the view every frame, not in ticks, so turning feels
//! immediate; a tick walks in the direction the view faces at that tick.
//! Looking up and down stops at straight up and straight down. While the
//! player plays, the mouse pointer is hidden and held in the window, so
//! turning never stops at the edge of the screen. A click asks for the hold
//! again.
//!
//! The same input gives the same movement on every platform
//! (`specification/PLATFORMS.md`): a tick uses only addition, subtraction,
//! multiplication, division, square root, rounding, comparison and the next
//! number up or down of `f32`, which IEEE 754 defines to the bit, and sine and
//! cosine from `bevy::math::ops`, which Bevy's `libm` feature makes the same
//! software routine on every target.

use std::ops::RangeInclusive;

use bevy::math::ops;
use bevy::prelude::*;

use super::KeepsFooting;
use super::breaking::BreakProgress;
use super::ground::Collision;
use super::health::ShowsHurt;
use super::hitting::Hitting;
use super::input::PlayerInput;
use super::pointing::PointedAt;
use super::screens::OpenScreen;
use super::using::Using;
use crate::fluids::water::{FALLING, STILL};
use crate::inventory::Inventory;
use crate::inventory::pointer::HeldStack;
use crate::modes::GameMode;
use crate::tick::TICKS_PER_SECOND;

/// The player's width across the ground, in both directions, in blocks.
pub const WIDTH: f32 = 0.6;
/// The player's height while standing, in blocks.
pub const HEIGHT: f32 = 1.8;
/// The height of the eyes above the feet while standing, in blocks.
pub const EYE_HEIGHT: f32 = 1.62;
/// The player's height while ducking, in blocks.
pub const DUCK_HEIGHT: f32 = 1.5;
/// The height of the eyes above the feet while ducking, in blocks.
pub const DUCK_EYE_HEIGHT: f32 = 1.27;
/// Walking speed, in blocks per second.
pub const WALK_SPEED: f32 = 4.317;
/// Running speed, in blocks per second.
pub const RUN_SPEED: f32 = 7.0;
/// Ducking speed, in blocks per second.
pub const DUCK_SPEED: f32 = 1.295;
/// How much the downward speed grows each tick, in blocks per tick.
pub const GRAVITY: f32 = 0.08;
/// The fastest fall, in blocks per tick (78.4 blocks per second).
pub const FASTEST_FALL: f32 = 3.92;

/// Swimming speed with the eyes out of the water, in blocks per second
/// (`game-mechanics/PLAYER.md`, Player: swimming, on the surface).
pub const SWIM_SPEED: f32 = 2.20;
/// Swimming speed with the eyes under the water, in blocks per second
/// (`game-mechanics/PLAYER.md`, Player: swimming, partly under water).
pub const SWIM_UNDER_SPEED: f32 = 1.97;
/// Running speed in water, in blocks per second (`game-mechanics/PLAYER.md`,
/// Player: swimming).
pub const SWIM_RUN_SPEED: f32 = 3.92;
/// How much the downward speed grows each tick in water, in blocks per tick:
/// half the gravity (`game-mechanics/PLAYER.md`, Player: swimming).
pub const WATER_GRAVITY: f32 = 0.04;
/// Swimming up with space held, in blocks per second
/// (`game-mechanics/PLAYER.md`, Player: swimming).
pub const SWIM_UP_SPEED: f32 = 0.8;
/// The steady descent control adds to the sinking in water, in blocks per
/// second (`game-mechanics/PLAYER.md`, Player: swimming).
pub const SINK_FASTER_SPEED: f32 = 0.8;
/// The top sinking speed in water, in blocks per second
/// (`game-mechanics/PLAYER.md`, Player: swimming).
pub const TOP_SINK_SPEED: f32 = 1.0;
/// Swimming under water with the flow of flowing water, in blocks per
/// second (`game-mechanics/PLAYER.md`, Player: swimming).
pub const SWIM_WITH_FLOW_SPEED: f32 = 1.81;
/// Swimming under water against the flow of flowing water, in blocks per
/// second (`game-mechanics/PLAYER.md`, Player: swimming).
pub const SWIM_AGAINST_FLOW_SPEED: f32 = 0.39;
/// How fast flowing water pushes the player along its flow, and falling
/// water pushes the player down, in blocks per second
/// (`game-mechanics/PLAYER.md`, Player: swimming).
pub const FLOW_PUSH_SPEED: f32 = 1.39;
/// Moving to the sides in lava, in blocks per second: half the walking speed
/// (`game-mechanics/FLUIDS.md`, Lava).
pub const LAVA_SPEED: f32 = WALK_SPEED / 2.0;
/// Swimming up in lava with space held, in blocks per second
/// (`game-mechanics/FLUIDS.md`, Lava).
pub const LAVA_SWIM_UP_SPEED: f32 = 0.64;
/// The steady descent control adds to the sinking in lava, in blocks per
/// second (`game-mechanics/FLUIDS.md`, Lava).
pub const LAVA_SINK_FASTER_SPEED: f32 = 0.64;
/// The top sinking speed in lava, in blocks per second
/// (`game-mechanics/FLUIDS.md`, Lava).
pub const LAVA_TOP_SINK_SPEED: f32 = 0.8;
/// How fast flowing lava pushes the player along its flow, and falling lava
/// pushes the player down, in blocks per second (`game-mechanics/FLUIDS.md`,
/// Lava).
pub const LAVA_FLOW_PUSH_SPEED: f32 = 0.7;
/// The player's height in the swimming pose, in blocks
/// (`game-mechanics/CREATURES.md`, Creatures: sizes).
pub const SWIM_HEIGHT: f32 = 0.6;
/// The height of the eyes above the feet in the swimming pose, in blocks
/// (`game-mechanics/PLAYER.md`, Player: movement).
pub const SWIM_EYE_HEIGHT: f32 = 0.54;

/// Flying speed in creative mode, in blocks per second
/// (`game-mechanics/PLAYER.md`, Player: movement).
pub const FLY_SPEED: f32 = 10.92;
/// Running speed while flying, in blocks per second.
pub const FLY_RUN_SPEED: f32 = 21.6;
/// Rising and sinking speed while flying, in blocks per second.
pub const RISE_SPEED: f32 = 7.49;

/// Flying distance in one tick.
const FLY_PER_TICK: f32 = FLY_SPEED / TICKS_PER_SECOND as f32;
/// Running distance in one tick while flying.
const FLY_RUN_PER_TICK: f32 = FLY_RUN_SPEED / TICKS_PER_SECOND as f32;
/// Rising or sinking distance in one tick while flying.
const RISE_PER_TICK: f32 = RISE_SPEED / TICKS_PER_SECOND as f32;

/// Half the width: the distance from the centre of the feet to each side.
const HALF_WIDTH: f32 = WIDTH / 2.0;
/// Walking distance in one tick.
const WALK_PER_TICK: f32 = WALK_SPEED / TICKS_PER_SECOND as f32;
/// Running distance in one tick.
pub(crate) const RUN_PER_TICK: f32 = RUN_SPEED / TICKS_PER_SECOND as f32;
/// Ducking distance in one tick.
const DUCK_PER_TICK: f32 = DUCK_SPEED / TICKS_PER_SECOND as f32;
/// Swimming distance in one tick with the eyes out of the water.
const SWIM_PER_TICK: f32 = SWIM_SPEED / TICKS_PER_SECOND as f32;
/// Swimming distance in one tick with the eyes under the water.
const SWIM_UNDER_PER_TICK: f32 = SWIM_UNDER_SPEED / TICKS_PER_SECOND as f32;
/// Running distance in one tick in water.
const SWIM_RUN_PER_TICK: f32 = SWIM_RUN_SPEED / TICKS_PER_SECOND as f32;
/// Rise in one tick of swimming up.
const SWIM_UP_PER_TICK: f32 = SWIM_UP_SPEED / TICKS_PER_SECOND as f32;
/// Descent control adds in one tick in water.
const SINK_FASTER_PER_TICK: f32 = SINK_FASTER_SPEED / TICKS_PER_SECOND as f32;
/// The top sinking speed in water, in blocks per tick.
pub(crate) const TOP_SINK_PER_TICK: f32 = TOP_SINK_SPEED / TICKS_PER_SECOND as f32;
/// Distance to the sides in one tick in lava.
const LAVA_PER_TICK: f32 = LAVA_SPEED / TICKS_PER_SECOND as f32;
/// Rise in one tick of swimming up in lava.
const LAVA_SWIM_UP_PER_TICK: f32 = LAVA_SWIM_UP_SPEED / TICKS_PER_SECOND as f32;
/// Descent control adds in one tick in lava.
const LAVA_SINK_FASTER_PER_TICK: f32 = LAVA_SINK_FASTER_SPEED / TICKS_PER_SECOND as f32;
/// The top sinking speed in lava, in blocks per tick.
const LAVA_TOP_SINK_PER_TICK: f32 = LAVA_TOP_SINK_SPEED / TICKS_PER_SECOND as f32;
/// The push of flowing or falling lava in one tick.
const LAVA_FLOW_PUSH_PER_TICK: f32 = LAVA_FLOW_PUSH_SPEED / TICKS_PER_SECOND as f32;
/// The push of flowing or falling water in one tick.
pub(crate) const FLOW_PUSH_PER_TICK: f32 = FLOW_PUSH_SPEED / TICKS_PER_SECOND as f32;
/// Under water in flowing water, the part of a tick's swim that follows the
/// keys: with the flow it adds to [`FLOW_SWIM_PER_TICK`] and against it
/// takes away from it, which gives the speeds with and against the flow.
const KEYS_IN_FLOW_PER_TICK: f32 =
    (SWIM_WITH_FLOW_SPEED + SWIM_AGAINST_FLOW_SPEED) / 2.0 / TICKS_PER_SECOND as f32;
/// Under water in flowing water, the part of a tick's swim that follows the
/// flow while the keys move the player.
const FLOW_SWIM_PER_TICK: f32 =
    (SWIM_WITH_FLOW_SPEED - SWIM_AGAINST_FLOW_SPEED) / 2.0 / TICKS_PER_SECOND as f32;
/// The jump height, in blocks (`game-mechanics/PLAYER.md`, Player: movement:
/// about 1.25 blocks).
pub const JUMP_HEIGHT: f32 = 1.25;
/// The upward speed a jump starts with, in blocks per tick: the speed whose
/// highest point is `JUMP_HEIGHT` under the gravity of the ticks.
pub(crate) const JUMP_SPEED: f32 = jump_speed(JUMP_HEIGHT);
/// Faces closer than this count as touching. It absorbs the rounding of
/// placing the player exactly against a block, so a player standing on the
/// ground or pressed to a wall is not taken to be inside it. Far below
/// anything a player sees: a ten-thousandth of a block.
pub(crate) const CONTACT: f32 = 1.0e-4;

/// The movement input held during one tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MoveInput {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    /// Where the left stick is pushed: x to the right and y ahead; zero while
    /// it is at rest. A stick pushed part of the way moves the body at that
    /// part of the speed of a key.
    pub stick: Vec2,
    /// Shift: keep the player from walking off an edge.
    pub keep_footing: bool,
    /// Space: jump, if the player stands on something; in water or lava,
    /// swim up, and climb out onto a block at the edge.
    pub jump: bool,
    /// Control: duck; in water or lava, sink faster.
    pub duck: bool,
    /// W was pressed twice quickly, the second time at this tick, or the left
    /// stick is pressed in: start running.
    pub start_running: bool,
    /// The hunger bar is too low to run.
    pub too_hungry_to_run: bool,
}

/// The slope between straight sideways and halfway to the diagonal: the
/// tangent of 22.5 degrees.
const AHEAD_SLOPE: f32 = 0.414_213_57;

impl MoveInput {
    /// Whether the player heads forwards, which running needs: W is held, or
    /// the stick is pushed nearer to one of the directions the keys give with W
    /// (ahead, or ahead and to one side) than to straight sideways.
    fn heads_forward(&self) -> bool {
        let Vec2 { x, y } = self.stick;
        self.forward || (y > AHEAD_SLOPE * x && y > -AHEAD_SLOPE * x)
    }
}

/// A player's body. Whoever has one is a player, with all that belongs to one
/// player alone: their game mode, their open screen, what they carry, what they do, what they point at, and how far they are in
/// breaking, hitting and using.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(PlayerInput, PointedAt, BreakProgress, Hitting, Using)]
#[require(Inventory, HeldStack, GameMode, OpenScreen, KeepsFooting, ShowsHurt)]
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
    /// Whether the player ducks.
    pub ducking: bool,
    /// Whether the player runs.
    pub running: bool,
    /// Whether the player flies (`specification/GAME-MODES.md`).
    pub flying: bool,
    /// Whether the last tick started a jump; hunger counts it
    /// (`player::hunger`).
    pub jumped: bool,
    /// Whether the body was in water in the last tick, and not flying;
    /// hunger counts the distance swum (`player::hunger`).
    pub swimming: bool,
    /// Whether the body is in the swimming pose, low and long, which running
    /// under water takes.
    pub swimming_pose: bool,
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
            ducking: false,
            running: false,
            flying: false,
            jumped: false,
            swimming: false,
            swimming_pose: false,
        }
    }

    /// The height of the body: shorter while ducking, and lowest in the
    /// swimming pose.
    pub fn height(&self) -> f32 {
        if self.swimming_pose {
            SWIM_HEIGHT
        } else if self.ducking {
            DUCK_HEIGHT
        } else {
            HEIGHT
        }
    }

    /// The height of the eyes above the feet: lower while ducking, and
    /// lowest in the swimming pose.
    pub fn eye_height(&self) -> f32 {
        if self.swimming_pose {
            SWIM_EYE_HEIGHT
        } else if self.ducking {
            DUCK_EYE_HEIGHT
        } else {
            EYE_HEIGHT
        }
    }
}

/// Advances `body` by one tick with the keys of `input` held; `collision`
/// says what the block at a position holds for the body to bump into.
///
/// A jump first, if space is held and the player stands on something; then
/// gravity, then the move: up or down, then along X, then along Z. Moving one
/// axis at a time lets a player who walks into a wall at an angle slide along
/// it. A block in the way stops the move on that axis at the face of its
/// collision; landing on a block or hitting one overhead ends the vertical
/// speed. Nothing lifts the player onto a higher block, except a stair: a
/// player on the ground who walks into stairs, and into nothing else, is
/// lifted onto them if there is room. A player on the ground who keeps their
/// footing walks along each axis only as far as some block is still under
/// them, so they stop at an edge and can still walk along it.
///
/// Before all that, the pose and the gait: control ducks, and letting go of
/// it stands the player up again where there is room for a standing body.
/// Running starts when W was pressed twice quickly or the left stick is pressed
/// in, and ends when the player no longer heads forwards,
/// when the player ducks or when the player is too hungry to run.
///
/// Gives the level of the feet where the body landed in this tick: the move
/// down stopped at a block, before the walk that may take the body off it or
/// up a stair. A body that did not land, and a flying body, give `None`.
pub fn tick(
    body: &mut Body,
    input: MoveInput,
    collision: impl Fn(IVec3) -> Collision,
) -> Option<f32> {
    tick_in_fluids(body, input, collision, |_| None, |_| false, |_| None)
}

/// [`tick`] in a world with water and lava: `water` gives the level of the
/// water in the block at a position (`game-mechanics/FLUIDS.md`, Water),
/// `None` where the block holds no water, `eye_under` whether an eye at a
/// point is under the water's surface, and `lava` the level of the lava in
/// the block at a position (`game-mechanics/FLUIDS.md`, Lava), `None` where
/// it holds none.
///
/// A body with any part in water swims: it sinks with [`WATER_GRAVITY`] in
/// place of [`GRAVITY`], never faster than the top sinking speed, moves at
/// the swimming speeds, and space does not jump. Space swims up while the
/// eyes are under water; with them out of it, space keeps the body from
/// sinking further than to where the eyes meet the surface. Space held while
/// a block stops the walk climbs out onto that block, if its top is at most
/// one block above the surface of the water the body is in and the body has
/// room up there. Control does not duck in water: it adds a steady descent
/// to the sinking. Flowing water the body is in pushes it along the flow,
/// and falling water pushes it down. Running with the whole body under water
/// takes the swimming pose.
///
/// A body with any part in lava moves by the same rules at the slower speeds
/// of lava, also where another part of it is in water, and does not run. Lava
/// that flows or falls pushes it as water does, at the speed of lava's push.
pub fn tick_in_fluids(
    body: &mut Body,
    input: MoveInput,
    collision: impl Fn(IVec3) -> Collision,
    water: impl Fn(IVec3) -> Option<u8>,
    eye_under: impl Fn(Vec3) -> bool,
    lava: impl Fn(IVec3) -> Option<u8>,
) -> Option<f32> {
    body.jumped = false;
    body.swimming = false;
    if body.flying {
        fly(body, input, collision);
        return None;
    }
    let is_water = |pos: IVec3| water(pos).is_some();
    let is_fluid = |pos: IVec3| is_water(pos) || lava(pos).is_some();
    let was_in_fluid = covered(body.feet, body.height()).any(is_fluid);
    if input.duck && !was_in_fluid {
        body.ducking = true;
    } else if body.ducking && room_to_stand(body.feet, DUCK_HEIGHT, &collision) {
        body.ducking = false;
    }
    if !input.heads_forward() || body.ducking || input.too_hungry_to_run || in_lava(body, &lava) {
        body.running = false;
    } else if input.start_running {
        body.running = true;
    }
    let eye_under_at = |body: &Body| eye_under(body.feet + Vec3::Y * body.eye_height());
    if body.swimming_pose {
        if (!body.running || !eye_under_at(body))
            && room_to_stand(body.feet, SWIM_HEIGHT, &collision)
        {
            body.swimming_pose = false;
        }
    } else if body.running && eye_under(body.feet + Vec3::Y * HEIGHT) {
        // The whole body is under water: the top of a standing body is
        // under the surface.
        body.swimming_pose = true;
    }
    let height = body.height();
    let surface = surface_of(body.feet, height, is_fluid);
    let in_water = in_water(body, &water);
    let in_lava = in_lava(body, &lava);
    body.swimming = in_water;
    let eye = body.feet + Vec3::Y * body.eye_height();
    let eyes_under =
        surface.is_some() && (eye_under(eye) || lava(eye.floor().as_ivec3()).is_some());
    // At the surface, space climbs out at the edge: the top of a block in
    // the way may be at most this high.
    let climb_to = surface
        .filter(|_| input.jump && !eyes_under)
        .map(|s| s + 1.0);
    if input.jump && surface.is_none() && stands_on_something(body.feet, height, &collision) {
        body.vertical_speed = JUMP_SPEED;
        body.jumped = true;
    }
    let (flow, falling_water) = flow_of(covered(body.feet, height), &water);
    let (lava_flow, falling_lava) = flow_of(covered(body.feet, height), &lava);
    // The move down or up of this tick, beyond the body's own speed.
    let mut extra_rise = 0.0;
    if let Some(surface) = surface {
        let (top_sink, swim_up, sink_faster) = if in_lava {
            (
                LAVA_TOP_SINK_PER_TICK,
                LAVA_SWIM_UP_PER_TICK,
                LAVA_SINK_FASTER_PER_TICK,
            )
        } else {
            (TOP_SINK_PER_TICK, SWIM_UP_PER_TICK, SINK_FASTER_PER_TICK)
        };
        body.vertical_speed = (body.vertical_speed - WATER_GRAVITY).max(-top_sink);
        if input.jump && eyes_under {
            body.vertical_speed = swim_up;
        } else if input.jump {
            // Afloat: sink no further than to where the eyes meet the
            // surface.
            let afloat = surface - body.eye_height() - body.feet.y;
            body.vertical_speed = body.vertical_speed.max(afloat.min(0.0));
        }
        if input.duck {
            extra_rise -= sink_faster;
        }
        if falling_water {
            extra_rise -= FLOW_PUSH_PER_TICK;
        }
        if falling_lava {
            extra_rise -= LAVA_FLOW_PUSH_PER_TICK;
        }
    } else {
        body.vertical_speed = (body.vertical_speed - GRAVITY).max(-FASTEST_FALL);
    }
    let speed = if body.ducking {
        DUCK_PER_TICK
    } else if in_lava {
        LAVA_PER_TICK
    } else if in_water && body.running {
        SWIM_RUN_PER_TICK
    } else if in_water && eyes_under {
        SWIM_UNDER_PER_TICK
    } else if in_water {
        SWIM_PER_TICK
    } else if body.running {
        RUN_PER_TICK
    } else {
        WALK_PER_TICK
    };
    let moving = walk_step(body.yaw, input, 1.0) != Vec3::ZERO;
    let walk = if flow == Vec3::ZERO {
        walk_step(body.yaw, input, speed)
    } else if moving && eyes_under && speed == SWIM_UNDER_PER_TICK {
        // Under water, the keys and the flow together give the speeds with
        // and against the flow.
        walk_step(body.yaw, input, KEYS_IN_FLOW_PER_TICK) + flow * FLOW_SWIM_PER_TICK
    } else {
        walk_step(body.yaw, input, speed) + flow * FLOW_PUSH_PER_TICK
    };
    let walk = walk + lava_flow * LAVA_FLOW_PUSH_PER_TICK;
    let rise = body.vertical_speed + extra_rise;
    let downward = rise < 0.0;
    let stopped = move_along(&mut body.feet, Axis::Y, rise, height, &collision).is_some();
    if stopped {
        body.vertical_speed = 0.0;
    }
    let on_ground = downward && stopped;
    let landing = body.feet.y;
    let keep_footing = input.keep_footing && on_ground;
    for (axis, distance) in [(Axis::X, walk.x), (Axis::Z, walk.z)] {
        let distance = if keep_footing {
            within_footing(body.feet, axis, distance, &collision)
        } else {
            distance
        };
        let before = body.feet;
        let stop = move_along(&mut body.feet, axis, distance, height, &collision);
        let further = |lifted: Vec3, feet: Vec3| {
            (lifted[axis.index()] - before[axis.index()]).abs()
                > (feet[axis.index()] - before[axis.index()]).abs()
        };
        if let Some(Stop {
            stairs_top: Some(top),
            ..
        }) = stop
            && on_ground
            && let Some(lifted) = walk_up_stairs(before, top, axis, distance, height, &collision)
            && further(lifted, body.feet)
        {
            body.feet = lifted;
        } else if let (Some(Stop { top, .. }), Some(highest)) = (stop, climb_to)
            && top > before.y
            && top <= highest + CONTACT
            && let Some(lifted) = lift_onto(before, top, axis, distance, height, &collision)
            && further(lifted, body.feet)
        {
            body.feet = lifted;
            body.vertical_speed = 0.0;
        }
    }
    on_ground.then_some(landing)
}

/// The blocks a body `height` blocks high, with its feet at `feet`, covers,
/// leaving out blocks it only touches.
pub(crate) fn covered(feet: Vec3, height: f32) -> impl Iterator<Item = IVec3> {
    let low = feet - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH);
    let high = feet + Vec3::new(HALF_WIDTH, height, HALF_WIDTH);
    let xs = (low.x + CONTACT).floor() as i32..(high.x - CONTACT).ceil() as i32;
    let ys = low.y.floor() as i32..(high.y - CONTACT).ceil() as i32;
    let zs = (low.z + CONTACT).floor() as i32..(high.z - CONTACT).ceil() as i32;
    xs.flat_map(move |x| {
        let zs = zs.clone();
        ys.clone()
            .flat_map(move |y| zs.clone().map(move |z| IVec3::new(x, y, z)))
    })
}

/// Whether any part of `body` is in water, where `water` gives the level of
/// the water in a block, `None` where it holds none
/// (`specification/FLUIDS.md`, The player and water).
pub fn in_water(body: &Body, water: impl Fn(IVec3) -> Option<u8>) -> bool {
    covered(body.feet, body.height()).any(|pos| water(pos).is_some())
}

/// Whether any part of `body` is in lava, where `lava` gives the level of the
/// lava in a block, `None` where it holds none (`specification/FLUIDS.md`,
/// Lava).
pub fn in_lava(body: &Body, lava: impl Fn(IVec3) -> Option<u8>) -> bool {
    covered(body.feet, body.height()).any(|pos| lava(pos).is_some())
}

/// Whether any part of `body` is in fire, where `fire` says whether a block is
/// one (`specification/FIRE.md`, Fire, the player and creatures).
pub fn in_fire(body: &Body, fire: impl Fn(IVec3) -> bool) -> bool {
    covered(body.feet, body.height()).any(fire)
}

/// The level of the surface of the water or lava that a body `height` blocks
/// high, with its feet at `feet`, is in: the top of the highest block of
/// `fluid` its box covers. `None` if no part of the body is in it.
fn surface_of(feet: Vec3, height: f32, fluid: impl Fn(IVec3) -> bool) -> Option<f32> {
    covered(feet, height)
        .filter(|&pos| fluid(pos))
        .map(|pos| pos.y)
        .max()
        .map(|y| (y + 1) as f32)
}

/// How the water in the blocks `places`, which a body or a lying item is in,
/// pushes it: the direction across the ground of the flowing water in them,
/// of length 1 (or none), and whether any of them holds falling water.
///
/// Flowing water flows away from the water that feeds it: from each flowing
/// block towards the water beside it of a higher level, and away from the
/// water beside it of a lower one. Water that falls feeds the water it lands
/// in as still water does. Still water does not push. Lava flows by the same
/// rules, so `water` may give the levels of lava instead.
pub(crate) fn flow_of(
    places: impl IntoIterator<Item = IVec3>,
    water: impl Fn(IVec3) -> Option<u8>,
) -> (Vec3, bool) {
    let fed_level = |level: u8| if level == FALLING { STILL } else { level };
    let mut flow = Vec3::ZERO;
    let mut falling = false;
    for pos in places {
        match water(pos) {
            Some(FALLING) => falling = true,
            Some(level) if level != STILL => {
                for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                    if let Some(beside) = water(pos + side) {
                        let rise = f32::from(fed_level(beside)) - f32::from(level);
                        flow += side.as_vec3() * rise;
                    }
                }
            }
            _ => {}
        }
    }
    let length = (flow.x * flow.x + flow.z * flow.z).sqrt();
    let direction = if length > 0.0 {
        flow / length
    } else {
        Vec3::ZERO
    };
    (direction, falling)
}

/// Advances a flying `body` by one tick (`specification/GAME-MODES.md`):
/// no gravity; space rises and control sinks instead of jumping and
/// ducking; the movement keys move at the flying speed, or at the flying
/// run speed after W was pressed twice quickly. Blocks still stop the body,
/// so it lands on any block it sinks onto.
fn fly(body: &mut Body, input: MoveInput, collision: impl Fn(IVec3) -> Collision) {
    if body.ducking && room_to_stand(body.feet, DUCK_HEIGHT, &collision) {
        body.ducking = false;
    }
    if body.swimming_pose && room_to_stand(body.feet, SWIM_HEIGHT, &collision) {
        body.swimming_pose = false;
    }
    if !input.heads_forward() {
        body.running = false;
    } else if input.start_running {
        body.running = true;
    }
    body.vertical_speed = 0.0;
    let height = body.height();
    let rise = f32::from(u8::from(input.jump)) - f32::from(u8::from(input.duck));
    if rise != 0.0 {
        move_along(
            &mut body.feet,
            Axis::Y,
            rise * RISE_PER_TICK,
            height,
            &collision,
        );
    }
    let speed = if body.running {
        FLY_RUN_PER_TICK
    } else {
        FLY_PER_TICK
    };
    let walk = walk_step(body.yaw, input, speed);
    for (axis, distance) in [(Axis::X, walk.x), (Axis::Z, walk.z)] {
        move_along(&mut body.feet, axis, distance, height, &collision);
    }
}

/// Where a walk of `distance` along `axis` from `feet` ends on top of stairs
/// whose top is at the level `top`, or `None` if they are more than one stair
/// higher than the feet or the body has no room up there. A stair is at most
/// one block high, so the walk lifts the player by at most one block.
fn walk_up_stairs(
    feet: Vec3,
    top: f32,
    axis: Axis,
    distance: f32,
    height: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> Option<Vec3> {
    let rise = top - feet.y;
    if !(rise > 0.0 && rise <= 1.0 + CONTACT) {
        return None;
    }
    lift_onto(feet, top, axis, distance, height, collision)
}

/// Where a walk of `distance` along `axis` from `feet` ends when the body is
/// first lifted to the level `top`, or `None` if the body has no room on the
/// way up.
fn lift_onto(
    feet: Vec3,
    top: f32,
    axis: Axis,
    distance: f32,
    height: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> Option<Vec3> {
    let rise = top - feet.y;
    let mut lifted = feet;
    if move_along(&mut lifted, Axis::Y, rise, height, &collision).is_some() {
        return None;
    }
    lifted.y = top;
    move_along(&mut lifted, axis, distance, height, &collision);
    Some(lifted)
}

/// Whether the player's feet at `feet`, in a body `height` blocks high, rest
/// on the collision of some block.
pub(crate) fn stands_on_something(
    feet: Vec3,
    height: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    rests_on_something(feet, WIDTH, height, collision)
}

/// [`stands_on_something`] for a body `width` wide, a creature's.
pub(crate) fn rests_on_something(
    feet: Vec3,
    width: f32,
    height: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    move_up(feet, width, height, -CONTACT, collision).1
}

/// Whether a body `height` blocks high, ducking or in the swimming pose,
/// with its feet at `feet` has room to stand up: no collision between its
/// top and the top of a standing body.
fn room_to_stand(feet: Vec3, height: f32, collision: impl Fn(IVec3) -> Collision) -> bool {
    let mut probe = feet;
    move_along(&mut probe, Axis::Y, HEIGHT - height, height, collision).is_none()
}

/// The part of a walk of `distance` along the horizontal `axis` after which a
/// block's collision is still under some part of the player's feet, for a
/// player standing on the ground at `feet`. The player stops with the feet
/// still a hair over the last box, so they keep standing on it.
fn within_footing(
    feet: Vec3,
    axis: Axis,
    distance: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> f32 {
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
    // Where each box under the feet in the block columns `columns` starts and
    // ends along the walk. A box the feet are beside is left out.
    let boxes_under = |columns: RangeInclusive<i32>| {
        let mut spans = Vec::new();
        for column in columns {
            for k in across.clone() {
                let mut pos = IVec3::new(0, below, 0);
                pos[a] = column;
                pos[o] = k;
                for (from, to) in boxes_in_the_way(collision(pos)) {
                    let (low, high) = (feet[o] - HALF_WIDTH, feet[o] + HALF_WIDTH);
                    if overlaps_along(low, high, o, pos, from, to) {
                        spans.push(box_span(pos, from, to, a));
                    }
                }
            }
        }
        spans
    };
    // Walk the boxes ahead, nearest first. A box the feet can reach without
    // losing the ground extends how far they can go; the first box out of
    // reach ends the search.
    let x = feet[a];
    let mut reach = x;
    // Far from the world's centre a coordinate is coarser than the hair the
    // stop keeps over the last box, so rounding can carry the feet past its
    // edge. Where the walk ends is checked as the ground check counts it, and
    // pulled back one representable step at a time until the feet are over
    // that box again.
    if distance > 0.0 {
        let first = (x - HALF_WIDTH + CONTACT).floor() as i32;
        let last = (x + distance + HALF_WIDTH).ceil() as i32;
        let mut spans = boxes_under(first..=last);
        spans.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut edge = f32::NEG_INFINITY;
        for (start, end) in spans {
            if start - HALF_WIDTH + CONTACT > reach {
                break;
            }
            reach = reach.max(end + HALF_WIDTH - 2.0 * CONTACT);
            edge = edge.max(end);
        }
        let mut walk = distance.min((reach - x).max(0.0));
        let mut to = x + walk;
        while walk > 0.0 && x + walk - HALF_WIDTH + CONTACT >= edge {
            to = to.next_down();
            walk = (to - x).max(0.0);
        }
        walk
    } else {
        let first = (x + HALF_WIDTH - CONTACT).ceil() as i32 - 1;
        let last = (x + distance - HALF_WIDTH).floor() as i32;
        let mut spans = boxes_under(last..=first);
        spans.sort_by(|one, other| other.1.total_cmp(&one.1));
        let mut edge = f32::INFINITY;
        for (start, end) in spans {
            if end + HALF_WIDTH - CONTACT < reach {
                break;
            }
            reach = reach.min(start - HALF_WIDTH + 2.0 * CONTACT);
            edge = edge.min(start);
        }
        let mut walk = distance.max((reach - x).min(0.0));
        let mut to = x + walk;
        while walk < 0.0 && x + walk + HALF_WIDTH - CONTACT <= edge {
            to = to.next_up();
            walk = (to - x).min(0.0);
        }
        walk
    }
}

/// The upward speed at which a jump rises `height` blocks. Gravity comes off
/// the speed before each tick's move, so a jump that starts at speed `v`
/// rises in its first `n` ticks by `n v - g n (n + 1) / 2`, and keeps rising
/// for as many ticks `n` as `v` is at least `n g`. For each `n` this is the
/// speed that reaches `height` in `n` rising ticks; the answer is the first
/// that rises for exactly `n` ticks.
pub(crate) const fn jump_speed(height: f32) -> f32 {
    let mut n = 1;
    while n < 1000 {
        let ticks = n as f32;
        let speed = (height + GRAVITY * ticks * (ticks + 1.0) / 2.0) / ticks;
        if speed < GRAVITY * (ticks + 1.0) {
            return speed;
        }
        n += 1;
    }
    0.0
}

/// The walk of one tick: `per_tick` blocks in the direction of the keys and
/// the stick, turned with the view. Two keys at once are no faster than one. The
/// stick alone walks as fast as it is pushed: half pushed is half of `per_tick`
/// (`specification/CONTROLS.md`, Controller).
fn walk_step(yaw: f32, input: MoveInput, per_tick: f32) -> Vec3 {
    let keys_ahead = f32::from(u8::from(input.forward)) - f32::from(u8::from(input.back));
    let keys_aside = f32::from(u8::from(input.right)) - f32::from(u8::from(input.left));
    let ahead = keys_ahead + input.stick.y;
    let aside = keys_aside + input.stick.x;
    let length = (ahead * ahead + aside * aside).sqrt();
    if length == 0.0 {
        return Vec3::ZERO;
    }
    let per_tick = if keys_ahead == 0.0 && keys_aside == 0.0 {
        // In a corner the stick can be further from its centre than 1.
        per_tick * length.min(1.0)
    } else {
        per_tick
    };
    let ahead = ahead / length * per_tick;
    let aside = aside / length * per_tick;
    // Forward is (-sin, 0, -cos) of the yaw and right is (cos, 0, -sin).
    let (sin, cos) = ops::sin_cos(yaw);
    Vec3::new(-ahead * sin + aside * cos, 0.0, -ahead * cos - aside * sin)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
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

/// What stopped a move: the blocks whose collision the body met first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stop {
    /// If every one of them is a stair, the level of the highest stair's top.
    stairs_top: Option<f32>,
    /// The level of the highest top among them.
    pub(crate) top: f32,
}

/// The highest a block's collision reaches above the bottom of its square,
/// in blocks. The search for blocks in the way looks one square further down
/// than the body reaches, so a box taller than this is cut to it.
const HIGHEST_BOX: f32 = 2.0;

/// The boxes the collision `shape` fills within its square
/// ([`Collision::boxes`]), kept within the square across and within
/// [`HIGHEST_BOX`] upward; a box with no room inside it, or one that is not a
/// number, stops nothing and is left out.
fn boxes_in_the_way(shape: Collision) -> impl Iterator<Item = (Vec3, Vec3)> {
    let top = Vec3::new(1.0, HIGHEST_BOX, 1.0);
    shape
        .boxes()
        .map(move |(low, high)| (low.clamp(Vec3::ZERO, top), high.clamp(Vec3::ZERO, top)))
        .filter(|(low, high)| low.cmplt(*high).all())
}

/// Where the box from `from` to `to` in the square at `pos` starts and ends
/// along the axis `i` of the world. A box that ends with its square ends where
/// the next square starts.
fn box_span(pos: IVec3, from: Vec3, to: Vec3, i: usize) -> (f32, f32) {
    let end = if i != 1 && to[i] == 1.0 {
        (pos[i] + 1) as f32
    } else {
        pos[i] as f32 + to[i]
    };
    (pos[i] as f32 + from[i], end)
}

/// Whether what reaches from `low` to `high` along the axis `i` overlaps the
/// box from `from` to `to` in the square at `pos` by more than a touch. A box
/// as wide as its square does, since callers only ask about the squares that
/// are covered that far.
fn overlaps_along(low: f32, high: f32, i: usize, pos: IVec3, from: Vec3, to: Vec3) -> bool {
    let (start, end) = box_span(pos, from, to, i);
    (i != 1 && from[i] == 0.0 && to[i] == 1.0) || (low + CONTACT < end && high - CONTACT > start)
}

/// Whether `body` overlaps what a block with the collision `shape` fills in
/// the square at `pos`. Touching faces, such as standing on the block, is not
/// overlapping.
pub fn overlaps_block(body: &Body, pos: IVec3, shape: Collision) -> bool {
    let low = body.feet - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH);
    let high = body.feet + Vec3::new(HALF_WIDTH, body.height(), HALF_WIDTH);
    boxes_in_the_way(shape).any(|(from, to)| {
        (0..3).all(|i| {
            let (start, end) = box_span(pos, from, to, i);
            low[i] + CONTACT < end && high[i] - CONTACT > start
        })
    })
}

/// Moves `feet` by `distance` along `axis`, stopping at the first face of a
/// block's collision that the player's box, `height` blocks high, would
/// enter. Returns what stopped the move, if anything did.
fn move_along(
    feet: &mut Vec3,
    axis: Axis,
    distance: f32,
    height: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> Option<Stop> {
    move_box_along(feet, axis, distance, (HALF_WIDTH, height), collision)
}

/// Where a body `width` wide and `height` high, a creature's or the player's,
/// stands after a move by `by` (x and z) across the ground from `feet`. Blocks
/// stop it as they stop the player's walk.
pub(crate) fn move_across(
    mut feet: Vec3,
    width: f32,
    height: f32,
    by: Vec2,
    collision: impl Fn(IVec3) -> Collision,
) -> Vec3 {
    let size = (width / 2.0, height);
    move_box_along(&mut feet, Axis::X, by.x, size, &collision);
    move_box_along(&mut feet, Axis::Z, by.y, size, &collision);
    feet
}

/// Where a body `width` wide and `height` high, a creature's, stands after a
/// move by `rise` straight up from `feet`, down where it is negative, and
/// whether a block stopped it, as blocks stop the player.
pub(crate) fn move_up(
    mut feet: Vec3,
    width: f32,
    height: f32,
    rise: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> (Vec3, bool) {
    let size = (width / 2.0, height);
    let stopped = move_box_along(&mut feet, Axis::Y, rise, size, collision).is_some();
    (feet, stopped)
}

/// [`move_along`] for a box that reaches `half_width` to each side of `feet`
/// and is `height` high.
pub(crate) fn move_box_along(
    feet: &mut Vec3,
    axis: Axis,
    distance: f32,
    (half_width, height): (f32, f32),
    collision: impl Fn(IVec3) -> Collision,
) -> Option<Stop> {
    if distance == 0.0 {
        return None;
    }
    // How far the box reaches from the feet, towards lower and higher
    // coordinates.
    let (below, above) = match axis {
        Axis::Y => (0.0, height),
        Axis::X | Axis::Z => (half_width, half_width),
    };
    let low = *feet - Vec3::new(half_width, 0.0, half_width);
    let high = *feet + Vec3::new(half_width, height, half_width);
    let a = axis.index();
    // The squares that may hold a collision in the way. Across the move: the
    // columns the box covers, leaving out squares it only touches, and one
    // square lower, whose collision may reach higher than a block. Along the
    // move: the squares the leading face passes. A face already touching
    // counts.
    let range = |i: usize| {
        if i == a {
            if distance > 0.0 {
                (high[a] - CONTACT).floor() as i32..=(high[a] + distance).ceil() as i32
            } else {
                (low[a] + distance).floor() as i32 - 1..=(low[a] + CONTACT).floor() as i32
            }
        } else if i == 1 {
            (low[1] + CONTACT).floor() as i32 - 1..=(high[1] - CONTACT).ceil() as i32 - 1
        } else {
            (low[i] + CONTACT).floor() as i32..=(high[i] - CONTACT).ceil() as i32 - 1
        }
    };
    let ranges = [0, 1, 2].map(range);
    // The nearest face found so far, and whether only stairs have it, with
    // the highest stair's top.
    let mut nearest: Option<(f32, Option<f32>, f32)> = None;
    for x in ranges[0].clone() {
        for y in ranges[1].clone() {
            for z in ranges[2].clone() {
                let pos = IVec3::new(x, y, z);
                let shape = collision(pos);
                for (from, to) in boxes_in_the_way(shape) {
                    let top = box_span(pos, from, to, 1).1;
                    // Across the move, the box must overlap more than a
                    // touch.
                    let overlaps =
                        |i: usize| i == a || overlaps_along(low[i], high[i], i, pos, from, to);
                    if !(0..3).all(overlaps) {
                        continue;
                    }
                    let face = if distance > 0.0 {
                        let near = box_span(pos, from, to, a).0;
                        if !(near >= high[a] - CONTACT && near < high[a] + distance) {
                            continue;
                        }
                        near
                    } else {
                        let far = box_span(pos, from, to, a).1;
                        if !(far <= low[a] + CONTACT && far > low[a] + distance) {
                            continue;
                        }
                        far
                    };
                    let stair = matches!(shape, Collision::Stairs { .. }).then_some(top);
                    nearest = match nearest {
                        Some((best, _, _))
                            if (distance > 0.0 && face > best)
                                || (distance < 0.0 && face < best) =>
                        {
                            nearest
                        }
                        Some((best, stairs, highest)) if face == best => Some((
                            best,
                            stairs.zip(stair).map(|(s, t)| s.max(t)),
                            highest.max(top),
                        )),
                        _ => Some((face, stair, top)),
                    };
                }
            }
        }
    }
    match nearest {
        Some((face, stairs_top, top)) => {
            feet[a] = if distance > 0.0 {
                face - above
            } else {
                face + below
            };
            Some(Stop { stairs_top, top })
        }
        None => {
            feet[a] += distance;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::blocks::kinds::bed::place;
    use crate::blocks::kinds::chest::CHEST_ID;
    use crate::blocks::kinds::fence::{COLLISION_HEIGHT as FENCE_HEIGHT, GateState};
    use crate::blocks::kinds::stairs::Facing;
    use crate::world::block_kinds::collision_of;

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
            stick: Vec2::ZERO,
            keep_footing: false,
            jump: false,
            duck: false,
            start_running: false,
            too_hungry_to_run: false,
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
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };
    const S: MoveInput = MoveInput {
        forward: false,
        back: true,
        left: false,
        right: false,
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };
    const A: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: true,
        right: false,
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };
    const D: MoveInput = MoveInput {
        forward: false,
        back: false,
        left: false,
        right: true,
        stick: Vec2::ZERO,
        keep_footing: false,
        jump: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };

    /// Every solid block of `solid` fills its whole square.
    fn full(solid: impl Fn(IVec3) -> bool) -> impl Fn(IVec3) -> Collision {
        move |pos| {
            if solid(pos) {
                Collision::FULL
            } else {
                Collision::Passable
            }
        }
    }

    fn run(body: &mut Body, input: MoveInput, ticks: u32, solid: impl Fn(IVec3) -> bool) {
        run_in(body, input, ticks, full(solid));
    }

    fn run_in(body: &mut Body, input: MoveInput, ticks: u32, blocks: impl Fn(IVec3) -> Collision) {
        for _ in 0..ticks {
            tick(body, input, &blocks);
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

    /// A flying body in the air, high above the ground.
    fn flying_body() -> Body {
        Body {
            flying: true,
            ..Body::at(Vec3::new(0.5, GROUND + 20.0, 0.5), 0.0)
        }
    }

    /// How far a flying body moves in one second with `input` held.
    fn flown_one_second(input: MoveInput) -> Vec3 {
        let mut body = flying_body();
        let start = body.feet;
        run(&mut body, input, 20, ground);
        body.feet - start
    }

    // specification/GAME-MODES.md: a flying player moves freely in the air;
    // with no key held it stays where it is and does not fall.
    #[test]
    fn a_flying_player_does_not_fall() {
        assert_eq!(flown_one_second(MoveInput::default()), Vec3::ZERO);
    }

    // game-mechanics/PLAYER.md, Player: movement: flying is about 10.92
    // blocks per second.
    #[test]
    fn a_flying_player_moves_at_the_flying_speed() {
        assert_near(
            flown_one_second(W),
            Vec3::new(0.0, 0.0, -10.92),
            "flying forward",
        );
    }

    // specification/GAME-MODES.md: entering water or lava does not stop
    // flying. With no key held the player neither sinks nor is pushed, and W
    // moves at the flying speed of 10.92 blocks per second.
    #[test]
    fn a_player_flies_on_in_flowing_water_and_lava() {
        let flowing = |pos: IVec3| Some(pos.x.rem_euclid(7) as u8 + 1);
        let dry = |_: IVec3| None;
        for (input, speed) in [(MoveInput::default(), 0.0), (W, 10.92)] {
            let mut in_water = flying_body();
            let mut in_lava = flying_body();
            let start = in_water.feet;
            for _ in 0..20 {
                tick_in_fluids(&mut in_water, input, full(ground), flowing, |_| true, dry);
                tick_in_fluids(&mut in_lava, input, full(ground), dry, |_| false, flowing);
            }
            let flown = Vec3::new(0.0, 0.0, -speed);
            assert_near(in_water.feet - start, flown, "in water");
            assert_near(in_lava.feet - start, flown, "in lava");
        }
    }

    // game-mechanics/PLAYER.md, Player: movement: running while flying is
    // 21.6 blocks per second.
    #[test]
    fn a_running_flying_player_moves_at_the_flying_run_speed() {
        let mut body = flying_body();
        body.running = true;
        let start = body.feet;
        run(&mut body, W, 20, ground);
        assert_near(
            body.feet - start,
            Vec3::new(0.0, 0.0, -21.6),
            "running in the air",
        );
    }

    // specification/CONTROLS.md: while flying, space rises and control
    // sinks, at 7.49 blocks per second (game-mechanics/PLAYER.md).
    #[test]
    fn space_rises_and_control_sinks_while_flying() {
        let up = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        let down = MoveInput {
            duck: true,
            ..MoveInput::default()
        };
        assert_near(flown_one_second(up), Vec3::new(0.0, 7.49, 0.0), "space");
        assert_near(
            flown_one_second(down),
            Vec3::new(0.0, -7.49, 0.0),
            "control",
        );
    }

    // specification/GAME-MODES.md: a flying player lands on any block; the
    // ground still stops the player from sinking through it.
    #[test]
    fn a_flying_player_cannot_sink_through_the_ground() {
        let mut body = flying_body();
        let down = MoveInput {
            duck: true,
            ..MoveInput::default()
        };
        run(&mut body, down, 100, ground);
        assert_eq!(body.feet.y, GROUND, "stopped on the top face");
        assert!(!body.ducking, "control sinks instead of ducking");
    }

    #[test]
    fn with_nothing_below_the_player_falls_ever_faster() {
        let mut body = Body::at(Vec3::new(0.5, 300.0, 0.5), 0.0);
        let mut fallen = 0.0;
        for n in 1..=10 {
            tick(&mut body, MoveInput::default(), full(|_| false));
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
            tick(&mut body, MoveInput::default(), full(|_| false));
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
            tick(&mut body, MoveInput::default(), full(solid));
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

    /// The jump height of `game-mechanics/PLAYER.md` (Player: movement):
    /// about 1.25 blocks.
    const SPEC_JUMP_HEIGHT: f32 = 1.25;
    /// How close "about" the jump height must come, in blocks.
    const ABOUT: f32 = 0.02;

    fn jumping(input: MoveInput) -> MoveInput {
        MoveInput {
            jump: true,
            ..input
        }
    }

    #[test]
    fn space_on_the_ground_jumps_about_one_and_a_quarter_blocks() {
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        tick(&mut body, jumping(MoveInput::default()), full(ground));
        let mut highest = body.feet.y;
        for _ in 0..40 {
            tick(&mut body, MoveInput::default(), full(ground));
            highest = highest.max(body.feet.y);
        }
        let height = highest - GROUND;
        assert!(
            (height - SPEC_JUMP_HEIGHT).abs() < ABOUT,
            "the jump reached {height} blocks; game-mechanics/PLAYER.md says about 1.25"
        );
        assert_eq!(body.feet.y, GROUND, "the player came back down");
    }

    #[test]
    fn space_in_the_air_does_not_jump() {
        let start = Body::at(Vec3::new(0.5, GROUND + 5.0, 0.5), 0.0);
        let (mut held, mut released) = (start, start);
        for n in 0..10 {
            tick(&mut held, jumping(MoveInput::default()), full(ground));
            tick(&mut released, MoveInput::default(), full(ground));
            assert_eq!(held, released, "tick {n}: space in the air changed nothing");
        }
    }

    #[test]
    fn a_jump_carries_the_player_onto_a_one_block_rise() {
        let solid = |pos: IVec3| ground(pos) || (pos.x >= 3 && pos.y == GROUND as i32);
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        // Space held until the jump has carried the player up, then let go.
        run(&mut body, jumping(D), 25, solid);
        run(&mut body, D, 20, solid);
        assert_eq!(body.feet.y, GROUND + 1.0, "on top of the rise");
        assert!(
            body.feet.x > 4.0,
            "walked on over the rise, at {}",
            body.feet
        );
    }

    /// Flat ground with `shape` at the places `at` names.
    fn ground_with(at: impl Fn(IVec3) -> bool, shape: Collision) -> impl Fn(IVec3) -> Collision {
        move |pos| {
            if at(pos) {
                shape
            } else if ground(pos) {
                Collision::FULL
            } else {
                Collision::Passable
            }
        }
    }

    /// A flight of `steps` stairs going up towards +X from x 3, ending at
    /// a platform as high as the top stair, which the stairs are the only
    /// way onto.
    fn stairs_to_a_platform(steps: i32) -> impl Fn(IVec3) -> Collision {
        move |pos| {
            let level = pos.y - GROUND as i32;
            let step = pos.x - 3;
            if (0..steps).contains(&step) && level == step {
                Collision::Stairs {
                    facing: Facing::West,
                }
            } else if ground(pos)
                || (step >= 0 && (0..=steps - 1).contains(&level) && level <= step)
            {
                Collision::FULL
            } else {
                Collision::Passable
            }
        }
    }

    #[test]
    fn a_flight_of_stairs_is_walked_up_without_jumping() {
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run_in(&mut body, D, 60, stairs_to_a_platform(3));
        assert_eq!(
            body.feet.y,
            GROUND + 3.0,
            "on the platform, at {}",
            body.feet
        );
        assert!(
            body.feet.x > 6.0,
            "walked past the stairs, at {}",
            body.feet
        );
    }

    #[test]
    fn a_player_stands_on_the_base_and_on_the_step_of_a_stair() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: the base is half a block
        // high, and so is the step on it, on the half away from where the
        // stair faces. The stair at x 3 faces west, so its step starts at
        // x 3.5; a body with its feet at x 3.1 reaches to 3.4.
        for (x, height) in [(3.1, 0.5), (3.9, 1.0)] {
            let mut body = Body::at(Vec3::new(x, GROUND + 3.0, 0.5), 0.0);
            let still = MoveInput::default();
            run_in(&mut body, still, 40, stairs_to_a_platform(1));
            assert_eq!(body.feet.y, GROUND + height, "at x {x}");
        }
    }

    #[test]
    fn a_stair_is_not_walked_up_from_under_a_low_ceiling() {
        // A ceiling over the walk towards the stair, low enough that the
        // player fits under it but cannot rise; above the stair there is room.
        let stairs = stairs_to_a_platform(1);
        let blocks = |pos: IVec3| {
            if pos.x < 3 && pos.y == GROUND as i32 + 2 {
                Collision::FULL
            } else {
                stairs(pos)
            }
        };
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run_in(&mut body, D, 40, blocks);
        assert_eq!(body.feet.y, GROUND, "still on the ground");
        assert!(
            (body.feet.x + HALF_WIDTH - 3.0).abs() < NEAR,
            "the stair stops the player at its side, reached {}",
            body.feet.x + HALF_WIDTH
        );
    }

    /// Walks right with space held towards a row of `shape` along x 3, and
    /// returns where the player ended.
    fn jump_at_a_row(row: impl Fn(IVec3) -> Collision) -> Body {
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run_in(&mut body, jumping(D), 80, row);
        body
    }

    fn row_at_3(pos: IVec3) -> bool {
        pos.x == 3 && pos.y == GROUND as i32
    }

    #[test]
    fn a_fence_cannot_be_jumped_over() {
        let body = jump_at_a_row(ground_with(row_at_3, Collision::of_height(FENCE_HEIGHT)));
        assert!(
            body.feet.x + HALF_WIDTH <= 3.0 + NEAR,
            "the fence stops the player at its side, reached {}",
            body.feet.x + HALF_WIDTH
        );
    }

    #[test]
    fn the_player_walks_through_an_open_fence_gate() {
        let open = Collision::of_height(GateState { open: true }.collision_height());
        let fence = Collision::of_height(FENCE_HEIGHT);
        // A fence along x 3 with an open gate where the player walks.
        let blocks = |pos: IVec3| {
            if row_at_3(pos) {
                if pos.z == 0 { open } else { fence }
            } else {
                full(ground)(pos)
            }
        };
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run_in(&mut body, D, 40, blocks);
        assert_eq!(body.feet.y, GROUND, "walked on the ground");
        assert!(body.feet.x > 4.0, "through the gate, at {}", body.feet);
    }

    /// Flat ground with a wooden door at x 3, z 0, two blocks high, facing
    /// west, with its hinge on the left as seen from the west (the north).
    fn ground_with_a_door(open: bool) -> impl Fn(IVec3) -> Collision {
        use crate::blocks::kinds::door::{self, Door, Half, Hinge};
        use crate::world::block_kinds::collision_in;
        move |pos: IVec3| {
            let level = GROUND as i32;
            if pos.x == 3 && pos.z == 0 && (pos.y == level || pos.y == level + 1) {
                let half = if pos.y == level {
                    Half::Lower
                } else {
                    Half::Upper
                };
                let door = Door {
                    facing: Facing::West,
                    half,
                    open,
                    hinge: Hinge::Left,
                };
                collision_in(door::ID, &door.states())
            } else {
                full(ground)(pos)
            }
        }
    }

    #[test]
    fn a_closed_door_stops_the_player_only_at_its_thin_panel() {
        // specification/BLOCKS.md, Wooden door: only the thin panel blocks
        // the player, not the rest of its square; game-mechanics/BLOCKS.md,
        // Blocks: shapes: the panel is 1/8 block thick. Closed and facing
        // west, the panel lies on the west edge of the square, from x 3 to
        // 3.125; a player walking west from behind it comes into the square.
        let mut body = Body::at(Vec3::new(6.5, GROUND, 0.5), 0.0);
        run_in(&mut body, A, 60, ground_with_a_door(false));
        let panel_east = 3.0 + 0.125 + WIDTH / 2.0;
        assert!(
            (body.feet.x - panel_east).abs() < NEAR,
            "stopped against the panel at {}, not at the square's edge",
            body.feet
        );
    }

    #[test]
    fn an_open_door_lets_the_player_through_and_its_panel_still_blocks() {
        // specification/BLOCKS.md, Wooden door: open, the panel turns to the
        // hinge edge and the player walks through; game-mechanics/BLOCKS.md,
        // Blocks: shapes: its collision is the panel, open or closed. The
        // hinge is on the north edge, from z 0 to 0.125.
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run_in(&mut body, D, 60, ground_with_a_door(true));
        assert!(body.feet.x > 4.0, "through the open door, at {}", body.feet);
        // Walking south along x 3.5 into the panel from the north.
        let mut body = Body::at(Vec3::new(3.5, GROUND, -3.5), 0.0);
        run_in(&mut body, S, 60, ground_with_a_door(true));
        assert!(
            (body.feet.z - (0.0 - WIDTH / 2.0)).abs() < NEAR,
            "stopped at the open panel, at {}",
            body.feet
        );
    }

    #[test]
    fn a_fence_holds_the_player_up_at_its_collision_height() {
        let fence = |pos: IVec3| pos == IVec3::new(0, GROUND as i32, 0);
        let mut body = Body::at(Vec3::new(0.5, GROUND + 4.0, 0.5), 0.0);
        run_in(
            &mut body,
            MoveInput::default(),
            40,
            ground_with(fence, Collision::of_height(FENCE_HEIGHT)),
        );
        assert_eq!(
            body.feet.y,
            GROUND + FENCE_HEIGHT,
            "on top of the fence's collision"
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
                tick(&mut body, MoveInput::default(), full(solid));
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

    /// A world of nothing but chests in the squares `at`, at the ground level.
    fn chests(at: &'static [(i32, i32)]) -> impl Fn(IVec3) -> Collision {
        move |pos| {
            if pos.y == GROUND as i32 && at.contains(&(pos.x, pos.z)) {
                collision_of(CHEST_ID)
            } else {
                Collision::Passable
            }
        }
    }

    // game-mechanics/BLOCKS.md, Blocks: properties, Chest: a box 14 of 16
    // wide and deep, in the middle of its square, and 14 of 16 high.
    const CHEST_LOW: f32 = 1.0 / 16.0;
    const CHEST_HIGH: f32 = 15.0 / 16.0;
    const CHEST_TOP: f32 = GROUND + 14.0 / 16.0;

    #[test]
    fn holding_shift_the_player_stops_at_the_edge_of_a_chest() {
        for (input, edge) in [
            (D, Vec3::new(CHEST_HIGH + HALF_WIDTH, CHEST_TOP, 0.5)),
            (A, Vec3::new(CHEST_LOW - HALF_WIDTH, CHEST_TOP, 0.5)),
            (S, Vec3::new(0.5, CHEST_TOP, CHEST_HIGH + HALF_WIDTH)),
            (W, Vec3::new(0.5, CHEST_TOP, CHEST_LOW - HALF_WIDTH)),
        ] {
            let mut body = Body::at(Vec3::new(0.5, CHEST_TOP, 0.5), 0.0);
            run_in(&mut body, with_shift(input), 40, chests(&[(0, 0)]));
            assert_near(body.feet, edge, "stopped at the edge of the chest");
        }
    }

    #[test]
    fn holding_shift_a_chest_the_feet_are_beside_is_no_footing() {
        // The feet reach 0.05 into the next square across, short of the box
        // of the chest there, one square ahead.
        let mut body = Body::at(Vec3::new(0.5, CHEST_TOP, 0.75), 0.0);
        run_in(&mut body, with_shift(D), 40, chests(&[(0, 0), (1, 1)]));
        let edge = Vec3::new(CHEST_HIGH + HALF_WIDTH, CHEST_TOP, 0.75);
        assert_near(body.feet, edge, "stopped at the edge of the chest");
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
            tick(
                &mut body,
                inputs[(n / 17) as usize % inputs.len()],
                full(solid),
            );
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

    /// The same as above for a walk and a run with the left stick, which moves
    /// the body in every direction. The expected bits are a baseline recorded on
    /// Linux and reviewed (rule 57); no spec gives them.
    #[test]
    fn the_same_stick_input_gives_the_same_position_on_every_target() {
        let solid = |pos: IVec3| ground(pos) || (pos.x == 4 && pos.y < GROUND as i32 + 2);
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.7);
        for n in 0..400_u32 {
            body.yaw += 0.013;
            let part = (n % 41) as f32 / 40.0;
            let input = MoveInput {
                stick: Vec2::new(part * 1.4 - 0.7, 0.9 - part),
                start_running: n % 50 == 0,
                jump: n % 60 == 0,
                ..MoveInput::default()
            };
            tick(&mut body, input, full(solid));
        }
        let bits = body.feet.to_array().map(f32::to_bits);
        // Feet at (-0.98943436, 64, 7.085626).
        assert_eq!(
            bits,
            [3212659602, 1115684864, 1088601459],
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
            tick(&mut body, input, full(platform));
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

    /// The same as above on the platform far from the world's centre, where a
    /// position is coarser than the hair the stop keeps over the last block
    /// and the step that pulls the stop back matters, in both directions of
    /// each axis. The expected bits are a baseline recorded on Linux and
    /// reviewed (rule 57); no spec gives them. The relation the spec does
    /// give, that the player keeps standing on the platform, is checked on
    /// every tick.
    #[test]
    fn holding_shift_at_the_edges_far_out_the_same_inputs_give_the_same_position_on_every_target() {
        // Tens of thousands of blocks out on each side of the centre.
        let origins_and_bits = [
            (
                IVec3::new(40_000, 0, 40_000),
                [1193034572, 1115684864, 1193034014],
            ),
            (
                IVec3::new(-40_003, 0, -40_003),
                [3340517300, 1115684864, 3340517858],
            ),
        ];
        let inputs = [
            with_shift(keys(true, false, false, false)),
            with_shift(keys(true, false, true, false)),
            with_shift(keys(false, false, false, true)),
            with_shift(keys(true, false, false, true)),
            with_shift(keys(false, true, true, false)),
        ];
        for (origin, expected_bits) in origins_and_bits {
            let solid = |pos: IVec3| platform(pos - origin);
            let start = origin.as_vec3() + Vec3::new(1.5, GROUND, 1.5);
            let mut body = Body::at(start, 0.7);
            for n in 0..400_u32 {
                body.yaw += 0.013;
                let input = inputs[(n / 17) as usize % inputs.len()];
                tick(&mut body, input, full(solid));
                assert_eq!(body.feet.y, GROUND, "kept the footing, at {}", body.feet);
            }
            let bits = body.feet.to_array().map(f32::to_bits);
            assert_eq!(
                bits, expected_bits,
                "feet at {} on the platform at {origin}: this target moves the player \
                 differently. No spec gives these exact bits; they are a baseline \
                 recorded on Linux and reviewed",
                body.feet
            );
        }
    }

    #[test]
    fn the_player_cannot_walk_through_or_step_over_a_bed() {
        // A bed lying east, away from the player, two squares off.
        let free = |pos: IVec3| !ground(pos);
        let near = IVec3::new(3, GROUND as i32, 0);
        let squares = match place(near, -FRAC_PI_2, free, ground, |_| true) {
            Ok(squares) => squares,
            Err(refused) => {
                assert_eq!(Err(refused), Ok(()), "the bed can be placed");
                return;
            }
        };
        let solid = |pos: IVec3| ground(pos) || squares.iter().any(|(at, _)| *at == pos);
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), -FRAC_PI_2);
        let forward = MoveInput {
            forward: true,
            ..MoveInput::default()
        };
        for _ in 0..60 {
            tick(&mut body, forward, full(solid));
        }
        assert_eq!(body.feet.y, GROUND, "the player stays on the ground");
        assert!(
            body.feet.x < 3.0,
            "the bed stops the player at its side, reached x {}",
            body.feet.x
        );
    }

    // Running and ducking (issues #38 and #39). The speeds and eye heights
    // are those of game-mechanics/PLAYER.md (Player: movement), the ducking
    // height that of game-mechanics/CREATURES.md (Creatures: sizes).

    const RUN_SPEC: f32 = 7.0;
    const DUCK_SPEC: f32 = 1.295;

    fn double_pressed(input: MoveInput) -> MoveInput {
        MoveInput {
            start_running: true,
            ..input
        }
    }

    fn ducking(input: MoveInput) -> MoveInput {
        MoveInput {
            duck: true,
            ..input
        }
    }

    fn too_hungry(input: MoveInput) -> MoveInput {
        MoveInput {
            too_hungry_to_run: true,
            ..input
        }
    }

    /// A body on flat ground that pressed W twice quickly at its first tick
    /// and holds W on.
    fn running_body() -> Body {
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        tick(&mut body, double_pressed(W), full(ground));
        body
    }

    /// How far `body` gets in one second with `input` held.
    fn one_second_on(body: &mut Body, input: MoveInput) -> f32 {
        let start = body.feet;
        run(body, input, 20, ground);
        (body.feet - start).length()
    }

    #[test]
    fn w_pressed_twice_quickly_runs_at_running_speed() {
        let mut body = running_body();
        assert!(body.running, "running after the double press");
        let covered = one_second_on(&mut body, W);
        assert!(
            (covered - RUN_SPEC).abs() < NEAR,
            "ran {covered} blocks in a second, expected {RUN_SPEC}"
        );
    }

    #[test]
    fn running_ends_when_w_is_let_go() {
        let mut body = running_body();
        tick(&mut body, MoveInput::default(), full(ground));
        assert!(!body.running, "W let go");
        let covered = one_second_on(&mut body, W);
        assert!(
            (covered - WALK_SPEED).abs() < NEAR,
            "W held again without a double press walks, covered {covered}"
        );
    }

    #[test]
    fn a_player_too_hungry_to_run_walks_after_a_double_press() {
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        tick(&mut body, too_hungry(double_pressed(W)), full(ground));
        assert!(!body.running);
        let covered = one_second_on(&mut body, too_hungry(W));
        assert!((covered - WALK_SPEED).abs() < NEAR, "covered {covered}");
    }

    #[test]
    fn a_running_player_who_gets_too_hungry_stops_running() {
        let mut body = running_body();
        tick(&mut body, too_hungry(W), full(ground));
        assert!(!body.running);
    }

    #[test]
    fn control_moves_the_player_at_ducking_speed_in_every_direction() {
        for input in [W, A, S, D] {
            let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
            let covered = one_second_on(&mut body, ducking(input));
            assert!(
                (covered - DUCK_SPEC).abs() < NEAR,
                "{input:?} ducking covered {covered}, expected {DUCK_SPEC}"
            );
        }
    }

    #[test]
    fn ducking_ends_running() {
        let mut body = running_body();
        tick(&mut body, ducking(W), full(ground));
        assert!(!body.running, "ducking");
        let covered = one_second_on(&mut body, ducking(W));
        assert!((covered - DUCK_SPEC).abs() < NEAR, "covered {covered}");
    }

    #[test]
    fn holding_control_lowers_the_eyes_and_letting_go_raises_them() {
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        assert_eq!(body.eye_height(), 1.62, "standing");
        tick(&mut body, ducking(MoveInput::default()), full(ground));
        assert!(body.ducking);
        assert_eq!(body.eye_height(), 1.27, "ducking");
        tick(&mut body, MoveInput::default(), full(ground));
        assert!(!body.ducking);
        assert_eq!(body.eye_height(), 1.62, "standing again");
    }

    /// Facing +X.
    const EAST: f32 = -FRAC_PI_2;

    /// Ground with a floor 0.4 blocks high on it, and from x = 2 on a ceiling
    /// whose bottom is 1.6 blocks above that floor: lower than a standing
    /// player, higher than a ducking one.
    fn low_tunnel(pos: IVec3) -> Collision {
        if pos.y < GROUND as i32 || (pos.y == GROUND as i32 + 2 && pos.x >= 2) {
            Collision::FULL
        } else if pos.y == GROUND as i32 {
            Collision::of_height(0.4)
        } else {
            Collision::Passable
        }
    }

    fn walk_east_into_the_tunnel(input: MoveInput) -> Body {
        let mut body = Body::at(Vec3::new(0.5, GROUND + 0.4, 0.5), EAST);
        run_in(&mut body, input, 60, low_tunnel);
        body
    }

    #[test]
    fn a_ducking_player_fits_where_a_standing_player_does_not() {
        let standing = walk_east_into_the_tunnel(W);
        assert!(
            (standing.feet.x - (2.0 - WIDTH / 2.0)).abs() < NEAR,
            "a standing player stops at the ceiling, reached x {}",
            standing.feet.x
        );
        let ducking = walk_east_into_the_tunnel(ducking(W));
        assert!(
            ducking.feet.x > 3.0,
            "a ducking player walks in, reached x {}",
            ducking.feet.x
        );
    }

    #[test]
    fn under_a_low_ceiling_letting_go_of_control_keeps_the_player_ducking() {
        let mut body = walk_east_into_the_tunnel(ducking(W));
        tick(&mut body, MoveInput::default(), low_tunnel);
        assert!(body.ducking, "no room to stand up");
        assert_eq!(body.eye_height(), 1.27);
        assert!(
            body.feet.y + body.height() <= GROUND + 2.0,
            "the body stays under the ceiling"
        );
    }

    /// Runs `ticks` ticks in a world whose solid blocks are `solid` and whose
    /// water blocks are `water`; an eye is under water in a water block.
    fn run_wet(
        body: &mut Body,
        input: MoveInput,
        ticks: u32,
        solid: impl Fn(IVec3) -> bool,
        water: impl Fn(IVec3) -> bool,
    ) {
        run_wet_in(body, input, ticks, full(solid), water);
    }

    /// [`run_wet`] with the collision of each block given by `blocks`.
    fn run_wet_in(
        body: &mut Body,
        input: MoveInput,
        ticks: u32,
        blocks: impl Fn(IVec3) -> Collision,
        water: impl Fn(IVec3) -> bool,
    ) {
        run_in_levels(body, input, ticks, blocks, |pos| {
            water(pos).then_some(STILL)
        });
    }

    /// [`run_wet_in`] with the level of the water in each block given by
    /// `levels`; an eye is under water in any water block.
    fn run_in_levels(
        body: &mut Body,
        input: MoveInput,
        ticks: u32,
        blocks: impl Fn(IVec3) -> Collision,
        levels: impl Fn(IVec3) -> Option<u8>,
    ) {
        for _ in 0..ticks {
            let eye_under = |eye: Vec3| levels(eye.floor().as_ivec3()).is_some();
            tick_in_fluids(body, input, &blocks, &levels, eye_under, |_| None);
        }
    }

    /// Water from the ground up to level `top`, everywhere.
    fn water_to(top: i32) -> impl Fn(IVec3) -> bool {
        move |pos| pos.y >= GROUND as i32 && pos.y <= top
    }

    #[test]
    fn in_water_the_player_moves_at_the_swimming_speeds() {
        // game-mechanics/PLAYER.md, Player: swimming: 2.20 blocks per second
        // with the eyes out of the water, 1.97 with them under, 3.92 running.
        // The player stands on the bottom; one block of water leaves the
        // standing eyes (1.62 above the feet) out, three put them under.
        let start = Vec3::new(0.5, GROUND, 0.5);
        let running = MoveInput {
            start_running: true,
            ..W
        };
        for (water, input, speed, what) in [
            (GROUND as i32, W, 2.20, "eyes out of the water"),
            (GROUND as i32 + 2, W, 1.97, "eyes under the water"),
            (GROUND as i32, running, 3.92, "running in water"),
        ] {
            let mut body = Body::at(start, 0.0);
            run_wet(&mut body, input, 20, ground, water_to(water));
            assert_near(body.feet - start, Vec3::new(0.0, 0.0, -speed), what);
        }
    }

    #[test]
    fn in_water_the_player_sinks_with_half_the_gravity() {
        // game-mechanics/PLAYER.md, Player: swimming: the downward speed in
        // water grows by 0.04 blocks per tick, half the gravity. Below the
        // top sinking speed: the body starts rising at 0.4 blocks per tick.
        let mut body = Body::at(Vec3::new(0.5, GROUND + 10.0, 0.5), 0.0);
        body.vertical_speed = 0.4;
        run_wet(
            &mut body,
            MoveInput::default(),
            10,
            ground,
            water_to(GROUND as i32 + 20),
        );
        assert!(
            body.vertical_speed.abs() < NEAR,
            "upward speed after 10 ticks: {}",
            body.vertical_speed
        );
    }

    /// One block of water at the ground's level for x below 3, and a bank
    /// `high` blocks high from x = 3 on.
    fn bank(high: i32) -> impl Fn(IVec3) -> bool {
        move |pos| ground(pos) || (pos.x >= 3 && pos.y < GROUND as i32 + high)
    }

    fn shallow_water(pos: IVec3) -> bool {
        pos.y == GROUND as i32 && pos.x < 3
    }

    #[test]
    fn at_the_surface_space_climbs_out_onto_a_block_one_step_above_the_water() {
        // specification/CONTROLS.md, Movement: a player at the surface who
        // holds space while moving against a block one step above the water
        // climbs out onto it. The water's surface is at the ground's level
        // plus one; the bank's top is one step above it.
        let start = Vec3::new(2.0, GROUND, 0.5);
        let jump_and_d = MoveInput { jump: true, ..D };
        let mut body = Body::at(start, 0.0);
        run_wet(&mut body, jump_and_d, 20, bank(2), shallow_water);
        // Space still held on the bank jumps there; let the player land.
        run_wet(&mut body, D, 40, bank(2), shallow_water);
        assert_eq!(body.feet.y, GROUND + 2.0, "on top of the bank");
        assert!(body.feet.x > 3.0, "walked onto the bank, at {}", body.feet);

        let mut body = Body::at(start, 0.0);
        run_wet(&mut body, D, 20, bank(2), shallow_water);
        assert_eq!(
            body.feet.y, GROUND,
            "without space the player stays in the water"
        );

        // A fence on a bank level with the water reaches higher than one
        // step above the water (game-mechanics/BLOCKS.md, Blocks: shapes).
        let fence_on_the_bank = |pos: IVec3| {
            if pos.x >= 3 && pos.y == GROUND as i32 + 1 {
                Collision::Box {
                    height: FENCE_HEIGHT,
                }
            } else {
                full(bank(1))(pos)
            }
        };
        let mut body = Body::at(start, 0.0);
        run_wet_in(&mut body, jump_and_d, 20, fence_on_the_bank, shallow_water);
        assert_eq!(body.feet.y, GROUND, "a fence is too high to climb out onto");
    }

    /// The rise of the feet over each tick of `ticks` with `input` held, in
    /// still water from the ground up to `top`.
    fn rises(body: &mut Body, input: MoveInput, ticks: u32, top: i32) -> Vec<f32> {
        (0..ticks)
            .map(|_| {
                let from = body.feet.y;
                run_wet(body, input, 1, ground, water_to(top));
                body.feet.y - from
            })
            .collect()
    }

    const SPACE: MoveInput = MoveInput {
        jump: true,
        forward: false,
        back: false,
        left: false,
        right: false,
        stick: Vec2::ZERO,
        keep_footing: false,
        duck: false,
        start_running: false,
        too_hungry_to_run: false,
    };

    #[test]
    fn holding_space_under_water_swims_up_at_a_steady_speed() {
        // game-mechanics/PLAYER.md, Player: swimming: holding space in water
        // rises steadily at 0.8 blocks per second, 0.04 blocks per tick.
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        let rises = rises(&mut body, SPACE, 20, GROUND as i32 + 9);
        for rise in rises {
            assert!((rise - 0.04).abs() < NEAR, "rose {rise} in a tick");
        }
    }

    #[test]
    fn holding_space_at_the_surface_keeps_the_eyes_out_of_the_water() {
        // game-mechanics/PLAYER.md, Player: swimming: at the surface the
        // player stays afloat with the eyes out of the water for as long as
        // space is held. Ten blocks of water; the player starts on the bottom.
        let top = GROUND as i32 + 9;
        let surface = (top + 1) as f32;
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run_wet(&mut body, SPACE, 400, ground, water_to(top));
        for _ in 0..100 {
            run_wet(&mut body, SPACE, 1, ground, water_to(top));
            let eye = body.feet.y + body.eye_height();
            assert!(eye >= surface, "eyes at {eye}, under the surface {surface}");
            assert!(body.swimming, "still in the water, feet at {}", body.feet);
        }
    }

    #[test]
    fn space_in_water_does_not_jump() {
        // game-mechanics/PLAYER.md, Player: swimming: space in water never
        // jumps. In one block of water the player stands on the bottom with
        // the eyes out of the water.
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        let rises = rises(&mut body, SPACE, 20, GROUND as i32);
        assert!(rises.iter().all(|&rise| rise <= 0.0), "rises: {rises:?}");
    }

    #[test]
    fn holding_control_in_water_adds_a_steady_descent_to_the_sinking() {
        // game-mechanics/PLAYER.md, Player: swimming: control adds a steady
        // descent of 0.8 blocks per second, 0.04 blocks per tick, to the
        // sinking at that moment.
        let control = MoveInput {
            duck: true,
            ..MoveInput::default()
        };
        let start = Vec3::new(0.5, GROUND + 10.0, 0.5);
        let mut sinking = Body::at(start, 0.0);
        let by_itself = rises(&mut sinking, MoveInput::default(), 20, GROUND as i32 + 20);
        let mut faster = Body::at(start, 0.0);
        let with_control = rises(&mut faster, control, 20, GROUND as i32 + 20);
        for (tick, (alone, held)) in by_itself.iter().zip(&with_control).enumerate() {
            assert!(
                (held - (alone - 0.04)).abs() < NEAR,
                "tick {tick}: sank {held} with control, {alone} without"
            );
        }
    }

    #[test]
    fn sinking_in_water_is_never_faster_than_the_top_sinking_speed() {
        // game-mechanics/PLAYER.md, Player: swimming: the top sinking speed
        // in water is 1.0 blocks per second, 0.05 blocks per tick, by itself
        // or after a fall. The player falls 20 blocks into deep water.
        let top = GROUND as i32 + 40;
        let mut body = Body::at(Vec3::new(0.5, (top + 21) as f32, 0.5), 0.0);
        while !body.swimming {
            run_wet(&mut body, MoveInput::default(), 1, ground, water_to(top));
        }
        let rises = rises(&mut body, MoveInput::default(), 60, top);
        assert!(
            rises.iter().all(|&rise| rise >= -0.05 - NEAR),
            "sank faster than 0.05 blocks a tick: {rises:?}"
        );
    }

    /// Flowing water from the ground up to two blocks above it, flowing
    /// towards +X: its level grows by one for each block along X.
    fn flowing_towards_x(pos: IVec3) -> Option<u8> {
        (pos.y >= GROUND as i32 && pos.y <= GROUND as i32 + 2)
            .then(|| (pos.x + 4).clamp(1, 7) as u8)
    }

    #[test]
    fn flowing_water_pushes_the_player_along_its_flow() {
        // game-mechanics/PLAYER.md, Player: swimming: flowing water pushes
        // the player along its flow at 1.39 blocks per second.
        let start = Vec3::new(0.5, GROUND, 0.5);
        let mut body = Body::at(start, 0.0);
        run_in_levels(
            &mut body,
            MoveInput::default(),
            20,
            full(ground),
            flowing_towards_x,
        );
        assert_near(body.feet - start, Vec3::new(1.39, 0.0, 0.0), "pushed");
    }

    #[test]
    fn under_water_swimming_with_the_flow_is_faster_than_against_it() {
        // game-mechanics/PLAYER.md, Player: swimming: under water, 1.81
        // blocks per second with the flow and 0.39 against it. Three blocks
        // of water put the standing eyes under; D swims with the flow, A
        // against it.
        let start = Vec3::new(0.5, GROUND, 0.5);
        for (input, along, what) in [(D, 1.81, "with the flow"), (A, -0.39, "against the flow")] {
            let mut body = Body::at(start, 0.0);
            run_in_levels(&mut body, input, 20, full(ground), flowing_towards_x);
            assert_near(body.feet - start, Vec3::new(along, 0.0, 0.0), what);
        }
    }

    #[test]
    fn falling_water_pushes_the_player_down() {
        // game-mechanics/PLAYER.md, Player: swimming: water that falls
        // straight down pushes the player down at 1.39 blocks per second,
        // 0.0695 blocks per tick, on top of the sinking. A column of falling
        // water; the player sinks in it at the top sinking speed.
        let falling =
            |pos: IVec3| (pos.y >= GROUND as i32 && pos.y <= GROUND as i32 + 40).then_some(FALLING);
        let mut body = Body::at(Vec3::new(0.5, GROUND + 30.0, 0.5), 0.0);
        run_in_levels(&mut body, MoveInput::default(), 20, full(ground), falling);
        let from = body.feet.y;
        run_in_levels(&mut body, MoveInput::default(), 1, full(ground), falling);
        let sank = from - body.feet.y;
        assert!(
            (sank - (0.05 + 0.0695)).abs() < NEAR,
            "sank {sank} in a tick"
        );
    }

    #[test]
    fn running_under_water_takes_the_swimming_pose_until_running_stops() {
        // game-mechanics/PLAYER.md, Player: swimming: the swimming pose,
        // 0.6 blocks high, applies while the player runs with the whole body
        // under water, and ends when the player stops running.
        let running = MoveInput {
            start_running: true,
            ..W
        };
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        let deep = water_to(GROUND as i32 + 9);
        run_wet(&mut body, running, 1, ground, &deep);
        run_wet(&mut body, W, 5, ground, &deep);
        assert_eq!(body.height(), SWIM_HEIGHT, "running under water");
        run_wet(&mut body, MoveInput::default(), 1, ground, &deep);
        assert_eq!(body.height(), HEIGHT, "after running stops");
    }

    #[test]
    fn the_swimming_pose_ends_at_the_surface() {
        // game-mechanics/PLAYER.md, Player: swimming: the swimming pose ends
        // when the player reaches the surface. The player runs and swims up
        // from the bottom of ten blocks of water.
        let running_up = MoveInput {
            start_running: true,
            jump: true,
            ..W
        };
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        let deep = water_to(GROUND as i32 + 9);
        run_wet(&mut body, running_up, 1, ground, &deep);
        assert_eq!(body.height(), SWIM_HEIGHT, "running under water");
        run_wet(&mut body, MoveInput { jump: true, ..W }, 400, ground, &deep);
        assert!(body.running, "still running");
        assert_eq!(body.height(), HEIGHT, "at the surface");
    }

    #[test]
    fn running_in_water_with_the_head_out_keeps_the_standing_pose() {
        // game-mechanics/PLAYER.md, Player: swimming: the swimming pose needs
        // the whole body under water. One block of water leaves the body out.
        let running = MoveInput {
            start_running: true,
            ..W
        };
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        run_wet(&mut body, running, 1, ground, water_to(GROUND as i32));
        run_wet(&mut body, W, 5, ground, water_to(GROUND as i32));
        assert!(body.running, "running");
        assert_eq!(body.height(), HEIGHT, "standing pose");
    }

    /// The move of the feet over each tick of `ticks` with `input` held, with
    /// still lava in the blocks `lava` gives.
    fn moves_in_lava(
        body: &mut Body,
        input: MoveInput,
        ticks: u32,
        solid: impl Fn(IVec3) -> bool,
        lava: impl Fn(IVec3) -> bool,
    ) -> Vec<Vec3> {
        moves_in_lava_levels(body, input, ticks, solid, |pos| lava(pos).then_some(STILL))
    }

    /// The move of the feet over each tick of `ticks` with `input` held, in
    /// lava of the levels `lava` gives.
    fn moves_in_lava_levels(
        body: &mut Body,
        input: MoveInput,
        ticks: u32,
        solid: impl Fn(IVec3) -> bool,
        lava: impl Fn(IVec3) -> Option<u8>,
    ) -> Vec<Vec3> {
        let blocks = full(solid);
        (0..ticks)
            .map(|_| {
                let from = body.feet;
                tick_in_fluids(body, input, &blocks, |_| None, |_| false, &lava);
                body.feet - from
            })
            .collect()
    }

    #[test]
    fn in_lava_the_player_moves_at_half_the_walking_speed_and_never_runs() {
        // game-mechanics/FLUIDS.md, Lava: half the speed to the sides, and no
        // running. Walking is 4.317 blocks per second, 20 ticks. The player
        // runs into the lava, and W pressed twice in it starts no running.
        let running = MoveInput {
            start_running: true,
            ..W
        };
        for depth in [0, 4] {
            let lava = water_to(GROUND as i32 + depth);
            let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
            moves_in_lava(&mut body, running, 5, ground, |_| false);
            assert!(body.running, "running on land");
            for input in [W, running] {
                for step in moves_in_lava(&mut body, input, 10, ground, &lava) {
                    assert!(
                        (step.length() - 4.317 / 2.0 / 20.0).abs() < NEAR,
                        "lava {depth} blocks above the feet: a step of {step}"
                    );
                }
                assert!(!body.running, "running in lava");
            }
        }
    }

    #[test]
    fn after_a_fall_the_player_sinks_in_lava_at_its_top_sinking_speed() {
        // game-mechanics/FLUIDS.md, Lava: at most 0.8 blocks per second, 0.04
        // blocks per tick, by itself or after a fall. The player falls 20
        // blocks into deep lava.
        let top = GROUND as i32 + 40;
        let mut body = Body::at(Vec3::new(0.5, (top + 21) as f32, 0.5), 0.0);
        while body.feet.y >= (top + 1) as f32 {
            moves_in_lava(&mut body, MoveInput::default(), 1, ground, water_to(top));
        }
        for step in moves_in_lava(&mut body, MoveInput::default(), 60, ground, water_to(top)) {
            assert!((step.y + 0.04).abs() < NEAR, "sank by {}", step.y);
        }
    }

    #[test]
    fn holding_control_in_lava_adds_a_steady_descent_to_the_sinking() {
        // game-mechanics/FLUIDS.md, Lava: 0.64 blocks per second, 0.032
        // blocks per tick, on top of the 0.04 of the top sinking speed.
        let control = MoveInput {
            duck: true,
            ..MoveInput::default()
        };
        let lava = water_to(GROUND as i32 + 20);
        let mut body = Body::at(Vec3::new(0.5, GROUND + 10.0, 0.5), 0.0);
        for step in moves_in_lava(&mut body, control, 20, ground, lava) {
            assert!((step.y + 0.072).abs() < NEAR, "sank by {}", step.y);
        }
        assert!(!body.ducking, "control does not duck in lava");
    }

    #[test]
    fn holding_space_in_lava_swims_up_to_the_surface_and_never_jumps() {
        // game-mechanics/FLUIDS.md, Lava: a steady rise of 0.64 blocks per
        // second, 0.032 blocks per tick; space never jumps. At the surface
        // the player stays afloat with the eyes out, as in water.
        let deep = GROUND as i32 + 9;
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        for step in moves_in_lava(&mut body, SPACE, 60, ground, water_to(deep)) {
            assert!((step.y - 0.032).abs() < NEAR, "rose by {}", step.y);
        }
        moves_in_lava(&mut body, SPACE, 400, ground, water_to(deep));
        for step in moves_in_lava(&mut body, SPACE, 60, ground, water_to(deep)) {
            assert!(step.y.abs() < 0.04, "moved by {} at the surface", step.y);
            let eyes = body.feet.y + body.eye_height() - (deep + 1) as f32;
            assert!(eyes.abs() < 0.04, "eyes {eyes} above the surface");
        }
        let mut body = Body::at(Vec3::new(0.5, GROUND, 0.5), 0.0);
        for step in moves_in_lava(&mut body, SPACE, 20, ground, water_to(GROUND as i32)) {
            assert!(step.y <= 0.0, "jumped by {}", step.y);
        }
    }

    #[test]
    fn flowing_lava_pushes_the_player_along_its_flow() {
        // game-mechanics/FLUIDS.md, Lava: 0.7 blocks per second along the
        // flow, 0.035 blocks per tick, whatever its level. The still lava is
        // at -X, and the level grows by 2 for each block along X.
        let flowing = |pos: IVec3| {
            (pos.y == GROUND as i32 && (-1..=2).contains(&pos.x)).then(|| (pos.x + 1) as u8 * 2)
        };
        for x in [0.5, 1.5, 2.4] {
            let mut body = Body::at(Vec3::new(x, GROUND, 0.5), 0.0);
            for step in moves_in_lava_levels(&mut body, MoveInput::default(), 5, ground, flowing) {
                assert_near(step, Vec3::new(0.035, 0.0, 0.0), "pushed");
            }
        }
    }

    #[test]
    fn falling_lava_pushes_the_player_down() {
        // game-mechanics/FLUIDS.md, Lava: lava that falls straight down
        // pushes down at 0.7 blocks per second, 0.035 blocks per tick, on top
        // of the 0.04 of the top sinking speed. The first ticks bring the
        // player to that speed.
        let falling = |pos: IVec3| (pos.y >= GROUND as i32).then_some(FALLING);
        let mut body = Body::at(Vec3::new(0.5, GROUND + 30.0, 0.5), 0.0);
        let still = MoveInput::default();
        moves_in_lava_levels(&mut body, still, 20, ground, falling);
        for step in moves_in_lava_levels(&mut body, still, 20, ground, falling) {
            assert_near(step, Vec3::new(0.0, -0.075, 0.0), "pushed down");
        }
    }

    #[test]
    fn at_the_edge_of_lava_space_climbs_out() {
        // specification/CONTROLS.md, Movement: a player at the surface who
        // holds space while moving against a block one step above the lava
        // climbs out onto it. The bank's top is one step above the surface.
        let start = Vec3::new(2.0, GROUND, 0.5);
        let jump_and_d = MoveInput { jump: true, ..D };
        let mut body = Body::at(start, 0.0);
        moves_in_lava(&mut body, jump_and_d, 20, bank(2), shallow_water);
        // Space still held on the bank jumps there; let the player land.
        moves_in_lava(&mut body, D, 40, bank(2), shallow_water);
        assert_eq!(body.feet.y, GROUND + 2.0, "on top of the bank");
        let mut body = Body::at(start, 0.0);
        moves_in_lava(&mut body, D, 20, bank(2), shallow_water);
        assert_eq!(body.feet.y, GROUND, "without space the player stays in it");
    }
}

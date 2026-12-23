//! What a hostile creature sees (`specification/MOBS.md`, Sight): a player in
//! front of it, within a fixed angle and its greatest view distance, with no
//! block between them. No setting of the player changes it.

use bevy::math::ops;
use bevy::prelude::*;

use super::body::{CreatureBody, CreatureBox};
use crate::player::ground::Collision;
use crate::player::movement::Body;
use crate::player::pointing::{Sight, entry_distance, first_block};

/// The angle it sees from side to side and from bottom to top, in degrees
/// (`game-mechanics/CREATURES.md`, Creatures: sight).
const SIDE_TO_SIDE: f32 = 102.0;
const BOTTOM_TO_TOP: f32 = 70.0;

/// Where a creature looks from: the top of its body. No spec says where its
/// eyes are; that is where it takes its breath too ([`super::health`]).
fn eyes_of(body: &CreatureBody) -> Vec3 {
    body.feet + Vec3::Y * body.form.height
}

/// The parts of `player` a creature looks for: their eyes, their middle and
/// their feet.
fn parts_of(player: &Body) -> impl Iterator<Item = Vec3> {
    let feet = player.feet;
    [player.eye_height(), player.height() / 2.0, 0.0]
        .into_iter()
        .map(move |height| feet + Vec3::Y * height)
}

/// Whether the creature of `body` sees `player` within `farthest` blocks:
/// their eyes, their middle or their feet. It looks level, the way it faces.
pub fn sees(
    body: &CreatureBody,
    farthest: f32,
    player: &Body,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    let eyes = eyes_of(body);
    let (sin, cos) = ops::sin_cos(body.yaw);
    let widest = ops::tan((SIDE_TO_SIDE / 2.0).to_radians());
    let highest = ops::tan((BOTTOM_TO_TOP / 2.0).to_radians());
    parts_of(player).any(|place| {
        let to = place - eyes;
        let ahead = -to.x * sin - to.z * cos;
        let aside = to.x * cos - to.z * sin;
        to.length_squared() <= farthest * farthest
            && ahead > 0.0
            && aside.abs() <= ahead * widest
            && to.y.abs() <= ahead * highest
            && is_clear(eyes, place, &collision)
    })
}

/// Whether blocks stand between the creature of `body` and every part of
/// `player`, whichever way it faces.
pub fn is_behind_a_block(
    body: &CreatureBody,
    player: &Body,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    are_hidden(body, parts_of(player), collision)
}

/// Whether blocks stand between the creature of `body` and the top, the middle
/// and the feet of the creature of `other`, whichever way it faces.
pub fn is_creature_behind_a_block(
    body: &CreatureBody,
    other: &CreatureBody,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    let height = other.form.height;
    let parts = [height, height / 2.0, 0.0].map(|height| other.feet + Vec3::Y * height);
    are_hidden(body, parts.into_iter(), collision)
}

/// Whether blocks stand between the creature of `body` and each of `places`.
fn are_hidden(
    body: &CreatureBody,
    mut places: impl Iterator<Item = Vec3>,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    !places.any(|place| is_clear(eyes_of(body), place, &collision))
}

/// Whether nothing that stops a body stands between `from` and `to`: glass and
/// glass panes do, water and plants do not.
fn is_clear(from: Vec3, to: Vec3, collision: impl Fn(IVec3) -> Collision) -> bool {
    let distance = from.distance(to);
    let direction = (to - from).normalize_or_zero();
    let stops = |pos: IVec3| {
        // One square lower too: a fence reaches higher than its square.
        [pos, pos - IVec3::Y].into_iter().any(|pos| {
            collision(pos).boxes().any(|(low, high)| {
                let area = CreatureBox {
                    min: pos.as_vec3() + low,
                    max: pos.as_vec3() + high,
                };
                // Touching the block the feet stand on is not behind it.
                entry_distance(from, direction, area).is_some_and(|at| at < distance - 0.01)
            })
        })
    };
    let sight = |pos| {
        if stops(pos) {
            Sight::Block
        } else {
            Sight::Empty
        }
    };
    first_block(from, direction, distance, sight).is_none()
}

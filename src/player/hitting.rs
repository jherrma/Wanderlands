//! Hitting: a left click on the creature the player points at hurts it
//! (`specification/PLAYER.md`, Hitting creatures). Only a creature within the
//! reach for hitting can be pointed at (`pointing`), so a click reaches no
//! creature beyond it.

use bevy::prelude::*;

use crate::creatures::health::Health;
use crate::player::pointing::{Pointed, PointedAt};

/// How many health points one hit takes. Placeholder: the damage of a hit by
/// the hand, an item, a tool or a sword is still open
/// (`game-mechanics/TOOLS-AND-WEAPONS.md`, Hitting creatures), so every hit
/// takes one point until those numbers are set.
pub const PLACEHOLDER_HIT_DAMAGE: u32 = 1;

/// Hurts the pointed creature when the left mouse button is pressed.
pub(super) fn hit_pointed(
    mouse: Res<ButtonInput<MouseButton>>,
    pointed: Res<PointedAt>,
    mut creatures: Query<&mut Health>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    if let Pointed::Creature(creature) = pointed.0
        && let Ok(mut health) = creatures.get_mut(creature)
    {
        health.hurt(PLACEHOLDER_HIT_DAMAGE);
    }
}

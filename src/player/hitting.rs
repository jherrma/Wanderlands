//! Hitting: a left click or the right trigger on the creature the player points at hurts it by the
//! item in hand (`specification/PLAYER.md`, Hitting creatures;
//! `specification/TOOLS-AND-WEAPONS.md`, Hit damage). Only a creature within
//! the reach for hitting can be pointed at (`pointing`), so a click reaches no
//! creature beyond it.

use bevy::prelude::*;

use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::hit_damage;
use crate::controls::{Action, Controls};
use crate::inventory::Inventory;
use crate::player::hunger::{HIT_UNITS, PlayerHunger};
use crate::player::pointing::{Pointed, PointedAt};

/// Hurts the pointed creature when the left mouse button or the right
/// trigger is pressed, by the
/// damage of the item in hand, or of the bare hand.
pub(super) fn hit_pointed(
    controls: Controls,
    pointed: Res<PointedAt>,
    inventory: Option<Res<Inventory>>,
    mut creatures: Query<&mut Health>,
    mut players: Query<&mut PlayerHunger>,
) {
    if !controls.just_pressed(Action::Break) {
        return;
    }
    if let Pointed::Creature(creature) = pointed.0
        && let Ok(mut health) = creatures.get_mut(creature)
    {
        let held = inventory
            .as_deref()
            .and_then(|inventory| inventory.item_in_hand());
        health.take(
            Target::Creature,
            Damage {
                source: Source::Hit,
                amount: hit_damage(held.map(|stack| stack.id.as_str())),
            },
        );
        // A hit is work for the player (`game-mechanics/FOOD.md`, Food:
        // exhaustion and falling hunger).
        for mut hunger in &mut players {
            hunger.work += HIT_UNITS;
        }
    }
}

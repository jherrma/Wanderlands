//! Hitting: a left click or the right trigger on the creature the player points at hurts it by the
//! item in hand (`specification/PLAYER.md`, Hitting creatures;
//! `specification/TOOLS-AND-WEAPONS.md`, Hit damage). Only a creature within
//! the reach for hitting can be pointed at (`pointing`), so a click reaches no
//! creature beyond it. Holding the button hits again and again
//! (`specification/CONTROLS.md`, Controller).

use bevy::prelude::*;

use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::hit_damage;
use crate::controls::{Action, Controls};
use crate::inventory::Inventory;
use crate::player::hold::Hold;
use crate::player::hunger::{HIT_UNITS, PlayerHunger};
use crate::player::pointing::{Pointed, PointedAt};

/// The ticks between two hits while the button is held
/// (`game-mechanics/CONTROLLER.md`).
const REPEAT_TICKS: u32 = 10;

/// The hit of this frame, and how long the button has been held since the last.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Hitting(Hold);

/// Decides whether the player hits in this frame.
pub(super) fn note_hit(controls: Controls, mut hitting: ResMut<Hitting>) {
    let next = hitting.0.next(&controls, Action::Break, REPEAT_TICKS);
    hitting.set_if_neq(Hitting(next));
}

/// Counts the ticks the button is held.
pub(super) fn count_hit_ticks(mut hitting: ResMut<Hitting>) {
    hitting.0.count_tick();
}

/// Outside play and on a screen nothing is hit, and the hold ends.
pub(super) fn end_hit(mut hitting: ResMut<Hitting>) {
    hitting.set_if_neq(Hitting::default());
}

/// Hurts the pointed creature when the player hits in this frame
/// ([`Hitting`]), by the damage of the item in hand, or of the bare hand.
pub(super) fn hit_pointed(
    hitting: Res<Hitting>,
    pointed: Res<PointedAt>,
    inventory: Option<Res<Inventory>>,
    mut creatures: Query<&mut Health>,
    mut players: Query<&mut PlayerHunger>,
) {
    if !hitting.0.now() {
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

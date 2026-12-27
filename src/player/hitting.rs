//! Hitting: a left click or the right trigger on the creature the player points at hurts it by the
//! item in hand (`specification/PLAYER.md`, Hitting creatures;
//! `specification/TOOLS-AND-WEAPONS.md`, Hit damage). Only a creature within
//! the reach for hitting can be pointed at (`pointing`), so a click reaches no
//! creature beyond it. The hit pushes the creature back
//! ([`crate::combat::push_back`]). Holding the button hits again and again
//! (`specification/CONTROLS.md`, Controller).

use bevy::prelude::*;

use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::hit_damage;
use crate::combat::push_back::pushed_back;
use crate::controls::Action;
use crate::creatures::body::CreatureBody;
use crate::creatures::hunting::HurtByPlayer;
use crate::inventory::Inventory;
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::player::ground::Ground;
use crate::player::hold::Hold;
use crate::player::hunger::PlayerHunger;
use crate::player::input::PlayerInput;
use crate::player::movement::Body;
use crate::player::pointing::{Pointed, PointedAt};
use crate::player::wear::ToolWear;
use crate::scripting::hunger::{Deed, HungerScript};
use crate::scripting::stopped::answer;

/// The ticks between two hits while the button is held
/// (`game-mechanics/CONTROLLER.md`).
const REPEAT_TICKS: u32 = 10;

/// The hit of a player in this frame, and how long the button has been held since the last.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Hitting(Hold);

/// Decides whether each player hits in this frame.
pub(super) fn note_hit(mut players: Query<(&PlayerInput, &mut Hitting)>) {
    for (input, mut hitting) in &mut players {
        let next = hitting.0.next(input, Action::Break, REPEAT_TICKS);
        hitting.set_if_neq(Hitting(next));
    }
}

/// Counts the ticks the button is held.
pub(super) fn count_hit_ticks(mut players: Query<&mut Hitting>) {
    for mut hitting in &mut players {
        hitting.0.count_tick();
    }
}

/// Outside play and on a screen nothing is hit, and the hold ends.
pub(super) fn end_hit(mut players: Query<&mut Hitting>) {
    for mut hitting in &mut players {
        hitting.set_if_neq(Hitting::default());
    }
}

/// Hurts the creature a player points at when they hit in this frame
/// ([`Hitting`]), by the damage of the item in hand, or of the bare hand, and
/// pushes it back; the creature gets to know of it. The hit wears the tool or sword in hand by one use. A hit
/// that the short protection of the creature ignores does none of this
/// (`specification/TOOLS-AND-WEAPONS.md`, Short protection).
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn hit_pointed<G: Ground>(
    shown: Res<G>,
    mode: Option<Res<GameMode>>,
    mut creatures: Query<(&mut Health, &mut CreatureBody)>,
    mut players: Query<HittingPlayer>,
    mut hurts: MessageWriter<HurtByPlayer>,
    mut wear: ToolWear,
    mut script: NonSendMut<HungerScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let mode = mode.map_or_else(GameMode::default, |mode| *mode);
    for (id, hitting, pointed, player, mut inventory, hunger) in &mut players {
        if !hitting.0.now() {
            continue;
        }
        let Pointed::Creature(creature) = pointed.0 else {
            continue;
        };
        let Ok((mut health, mut target)) = creatures.get_mut(creature) else {
            continue;
        };
        let held = inventory.item_in_hand();
        let does = health.hit(
            Target::Creature,
            Damage {
                source: Source::Hit,
                amount: hit_damage(held.map(|stack| stack.id.as_str())),
            },
        );
        if does.hurts {
            hurts.write(HurtByPlayer {
                creature,
                from: player.feet,
            });
        }
        if does.pushes {
            target.feet = pushed_back(
                target.feet,
                (target.form.width, target.form.height),
                player.feet,
                player.yaw,
                |pos| shown.collision(pos),
            );
        }
        if does.hurts {
            wear.wear(id, &mut inventory, mode, 1);
        }
        // A hit is work for the player (`game-mechanics/FOOD.md`, Food:
        // exhaustion and falling hunger).
        let units = answer(script.work(Deed::Hit), &mut messages).unwrap_or_default();
        if let Some(mut hunger) = hunger {
            hunger.tire(units);
        }
    }
}

/// What a hit reads and changes of the player who hits.
type HittingPlayer = (
    Entity,
    &'static Hitting,
    &'static PointedAt,
    &'static Body,
    &'static mut Inventory,
    Option<&'static mut PlayerHunger>,
);

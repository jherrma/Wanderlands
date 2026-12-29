//! Hitting: a left click or the right trigger on the creature the player points at hurts it by the
//! item in hand (`specification/PLAYER.md`, Hitting creatures;
//! `specification/TOOLS-AND-WEAPONS.md`, Hit damage). Only a creature within
//! the reach for hitting can be pointed at (`pointing`), so a click reaches no
//! creature beyond it. The hit pushes the creature back
//! ([`crate::combat::push_back`]). Holding the button hits again and again
//! (`specification/CONTROLS.md`, Controller).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::hit_damage;
use crate::combat::push_back::pushed_back;
use crate::controls::Action;
use crate::creatures::body::CreatureBody;
use crate::creatures::health::Dying;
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
use crate::player::screens::OpenScreen;
use crate::player::wear::ToolWear;
use crate::scripting::hunger::{Deed, HungerScript};
use crate::scripting::stopped::answer;

/// The ticks between two hits while the button is held
/// (`game-mechanics/CONTROLLER.md`).
const REPEAT_TICKS: u32 = 10;

/// The hit of a player in this frame, and how long the button has been held since the last.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Hitting(Hold);

impl Hitting {
    pub(crate) fn now(&self) -> bool {
        self.0.now()
    }
}

/// Decides whether each player hits in this frame. While a player has a screen
/// or the in-game menu open they do not, and the hold ends.
pub(crate) fn note_hit(mut players: Query<(&PlayerInput, &OpenScreen, &mut Hitting)>) {
    for (input, open, mut hitting) in &mut players {
        if !open.acts() {
            hitting.set_if_neq(Hitting::default());
            continue;
        }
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

/// What a hit reads and changes in the world `G`.
#[derive(SystemParam)]
pub(crate) struct Hits<'w, 's, G: Ground> {
    shown: Res<'w, G>,
    creatures: Query<'w, 's, (&'static mut Health, &'static mut CreatureBody), Without<Dying>>,
    players: Query<'w, 's, HittingPlayer>,
    hurts: MessageWriter<'w, HurtByPlayer>,
    wear: ToolWear<'w>,
    script: NonSendMut<'w, HungerScript>,
    messages: Option<ResMut<'w, MessageLog>>,
}

/// What a hit reads and changes of the player who hits.
type HittingPlayer = (
    &'static GameMode,
    &'static Body,
    &'static mut Inventory,
    Option<&'static mut PlayerHunger>,
);

impl<G: Ground> Hits<'_, '_, G> {
    /// `player` hits `creature`. That hurts it by the damage of the item in hand, or of
    /// the bare hand, and pushes it back; the creature gets to know of it. The hit wears
    /// the tool or sword in hand by one use. A hit that the short protection of the
    /// creature ignores does none of this
    /// (`specification/TOOLS-AND-WEAPONS.md`, Short protection).
    fn hit(&mut self, player: Entity, creature: Entity) {
        let Ok((mode, body, mut inventory, hunger)) = self.players.get_mut(player) else {
            return;
        };
        let Ok((mut health, mut target)) = self.creatures.get_mut(creature) else {
            return;
        };
        let held = inventory.item_in_hand();
        let does = health.hit(
            Target::Creature,
            Damage {
                source: Source::Hit,
                amount: hit_damage(held.map(|stack| stack.id.as_str())),
            },
        );
        if does.pushes {
            target.feet = pushed_back(
                target.feet,
                (target.form.width, target.form.height),
                body.feet,
                body.yaw,
                |pos| self.shown.collision(pos),
            );
        }
        if does.hurts {
            self.hurts.write(HurtByPlayer {
                creature,
                by: player,
                from: body.feet,
            });
            self.wear.wear(player, &mut inventory, *mode, 1);
        }
        // A hit is work for the player (`game-mechanics/FOOD.md`, Food:
        // exhaustion and falling hunger).
        let units = answer(self.script.work(Deed::Hit), &mut self.messages).unwrap_or_default();
        if let Some(mut hunger) = hunger {
            hunger.tire(units);
        }
    }
}

/// Each player who hits in this frame ([`Hitting`]) hits the creature they point at.
pub(super) fn hit_pointed<G: Ground>(
    mut hits: Hits<G>,
    players: Query<(Entity, &Hitting, &PointedAt)>,
) {
    for (player, hitting, pointed) in &players {
        if let Pointed::Creature(creature) = pointed.0
            && hitting.now()
        {
            hits.hit(player, creature);
        }
    }
}

/// One player hits a creature that they reach.
pub(crate) fn hit_by<G: Ground>(In((player, creature)): In<(Entity, Entity)>, mut hits: Hits<G>) {
    hits.hit(player, creature);
}

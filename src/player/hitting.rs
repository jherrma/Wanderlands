//! Hitting: a left click or the right trigger on the creature or other player whom the
//! player points at hurts them by the item in hand (`specification/PLAYER.md`, Hitting creatures;
//! `specification/TOOLS-AND-WEAPONS.md`, Hit damage and Fighting). Only who is within
//! the reach for hitting can be pointed at (`pointing`), so a click reaches
//! nobody beyond it. The hit pushes them back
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
use crate::player::movement::{Body, WIDTH, in_lava, in_water, jump_speed, stands_on_something};
use crate::player::pointing::{Pointed, PointedAt};
use crate::player::screens::OpenScreen;
use crate::player::wear::ToolWear;
use crate::scripting::content::active;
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
    creatures: Query<'w, 's, HitCreature, (Without<Dying>, Without<Body>)>,
    players: Query<'w, 's, HittingPlayer>,
    hurts: MessageWriter<'w, HurtByPlayer>,
    wear: ToolWear<'w>,
    script: NonSendMut<'w, HungerScript>,
    messages: Option<ResMut<'w, MessageLog>>,
}

type HitCreature = (&'static mut Health, &'static mut CreatureBody);

/// What a hit reads and changes of the player who hits, and of one who is hit.
type HittingPlayer = (
    &'static GameMode,
    &'static mut Body,
    &'static mut Inventory,
    Option<&'static mut Health>,
    Option<&'static mut PlayerHunger>,
);

impl<G: Ground> Hits<'_, '_, G> {
    /// `player` hits `target`, a creature or another player. That hurts it by the damage
    /// of the item in hand, or of the bare hand, and pushes it back; a creature gets to
    /// know of it, and a player hops. The hit wears the tool or sword in hand by one use.
    /// A hit that the damage rule ignores does none of this
    /// (`specification/TOOLS-AND-WEAPONS.md`, Fighting and Short protection).
    fn hit(&mut self, player: Entity, target: Entity) {
        let Ok((&mode, &by, inventory, ..)) = self.players.get(player) else {
            return;
        };
        let held = inventory.item_in_hand();
        let damage = Damage {
            source: match mode {
                GameMode::Survival => Source::PlayerHit,
                GameMode::Creative => Source::CreativePlayerHit,
            },
            amount: hit_damage(held.map(|stack| stack.id.as_str())),
        };
        let collision = |pos: IVec3| self.shown.collision(pos);
        let hurts = if let Ok((mut health, mut body)) = self.creatures.get_mut(target) {
            let does = health.hit(Target::Creature, damage);
            if does.pushes {
                let size = (body.form.width, body.form.height);
                body.feet = pushed_back(body.feet, size, by.feet, by.yaw, collision);
            }
            if does.hurts {
                self.hurts.write(HurtByPlayer {
                    creature: target,
                    by: player,
                    from: by.feet,
                });
            }
            does.hurts
        } else if let Ok((&mode, mut body, _, Some(mut health), _)) = self.players.get_mut(target) {
            let does = health.hit(Target::Player(mode), damage);
            let (feet, height) = (body.feet, body.height());
            // Who swims does not stand on the ground.
            let swims = in_water(&body, |pos| self.shown.water_level(pos))
                || in_lava(&body, |pos| self.shown.lava_level(pos));
            if does.hops && !swims && stands_on_something(feet, height, collision) {
                body.vertical_speed = jump_speed(active().hits().hop);
            }
            if does.pushes {
                body.feet = pushed_back(feet, (WIDTH, height), by.feet, by.yaw, collision);
            }
            does.hurts
        } else {
            return;
        };
        let Ok((_, _, mut inventory, _, hunger)) = self.players.get_mut(player) else {
            return;
        };
        if hurts {
            self.wear.wear(player, &mut inventory, mode, 1);
        }
        // A hit is work for the player (`game-mechanics/FOOD.md`, Food:
        // exhaustion and falling hunger).
        let units = answer(self.script.work(Deed::Hit), &mut self.messages).unwrap_or_default();
        if let Some(mut hunger) = hunger {
            hunger.tire(units);
        }
    }
}

/// Each player who hits in this frame ([`Hitting`]) hits the creature or player they point at.
pub(super) fn hit_pointed<G: Ground>(
    mut hits: Hits<G>,
    players: Query<(Entity, &Hitting, &PointedAt)>,
) {
    for (player, hitting, pointed) in &players {
        if let Pointed::Creature(target) = pointed.0
            && hitting.now()
        {
            hits.hit(player, target);
        }
    }
}

/// One player hits a creature or another player whom they reach.
pub(crate) fn hit_by<G: Ground>(In((player, target)): In<(Entity, Entity)>, mut hits: Hits<G>) {
    hits.hit(player, target);
}

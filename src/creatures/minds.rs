//! What creatures want is decided by scripts ([`crate::scripting::creature_behaviours`]). Once in a tick
//! this module tells them how every creature is, asks them, and carries out what each creature
//! wants, in the order of their numbers.
//!
//! Fleeing and wandering are there (`fleeing.lua` and `wandering.lua` in `data/scripts/core/`).
//! Hunting and fighting are still decided by [`super::hunting`], [`super::wolves`] and
//! [`super::fighting_back`], and come before every script.

use std::collections::HashMap;

use bevy::prelude::*;

use super::body::CreatureBody;
use super::draws::CreatureDraws;
use super::fleeing::HurtBy;
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::{Hunt, HurtByPlayer};
use super::kinds::{Form, kind};
use super::steps::Squares;
use super::wandering::Home;
use super::ways::{Goal, Way};
use super::wolves::{Fight, Tamed};
use super::{Creature, Number};
use crate::messages::MessageLog;
use crate::scripting::creature_behaviours::{Asked, Asking, Behaviours};
use crate::scripting::stopped::stopped_message;

/// Marks a creature that stands with nothing on its mind: it may feed and look about
/// ([`super::idle`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AtEase;

/// What the scripts are told of a creature.
type Mind = (
    Entity,
    &'static Number,
    &'static Creature,
    &'static CreatureBody,
    &'static Home,
    Option<&'static Way>,
    (Has<Hunt>, Has<Fight>, Has<Tamed>),
    (Has<Goal>, Has<AtEase>),
);

/// A creature that is asked, besides what the scripts are told.
struct Its {
    entity: Entity,
    form: Form,
    has_goal: bool,
    at_ease: bool,
}

/// Asks the scripts what every creature wants in this tick, and gives it its [`Goal`].
pub(super) fn decide<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    draws: Option<Res<CreatureDraws>>,
    mut behaviours: ResMut<Behaviours>,
    mut messages: Option<ResMut<MessageLog>>,
    (mut by_players, mut by_others): (MessageReader<HurtByPlayer>, MessageReader<HurtBy>),
    (creatures, all): (Query<Mind, Living>, Query<&Number, With<Creature>>),
) {
    let by_players = by_players.read().map(|hit| (hit.creature, hit.from));
    let by_others = by_others.read().map(|hit| (hit.creature, hit.from));
    // Of several attacks on one creature the last one counts.
    let hurts: HashMap<Entity, Vec3> = by_players.chain(by_others).collect();
    let Some(draws) = draws else { return };
    behaviours.keep_only(all.iter().len(), all.iter().copied());
    let mut minds: Vec<(Asked, Its)> = creatures
        .iter()
        .filter_map(|(entity, &number, creature, body, home, way, busy, now)| {
            let (hunts, fights, tamed) = busy;
            let (has_goal, at_ease) = now;
            let asked = Asked {
                number,
                kind: kind(creature.kind)?,
                place: body.feet,
                moved: (body.feet - body.before).xz(),
                home: home.0,
                way: way.map(Way::progress),
                tamed,
                yaw: body.yaw,
                hurt_from: hurts.get(&entity).copied(),
                busy: hunts || fights,
            };
            let its = Its {
                entity,
                form: body.form,
                has_goal,
                at_ease,
            };
            Some((asked, its))
        })
        .collect();
    minds.sort_unstable_by_key(|(asked, _)| asked.number);
    let (asked, its): (Vec<Asked>, Vec<Its>) = minds.into_iter().unzip();
    for (asked, its) in asked.iter().zip(&its) {
        if asked.busy && its.at_ease {
            commands.entity(its.entity).remove::<AtEase>();
        }
    }
    let world = &*world;
    let answers = behaviours.ask(Asking {
        creatures: &asked,
        draws: &draws,
        place_to_stand: &|who, near| {
            Squares::of(world).standing_near(its[who].form, asked[who].kind.swims, near)
        },
    });
    for wish in answers.wishes {
        let its = &its[wish.who];
        let mut entity = commands.entity(its.entity);
        match wish.goal {
            // One that nothing keeps busy goes nowhere.
            None if !wish.busy && its.has_goal => {
                entity.remove::<Goal>();
            }
            None => {}
            Some(None) => {
                entity.remove::<Goal>();
            }
            Some(Some(goal)) => {
                entity.insert((goal, Way::default()));
            }
        }
        if wish.at_ease && !its.at_ease {
            entity.insert(AtEase);
        } else if !wish.at_ease && its.at_ease {
            entity.remove::<AtEase>();
        }
    }
    for error in answers.stopped {
        error!("{error}");
        if let Some(messages) = &mut messages {
            messages.post(stopped_message(&error));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::creatures::kinds::COW;
    use crate::creatures::wandering::tests::{START, app_with, watch};

    #[test]
    fn creatures_stand_once_their_behaviour_failed_and_the_player_reads_it_once() {
        let (mut app, cow) = app_with(&COW, 1);
        app.insert_resource(Behaviours::test(
            "behaviour('test', { before_move = function(me)
                 me.memory.ticks = (me.memory.ticks or 0) + 1
                 if me.memory.ticks == 1 then me:go(9.5, 65, 0.5, 1) end
                 if me.memory.ticks == 40 then error('oh no') end
                 return true
             end })",
        ));
        app.init_resource::<MessageLog>();
        let walked = watch(&mut app, cow, 38);
        assert!(walked[38].x > START.x + 1.0, "it walks: {}", walked[38]);
        watch(&mut app, cow, 3);
        assert!(app.world().get::<Goal>(cow).is_none());
        let stands = watch(&mut app, cow, 60);
        assert!(stands.iter().all(|place| *place == stands[0]), "it stands");
        let log = app.world().resource::<MessageLog>();
        let told = log
            .messages()
            .filter(|it| it.text.contains("oh no"))
            .count();
        assert_eq!(told, 1);
    }

    #[test]
    fn what_creatures_remember_ends_with_the_stay_in_the_world() {
        let (mut app, cow) = app_with(&COW, 1);
        watch(&mut app, cow, 3);
        assert_eq!(app.world().resource::<Behaviours>().known(), 1);
        let left = app.world_mut().run_system_once(super::super::forget_draws);
        assert!(left.is_ok());
        assert_eq!(app.world().resource::<Behaviours>().known(), 0);
    }
}

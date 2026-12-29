//! What creatures want is decided by scripts ([`crate::scripting::creature_behaviours`]). Once in a
//! tick this module tells them how every creature is, asks them, and carries out what each creature
//! wants, in the order of their numbers.
//!
//! The scripts are `fighting_back.lua`, `hunting.lua`, `wolves.lua`, `fleeing.lua` and
//! `wandering.lua` in `data/scripts/core/`. They decide whom a creature goes after, and find
//! out here what that takes: who is there, whom it sees, where the ground is and whether an
//! arrow would get there. What a creature does once it is near enough is in [`super::strikes`],
//! [`super::shooting`], [`super::cackling`] and [`super::leaping`].
//!
//! Those that hunt are asked first ([`hunters_decide`]), then they shoot and laugh, and then all
//! others are asked ([`others_decide`]): a tamed wolf joins in the moment its player is attacked.

use std::collections::HashMap;
use std::sync::OnceLock;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::apart::Room;
use super::body::CreatureBody;
use super::cackling::Laughing;
use super::draws::CreatureDraws;
use super::fleeing::HurtBy;
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::{Hunt, HurtByPlayer, near_enough, towards};
use super::kinds::{CreatureKind, kind};
use super::shooting::{Mark, aim};
use super::sight::sees;
use super::steps::Squares;
use super::strikes::reaches;
use super::wandering::Home;
use super::ways::{Goal, Way};
use super::wolves::{AttacksPlayer, Fight, Foe, Tamed};
use super::{Creature, Number};
use crate::combat::damage::Health;
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::player::movement::{Body, WIDTH};
use crate::scripting::creature_behaviours::{
    After, Asked, Asking, Behaviours, Chase, News, OtherNow, PlayerNow, Round, Surroundings, Whom,
};
use crate::scripting::stopped::stopped_message;

/// Marks a creature that stands with nothing on its mind: it may feed and look about
/// ([`super::idle`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtEase;

/// What the scripts are told of a creature.
type Mind = (
    Entity,
    &'static Number,
    &'static Creature,
    &'static CreatureBody,
    &'static Home,
    Option<&'static Way>,
    (Option<&'static Tamed>, Has<Laughing>),
    (Has<Goal>, Has<AtEase>, Has<Hunt>, Has<Fight>),
);

/// What the scripts are told of a player.
type Player = (
    Entity,
    &'static GameMode,
    &'static Body,
    Option<&'static Health>,
);

/// The creatures that one may be after, or that a script asks for.
type Others<'w, 's> = Query<'w, 's, (&'static CreatureBody, Has<Tamed>), (With<Creature>, Living)>;

/// A creature that is asked, besides what the scripts are told.
struct Its<'a> {
    entity: Entity,
    body: &'a CreatureBody,
    kind: &'static CreatureKind,
    has_goal: bool,
    at_ease: bool,
    hunts: bool,
    fights: bool,
}

/// What deciding reads and changes.
#[derive(SystemParam)]
pub(super) struct Deciding<'w, 's, W: CreatureWorld> {
    commands: Commands<'w, 's>,
    world: Res<'w, W>,
    draws: Option<Res<'w, CreatureDraws>>,
    behaviours: ResMut<'w, Behaviours>,
    messages: Option<ResMut<'w, MessageLog>>,
    hits: MessageReader<'w, 's, HurtByPlayer>,
    hurts: MessageReader<'w, 's, HurtBy>,
    attacks: MessageReader<'w, 's, AttacksPlayer>,
    creatures: Query<'w, 's, Mind, Living>,
    others: Others<'w, 's>,
    numbers: Query<'w, 's, (Entity, &'static Number), With<Creature>>,
    players: Query<'w, 's, Player>,
}

/// Asks the scripts what every creature of a kind that hunts wants in this tick.
pub(super) fn hunters_decide<W: CreatureWorld>(deciding: Deciding<W>) {
    decide(deciding, Round::Hunters);
}

/// Asks the scripts what every other creature wants in this tick.
pub(super) fn others_decide<W: CreatureWorld>(deciding: Deciding<W>) {
    decide(deciding, Round::Others);
}

/// Asks the scripts what every creature of `round` wants in this tick, and gives it its [`Goal`],
/// [`Hunt`] or [`Fight`].
fn decide<W: CreatureWorld>(mut deciding: Deciding<W>, round: Round) {
    let numbers = &deciding.numbers;
    let number_of = |entity: Entity| numbers.get(entity).ok().map(|(_, number)| *number);
    // Of several attacks on one creature the last one counts, and one of another creature after
    // one of a player.
    let mut news: HashMap<Entity, News> = HashMap::new();
    let mut foes: Vec<Number> = Vec::new();
    for hit in deciding.hits.read() {
        let its = news.entry(hit.creature).or_default();
        its.hurt_from = Some(hit.from);
        its.hit_from = Some(hit.from);
        its.hit_by = Some(hit.by);
        foes.extend(number_of(hit.creature));
    }
    for hurt in deciding.hurts.read() {
        let its = news.entry(hurt.creature).or_default();
        its.hurt_from = Some(hurt.from);
        its.attacker = hurt.by.and_then(number_of);
    }
    foes.extend((deciding.attacks.read()).filter_map(|attack| number_of(attack.creature)));
    deciding.behaviours.keep_only(
        numbers.iter().len(),
        numbers.iter().map(|(_, number)| *number),
    );
    let mut minds: Vec<(Asked, Its)> = deciding
        .creatures
        .iter()
        .filter_map(|(entity, &number, creature, body, home, way, is, now)| {
            let kind = kind(creature.kind)?;
            if kind.hunts.is_some() != (round == Round::Hunters) {
                return None;
            }
            let (tamed, laughing) = is;
            let (has_goal, at_ease, hunts, fights) = now;
            let asked = Asked {
                number,
                kind,
                place: body.feet,
                moved: (body.feet - body.before).xz(),
                home: home.0,
                way: way.map(Way::progress),
                tamed: tamed.is_some(),
                sits: tamed.is_some_and(|tamed| tamed.sits),
                laughing,
                yaw: body.yaw,
                news: news.get(&entity).copied().unwrap_or_default(),
            };
            let its = Its {
                entity,
                body,
                kind,
                has_goal,
                at_ease,
                hunts,
                fights,
            };
            Some((asked, its))
        })
        .collect();
    minds.sort_unstable_by_key(|(asked, _)| asked.number);
    let (asked, its): (Vec<Asked>, Vec<Its>) = minds.into_iter().unzip();
    let around = Around {
        world: &*deciding.world,
        its: &its,
        players_now: (deciding.players.iter())
            .map(|(id, mode, body, health)| PlayerNow {
                id,
                feet: body.feet,
                dead: health.is_some_and(Health::is_gone),
                creative: mode.is_creative(),
            })
            .collect(),
        players: (deciding.players.iter())
            .map(|(id, _, body, _)| (id, body))
            .collect(),
        others: &deciding.others,
        numbers,
        entities: OnceLock::new(),
    };
    let answers = deciding.behaviours.ask(Asking {
        round,
        creatures: &asked,
        foes: &foes,
        draws: deciding.draws.as_deref(),
        around: &around,
    });
    for wish in answers.wishes {
        let its = &its[wish.who];
        let mut entity = deciding.commands.entity(its.entity);
        match wish.goal {
            // One that nothing keeps busy goes nowhere.
            None if !wish.busy && its.has_goal => {
                entity.remove::<Goal>();
            }
            None => {}
            Some(None) => {
                entity.remove::<Goal>();
            }
            // One in the middle of a wall would fall if it dropped the way it is on: there it
            // goes on, and searches anew at the top.
            Some(Some(goal)) if wish.anew && !its.body.climbing => {
                entity.insert((goal, Way::default()));
            }
            Some(Some(goal)) => {
                entity.insert(goal);
            }
        }
        match wish.after {
            After::AsBefore | After::Nobody => {}
            After::Hunts(hunt) => {
                entity.insert(hunt);
            }
            After::Fights(fight) => {
                entity.insert(fight);
            }
        }
        if its.hunts && matches!(wish.after, After::Nobody | After::Fights(_)) {
            entity.remove::<Hunt>();
        }
        if its.fights && matches!(wish.after, After::Nobody | After::Hunts(_)) {
            entity.remove::<Fight>();
        }
        if wish.at_ease && !its.at_ease {
            entity.insert(AtEase);
        } else if !wish.at_ease && its.at_ease {
            entity.remove::<AtEase>();
        }
    }
    for error in answers.stopped {
        error!("{error}");
        if let Some(messages) = &mut deciding.messages {
            messages.post_for_everyone(stopped_message(&error));
        }
    }
}

/// What is around the creatures that are asked.
struct Around<'a, 'w, 's, W> {
    world: &'a W,
    its: &'a [Its<'a>],
    players: Vec<(Entity, &'a Body)>,
    /// The same as the scripts see them.
    players_now: Vec<PlayerNow>,
    others: &'a Others<'w, 's>,
    numbers: &'a Query<'w, 's, (Entity, &'static Number), With<Creature>>,
    /// Which creature has which number, once a script asks for one.
    entities: OnceLock<HashMap<Number, Entity>>,
}

impl<W: CreatureWorld> Around<'_, '_, '_, W> {
    fn body_of(&self, number: Number) -> Option<(Entity, &CreatureBody, bool)> {
        let all = self.entities.get_or_init(|| {
            let numbers = self.numbers.iter();
            numbers.map(|(entity, &number)| (number, entity)).collect()
        });
        let &entity = all.get(&number)?;
        let (body, tamed) = self.others.get(entity).ok()?;
        Some((entity, body, tamed))
    }
}

impl<W: CreatureWorld> Surroundings for Around<'_, '_, '_, W> {
    fn place_to_stand(&self, who: usize, near: Vec3) -> Option<Vec3> {
        let Its { body, kind, .. } = &self.its[who];
        Squares::of(self.world).standing_near(body.form, kind.swims, near)
    }

    fn ground_below(&self, place: Vec3) -> Vec3 {
        let below = Squares::of(self.world).ground_under(place, WIDTH);
        below.unwrap_or(place)
    }

    fn players(&self) -> &[PlayerNow] {
        &self.players_now
    }

    /// The nearest one: a tamed wolf does not say yet to which player it belongs (issue #76), so
    /// with several players this has to be told apart here.
    fn owner(&self, who: usize) -> Option<usize> {
        let feet = self.its[who].body.feet;
        let apart = |(_, player): &(Entity, &Body)| player.feet.distance(feet);
        let players = self.players.iter().map(apart).enumerate();
        let nearest = players.min_by(|(_, a), (_, b)| a.total_cmp(b));
        nearest.map(|(at, _)| at)
    }

    fn creature(&self, number: Number) -> Option<OtherNow> {
        let (_, body, tamed) = self.body_of(number)?;
        Some(OtherNow {
            feet: body.feet,
            tamed,
        })
    }

    fn sees(&self, who: usize, player: usize, farthest: f32) -> bool {
        let player = self.players.get(player);
        player.is_some_and(|(_, player)| {
            sees(self.its[who].body, farthest, player, |pos| {
                self.world.collision(pos)
            })
        })
    }

    fn reaches(&self, who: usize, other: Number) -> bool {
        self.body_of(other).is_some_and(|(_, other, _)| {
            reaches(self.its[who].body, other, |pos| self.world.collision(pos))
        })
    }

    fn chase(&self, who: usize, foe: Whom, shoots: bool) -> Option<Chase> {
        let Its { body, kind, .. } = self.its[who];
        let (foe, room, mark) = match foe {
            Whom::Player(player) => {
                let (id, player) = *self.players.get(player)?;
                (
                    Foe::Player(id),
                    Room::of_player(player),
                    Mark::Player(player),
                )
            }
            Whom::Creature(number) => {
                let (entity, other, _) = self.body_of(number)?;
                let foe = Foe::Creature(entity);
                (foe, Room::of_creature(other), Mark::Creature(other))
            }
        };
        let shooter = kind.shoots.as_ref().filter(|_| shoots);
        let aim =
            shooter.and_then(|shooter| aim((body, shooter), mark, |pos| self.world.collision(pos)));
        // One in the air is followed on the ground below.
        let place = Squares::of(self.world).ground_under(room.feet, room.width);
        Some(Chase {
            foe,
            face: towards(body.feet, room.feet),
            aim,
            place: place.unwrap_or(room.feet),
            // One that shoots comes no nearer than it needs for that.
            within: if aim.is_some() {
                f32::INFINITY
            } else {
                near_enough(body, &room)
            },
        })
    }

    fn facing(&self, who: usize, place: Vec2) -> Option<f32> {
        let feet = self.its[who].body.feet;
        towards(feet, Vec3::new(place.x, feet.y, place.y))
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::creatures::kinds::{COW, GLOOMER};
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
    fn a_creature_is_after_nobody_once_the_behaviour_that_hunts_failed() {
        // AGENTS.md rules 28 and 35: the game goes on, and it wanders or stands.
        let (mut app, gloomer) = app_with(&GLOOMER, 1);
        app.world_mut().spawn(Body::at(START - Vec3::Z * 9.0, 0.0));
        app.insert_resource(Behaviours::test(
            "behaviour('test', { before_move = function(me)
                 me.memory.ticks = (me.memory.ticks or 0) + 1
                 me:hunt(me:players()[1], 1)
                 if me.memory.ticks == 5 then error('oh no') end
                 return true
             end })",
        ));
        watch(&mut app, gloomer, 4);
        assert!(app.world().get::<Hunt>(gloomer).is_some());
        watch(&mut app, gloomer, 2);
        assert!(app.world().get::<Hunt>(gloomer).is_none());
        assert!(app.world().get::<Goal>(gloomer).is_none());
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

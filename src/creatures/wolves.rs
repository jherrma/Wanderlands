//! Wolves fight (`specification/MOBS.md`, Neutral creatures, Taming,
//! Attacking; `game-mechanics/CREATURES.md`, Friendly creatures and wolves,
//! Wolves). A wild wolf leaves players alone until one hurts it; then
//! it follows and bites that one until they are far enough away or it calms down. A
//! tamed wolf that does not sit fights every creature that attacks its player
//! or that its player attacks, one after the other, but no other tamed wolf. It
//! gives up on one that is far from its player or that it does not reach for
//! long. Difficulty and game mode play no part.
//!
//! Whom a wolf fights is decided in the script `data/scripts/core/wolves.lua`,
//! which [`super::minds`] asks. Here is what the rest of the game reads of a
//! creature that fights, its [`Fight`], how a wolf is tamed, and the tests of the
//! rules. How a wolf bites once it is near enough is in [`super::strikes`].
//!
//! A tamed wolf does not say to whom it belongs yet (issue #76).
//!
//! Not here yet: giving bones, sitting on command, following the player and the
//! look of a tamed wolf (issue #251) and saving whether a wolf is tamed (issue
//! #76); they build on [`tame`] and [`Tamed`]. Nothing tames a wolf in the game
//! until then.

use bevy::prelude::*;

use super::Creature;
use super::body::{CreatureBody, Steering};
use super::health::{Living, Vitals};
use super::kinds::kind;
use crate::combat::damage::Health;
use crate::scripting::creature_behaviours::Chase;

/// A wolf that has been tamed. It belongs to the player.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tamed {
    /// Whether it sits: then it fights nobody.
    pub sits: bool,
}

/// Tames `wolf`, which then stands. Does nothing to another creature, to a
/// wolf that is tamed already or dead and to one that is fighting the player.
///
/// Its health grows by as much as its maximum does. No spec says what becomes
/// of the health of a hurt wolf; so one that was not hurt has all of it.
pub fn tame(mut wolf: EntityWorldMut) {
    let kind = wolf
        .get::<Creature>()
        .and_then(|creature| kind(creature.kind));
    let Some(defender) = kind.and_then(|kind| kind.defends) else {
        return;
    };
    if wolf.contains::<Tamed>()
        || wolf.contains::<Fight>()
        || wolf.get::<Health>().is_none_or(Health::is_gone)
    {
        return;
    }
    if let Ok((mut vitals, mut health)) = wolf.get_components_mut::<(&mut Vitals, &mut Health)>() {
        vitals.raise_most(defender.tamed_health, &mut health);
    }
    wolf.insert(Tamed::default());
}

/// A creature has begun to attack a player. Whatever attacks the player in a
/// way of its own sends this, so that the player's tamed wolves join in.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttacksPlayer {
    pub creature: Entity,
}

/// A creature that fights: a wolf, or a hostile creature that fights back
/// against another one ([`super::fighting_back`]).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Fight {
    foe: Foe,
    /// The way it turns to at the end of this tick, unless it walks.
    face: Option<f32>,
    /// The direction in which an archer has to shoot to hit its foe, if it has a
    /// clear line of flight.
    aim: Option<Vec3>,
}

/// Whom a creature goes for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foe {
    Player(Entity),
    Creature(Entity),
}

impl Fight {
    /// The fight of one that goes for a foe.
    pub(crate) fn of(chase: Chase) -> Self {
        Self {
            foe: chase.foe,
            face: chase.face,
            aim: chase.aim,
        }
    }

    /// The direction in which an archer has to shoot to hit its foe, if it has a
    /// clear line of flight.
    pub(super) fn aim(&self) -> Option<Vec3> {
        self.aim
    }

    /// Whom it fights now.
    pub(crate) fn foe(&self) -> Foe {
        self.foe
    }
}

/// A creature that fights and stands turns to its foe at the end of the tick, after
/// the bodies moved.
pub(super) fn turn(mut wolves: Query<(&Fight, &Steering, &mut CreatureBody), Living>) {
    for (fight, steering, mut body) in &mut wolves {
        if let Some(yaw) = fight.face
            && *steering == Steering::default()
        {
            body.yaw = yaw;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::fence::FENCE;
    use crate::creatures::Number;
    use crate::creatures::draws::CreatureDraws;
    use crate::creatures::hunting::HurtByPlayer;
    use crate::creatures::kinds::{CACKLER, COW, CreatureKind, GLOOMER, HORSE, WOLF};
    use crate::creatures::strikes::Striking;
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put, tell_of_a_hit};
    use crate::creatures::ways::Goal;
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::player::movement::Body;
    use crate::player::testing::OwnPlayer;
    use crate::scripting::creature_behaviours::Behaviours;
    use crate::worldgen::WorldSeed;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);
    /// Enough health to be bitten many times.
    const MUCH: f32 = 1000.0;

    /// A test app in a meadow on `difficulty` with a wolf at [`START`] and a
    /// player `away` from there, behind it.
    fn app_on(difficulty: Difficulty, away: f32) -> (App, Entity, Entity) {
        let mut app = app_in_the_meadow();
        app.insert_resource(difficulty);
        let player = (Body::at(START + Vec3::Z * away, 0.0), Health::of(MUCH));
        let player = app.world_mut().spawn(player).id();
        let wolf = put(&mut app, &WOLF, START);
        (app, wolf, player)
    }

    /// [`app_on`] easy, with a tamed wolf.
    fn app_tamed(away: f32) -> (App, Entity, Entity) {
        let (mut app, wolf, player) = app_on(Difficulty::Easy, away);
        tame(app.world_mut().entity_mut(wolf));
        (app, wolf, player)
    }

    /// A `kind` with much health at `place` from [`START`].
    fn put_strong(app: &mut App, kind: &CreatureKind, place: Vec3) -> Entity {
        let creature = put(app, kind, START + place);
        app.world_mut()
            .entity_mut(creature)
            .insert((Health::of(MUCH), Vitals::hurt_before(kind, MUCH)));
        creature
    }

    fn player_hits(app: &mut App, creature: Entity) {
        let from = START;
        tell_of_a_hit(app, creature, from);
    }

    // specification/MOBS.md, Neutral creatures: it follows and bites the player who hurt
    // it, until that player is far enough away.
    #[test]
    fn a_wolf_fights_the_player_who_hurt_it_and_no_other() {
        let (mut app, wolf, near) = app_on(Difficulty::Easy, 1.5);
        let far = (Body::at(START + Vec3::X * 8.0, 0.0), Health::of(MUCH));
        let far = app.world_mut().spawn(far).id();
        let hit = HurtByPlayer {
            creature: wolf,
            by: far,
            from: START + Vec3::X * 8.0,
        };
        app.world_mut().write_message(hit);
        assert!(!losses(&mut app, far, 100).is_empty(), "it bites them");
        assert_eq!(points(&app, near), MUCH);

        // The other stands between the two as it bites.
        let before = points(&app, far);
        for _ in 0..60 {
            let world = app.world_mut();
            let its = world.get::<CreatureBody>(wolf).map(|body| body.feet);
            let foe = world.get::<Body>(far).map(|body| body.feet);
            if let (Some(its), Some(foe), Some(mut body)) = (its, foe, world.get_mut::<Body>(near))
            {
                body.feet = its.midpoint(foe);
            }
            app.update();
        }
        assert!(points(&app, far) < before);
        assert_eq!(points(&app, near), MUCH);
        if let Some(mut body) = app.world_mut().get_mut::<Body>(far) {
            body.feet = START + Vec3::X * 80.0;
        }
        wait(&mut app, 60);
        assert_eq!(points(&app, near), MUCH, "it is calm");
    }

    fn move_player(app: &mut App, player: Entity, away: f32) {
        if let Some(mut body) = app.world_mut().get_mut::<Body>(player) {
            body.feet = START + Vec3::Z * away;
        }
    }

    fn points(app: &App, being: Entity) -> f32 {
        let health = app.world().get::<Health>(being);
        health.map_or(0.0, |health| health.points)
    }

    /// The ticks of `ticks` in which `being` lost health, with how much.
    fn losses(app: &mut App, being: Entity, ticks: u32) -> Vec<(u32, f32)> {
        let mut losses = Vec::new();
        for tick in 0..ticks {
            let before = points(app, being);
            app.update();
            let now = points(app, being);
            if now < before {
                losses.push((tick, before - now));
            }
        }
        losses
    }

    #[test]
    fn a_hurt_wild_wolf_follows_and_bites_the_player_alike_on_every_difficulty() {
        // game-mechanics/CREATURES.md, Wolves: 4 points, at most once a second.
        for difficulty in [
            Difficulty::Peaceful,
            Difficulty::Easy,
            Difficulty::Medium,
            Difficulty::Hard,
        ] {
            let (mut app, wolf, player) = app_on(difficulty, 8.0);
            assert_eq!(losses(&mut app, player, 60), [], "it was not hurt");
            player_hits(&mut app, wolf);
            let bites = losses(&mut app, player, 160);
            let case = format!("{difficulty:?}: {bites:?}");
            assert!(bites.len() >= 3, "{case}");
            assert!(bites.iter().all(|(_, lost)| *lost == 4.0), "{case}");
            let apart = |two: &[(u32, f32)]| two[1].0 - two[0].0;
            assert!(bites.windows(2).all(|two| apart(two) >= 20), "{case}");
        }
    }

    #[test]
    fn a_wild_wolf_that_is_not_hurt_attacks_nobody() {
        // specification/MOBS.md, Neutral creatures, Attacking: only a player
        // who hurt it, and no friendly creature on its own.
        let (mut app, wolf, player) = app_on(Difficulty::Hard, 1.2);
        let cow = put_strong(&mut app, &COW, Vec3::X * 1.4);
        let other = put_strong(&mut app, &WOLF, Vec3::NEG_X * 3.0);
        for hurt in [None, Some(cow), Some(other)] {
            if let Some(hurt) = hurt {
                player_hits(&mut app, hurt);
            }
            for _ in 0..200 {
                app.update();
                assert!(app.world().get::<Fight>(wolf).is_none(), "{hurt:?} hurt");
            }
            assert_eq!(points(&app, cow), MUCH);
            // Of the two only the one that was hurt bites.
            assert_eq!(points(&app, player) < MUCH, hurt == Some(other));
        }
    }

    #[test]
    fn a_wolf_goes_for_a_player_in_creative_mode_too_and_does_not_hurt_them() {
        // specification/MOBS.md, Game modes: a neutral creature behaves the
        // same; only hostile ones ignore the player.
        let (mut app, wolf, player) = app_on(Difficulty::Easy, 8.0);
        app.play_in(GameMode::Creative);
        player_hits(&mut app, wolf);
        assert_eq!(losses(&mut app, player, 80), []);
        let body = app.world().get::<CreatureBody>(wolf);
        let apart = body.map(|body| body.feet.distance(START + Vec3::Z * 8.0));
        assert!(apart.is_some_and(|apart| apart < 1.0), "{apart:?}");
    }

    #[test]
    fn a_wolf_calms_down_when_the_player_is_far_away_or_after_32_seconds() {
        // game-mechanics/CREATURES.md, Wolves: more than 16 blocks, 32 seconds.
        for (away, calms) in [(15.0, false), (17.0, true)] {
            let (mut app, wolf, player) = app_on(Difficulty::Easy, 2.0);
            player_hits(&mut app, wolf);
            app.update();
            move_player(&mut app, player, away);
            app.update();
            move_player(&mut app, player, 4.0);
            let bites = losses(&mut app, player, 60);
            assert_eq!(bites.is_empty(), calms, "{away} blocks away: {bites:?}");
        }
        let (mut app, wolf, player) = app_on(Difficulty::Easy, 2.0);
        player_hits(&mut app, wolf);
        let bites = losses(&mut app, player, 800);
        let last = bites.last().map_or(0, |(tick, _)| *tick);
        assert!((600..=645).contains(&last), "the last bite at {last}");
    }

    #[test]
    fn a_tamed_wolf_has_40_health_and_one_hurt_before_lacks_as_much() {
        // game-mechanics/CREATURES.md, Creatures: health. No spec says what
        // becomes of a hurt wolf; only the whole one is a requirement.
        for (before, after) in [(8.0, 40.0), (5.0, 37.0)] {
            let (mut app, wolf, _) = app_on(Difficulty::Easy, 8.0);
            app.world_mut().entity_mut(wolf).insert(Health::of(before));
            app.update();
            tame(app.world_mut().entity_mut(wolf));
            tame(app.world_mut().entity_mut(wolf));
            assert_eq!(points(&app, wolf), after);
            // It heals up to 40: 3 points take 24 seconds.
            wait(&mut app, 500);
            assert_eq!(points(&app, wolf), 40.0);
        }
    }

    #[test]
    fn only_a_wolf_that_does_not_fight_the_player_can_be_tamed() {
        // specification/MOBS.md, Taming.
        let (mut app, wolf, player) = app_on(Difficulty::Easy, 4.0);
        let cow = put(&mut app, &COW, START + Vec3::X * 5.0);
        player_hits(&mut app, wolf);
        app.update();
        let is_tamed = |app: &mut App, creature: Entity| {
            tame(app.world_mut().entity_mut(creature));
            app.world().get::<Tamed>(creature).is_some()
        };
        assert!(!is_tamed(&mut app, wolf), "it is angry");
        assert!(!is_tamed(&mut app, cow), "a cow");
        move_player(&mut app, player, 40.0);
        app.update();
        assert!(is_tamed(&mut app, wolf), "it has calmed down");
    }

    #[test]
    fn a_tamed_wolf_that_stands_attacks_what_its_player_attacks() {
        for sits in [false, true] {
            let (mut app, wolf, player) = app_tamed(4.0);
            app.world_mut().entity_mut(wolf).insert(Tamed { sits });
            let cow = put_strong(&mut app, &COW, Vec3::X * 5.0);
            assert_eq!(losses(&mut app, cow, 60), [], "on its own");
            player_hits(&mut app, cow);
            let bites = losses(&mut app, cow, 200);
            assert_eq!(bites.is_empty(), sits, "sits {sits}: {bites:?}");
            assert!(bites.iter().all(|(_, lost)| *lost == 4.0), "{bites:?}");
            assert_eq!(points(&app, player), MUCH, "never its player");
        }
    }

    #[test]
    fn a_tamed_wolf_that_stands_attacks_what_attacks_its_player() {
        for (kind, sits) in [(&GLOOMER, false), (&GLOOMER, true), (&CACKLER, false)] {
            // It stands behind the player, whom it sees.
            let (mut app, wolf, player) = app_tamed(4.0);
            app.world_mut().entity_mut(wolf).insert(Tamed { sits });
            let attacker = put_strong(&mut app, kind, Vec3::Z * 5.0);
            // A cackler is gone 30 ticks after its laugh begins.
            let bites = losses(&mut app, attacker, 28);
            let case = format!("{}, sits {sits}: {bites:?}", kind.id);
            assert_eq!(bites.is_empty(), sits, "{case}");
            let hurt = points(&app, player) < MUCH;
            assert_eq!(hurt, kind.id == GLOOMER.id, "it attacks: {case}");
        }
    }

    #[test]
    fn a_tamed_wolf_never_bites_its_player_who_hits_it_or_stands_in_its_way() {
        let (mut app, wolf, player) = app_tamed(1.5);
        // It dies of the first bite.
        let cow = put(&mut app, &COW, START + Vec3::new(1.0, 0.0, 1.5));
        app.world_mut().entity_mut(cow).insert(Health::of(1.0));
        player_hits(&mut app, wolf);
        assert_eq!(losses(&mut app, player, 60), [], "hit by its player");
        assert_eq!(points(&app, wolf), 40.0, "nor itself");
        player_hits(&mut app, cow);
        assert_eq!(losses(&mut app, player, 60), [], "beside its prey");
        assert_eq!(points(&app, cow), 0.0, "it killed that");
    }

    #[test]
    fn a_horse_bitten_by_a_tamed_wolf_runs_away_from_it() {
        // specification/MOBS.md, Wandering and fleeing: from whatever hurt it.
        let (mut app, _, _) = app_tamed(8.0);
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(1)));
        app.insert_resource(Behaviours::default());
        let horse = put_strong(&mut app, &HORSE, Vec3::X * 2.0);
        player_hits(&mut app, horse);
        // The player's hit makes it flee too, so it is made to forget that.
        let mut bitten = false;
        for _ in 0..200 {
            app.world_mut().entity_mut(horse).remove::<Goal>();
            if let Some(&number) = app.world().get::<Number>(horse) {
                let mut behaviours = app.world_mut().resource_mut::<Behaviours>();
                behaviours.forget(number);
            }
            bitten = !losses(&mut app, horse, 1).is_empty();
            if bitten {
                break;
            }
        }
        assert!(bitten, "the wolf bites it");
        wait(&mut app, 60);
        let place = app.world().get::<CreatureBody>(horse);
        let apart = place.map(|body| body.feet.distance(START));
        assert!(apart.is_some_and(|apart| apart > 15.0), "{apart:?}");
    }

    #[test]
    fn a_wolf_made_to_sit_as_it_strikes_does_not_hit_and_its_player_is_safe() {
        // It stands between the two and touches both, so it walks no nearer.
        let (mut app, wolf, player) = app_tamed(0.7);
        let cow = put_strong(&mut app, &COW, Vec3::NEG_Z * 0.76);
        player_hits(&mut app, cow);
        // The hit lands 8 ticks after the strike begins.
        wait(&mut app, 5);
        let strikes = |app: &App| app.world().get::<Striking>(wolf).is_some();
        assert!(strikes(&app), "it strikes");
        app.world_mut()
            .entity_mut(wolf)
            .insert(Tamed { sits: true });
        assert_eq!(losses(&mut app, cow, 30), []);
        assert_eq!(points(&app, player), MUCH);
        assert!(!strikes(&app), "it is done");
    }

    #[test]
    fn a_tamed_wolf_fights_one_foe_after_the_other_and_then_nobody() {
        let (mut app, wolf, _) = app_tamed(8.0);
        // The cows do not get far from the player.
        fence_in(&mut app, IVec2::ZERO, 6);
        let cows = [Vec3::X * 4.0, Vec3::NEG_X * 4.0].map(|place| {
            let cow = put(&mut app, &COW, START + place);
            player_hits(&mut app, cow);
            cow
        });
        wait(&mut app, 400);
        for cow in cows {
            assert_eq!(points(&app, cow), 0.0, "killed");
        }
        assert!(app.world().get::<Fight>(wolf).is_none(), "it is done");
        assert!(app.world().get::<Goal>(wolf).is_none(), "and stays there");
    }

    #[test]
    fn tamed_wolves_leave_each_other_alone_when_their_player_hits_one() {
        // specification/MOBS.md, Taming.
        let (mut app, wolf, _) = app_tamed(4.0);
        let other = put(&mut app, &WOLF, START + Vec3::X * 2.0);
        tame(app.world_mut().entity_mut(other));
        player_hits(&mut app, other);
        for _ in 0..60 {
            app.update();
            for wolf in [wolf, other] {
                assert!(app.world().get::<Fight>(wolf).is_none());
                assert_eq!(points(&app, wolf), 40.0);
            }
        }
    }

    #[test]
    fn a_tamed_wolf_gives_up_on_a_creature_far_from_its_player() {
        // game-mechanics/CREATURES.md, Wolves: more than 16 blocks.
        for (away, gives_up) in [(15.0, false), (17.0, true)] {
            let (mut app, wolf, player) = app_tamed(4.0);
            let cow = put_strong(&mut app, &COW, Vec3::X * 5.0);
            player_hits(&mut app, cow);
            wait(&mut app, 2);
            let fights = |app: &App| app.world().get::<Fight>(wolf).is_some();
            assert!(fights(&app));
            let place = app.world().get::<CreatureBody>(cow);
            let place = place.map_or(Vec3::NAN, |body| body.feet);
            if let Some(mut body) = app.world_mut().get_mut::<Body>(player) {
                body.feet = place + Vec3::Z * away;
            }
            wait(&mut app, 2);
            assert_eq!(!fights(&app), gives_up, "{away} blocks away");
            move_player(&mut app, player, 4.0);
            wait(&mut app, 2);
            assert_eq!(!fights(&app), gives_up, "and it is over");
        }
    }

    /// Puts fences around the square that reaches `reach` blocks from the
    /// column of `middle` to each side.
    fn fence_in(app: &mut App, middle: IVec2, reach: i32) {
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for (x, z) in (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |z| (x, z))) {
            if x.abs().max(z.abs()) == reach {
                meadow.put(IVec3::new(middle.x + x, 65, middle.y + z), FENCE.id);
            }
        }
    }

    #[test]
    fn a_tamed_wolf_gives_up_on_a_creature_it_does_not_reach_for_32_seconds() {
        // game-mechanics/CREATURES.md, Wolves. Then it turns to the next one.
        let (mut app, _, player) = app_tamed(8.0);
        // Near both cows and out of the way of the one that flees.
        if let Some(mut body) = app.world_mut().get_mut::<Body>(player) {
            body.feet = START + Vec3::X * 3.0;
        }
        let fenced = put_strong(&mut app, &COW, Vec3::NEG_Z * 6.0);
        fence_in(&mut app, IVec2::new(0, -6), 1);
        let next = put_strong(&mut app, &COW, Vec3::Z * 3.0);
        player_hits(&mut app, fenced);
        app.update();
        player_hits(&mut app, next);
        let bites = losses(&mut app, next, 800);
        let first = bites.first().map(|(tick, _)| *tick);
        let expected = first.is_some_and(|first| (630..=740).contains(&first));
        assert!(expected, "the first bite at {first:?}");
        assert_eq!(points(&app, fenced), MUCH);
    }

    #[test]
    fn a_tamed_wolf_does_not_give_up_on_a_creature_it_reaches() {
        // Both are in one pen, so the cow does not get far.
        let (mut app, wolf, _) = app_tamed(6.0);
        let cow = put_strong(&mut app, &COW, Vec3::X * 1.5);
        fence_in(&mut app, IVec2::ZERO, 3);
        player_hits(&mut app, cow);
        for tick in 0..900 {
            app.update();
            assert!(app.world().get::<Fight>(wolf).is_some(), "tick {tick}");
        }
    }

    #[test]
    fn a_wolf_does_not_bite_a_creature_behind_a_fence() {
        // game-mechanics/CREATURES.md, Creatures: strikes: a hit does not land
        // behind a block.
        for fenced in [false, true] {
            // The cow flees towards the player.
            let (mut app, wolf, _) = app_tamed(-12.0);
            // Near enough to be bitten over the fence between the two.
            let cow = put_strong(&mut app, &COW, Vec3::NEG_Z * 1.8);
            if fenced {
                let mut meadow = app.world_mut().resource_mut::<Meadow>();
                for (x, z) in (-1..=1).flat_map(|x| (-3..=-1).map(move |z| (x, z))) {
                    if (x, z) != (0, -2) {
                        meadow.put(IVec3::new(x, 65, z), FENCE.id);
                    }
                }
            }
            player_hits(&mut app, cow);
            let bites = losses(&mut app, cow, 60);
            assert_eq!(bites.is_empty(), fenced, "fenced {fenced}: {bites:?}");
            assert!(app.world().get::<Fight>(wolf).is_some());
        }
    }

    fn wait(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }
}

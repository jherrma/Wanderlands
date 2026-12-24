//! Wolves fight (`specification/MOBS.md`, Neutral creatures, Taming,
//! Attacking; `game-mechanics/CREATURES.md`, Friendly creatures and wolves,
//! Wolves). A wild wolf leaves the player alone until the player hurts it; then
//! it follows and bites them until they are far enough away or it calms down. A
//! tamed wolf that does not sit fights every creature that attacks its player
//! or that its player attacks, one after the other, but no other tamed wolf. It
//! gives up on one that is far from its player or that it does not reach for
//! long. Difficulty and game mode play no part.
//!
//! This module says whom a wolf fights and sends it there; how it bites once it
//! is near enough is in [`super::strikes`]. A wolf with a [`Fight`] is busy, and
//! only this module gives it a [`Goal`].
//!
//! The game has one player so far, so a tamed wolf belongs to that player and
//! the wolf does not say to whom.
//!
//! Not here yet: giving bones, sitting on command, following the player and the
//! look of a tamed wolf (issue #251) and saving whether a wolf is tamed (issue
//! #76); they build on [`tame`] and [`Tamed`]. Nothing tames a wolf in the game
//! until then.

use bevy::prelude::*;

use super::Creature;
use super::apart::Room;
use super::body::{CreatureBody, Steering};
use super::ground::CreatureWorld;
use super::health::{Living, Vitals};
use super::hunting::{HurtByPlayer, near_enough, towards};
use super::kinds::WOLF;
use super::steps::Squares;
use super::strikes::reaches;
use super::ways::Goal;
use crate::combat::damage::Health;
use crate::player::movement::Body;
use crate::tick::TICKS_PER_SECOND;

/// How fast a wolf hunts, in blocks per second.
const SPEED: f32 = 5.5;
/// A wild wolf calms down when the player is farther away than this, in blocks,
/// and a tamed one gives up on a creature farther than this from its player.
const LETS_GO: f32 = 16.0;
/// A wild wolf calms down this long after it was last hurt: 32 seconds.
const ANGRY_TICKS: u32 = 32 * TICKS_PER_SECOND as u32;
/// A tamed wolf gives up on a creature it has not reached for this long: 32
/// seconds.
const UNREACHED_TICKS: u32 = 32 * TICKS_PER_SECOND as u32;
/// The maximum health of a tamed wolf.
const TAMED_HEALTH: f32 = 40.0;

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
    let is_wolf = |creature: &Creature| creature.kind == WOLF.id;
    if !wolf.get::<Creature>().is_some_and(is_wolf)
        || wolf.contains::<Tamed>()
        || wolf.contains::<Fight>()
        || wolf.get::<Health>().is_none_or(Health::is_gone)
    {
        return;
    }
    if let Ok((mut vitals, mut health)) = wolf.get_components_mut::<(&mut Vitals, &mut Health)>() {
        vitals.raise_most(TAMED_HEALTH, &mut health);
    }
    wolf.insert(Tamed::default());
}

/// A creature has begun to attack a player. Whatever attacks the player in a
/// way of its own sends this, so that the player's tamed wolves join in.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttacksPlayer {
    pub creature: Entity,
}

/// Whom a wolf fights.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Against {
    /// The player who hurt it, so many ticks ago.
    Player(u32),
    Creatures {
        /// The first one now; never none.
        foes: Vec<Entity>,
        /// The ticks since it last reached the first one, or since it turned
        /// to it.
        unreached: u32,
    },
}

/// A creature that fights: a wolf, or a hostile creature that fights back
/// against another one ([`super::fighting_back`]).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Fight {
    against: Against,
    /// The way it turns to at the end of this tick, unless it walks.
    face: Option<f32>,
    /// The direction in which an archer has to shoot to hit its foe, if it has a
    /// clear line of flight.
    aim: Option<Vec3>,
}

/// Whom a creature goes for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Foe {
    Player,
    Creature(Entity),
}

impl Fight {
    /// A fight against the creature `foe` that turns to `face`.
    pub(super) fn against(foe: Entity, face: Option<f32>) -> Self {
        Self {
            against: Against::Creatures {
                foes: vec![foe],
                unreached: 0,
            },
            face,
            aim: None,
        }
    }

    /// The same fight of an archer that has to shoot along `aim`.
    pub(super) fn aiming(self, aim: Option<Vec3>) -> Self {
        Self { aim, ..self }
    }

    /// The direction in which an archer has to shoot to hit its foe, if it has a
    /// clear line of flight.
    pub(super) fn aim(&self) -> Option<Vec3> {
        self.aim
    }

    /// Whom it fights now.
    pub(super) fn foe(&self) -> Option<Foe> {
        match &self.against {
            Against::Player(_) => Some(Foe::Player),
            Against::Creatures { foes, .. } => foes.first().copied().map(Foe::Creature),
        }
    }
}

/// What fighting reads and changes of a wolf.
type Wolf = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    Option<&'static Tamed>,
    Option<&'static Fight>,
);

/// The creatures a tamed wolf may fight: those alive, but no other tamed wolf, as
/// all of them belong to the one player.
type Prey = (With<Creature>, Living, Without<Tamed>);

/// One tick of whom every wolf fights and where it goes for that.
pub(super) fn fight<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    mut hits: MessageReader<HurtByPlayer>,
    mut attacks: MessageReader<AttacksPlayer>,
    players: Query<(&Body, Option<&Health>)>,
    creatures: Query<&CreatureBody, Prey>,
    wolves: Query<Wolf, Living>,
) {
    let hits: Vec<Entity> = hits.read().map(|hit| hit.creature).collect();
    let mut foes = hits.clone();
    foes.extend(attacks.read().map(|attack| attack.creature));
    let squares = Squares::of(&*world);
    for (entity, creature, body, tamed, fight) in &wolves {
        if creature.kind != WOLF.id {
            continue;
        }
        let before = fight.map(|fight| &fight.against);
        let next = match tamed {
            Some(tamed) if tamed.sits => None,
            Some(_) => {
                let players = players.iter().map(|(player, _)| player.feet);
                let owner = players.min_by(|a, b| {
                    let apart = |player: &Vec3| player.distance(body.feet);
                    apart(a).total_cmp(&apart(b))
                });
                let near = |foe: &&CreatureBody| {
                    owner.is_none_or(|owner| owner.distance(foe.feet) <= LETS_GO)
                };
                let prey = |foe| creatures.get(foe).ok().filter(near);
                joined(before, &foes, prey, |foe| {
                    reaches(body, foe, |pos| world.collision(pos))
                })
            }
            None => {
                let since = match before {
                    _ if hits.contains(&entity) => Some(0),
                    Some(Against::Player(since)) => Some(since + 1),
                    _ => None,
                };
                since
                    .filter(|since| *since < ANGRY_TICKS)
                    .and_then(|since| {
                        // A dead player waits on the death screen.
                        let player = players
                            .iter()
                            .filter(|(_, health)| !health.is_some_and(Health::is_gone))
                            .map(|(player, _)| player)
                            .filter(|player| player.feet.distance(body.feet) <= LETS_GO)
                            .min_by(|a, b| {
                                let apart = |player: &Body| player.feet.distance(body.feet);
                                apart(a).total_cmp(&apart(b))
                            })?;
                        Some((Against::Player(since), Room::of_player(player)))
                    })
            }
        };
        let Some((against, foe)) = next else {
            if fight.is_some() {
                commands.entity(entity).remove::<(Fight, Goal)>();
            }
            continue;
        };
        // One in the air is followed on the ground below.
        let place = squares.ground_under(foe.feet, foe.width);
        let goal = Goal {
            place: place.unwrap_or(foe.feet),
            speed: SPEED,
            within: near_enough(body, &foe),
        };
        let face = towards(body.feet, foe.feet);
        let fight = Fight {
            against,
            face,
            aim: None,
        };
        commands.entity(entity).insert((fight, goal));
    }
}

/// Whom a tamed wolf fights after `before` and the creatures `new`, and the room
/// of the first of them: those that `prey` finds, in the order in which they
/// came. It gives up on the first one if it does not reach it for too long.
fn joined<'a>(
    before: Option<&Against>,
    new: &[Entity],
    prey: impl Fn(Entity) -> Option<&'a CreatureBody>,
    reaches: impl Fn(&CreatureBody) -> bool,
) -> Option<(Against, Room)> {
    let (mut foes, unreached) = match before {
        Some(Against::Creatures { foes, unreached }) => (foes.clone(), unreached + 1),
        _ => (Vec::new(), 0),
    };
    let mut last = foes.first().copied();
    if unreached >= UNREACHED_TICKS {
        foes.retain(|&foe| Some(foe) != last);
        last = None;
    }
    for &foe in new {
        if !foes.contains(&foe) {
            foes.push(foe);
        }
    }
    foes.retain(|&foe| prey(foe).is_some());
    let first = *foes.first()?;
    let body = prey(first)?;
    let goes_on = last == Some(first) && !reaches(body);
    let unreached = if goes_on { unreached } else { 0 };
    Some((
        Against::Creatures { foes, unreached },
        Room::of_creature(body),
    ))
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
    use crate::creatures::fleeing::Flight;
    use crate::creatures::kinds::{CACKLER, COW, CreatureKind, GLOOMER, HORSE};
    use crate::creatures::strikes::Striking;
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::OpenWorld;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);
    /// Enough health to be bitten many times.
    const MUCH: f32 = 1000.0;

    /// A test app in a meadow on `difficulty` with a wolf at [`START`] and a
    /// player `away` from there, behind it.
    fn app_on(difficulty: Difficulty, away: f32) -> (App, Entity, Entity) {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = difficulty;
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
        app.world_mut()
            .write_message(HurtByPlayer { creature, from });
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
        app.insert_resource(GameMode::Creative);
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
            assert_eq!(hurt, kind == &GLOOMER, "it attacks: {case}");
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
        let horse = put_strong(&mut app, &HORSE, Vec3::X * 2.0);
        player_hits(&mut app, horse);
        // The player's hit makes it flee too, so that flight is taken away.
        let mut bitten = false;
        for _ in 0..200 {
            app.world_mut().entity_mut(horse).remove::<(Flight, Goal)>();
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

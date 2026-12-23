//! A hostile creature that another creature attacks fights back
//! (`specification/MOBS.md`, Attacking, Arrows): a gloomer or a murkling that a
//! tamed wolf bites goes for that wolf and strikes it ([`super::strikes`]), and an
//! archer shoots at it ([`super::shooting`]). It attacks no creature that did not
//! attack it.
//!
//! It fights the one that attacked it last, a player included: a hit of the
//! player sends it after them again ([`super::hunting`]). It gives up on a
//! creature that is dead or farther away than it can see. The specs name no
//! other end.
//!
//! The cackler never fights a creature: its blast is its only attack.

use bevy::prelude::*;

use super::Creature;
use super::apart::Room;
use super::body::CreatureBody;
use super::fleeing::HurtBy;
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::{Hunt, HurtByPlayer, near_enough, towards};
use super::kinds::{ARCHER, kind};
use super::shooting::{Mark, aim};
use super::steps::Squares;
use super::ways::Goal;
use super::wolves::{Fight, Foe};

/// What fighting back reads of a creature.
type Fighter = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    Option<&'static Fight>,
);

/// One tick of whom every hostile creature fights back against and where it
/// goes for that.
pub(super) fn fight_back<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    mut hits: MessageReader<HurtByPlayer>,
    mut attacks: MessageReader<HurtBy>,
    others: Query<&CreatureBody, (With<Creature>, Living)>,
    creatures: Query<Fighter, Living>,
) {
    let hits: Vec<Entity> = hits.read().map(|hit| hit.creature).collect();
    let attacks: Vec<HurtBy> = attacks.read().copied().collect();
    let squares = Squares::of(&*world);
    for (entity, creature, body, fight) in &creatures {
        let Some(kind) = kind(creature.kind) else {
            continue;
        };
        let shoots = kind.id == ARCHER.id;
        let Some(hunter) = kind.hunts.filter(|_| shoots || kind.strikes.is_some()) else {
            continue;
        };
        let attacked = attacks.iter().rev().find(|it| it.creature == entity);
        let foe = attacked.and_then(|attack| attack.by).or_else(|| {
            let foe = fight.and_then(Fight::foe);
            foe.and_then(|foe| match foe {
                Foe::Creature(foe) => Some(foe),
                Foe::Player => None,
            })
        });
        let foe = foe.filter(|_| !hits.contains(&entity)).and_then(|foe| {
            let other = others.get(foe).ok()?;
            let near = other.feet.distance(body.feet) <= hunter.sees;
            near.then_some((foe, other))
        });
        let Some((foe, other)) = foe else {
            if fight.is_some() {
                commands.entity(entity).remove::<(Fight, Goal)>();
            }
            continue;
        };
        let room = Room::of_creature(other);
        let aim = shoots
            .then(|| aim(body, Mark::Creature(other), |pos| world.collision(pos)))
            .flatten();
        // One in the air is followed on the ground below.
        let place = squares.ground_under(room.feet, room.width);
        let goal = Goal {
            place: place.unwrap_or(room.feet),
            speed: hunter.speed,
            // An archer comes no nearer than it needs to shoot.
            within: if aim.is_some() {
                f32::INFINITY
            } else {
                near_enough(body, &room)
            },
        };
        let fight = Fight::against(foe, towards(body.feet, room.feet)).aiming(aim);
        commands
            .entity(entity)
            .insert((fight, goal))
            .remove::<Hunt>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::combat::damage::Health;
    use crate::creatures::arrows::Arrow;
    use crate::creatures::health::Vitals;
    use crate::creatures::kinds::{CACKLER, COW, CreatureKind, GLOOMER, MURKLING, WOLF};
    use crate::creatures::shooting::Shooting;
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::creatures::wolves::{AttacksPlayer, Tamed, tame};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::player::movement::Body;
    use crate::save::OpenWorld;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);
    /// Enough health to be hit many times.
    const MUCH: f32 = 1000.0;

    /// A test app in a meadow on medium with a `kind` at [`START`], which faces
    /// -Z, a tamed wolf 3 blocks behind it and a player 12 blocks behind it.
    fn app_with(kind: &CreatureKind) -> (App, Entity, Entity, Entity) {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Medium;
        let player = (Body::at(START + Vec3::Z * 12.0, 0.0), Health::of(MUCH));
        let player = app.world_mut().spawn(player).id();
        let creature = put_strong(&mut app, kind, Vec3::ZERO);
        let wolf = put(&mut app, &WOLF, START + Vec3::Z * 3.0);
        tame(app.world_mut().entity_mut(wolf));
        make_strong(&mut app, &WOLF, wolf);
        (app, creature, wolf, player)
    }

    fn make_strong(app: &mut App, kind: &CreatureKind, creature: Entity) {
        app.world_mut()
            .entity_mut(creature)
            .insert((Health::of(MUCH), Vitals::hurt_before(kind, MUCH)));
    }

    fn put_strong(app: &mut App, kind: &CreatureKind, place: Vec3) -> Entity {
        let creature = put(app, kind, START + place);
        make_strong(app, kind, creature);
        creature
    }

    /// Sends the wolves after `creature`.
    fn set_wolves_on(app: &mut App, creature: Entity) {
        app.world_mut().write_message(AttacksPlayer { creature });
    }

    /// The health each of `beings` loses during `ticks` ticks.
    fn lost<const N: usize>(app: &mut App, beings: [Entity; N], ticks: u32) -> [f32; N] {
        let points = |app: &App| {
            beings.map(|being| {
                let health = app.world().get::<Health>(being);
                health.map_or(0.0, |health| health.points)
            })
        };
        let before = points(app);
        for _ in 0..ticks {
            app.update();
        }
        let after = points(app);
        std::array::from_fn(|at| before[at] - after[at])
    }

    #[test]
    fn a_creature_that_a_tamed_wolf_bites_strikes_that_wolf() {
        // game-mechanics/CREATURES.md, Hostile creatures: damage: on medium 4
        // and 3 points.
        for (kind, points) in [(&GLOOMER, 4.0), (&MURKLING, 3.0)] {
            for mode in [GameMode::Survival, GameMode::Creative] {
                let (mut app, creature, wolf, player) = app_with(kind);
                app.insert_resource(mode);
                set_wolves_on(&mut app, creature);
                let [bitten, wolf, player] = lost(&mut app, [creature, wolf, player], 200);
                let case = format!("{} {mode:?}: {bitten} {wolf} {player}", kind.id);
                assert!(bitten > 0.0, "{case}");
                assert!(wolf >= 2.0 * points && wolf % points == 0.0, "{case}");
                assert_eq!(player, 0.0, "{case}");
            }
        }
    }

    #[test]
    fn a_creature_attacks_no_creature_that_did_not_attack_it() {
        // specification/MOBS.md, Attacking.
        for kind in [&GLOOMER, &MURKLING, &ARCHER] {
            let (mut app, creature, biter, _) = app_with(kind);
            let near = [
                put_strong(&mut app, &COW, Vec3::new(1.2, 0.0, 0.0)),
                put_strong(&mut app, &WOLF, Vec3::new(-1.2, 0.0, 0.0)),
                put_strong(&mut app, &GLOOMER, Vec3::new(0.0, 0.0, -1.2)),
            ];
            assert_eq!(lost(&mut app, near, 100), [0.0; 3], "{}", kind.id);
            set_wolves_on(&mut app, creature);
            let [bystander, wild, other, wolf] =
                lost(&mut app, [near[0], near[1], near[2], biter], 200);
            assert_eq!([bystander, wild, other], [0.0; 3], "{}", kind.id);
            assert!(wolf > 0.0, "only the one that bit it");
        }
    }

    #[test]
    fn a_hit_of_the_player_turns_it_from_the_wolf_to_them() {
        let (mut app, gloomer, wolf, _) = app_with(&GLOOMER);
        set_wolves_on(&mut app, gloomer);
        lost(&mut app, [wolf], 60);
        assert!(app.world().get::<Fight>(gloomer).is_some());
        app.world_mut().write_message(HurtByPlayer {
            creature: gloomer,
            from: START + Vec3::Z * 12.0,
        });
        app.update();
        assert!(app.world().get::<Fight>(gloomer).is_none());
        assert!(app.world().get::<Hunt>(gloomer).is_some());
    }

    #[test]
    fn it_gives_up_on_a_wolf_that_is_dead_or_out_of_its_sight() {
        for dies in [true, false] {
            let (mut app, gloomer, wolf, _) = app_with(&GLOOMER);
            set_wolves_on(&mut app, gloomer);
            lost(&mut app, [wolf], 60);
            assert!(app.world().get::<Fight>(gloomer).is_some());
            if dies {
                app.world_mut().entity_mut(wolf).insert(Health::of(0.0));
            } else if let Some(mut body) = app.world_mut().get_mut::<CreatureBody>(wolf) {
                body.feet = START + Vec3::X * 40.0;
            }
            app.update();
            app.update();
            let fights = app.world().get::<Fight>(gloomer).is_some();
            assert!(!fights, "the wolf dies: {dies}");
        }
    }

    #[test]
    fn an_archer_shoots_the_wolf_that_bites_it_by_the_difficulty() {
        // specification/MOBS.md, Arrows; game-mechanics/CREATURES.md, Hostile
        // creatures: damage: 2, 3 and 4 points, every 2 seconds.
        for (difficulty, points) in [
            (Difficulty::Easy, 2.0),
            (Difficulty::Medium, 3.0),
            (Difficulty::Hard, 4.0),
        ] {
            for mode in [GameMode::Survival, GameMode::Creative] {
                let (mut app, archer, wolf, player) = app_with(&ARCHER);
                app.world_mut().resource_mut::<OpenWorld>().difficulty = difficulty;
                app.insert_resource(mode);
                set_wolves_on(&mut app, archer);
                let mut hits = Vec::new();
                for tick in 0..200 {
                    let [_, wolf, player] = lost(&mut app, [archer, wolf, player], 1);
                    assert_eq!(player, 0.0);
                    if wolf > 0.0 {
                        hits.push((tick, wolf));
                    }
                }
                let case = format!("{difficulty:?} {mode:?}: {hits:?}");
                assert!(hits.len() >= 3, "{case}");
                assert!(hits.iter().all(|(_, lost)| *lost == points), "{case}");
                let apart = |two: &[(u32, f32)]| two[1].0 - two[0].0;
                assert!(hits.windows(2).all(|two| apart(two) >= 38), "{case}");
            }
        }
    }

    /// An archer on medium that fights a tamed wolf which sits 10 blocks in
    /// front of it.
    fn archer_and_far_wolf() -> (App, Entity, Entity) {
        let (mut app, archer, wolf, _) = app_with(&ARCHER);
        app.insert_resource(GameMode::Creative);
        app.world_mut()
            .entity_mut(wolf)
            .insert(Tamed { sits: true });
        if let Some(mut body) = app.world_mut().get_mut::<CreatureBody>(wolf) {
            body.feet = START - Vec3::Z * 10.0;
        }
        app.update();
        app.world_mut().write_message(HurtBy {
            creature: archer,
            by: Some(wolf),
            from: START,
        });
        (app, archer, wolf)
    }

    #[test]
    fn an_arrow_at_a_wolf_flies_past_other_creatures_and_comes_to_rest() {
        // specification/MOBS.md, Arrows.
        let (mut app, archer, wolf) = archer_and_far_wolf();
        let between = [
            put_strong(&mut app, &COW, Vec3::new(0.0, 0.0, -4.0)),
            put_strong(&mut app, &WOLF, Vec3::new(0.0, 0.0, -6.0)),
        ];
        let [cow, wild, hurt] = lost(&mut app, [between[0], between[1], wolf], 36);
        assert_eq!([cow, wild, hurt], [0.0, 0.0, 3.0]);
        let mut arrows = app.world_mut().query::<&Arrow>();
        let landed: Vec<bool> = arrows.iter(app.world()).map(Arrow::has_landed).collect();
        assert_eq!(landed, [true], "it stays in the world");
        let feet = app.world().get::<CreatureBody>(archer).map(|it| it.feet);
        assert_eq!(feet, Some(START), "it shoots from where it stands");
    }

    #[test]
    fn an_archer_does_not_shoot_at_a_wolf_behind_a_wall() {
        // specification/MOBS.md, Attacking: it needs a clear line of flight.
        let (mut app, archer, wolf) = archer_and_far_wolf();
        let [_] = lost(&mut app, [wolf], 5);
        assert!(app.world().get::<Shooting>(archer).is_some(), "it draws");
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for (x, y) in (-12..=12).flat_map(|x| (65..70).map(move |y| (x, y))) {
            meadow.put(IVec3::new(x, y, -5), STONE_ID);
        }
        let [hurt] = lost(&mut app, [wolf], 30);
        assert_eq!(hurt, 0.0);
        assert!(app.world().get::<Shooting>(archer).is_none(), "bow down");
        let mut arrows = app.world_mut().query::<&Arrow>();
        assert_eq!(arrows.iter(app.world()).count(), 0);
        let feet = app.world().get::<CreatureBody>(archer).map(|it| it.feet);
        assert!(
            feet.is_some_and(|at| at.distance(START) > 1.0),
            "it goes round"
        );
    }

    #[test]
    fn a_cackler_does_not_fight_a_wolf_that_bites_it() {
        // specification/MOBS.md, The cackler's blast.
        let (mut app, cackler, wolf, _) = app_with(&CACKLER);
        set_wolves_on(&mut app, cackler);
        let [bitten, wolf] = lost(&mut app, [cackler, wolf], 200);
        assert!(bitten > 0.0, "it is bitten");
        assert_eq!(wolf, 0.0);
        assert!(app.world().get::<Fight>(cackler).is_none());
    }
}

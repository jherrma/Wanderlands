//! Creatures strike up close (`specification/MOBS.md`, Attacking;
//! `game-mechanics/CREATURES.md`, Creatures: strikes, Hostile creatures:
//! damage). A hostile one that sees the player it hunts, one that fights back
//! ([`super::fighting_back`]) or a wolf that fights ([`super::wolves`]) begins a
//! strike when it is near enough, which is seen and heard; a moment later the
//! hit lands, unless its foe got out of reach or behind a block. A foe that is a
//! creature is struck by the rules for the player: the specs give no others.
//!
//! The gloomer, the murkling and the wolf strike. The archer shoots
//! ([`super::shooting`]) and the cackler blows itself up ([`super::cackling`]).
//! A leap of the murkling ([`super::leaping`]) is a strike too, which begins as it
//! jumps and hits as it lands.
//!
//! When a strike begins and lands and how far a creature reaches is said by the
//! script `data/scripts/core/striking.lua`. This module finds out who is in reach
//! and lets the hit land.

use bevy::prelude::*;

use super::appearing::difficulty_of;
use super::arrows::body_box;
use super::body::CreatureBody;
use super::events::{CreatureDid, CreatureEvent};
use super::fleeing::HurtBy;
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::Hunt;
use super::kinds::kind;
use super::leaping::Leaping;
use super::sight::{is_behind_a_block, is_room_behind_a_block};
use super::wolves::{AttacksPlayer, Fight, Foe};
use super::{Creature, Number, is_hostile};
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::push_back::pushed_back;
use crate::difficulty::Difficulty;
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::player::ground::Collision;
use crate::player::movement::{Body, WIDTH};
use crate::scripting::attacks::{StrikeGoes, StrikeNow, StrikingScript};
use crate::scripting::content::active;
use crate::scripting::stopped::answer;

/// How near its hit box is to the player or the creature it strikes, in blocks.
pub(super) fn reach() -> f32 {
    active().strikes().reach
}

/// The hit lands this many ticks after the strike began.
pub fn lands_after() -> u32 {
    active().strikes().lands_after
}

/// A creature that strikes, until it may strike again.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Striking {
    /// The ticks since the strike began.
    ticks: u32,
    /// Whether it is a leap, whose hit lands with the creature.
    leaps: bool,
}

impl Striking {
    pub(super) fn tick(&mut self) {
        self.ticks += 1;
    }

    /// Whether it still goes on in the next tick, if the next strike begins `every` ticks
    /// after this one.
    pub(super) fn goes_on_after(&self, every: u32) -> bool {
        self.ticks + 1 < every
    }

    /// The ticks since the strike began, `fraction` of the way from the last
    /// tick to this one.
    pub fn since(&self, fraction: f32) -> f32 {
        (self.ticks as f32 - 1.0 + fraction).max(0.0)
    }

    /// A strike that began `ticks` ticks ago.
    #[cfg(test)]
    pub(crate) fn begun(ticks: u32) -> Self {
        Self {
            ticks,
            leaps: false,
        }
    }
}

/// Whether the creature of `body` is near enough to strike that of `other`, with
/// no block between them.
pub(super) fn reaches(
    body: &CreatureBody,
    other: &CreatureBody,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    body.hit_box().distance_to(other.creature_box()) <= reach()
        && !is_room_behind_a_block(body, (other.feet, other.form.height), collision)
}

/// What striking reads and changes of a creature.
type Striker = (
    Entity,
    &'static Number,
    &'static Creature,
    &'static CreatureBody,
    Option<&'static Hunt>,
    Option<&'static Fight>,
    Option<&'static mut Striking>,
    Has<Leaping>,
);

/// The hit of a creature lands on another one.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub(super) struct Bite {
    creature: Entity,
    /// The one that bites.
    by: Entity,
    /// The health points it takes.
    amount: f32,
    /// Where the one that bites stands and how it is turned.
    from: Vec3,
    yaw: f32,
}

/// One tick of every creature that strikes.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn strike<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    difficulty: Option<Res<Difficulty>>,
    mut script: NonSendMut<StrikingScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut creatures: Query<Striker, Living>,
    mut players: Query<(Entity, &GameMode, &mut Body, &mut Health), Without<Creature>>,
    foes: Query<&CreatureBody, (With<Creature>, Living)>,
    mut events: MessageWriter<CreatureDid>,
    mut attacks: MessageWriter<AttacksPlayer>,
    mut bites: MessageWriter<Bite>,
) {
    let difficulty = difficulty_of(difficulty);
    let rules = active().strikes();
    let collision = |pos: IVec3| world.collision(pos);
    // Whose hit lands first counts: the next is held off for a moment.
    let creatures = creatures.iter_mut().sort::<&Number>();
    for (entity, _, creature, body, hunt, fight, striking, leaping) in creatures {
        let Some(strike) = kind(creature.kind).and_then(|kind| kind.strikes) else {
            continue;
        };
        let began = striking.is_some();
        let goes = striking.map_or(StrikeGoes::Ready, |mut striking| {
            striking.tick();
            let now = StrikeNow {
                since: striking.ticks,
                every: strike.every,
                leaps: striking.leaps,
                leaping,
                on_ground: body.on_ground,
            };
            // Once the script failed the strike is over.
            answer(script.goes_on(now), &mut messages).unwrap_or(StrikeGoes::Ready)
        });
        let ready = goes == StrikeGoes::Ready;
        let is_after_somebody = leaping || fight.is_some() || hunt.is_some();
        if goes == StrikeGoes::Rests || (ready && !began && !is_after_somebody) {
            continue;
        }
        // One that fights strikes nobody but its foe, a tamed wolf its player
        // least of all. A hostile one strikes any player it does not ignore, but
        // first the one it goes for.
        let foe = fight.map(Fight::foe);
        let hunts = hunt.and_then(Hunt::player);
        let strikes = |player: Entity, mode: &GameMode| match foe {
            Some(foe) => foe == Foe::Player(player),
            None => is_hostile(creature) && !mode.is_creative(),
        };
        let hit_box = body.hit_box();
        let prey = match foe {
            Some(Foe::Creature(foe)) => foes
                .get(foe)
                .ok()
                .filter(|other| reaches(body, other, collision)),
            _ => None,
        };
        // The player alive in reach whom it goes for, or else the nearest.
        let in_reach = players
            .iter_mut()
            .filter(|(player, mode, _, health)| strikes(*player, mode) && !health.is_gone())
            .map(|(entity, mode, player, health)| {
                let apart = hit_box.distance_to(body_box(&player));
                ((hunts != Some(entity), apart), *mode, player, health)
            })
            .filter(|((_, apart), _, player, _)| {
                *apart <= rules.reach && !is_behind_a_block(body, player, collision)
            })
            .min_by(|(a, ..), (b, ..)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        if ready {
            let sees = fight.is_some() || hunt.is_some_and(Hunt::sees);
            let is_in_reach = in_reach.is_some() || prey.is_some();
            if !script.is_off() && rules.begins(sees, is_in_reach, leaping) {
                if !matches!(foe, Some(Foe::Creature(_))) {
                    attacks.write(AttacksPlayer { creature: entity });
                }
                commands.entity(entity).insert(Striking {
                    ticks: 0,
                    leaps: leaping,
                });
                events.write(CreatureDid {
                    kind: creature.kind,
                    event: CreatureEvent::Strike,
                    at: body.feet + Vec3::Y * body.form.height,
                });
            } else if began {
                commands.entity(entity).remove::<Striking>();
            }
        } else if let (Some(Foe::Creature(creature)), Some(_)) = (foe, prey) {
            bites.write(Bite {
                creature,
                by: entity,
                amount: strike.damages.on(difficulty),
                from: body.feet,
                yaw: body.yaw,
            });
        } else if let Some((_, mode, mut player, mut health)) = in_reach {
            let damage = Damage {
                source: Source::Hit,
                amount: strike.damages.on(difficulty),
            };
            if health.hit(Target::Player(mode), damage).pushes {
                let size = (WIDTH, player.height());
                player.feet = pushed_back(player.feet, size, body.feet, body.yaw, collision);
            }
        }
    }
}

/// The hits that land on creatures in this tick: each hurts by the damage rule
/// and pushes back.
pub(super) fn bite_creatures<W: CreatureWorld>(
    world: Res<W>,
    mut bites: MessageReader<Bite>,
    mut creatures: Query<(&mut CreatureBody, &mut Health), (With<Creature>, Living)>,
    mut hurts: MessageWriter<HurtBy>,
) {
    for &Bite {
        creature,
        by,
        amount,
        from,
        yaw,
    } in bites.read()
    {
        let Ok((mut body, mut health)) = creatures.get_mut(creature) else {
            continue;
        };
        let damage = Damage {
            source: Source::Hit,
            amount,
        };
        let does = health.hit(Target::Creature, damage);
        if does.hurts {
            hurts.write(HurtBy {
                creature,
                by: Some(by),
                from,
            });
        }
        if does.pushes {
            let size = (body.form.width, body.form.height);
            body.feet = pushed_back(body.feet, size, from, yaw, |pos| world.collision(pos));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::door;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::state::{BlockStates, FACING};
    use crate::creatures::hunting::HurtByPlayer;
    use crate::creatures::kinds::{ARCHER, CACKLER, CreatureKind, GLOOMER, MURKLING};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::player::testing::OwnPlayer;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// A test app in a meadow on `difficulty` with a `kind` that stands right
    /// before a player with much health.
    fn app_with(kind: &CreatureKind, difficulty: Difficulty) -> App {
        let mut app = app_in_the_meadow();
        app.insert_resource(difficulty);
        let player = Body::at(START + Vec3::NEG_Z, 0.0);
        app.world_mut().spawn((player, Health::of(1000.0)));
        put(&mut app, kind, START);
        app
    }

    fn with_player<T>(app: &mut App, act: impl FnOnce(&mut Body, &mut Health) -> T) -> Option<T> {
        let mut players = app
            .world_mut()
            .query_filtered::<(&mut Body, &mut Health), Without<Creature>>();
        let (mut body, mut health) = players.iter_mut(app.world_mut()).next()?;
        Some(act(&mut body, &mut health))
    }

    /// Has no meaning but to make the engine keep a creature elsewhere.
    #[derive(Component)]
    struct KeptElsewhere;

    #[test]
    fn of_two_hits_in_a_tick_that_of_the_lower_number_lands_whoever_is_kept_first() {
        // Issue #1253; game-mechanics/TOOLS-AND-WEAPONS.md, Short protection:
        // the second is held off, so the player is pushed away from the first.
        for elsewhere in [0, 1] {
            let mut app = app_in_the_meadow();
            app.insert_resource(Difficulty::Easy);
            let player = Body::at(START, 0.0);
            app.world_mut().spawn((player, Health::of(1000.0)));
            // Both look at the player, the first from the west, the other from the east.
            let both = [-0.6, 0.6].map(|x| {
                let feet = START + Vec3::new(x, 0.0, 0.8);
                put(&mut app, &GLOOMER, feet)
            });
            app.world_mut()
                .entity_mut(both[elsewhere])
                .insert(KeptElsewhere);
            let mut pushed = 0.0;
            for _ in 0..60 {
                app.update();
                let x = with_player(&mut app, |body, health| (body.feet.x, health.points));
                if let Some((x, points)) = x
                    && points < 1000.0
                {
                    pushed = x - START.x;
                    break;
                }
            }
            assert!(
                pushed > 0.1,
                "pushed by {pushed}, kept elsewhere: {elsewhere}"
            );
        }
    }

    /// The ticks of `ticks` in which a strike was heard, and those in which
    /// the player lost health, with how much.
    fn watch(app: &mut App, ticks: u32) -> (Vec<u32>, Vec<(u32, f32)>) {
        let (mut heard, mut hurt) = (Vec::new(), Vec::new());
        let points = |app: &mut App| with_player(app, |_, health| health.points).unwrap_or(0.0);
        let mut before = points(app);
        for tick in 0..ticks {
            app.world_mut()
                .resource_mut::<Messages<CreatureDid>>()
                .clear();
            app.update();
            let mut sounds = app.world_mut().resource_mut::<Messages<CreatureDid>>();
            let strikes = sounds
                .drain()
                .filter(|it| it.event == CreatureEvent::Strike);
            heard.extend(strikes.map(|_| tick));
            let now = points(app);
            if now < before {
                hurt.push((tick, before - now));
            }
            before = now;
        }
        (heard, hurt)
    }

    #[test]
    fn a_strike_is_heard_and_then_hurts_by_the_difficulty_as_often_as_the_spec_says() {
        // game-mechanics/CREATURES.md, Hostile creatures: damage, Creatures:
        // strikes: 0.4 seconds are 8 ticks.
        for (kind, every, amounts) in [
            (&GLOOMER, 30, [3.0, 4.0, 6.0]),
            (&MURKLING, 20, [2.0, 3.0, 4.0]),
        ] {
            let levels = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];
            for (difficulty, amount) in levels.into_iter().zip(amounts) {
                let mut app = app_with(kind, difficulty);
                let (heard, hurt) = watch(&mut app, 3 * every + 15);
                let case = format!("{} on {difficulty:?}: {heard:?} {hurt:?}", kind.id);
                assert!(hurt.len() >= 3, "{case}");
                for (at, (tick, lost)) in hurt.iter().enumerate() {
                    assert_eq!(*tick, heard[at] + 8, "{case}");
                    assert_eq!(*lost, amount, "{case}");
                }
                for two in heard.windows(2) {
                    assert_eq!(two[1] - two[0], every, "{case}");
                }
            }
        }
    }

    #[test]
    fn a_player_who_gets_away_or_behind_a_block_in_time_is_not_hit() {
        // specification/MOBS.md, Attacking.
        for (escape, hit) in [("none", true), ("away", false), ("door", false)] {
            let mut app = app_with(&GLOOMER, Difficulty::Easy);
            for _ in 0..30 {
                if !watch(&mut app, 1).0.is_empty() {
                    break;
                }
            }
            match escape {
                "away" => {
                    with_player(&mut app, |body, _| body.feet.z -= 3.0);
                }
                "door" => {
                    // A closed door between the two, thin enough that the
                    // player is still near, and walls that keep the gloomer
                    // from going around it.
                    let shut = BlockStates::new().with(FACING, "south");
                    let shut = shut.unwrap_or_default();
                    let mut meadow = app.world_mut().resource_mut::<Meadow>();
                    for y in 65..=66 {
                        meadow.put_in_states(IVec3::new(0, y, -1), door::ID, shut.clone());
                        for (x, z) in [(-1, 0), (1, 0), (0, 1)] {
                            meadow.put(IVec3::new(x, y, z), STONE_ID);
                        }
                    }
                }
                _ => {}
            }
            let (_, hurt) = watch(&mut app, 10);
            assert_eq!(!hurt.is_empty(), hit, "{escape}: {hurt:?}");
        }
    }

    #[test]
    fn a_hit_pushes_the_player_away_from_the_creature() {
        // specification/TOOLS-AND-WEAPONS.md, Being hit.
        let mut app = app_with(&GLOOMER, Difficulty::Easy);
        let place = |app: &mut App| with_player(app, |body, _| body.feet.z).unwrap_or(0.0);
        let mut furthest: f32 = 0.0;
        for _ in 0..30 {
            let before = place(&mut app);
            app.update();
            furthest = furthest.max(before - place(&mut app));
        }
        assert!((0.99..=1.2).contains(&furthest), "by {furthest} blocks");
    }

    #[test]
    fn a_hit_does_not_push_a_player_who_just_returned() {
        // specification/PLAYER.md, Death and return: only the creature that
        // walks into them moves them aside a little, not a block as a hit.
        let mut app = app_with(&GLOOMER, Difficulty::Easy);
        let place = |app: &mut App| with_player(app, |body, _| body.feet).unwrap_or_default();
        with_player(&mut app, |_, health| *health = health.safe_for(100));
        let before = place(&mut app);
        let (heard, hurt) = watch(&mut app, 30);
        assert!(!heard.is_empty(), "the creature strikes");
        assert!(hurt.is_empty(), "{hurt:?}");
        let moved = place(&mut app).distance(before);
        assert!(moved < 0.5, "by {moved} blocks");
    }

    #[test]
    fn the_archer_and_the_cackler_do_not_strike_and_no_one_in_creative_mode() {
        for (kind, mode) in [
            (&ARCHER, GameMode::Survival),
            (&CACKLER, GameMode::Survival),
            (&GLOOMER, GameMode::Creative),
        ] {
            let mut app = app_with(kind, Difficulty::Hard);
            app.play_in(mode);
            let (heard, hurt) = watch(&mut app, 60);
            assert!(heard.is_empty(), "{} {mode:?}", kind.id);
            // The arrows of the archer hurt.
            let shoots = kind.id == ARCHER.id;
            assert!(shoots || hurt.is_empty(), "{} {mode:?}", kind.id);
        }
    }

    #[test]
    fn a_hostile_creature_does_not_strike_a_player_in_creative_mode_who_is_in_its_way() {
        // specification/MOBS.md, Sight: it ignores them, also while it goes for
        // somebody else.
        let mut app = app_with(&GLOOMER, Difficulty::Easy);
        app.play_in(GameMode::Creative);
        let hunted = Body::at(START + Vec3::NEG_Z * 10.0, 0.0);
        let hunted = app.world_mut().spawn((hunted, Health::of(1000.0))).id();
        app.world_mut()
            .entity_mut(hunted)
            .insert(GameMode::Survival);
        let (heard, _) = watch(&mut app, 15);
        let mut hunts = app.world_mut().query::<&Hunt>();
        assert!(hunts.single(app.world()).is_ok_and(Hunt::sees), "it hunts");
        assert!(heard.is_empty(), "{heard:?}");
    }

    #[test]
    fn of_two_players_in_reach_the_one_a_creature_goes_for_is_struck() {
        // specification/MOBS.md, Attacking: it attacks whatever attacked it.
        let mut app = app_with(&GLOOMER, Difficulty::Easy);
        let place = START + Vec3::new(0.9, 0.0, -0.9);
        let hitter = (Body::at(place, 0.0), Health::of(1000.0));
        let hitter = app.world_mut().spawn(hitter).id();
        let mut gloomers = app.world_mut().query_filtered::<Entity, With<Creature>>();
        let creature = gloomers.single(app.world());
        app.world_mut().write_message(HurtByPlayer {
            creature: creature.unwrap_or(Entity::PLACEHOLDER),
            by: hitter,
            from: place,
        });
        let mut players = app
            .world_mut()
            .query_filtered::<(Entity, &Health), With<Body>>();
        for _ in 0..30 {
            app.update();
            let hurt = |(_, health): &(Entity, &Health)| health.points < 1000.0;
            let hurt = players.iter(app.world()).find(hurt);
            if let Some((player, _)) = hurt {
                assert_eq!(player, hitter);
                return;
            }
        }
        unreachable!("somebody is hurt");
    }

    #[test]
    fn a_strike_ends_when_its_script_fails_and_none_begins() {
        // AGENTS.md rules 28 and 35.
        let mut app = app_with(&GLOOMER, Difficulty::Easy);
        app.insert_non_send(StrikingScript::test(
            "function goes_on(since) if since == 5 then error('oh no') end return 'rests' end",
        ));
        assert_eq!(watch(&mut app, 4).0.len(), 1);
        let (heard, hurt) = watch(&mut app, 60);
        assert!(heard.is_empty() && hurt.is_empty(), "{heard:?} {hurt:?}");
        let mut striking = app.world_mut().query::<&Striking>();
        assert_eq!(striking.iter(app.world()).count(), 0);
    }
}

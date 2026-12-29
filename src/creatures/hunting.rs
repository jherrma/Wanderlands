//! Hostile creatures hunt the player (`specification/MOBS.md`, Attacking,
//! Sight). One that sees a player follows them. When it loses sight of them it
//! goes to where it last saw them, looks around there, and gives up if it does
//! not see them again. One that is hurt by a player it does not see turns
//! towards the hit and looks for them there. In creative mode the player is
//! ignored.
//!
//! All of that is decided in the script `data/scripts/core/hunting.lua`, which
//! [`super::minds`] asks. Here is what the rest of the game reads of a creature
//! that hunts, its [`Hunt`], how it turns, and the tests of the rules.
//!
//! How it strikes once it is near enough is in [`super::strikes`], how the
//! archer shoots in [`super::shooting`], how the cackler blows itself up in
//! [`super::cackling`], how a hostile creature fights back against another
//! creature in [`super::fighting_back`], and how a wolf fights in
//! [`super::wolves`]. How the murkling climbs on its way is in [`super::ways`], and
//! how it leaps at the player in [`super::leaping`].

use bevy::prelude::*;

use super::Asleep;
use super::apart::Room;
use super::body::{CreatureBody, Steering, yaw_along};
use super::leaping::Leaping;
use super::wolves::Foe;
use crate::scripting::creature_behaviours::Chase;

/// A player has hurt a creature with a hit.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct HurtByPlayer {
    pub creature: Entity,
    pub by: Entity,
    /// Where they stood.
    pub from: Vec3,
}

/// A hostile creature that is after a player.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Hunt {
    /// The player it goes for, while it sees them.
    player: Option<Entity>,
    /// The way it turns to at the end of this tick, unless it walks.
    face: Option<f32>,
    /// The direction in which an archer has to shoot to hit the player it
    /// sees, if it has a clear line of flight.
    aim: Option<Vec3>,
    /// Whether it turns that way even if it walks: it was just hit.
    at_once: bool,
}

/// The turn that faces from `from` towards `to`; `None` straight above or
/// below.
pub(super) fn towards(from: Vec3, to: Vec3) -> Option<f32> {
    (to - from).xz().try_normalize().map(yaw_along)
}

/// How near the middle of `other` the creature of `body` goes to get at it, in
/// blocks. Once the two touch it goes no farther, so that it does not push the
/// other away.
pub(super) fn near_enough(body: &CreatureBody, other: &Room) -> f32 {
    if Room::of_creature(body).touches(other) {
        f32::INFINITY
    } else {
        (body.form.width + other.width) / 2.0
    }
}

impl Hunt {
    /// The hunt of one that goes for the player it sees.
    pub(crate) fn after(chase: Chase) -> Self {
        Self {
            player: match chase.foe {
                Foe::Player(player) => Some(player),
                Foe::Creature(_) => None,
            },
            face: chase.face,
            aim: chase.aim,
            at_once: false,
        }
    }

    /// The hunt of one that does not see the player.
    pub(crate) fn searching() -> Self {
        Self {
            player: None,
            face: None,
            aim: None,
            at_once: false,
        }
    }

    /// It turns to `yaw`, unless it walks.
    pub(crate) fn face(&mut self, yaw: f32) {
        self.face = Some(yaw);
        self.at_once = false;
    }

    /// It turns to `yaw`, even if it walks.
    pub(crate) fn face_at_once(&mut self, yaw: Option<f32>) {
        self.face = yaw;
        self.at_once = true;
    }

    /// Whether it sees the player now.
    pub fn sees(&self) -> bool {
        self.player.is_some()
    }

    /// The player it goes for, while it sees them.
    pub(super) fn player(&self) -> Option<Entity> {
        self.player
    }

    /// The direction in which an archer has to shoot to hit the player, if it
    /// has a clear line of flight.
    pub fn aim(&self) -> Option<Vec3> {
        self.aim
    }
}

/// A creature that can turn: not one in the air on a leap.
type Turns = (Without<Asleep>, Without<Leaping>);

/// Creatures that hunt turn at the end of the tick, after their bodies moved:
/// one that stands faces the player or looks around, and one that was just hit
/// turns towards the hit.
pub(super) fn turn(mut creatures: Query<(&Hunt, &Steering, &mut CreatureBody), Turns>) {
    for (hunt, steering, mut body) in &mut creatures {
        if let Some(yaw) = hunt.face
            && (hunt.at_once || *steering == Steering::default())
        {
            body.yaw = yaw;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;
    use crate::blocks::kinds::fence::FENCE;
    use crate::blocks::kinds::glass;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::combat::damage::Health;
    use crate::creatures::kinds::{ARCHER, CACKLER, COW, CreatureKind, GLOOMER, Nature, WOLF, all};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put, tell_of_a_hit};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::player::movement::Body;
    use crate::player::testing::OwnPlayer;

    /// Where the creature of each test stands, facing -Z.
    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// A test app in a meadow with a `kind` at [`START`] and a player at
    /// `player` from there.
    fn app_with(kind: &CreatureKind, player: Vec3) -> (App, Entity) {
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Easy);
        app.world_mut().spawn(Body::at(START + player, 0.0));
        let creature = put(&mut app, kind, START);
        (app, creature)
    }

    fn wait(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    fn move_player(app: &mut App, to: Vec3) {
        let mut players = app.world_mut().query::<&mut Body>();
        for mut body in players.iter_mut(app.world_mut()) {
            body.feet = START + to;
        }
    }

    fn body(app: &App, creature: Entity) -> CreatureBody {
        let body = app.world().get::<CreatureBody>(creature).copied();
        body.unwrap_or_else(|| CreatureBody::at(GLOOMER.grown, Vec3::NAN, 0.0))
    }

    /// How far `creature` is from the place `at` from [`START`].
    fn apart(app: &App, creature: Entity, at: Vec3) -> f32 {
        body(app, creature).feet.distance(START + at)
    }

    fn hunts(app: &App, creature: Entity) -> bool {
        app.world().get::<Hunt>(creature).is_some()
    }

    // specification/MOBS.md, Attacking: it attacks whatever attacked it.
    #[test]
    fn a_hostile_creature_goes_for_the_player_who_hurt_it_while_it_sees_them() {
        let (near, far) = (Vec3::new(-2.0, 0.0, -7.0), Vec3::new(-4.0, 0.0, -12.0));
        let (mut app, gloomer) = app_with(&GLOOMER, near);
        let hitter = app.world_mut().spawn(Body::at(START + far, 0.0)).id();
        wait(&mut app, 2);
        let goes_for = |app: &App| {
            let hunt = app.world().get::<Hunt>(gloomer);
            hunt.and_then(Hunt::player)
        };
        assert!(goes_for(&app).is_some_and(|player| player != hitter));
        app.world_mut().write_message(HurtByPlayer {
            creature: gloomer,
            by: hitter,
            from: START + far,
        });
        wait(&mut app, 30);
        assert_eq!(goes_for(&app), Some(hitter));

        // One it does not see, as it sees another before it, it looks for.
        let its = body(&app, gloomer);
        let ahead = Quat::from_rotation_y(its.yaw) * Vec3::NEG_Z;
        let mut players = app.world_mut().query::<(Entity, &mut Body)>();
        for (player, mut body) in players.iter_mut(app.world_mut()) {
            let way = if player == hitter { -6.0 } else { 4.0 };
            body.feet = its.feet + ahead * way;
        }
        let behind = its.feet - ahead * 6.0;
        wait(&mut app, 2);
        assert!(goes_for(&app).is_some_and(|player| player != hitter));
        for (mode, hunted) in [(GameMode::Creative, false), (GameMode::Survival, true)] {
            app.world_mut().entity_mut(hitter).insert(mode);
            app.world_mut().write_message(HurtByPlayer {
                creature: gloomer,
                by: hitter,
                from: behind,
            });
            wait(&mut app, 3);
            let player = goes_for(&app).filter(|player| (*player == hitter) == hunted);
            assert!(player.is_some(), "{mode:?}");
        }
    }

    /// A wall three blocks high across the way at `z` from [`START`], from `x`
    /// to the side as far as `x` to the other.
    fn wall(app: &mut App, z: i32, x: i32, id: &'static str) {
        for x in -x..=x {
            for y in 65..68 {
                app.world_mut()
                    .resource_mut::<Meadow>()
                    .put(IVec3::new(x, y, z), id);
            }
        }
    }

    #[test]
    fn every_hostile_kind_follows_a_player_it_sees_and_no_other_kind_does() {
        // The cackler and the archer stop farther away: each has tests of its
        // own.
        let walkers = all()
            .iter()
            .filter(|kind| !kind.swims && kind.flies.is_none())
            .filter(|kind| ![CACKLER.id, ARCHER.id].contains(&kind.id));
        for kind in walkers {
            let player = Vec3::new(0.0, 0.0, -10.0);
            let (mut app, creature) = app_with(kind, player);
            wait(&mut app, 60);
            if kind.nature == Nature::Hostile {
                // It stands before the player and faces them.
                let apart = apart(&app, creature, player);
                assert!((0.3..1.0).contains(&apart), "{}: {apart}", kind.id);
                assert!(body(&app, creature).yaw.abs() < 0.1, "{}", kind.id);
            } else {
                assert_eq!(body(&app, creature).feet, START, "{}", kind.id);
            }
        }
    }

    #[test]
    fn a_player_is_seen_in_front_near_enough_and_with_no_block_between() {
        // game-mechanics/CREATURES.md: 102 degrees from side to side, 70 from
        // bottom to top, 16 blocks.
        let at = |angle: f32, distance: f32| {
            let (sin, cos) = angle.to_radians().sin_cos();
            Vec3::new(-sin * distance, 0.0, -cos * distance)
        };
        for (player, seen) in [
            (at(0.0, 15.5), true),
            (at(0.0, 16.9), false),
            (at(49.0, 8.0), true),
            (at(-49.0, 8.0), true),
            (at(53.0, 8.0), false),
            (at(-53.0, 8.0), false),
            (at(180.0, 1.5), false),
            (at(0.0, 8.0) + Vec3::Y * 6.0, true),
            (at(0.0, 8.0) + Vec3::Y * 8.0, false),
        ] {
            let (mut app, gloomer) = app_with(&GLOOMER, player);
            wait(&mut app, 2);
            assert_eq!(hunts(&app, gloomer), seen, "a player at {player}");
        }
        for (id, seen) in [
            (STONE_ID, false),
            (glass::ID, false),
            (crate::blocks::breaking::WATER_ID, true),
        ] {
            let (mut app, gloomer) = app_with(&GLOOMER, at(0.0, 6.0));
            wall(&mut app, -3, 4, id);
            wait(&mut app, 2);
            assert_eq!(hunts(&app, gloomer), seen, "behind {id}");
        }
    }

    #[test]
    fn a_creature_follows_the_player_around_blocks() {
        // It sees over a fence and cannot get over it.
        let player = Vec3::new(0.0, 0.0, -6.0);
        let (mut app, gloomer) = app_with(&GLOOMER, player);
        for x in -4..=4 {
            app.world_mut()
                .resource_mut::<Meadow>()
                .put(IVec3::new(x, 65, -3), FENCE.id);
        }
        wait(&mut app, 120);
        let apart = apart(&app, gloomer, player);
        assert!(apart < 1.0, "{apart} blocks from the player");
    }

    #[test]
    fn a_player_who_walks_away_is_caught_and_one_who_runs_is_not() {
        // game-mechanics/PLAYER.md, Player: movement: 4.317 and 7 blocks per
        // second.
        for (speed, caught) in [(4.317, true), (7.0, false)] {
            let from = Vec3::new(0.0, 0.0, -4.0);
            let (mut app, gloomer) = app_with(&GLOOMER, from);
            let mut nearest = f32::INFINITY;
            for tick in 0..120 {
                let player = from - Vec3::Z * (speed * tick as f32 / 20.0);
                move_player(&mut app, player);
                app.update();
                nearest = nearest.min(apart(&app, gloomer, player));
            }
            assert_eq!(nearest < 1.0, caught, "at {speed}: {nearest}");
        }
    }

    #[test]
    fn a_creature_that_loses_the_player_looks_where_it_last_saw_them() {
        let player = Vec3::new(0.0, 0.0, -10.0);
        for comes_back in [false, true] {
            let (mut app, gloomer) = app_with(&GLOOMER, player);
            wait(&mut app, 5);
            move_player(&mut app, Vec3::new(0.0, 0.0, 40.0));
            wait(&mut app, 45);
            assert!(apart(&app, gloomer, player) < 1.0, "it went there");
            assert!(hunts(&app, gloomer), "it looks around");
            if comes_back {
                // From behind: it sees them as it looks around.
                let behind = player + Vec3::Z * 8.0;
                move_player(&mut app, behind);
                wait(&mut app, 180);
                assert!(apart(&app, gloomer, behind) < 1.0, "it follows again");
                continue;
            }
            let mut faced = [false; 4];
            let mut looked = 0;
            while hunts(&app, gloomer) && looked < 400 {
                app.update();
                looked += 1;
                let yaw = body(&app, gloomer).yaw.rem_euclid(TAU);
                faced[(yaw / TAU * 4.0) as usize % 4] = true;
            }
            // It got there within the 45 ticks of the wait.
            assert!((115..=165).contains(&looked), "8 seconds: {looked}");
            assert_eq!(faced, [true; 4], "to every side");
            let there = body(&app, gloomer).feet;
            wait(&mut app, 20);
            assert_eq!(body(&app, gloomer).feet, there, "it gave up");
        }
    }

    #[test]
    fn a_creature_hit_by_a_player_it_does_not_see_turns_and_looks_there() {
        let from = Vec3::new(0.0, 0.0, 2.0);
        for stays in [true, false] {
            let (mut app, gloomer) = app_with(&GLOOMER, from);
            // Its way there leads around a fence, so it starts to the side.
            for x in -3..=3 {
                app.world_mut()
                    .resource_mut::<Meadow>()
                    .put(IVec3::new(x, 65, 1), FENCE.id);
            }
            wait(&mut app, 5);
            assert!(!hunts(&app, gloomer), "the player is behind it");
            tell_of_a_hit(&mut app, gloomer, START + from);
            if !stays {
                move_player(&mut app, Vec3::new(0.0, 0.0, 40.0));
            }
            app.update();
            let yaw = body(&app, gloomer).yaw;
            assert!((yaw.abs() - TAU / 2.0).abs() < 0.01, "it turned: {yaw}");
            wait(&mut app, 80);
            let apart = apart(&app, gloomer, from);
            assert!(apart < 1.0, "{apart} from there, the player there: {stays}");
        }
    }

    #[test]
    fn a_player_in_creative_mode_or_dead_is_left_alone() {
        let player = Vec3::new(0.0, 0.0, -10.0);
        for creative in [true, false] {
            let (mut app, gloomer) = app_with(&GLOOMER, player);
            wait(&mut app, 5);
            assert!(hunts(&app, gloomer));
            if creative {
                app.play_in(GameMode::Creative);
                tell_of_a_hit(&mut app, gloomer, START + player);
            } else {
                let mut players = app.world_mut().query_filtered::<Entity, With<Body>>();
                let dead: Vec<Entity> = players.iter(app.world()).collect();
                for player in dead {
                    app.world_mut().entity_mut(player).insert(Health::of(0.0));
                }
            }
            wait(&mut app, 2);
            let seen = app.world().get::<Hunt>(gloomer);
            assert!(
                seen.is_none_or(|hunt| !creative && hunt.face.is_none()),
                "creative: {creative}"
            );
        }
    }

    #[test]
    fn friendly_creatures_and_wolves_do_not_hunt_a_player_who_hits_them() {
        // specification/MOBS.md, Sight, is for hostile creatures only.
        for kind in [&COW, &WOLF] {
            let (mut app, creature) = app_with(kind, Vec3::new(0.0, 0.0, -2.0));
            tell_of_a_hit(&mut app, creature, START);
            wait(&mut app, 5);
            assert!(!hunts(&app, creature), "{}", kind.id);
        }
    }
}

//! Creatures are saved with the world and come back with it
//! (`specification/MOBS.md`, Rules): each with its kind, its place, the way it
//! faces, its health, whether it is young, how long it still burns and where
//! its home is, which its area lies around.
//! Everything else about it starts anew: a fall, its air, its short protection
//! after damage, how long it was left alone and how far it has faded.
//!
//! Not here yet, because creatures do not have it yet: how far a young one has
//! grown, the wait before it breeds again, a sheep's wool, a chicken's next
//! egg, whether it is tamed, by whom and whether it sits, and a horse's
//! saddle.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::appearing::Appearing;
use super::body::CreatureBody;
use super::health::Vitals;
use super::kinds::kind;
use super::wandering::Home;
use super::{Creature, Number, creature};
use crate::combat::burning::Burning;
use crate::combat::damage::Health;

/// One creature as a save keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedCreature {
    /// The full id of its kind, which the game need not know.
    pub kind: String,
    pub young: bool,
    /// The centre of the bottom of its body.
    pub feet: Vec3,
    /// Which way it faces, in radians.
    pub yaw: f32,
    /// Its health, in points; always above zero.
    pub health: f32,
    /// Where it appeared or was born (x and z).
    pub home: Vec2,
    /// How long it still burns.
    pub burning: Burning,
}

/// The creatures of a save. As a resource, those of the open world that have
/// not come into it: all of them until play starts, then those of kinds the
/// game does not know, which the next save keeps as they are.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SavedCreatures {
    pub creatures: Vec<SavedCreature>,
    /// The chunks that had their chance of creatures when their land was made.
    pub settled: Vec<IVec2>,
}

impl SavedCreatures {
    pub fn is_empty(&self) -> bool {
        self.creatures.is_empty() && self.settled.is_empty()
    }
}

/// What a save keeps of a creature.
type Kept = (
    &'static Number,
    &'static Creature,
    &'static CreatureBody,
    &'static Health,
    &'static Burning,
    &'static Home,
);

/// The creatures of the open world, as a save reads them.
#[derive(SystemParam)]
pub struct CreaturesToSave<'w, 's> {
    living: Query<'w, 's, Kept>,
    /// Those of the save that are not in the world.
    apart: Option<Res<'w, SavedCreatures>>,
    appearing: Option<Res<'w, Appearing>>,
}

impl CreaturesToSave<'_, '_> {
    /// Every creature that is alive, in the order of their numbers, and the land
    /// that had its creatures. A dying one is not saved.
    pub fn snapshot(&self) -> SavedCreatures {
        let mut saved = self.apart.as_deref().cloned().unwrap_or_default();
        let living = self
            .living
            .iter()
            .sort::<&Number>()
            .filter(|(_, _, _, health, ..)| !health.is_gone());
        saved
            .creatures
            .extend(
                living.map(|(_, creature, body, health, burning, home)| SavedCreature {
                    kind: creature.kind.to_owned(),
                    young: creature.young,
                    feet: body.feet,
                    yaw: body.yaw,
                    health: health.points,
                    burning: *burning,
                    home: home.0,
                }),
            );
        if let Some(appearing) = self.appearing.as_deref() {
            saved.settled.extend(appearing.settled());
        }
        saved
    }
}

/// Brings the creatures of the save into the world as play starts. Those in
/// parts of it that are not loaded yet sleep until they are. Those of a kind
/// the game does not know stay apart, to be saved again. A world that never had
/// creatures is a new one.
pub(super) fn bring_back(
    mut commands: Commands,
    saved: Option<ResMut<SavedCreatures>>,
    mut appearing: ResMut<Appearing>,
) {
    appearing.in_new_world = saved.as_ref().is_none_or(|saved| saved.is_empty());
    let Some(mut saved) = saved else { return };
    appearing.settle(saved.settled.drain(..));
    saved.creatures.retain(|saved| {
        let Some(kind) = kind(&saved.kind) else {
            warn!("a creature of the unknown kind {} is not shown", saved.kind);
            return true;
        };
        // Its health is at most that of its kind, and one of a kind that has no
        // young is grown.
        let young = saved.young && kind.young.is_some();
        let health = saved.health.min(kind.health);
        commands
            .spawn(creature(kind, young, saved.feet, saved.yaw))
            .insert((
                Health::of(health),
                Vitals::hurt_before(kind, health),
                Home(saved.home),
                saved.burning,
            ));
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::AppState;
    use crate::creatures::draws::CreatureDraws;
    use crate::creatures::kinds::{COW, CreatureKind, GLOOMER};
    use crate::creatures::tests::{Meadow, app_in, creatures};
    use crate::difficulty::Difficulty;
    use crate::light::place::PlaceLight;
    use crate::player::movement::Body;
    use crate::worldgen::WorldSeed;
    use bevy::ecs::system::RunSystemOnce;

    fn saved(app: &mut App) -> SavedCreatures {
        app.world_mut()
            .run_system_once(|creatures: CreaturesToSave| creatures.snapshot())
            .unwrap_or_default()
    }

    fn set_state(app: &mut App, state: AppState) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        app.update();
    }

    /// A test app in play in `meadow` on easy, whose save held `saved`.
    fn opened(meadow: Meadow, saved: SavedCreatures) -> App {
        let mut app = app_in(Meadow::default(), Difficulty::Easy);
        set_state(&mut app, AppState::MainMenu);
        app.insert_resource(meadow)
            .insert_resource(saved)
            .insert_resource(CreatureDraws::of(WorldSeed::chosen(8)));
        set_state(&mut app, AppState::InGame);
        app
    }

    fn a_saved(kind: &CreatureKind, feet: Vec3, health: f32) -> SavedCreatures {
        SavedCreatures {
            creatures: vec![SavedCreature {
                kind: kind.id.to_owned(),
                young: false,
                feet,
                yaw: 0.0,
                health,
                home: feet.xz(),
                burning: Burning::default(),
            }],
            settled: Vec::new(),
        }
    }

    #[test]
    fn land_that_had_its_creatures_gets_no_more_when_the_world_is_opened_again() {
        // specification/MOBS.md, Where and when creatures appear: they are
        // placed when a part of the land is first made.
        let mut app = app_in(Meadow::default(), Difficulty::Peaceful);
        for _ in 0..20 {
            app.update();
        }
        let before = creatures(&mut app);
        assert!(before > 0, "the land has creatures");
        let mut app = opened(Meadow::default(), saved(&mut app));
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(creatures(&mut app), before);
    }

    #[test]
    fn creatures_keep_their_order_after_a_save_and_a_load() {
        // Issue #1253.
        let mut app = app_in(Meadow::default(), Difficulty::Peaceful);
        let places = [3.0, 1.0, 4.0, 2.0].map(|x| Vec3::new(x + 40.5, 65.0, 0.5));
        for feet in places {
            crate::creatures::tests::put(&mut app, &COW, feet);
        }
        // One is kept elsewhere by the engine, as when it does something.
        let mut cows = app.world_mut().query::<(Entity, &CreatureBody)>();
        let first = cows.iter(app.world()).find(|(_, it)| it.feet == places[0]);
        let first = first.map_or(Entity::PLACEHOLDER, |(entity, _)| entity);
        app.world_mut()
            .entity_mut(first)
            .insert(crate::creatures::Asleep);
        let ours = |saved: &SavedCreatures| -> Vec<Vec3> {
            let feet = saved.creatures.iter().map(|creature| creature.feet);
            feet.filter(|feet| places.contains(feet)).collect()
        };
        let saved_once = saved(&mut app);
        assert_eq!(ours(&saved_once), places);
        let mut app = opened(Meadow::default(), saved_once);
        let mut numbers = app.world_mut().query::<(&Number, &Home)>();
        let mut numbers: Vec<_> = numbers.iter(app.world()).collect();
        numbers.sort_by_key(|(number, _)| **number);
        let homes: Vec<Vec2> = numbers.iter().map(|(_, home)| home.0).collect();
        let homes: Vec<Vec2> = homes
            .into_iter()
            .filter(|home| places.iter().any(|place| place.xz() == *home))
            .collect();
        assert_eq!(homes, places.map(|place| place.xz()));
    }

    #[test]
    fn a_hostile_creature_of_a_save_vanishes_only_by_the_rules() {
        // specification/MOBS.md, Where creatures vanish: a load never makes it
        // vanish; afterwards far from the player, in daylight and on peaceful
        // it does. The faint light keeps new ones away and is no daylight.
        let night = || {
            Meadow::lit(PlaceLight {
                sky_by_day: 0,
                blocks: 1,
            })
        };
        // No other gloomer appears. It may wander.
        let there = |app: &mut App| {
            let mut creatures = app.world_mut().query::<&Creature>();
            creatures
                .iter(app.world())
                .any(|creature| creature.kind == GLOOMER.id)
        };
        for (x, time, difficulty, stays) in [
            (10.5, 18_000, Difficulty::Easy, true),
            (140.5, 18_000, Difficulty::Easy, false),
            (10.5, 6_000, Difficulty::Easy, false),
            (10.5, 18_000, Difficulty::Peaceful, false),
        ] {
            let gloomer = a_saved(&GLOOMER, Vec3::new(x, 65.0, 0.5), 7.0);
            let mut app = opened(night(), gloomer);
            assert!(there(&mut app), "it is back");
            app.insert_resource(difficulty);
            app.insert_resource(crate::day_night::PlayTime {
                start: time,
                ticks: 0,
                ..default()
            });
            app.world_mut()
                .spawn(Body::at(Vec3::new(0.5, 65.0, 0.5), 0.0));
            for _ in 0..400 {
                app.update();
            }
            let case = format!("{x} blocks away at {time} on {difficulty:?}");
            assert_eq!(there(&mut app), stays, "{case}");
        }
    }

    #[test]
    fn a_hurt_creature_comes_back_hurt_and_does_not_cry_out_again() {
        // specification/MOBS.md, Rules: it keeps its health. The load is no
        // new hurt (Health and death: it shows one when it is hurt).
        let feet = Vec3::new(0.5, 65.0, 0.5);
        let mut app = opened(Meadow::default(), a_saved(&COW, feet, 4.0));
        app.update();
        let mut cows = app.world_mut().query::<(&CreatureBody, &Health, &Vitals)>();
        let cows: Vec<_> = (cows.iter(app.world()))
            .filter(|(body, ..)| body.feet == feet)
            .map(|(_, health, vitals)| (health.points, vitals.is_hurt()))
            .collect();
        assert_eq!(cows, [(4.0, false)]);
    }

    #[test]
    fn a_creature_away_from_its_home_comes_back_with_the_same_home() {
        // game-mechanics/CREATURES.md, Creatures: wandering: its area is where
        // it appeared, not where it was when the world was saved.
        let feet = Vec3::new(0.5, 65.0, 0.5);
        let mut cow = a_saved(&COW, feet, 5.0);
        cow.creatures[0].home = Vec2::new(12.5, -3.5);
        let mut app = opened(Meadow::default(), cow.clone());
        let again = saved(&mut app).creatures;
        assert!(again.contains(&cow.creatures[0]), "{again:?}");
    }

    #[test]
    fn a_creature_comes_back_with_no_more_health_than_its_kind_has() {
        let feet = Vec3::new(0.5, 65.0, 0.5);
        let cow = a_saved(&COW, feet, 1.0e9);
        let mut app = opened(Meadow::default(), cow);
        // Others may have appeared on the new land meanwhile.
        let mut cows = saved(&mut app).creatures;
        cows.retain(|creature| creature.feet == feet);
        let healths: Vec<f32> = cows.iter().map(|cow| cow.health).collect();
        assert_eq!(healths, [COW.health]);
    }
}

//! Hostile creatures vanish (`specification/MOBS.md`, Where creatures
//! vanish; `game-mechanics/CREATURES.md`, Creatures: appearing and vanishing,
//! Hostile creatures: daylight fade): far from every player, left alone, in
//! daylight and on peaceful. No other creature does, and one that vanishes
//! drops nothing.

use bevy::prelude::*;

use super::appearing::{AROUND, difficulty_of};
use super::body::{CreatureBody, squares_in};
use super::draws::CreatureDraws;
use super::ground::CreatureWorld;
use super::health::Dying;
use super::places::{DARK_ENOUGH, is_in_the_open};
use super::{Asleep, Creature, is_hostile};
use crate::day_night::PlayTime;
use crate::difficulty::Difficulty;
use crate::light::open_sky_level;
use crate::player::movement::Body;
use crate::save::OpenWorld;
use crate::tick::TICKS_PER_SECOND;

/// A creature with a player within this many blocks is not left alone.
const NEAR: f32 = 32.0;
/// The ticks after which a creature left alone may vanish: 30 seconds.
const ALONE_TICKS: u32 = 30 * TICKS_PER_SECOND as u32;
/// It then vanishes with a chance of one in this many at every tick.
const VANISHES_ONE_IN: u32 = 800;
/// The longest a creature in daylight waits before it fades: 16 seconds.
const LONGEST_WAIT: u32 = 16 * TICKS_PER_SECOND as u32;
/// How long the fade takes: 2 seconds.
const FADE_TICKS: u32 = 2 * TICKS_PER_SECOND as u32;

/// How long a hostile creature has had no player near, in ticks.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeftAlone(u32);

/// A hostile creature in daylight in the open: it waits, then fades away.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fading {
    /// The ticks it still waits.
    wait: u32,
    /// The ticks it has faded.
    faded: u32,
}

impl Fading {
    /// A creature in the middle of its fade.
    #[cfg(test)]
    pub(crate) fn half_gone() -> Self {
        Self {
            wait: 0,
            faded: FADE_TICKS / 2,
        }
    }

    /// How much of it still shows: 1 before it fades, 0 when it is gone.
    pub fn shows(&self) -> f32 {
        1.0 - self.faded.min(FADE_TICKS) as f32 / FADE_TICKS as f32
    }
}

/// On peaceful every hostile creature vanishes at once, also while the
/// in-game menu, where the difficulty is set, is open.
pub(super) fn vanish_on_peaceful(
    mut commands: Commands,
    open: Option<Res<OpenWorld>>,
    creatures: Query<(Entity, &Creature)>,
) {
    if difficulty_of(open.as_deref()) != Difficulty::Peaceful {
        return;
    }
    for (entity, creature) in &creatures {
        if is_hostile(creature) {
            commands.entity(entity).despawn();
        }
    }
}

type Vanishing<'a> = (
    Entity,
    &'a Creature,
    &'a CreatureBody,
    Option<&'a mut LeftAlone>,
    Option<&'a mut Fading>,
    Has<Asleep>,
);

/// One tick of vanishing far away, left alone and in daylight. A creature that
/// is dying does not vanish: its death gives drops.
pub(super) fn vanish<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<ResMut<CreatureDraws>>,
    players: Query<&Body>,
    mut creatures: Query<Vanishing, Without<Dying>>,
) {
    let Some(mut draws) = draws else { return };
    let draws = &mut draws.vanishing;
    let players: Vec<Vec3> = players.iter().map(|body| body.feet).collect();
    if players.is_empty() {
        return;
    }
    // It is day while the open is too bright for hostile creatures to
    // appear.
    let day = open_sky_level(time.map_or(0, |time| time.time_of_day())) > DARK_ENOUGH;
    for (entity, creature, body, alone, fading, asleep) in &mut creatures {
        if !is_hostile(creature) {
            continue;
        }
        let nearest = players
            .iter()
            .map(|player| player.distance_squared(body.feet))
            .fold(f32::INFINITY, f32::min);
        let left = match alone {
            Some(mut alone) => {
                alone.0 = if nearest <= NEAR * NEAR {
                    0
                } else {
                    alone.0.saturating_add(1)
                };
                alone.0 > ALONE_TICKS && draws.one_in(VANISHES_ONE_IN)
            }
            None => {
                commands.entity(entity).insert(LeftAlone::default());
                false
            }
        };
        if left || nearest > AROUND * AROUND {
            commands.entity(entity).despawn();
            continue;
        }
        if asleep {
            continue;
        }
        let fades = day
            && !squares_in(body.creature_box()).any(|pos| world.is_water(pos))
            && is_in_the_open(&*world, body);
        match fading {
            None if fades => {
                commands.entity(entity).insert(Fading {
                    wait: draws.between((0, LONGEST_WAIT)),
                    faded: 0,
                });
            }
            Some(_) if !fades => {
                commands.entity(entity).remove::<Fading>();
            }
            Some(mut fading) if fading.wait > 0 => fading.wait -= 1,
            Some(mut fading) => {
                fading.faded += 1;
                if fading.faded >= FADE_TICKS {
                    commands.entity(entity).despawn();
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use crate::creatures::creature;
    use crate::creatures::kinds::{COW, CreatureKind, GLOOMER, WOLF};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, creatures, put, set_pause};
    use crate::worldgen::WorldSeed;

    const NOON: u32 = 6_000;
    const MIDNIGHT: u32 = 18_000;

    /// A test app in a meadow at the tick of the day `start`, with a player
    /// in its middle, in which hostile creatures vanish, one tick for each
    /// update, and nothing else happens.
    fn app_at(start: u32) -> App {
        let mut app = App::new();
        app.init_resource::<Meadow>()
            .insert_resource(PlayTime { start, ticks: 0 })
            .insert_resource(CreatureDraws::of(WorldSeed::chosen(5)))
            .add_systems(Update, vanish::<Meadow>);
        app.world_mut()
            .spawn(Body::at(Vec3::new(0.5, 65.0, 0.5), 0.0));
        app
    }

    fn put_at(app: &mut App, kind: &CreatureKind, x: f32) -> Entity {
        let feet = Vec3::new(x, 65.0, 0.5);
        app.world_mut().spawn(creature(kind, false, feet, 0.0)).id()
    }

    fn is_there(app: &App, creature: Entity) -> bool {
        app.world().get_entity(creature).is_ok()
    }

    fn wait(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    #[test]
    fn a_hostile_creature_far_from_every_player_vanishes_at_once() {
        // game-mechanics/CREATURES.md, Creatures: appearing and vanishing:
        // more than 128 blocks away.
        let mut app = app_at(MIDNIGHT);
        let far = put_at(&mut app, &GLOOMER, 129.5);
        let nearer = put_at(&mut app, &GLOOMER, 127.5);
        let cow = put_at(&mut app, &COW, 500.0);
        app.update();
        app.update();
        assert!(!is_there(&app, far));
        assert!(is_there(&app, nearer));
        assert!(is_there(&app, cow), "a friendly creature never vanishes");
    }

    #[test]
    fn hostile_creatures_left_alone_vanish_one_by_one_after_thirty_seconds() {
        // The same section: more than 30 seconds with no player within 32
        // blocks, then 1 in 800 at every tick.
        let mut app = app_at(MIDNIGHT);
        let near = put_at(&mut app, &GLOOMER, 30.0);
        for _ in 0..100 {
            put_at(&mut app, &GLOOMER, 40.0);
        }
        wait(&mut app, 600);
        assert_eq!(creatures(&mut app), 101, "none before 30 seconds are over");
        // After 800 more ticks about 37 in 100 are left.
        wait(&mut app, 800);
        let left = creatures(&mut app) - 1;
        assert!((20..=55).contains(&left), "{left} of 100 are left");
        assert!(is_there(&app, near), "a player is near it");
    }

    #[test]
    fn a_player_who_comes_near_starts_the_wait_over() {
        let mut app = app_at(MIDNIGHT);
        for _ in 0..30 {
            put_at(&mut app, &GLOOMER, 40.0);
        }
        wait(&mut app, 500);
        let step = |app: &mut App, x: f32| {
            let mut players = app.world_mut().query::<&mut Body>();
            for mut body in players.iter_mut(app.world_mut()) {
                body.feet.x = x;
            }
        };
        step(&mut app, 20.0);
        app.update();
        step(&mut app, 0.5);
        wait(&mut app, 600);
        assert_eq!(creatures(&mut app), 30);
    }

    #[test]
    fn in_daylight_hostile_creatures_in_the_open_fade_one_after_another() {
        // game-mechanics/CREATURES.md, Hostile creatures: daylight fade: a
        // wait of 0 to 16 seconds and a fade of 2.
        let mut app = app_at(NOON);
        for x in 0..20 {
            put_at(&mut app, &GLOOMER, x as f32);
        }
        let wolf = put_at(&mut app, &WOLF, 5.5);
        let mut left = Vec::new();
        for _ in 0..(16 + 2) * 20 + 2 {
            app.update();
            left.push(creatures(&mut app) - 1);
        }
        assert_eq!(left.first(), Some(&20), "the fade takes time");
        assert_eq!(left.last(), Some(&0), "all are gone");
        left.dedup();
        assert!(left.len() > 10, "one after another: {left:?}");
        assert!(is_there(&app, wolf), "a wolf does not fade");
    }

    #[test]
    fn a_hostile_creature_under_a_roof_or_in_water_does_not_fade() {
        // specification/MOBS.md, Where creatures vanish, Daylight: a roof
        // protects it, and so do leaves; one that gets into shade while it
        // fades stops fading.
        let mut app = app_at(NOON);
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        meadow.put(IVec3::new(4, 80, 0), crate::blocks::kinds::leaves::ID);
        meadow.put(IVec3::new(8, 65, 0), crate::blocks::breaking::WATER_ID);
        let shaded = put_at(&mut app, &GLOOMER, 4.5);
        let wet = put_at(&mut app, &GLOOMER, 8.5);
        let caught = put_at(&mut app, &GLOOMER, 12.5);
        wait(&mut app, 2);
        assert!(app.world().get::<Fading>(caught).is_some());
        app.world_mut()
            .resource_mut::<Meadow>()
            .put(IVec3::new(12, 70, 0), "wanderlands:block:stone");
        wait(&mut app, 400);
        for creature in [shaded, wet, caught] {
            assert!(is_there(&app, creature));
            assert!(app.world().get::<Fading>(creature).is_none());
        }
    }

    #[test]
    fn on_peaceful_every_hostile_creature_vanishes_at_once_even_in_the_menu() {
        // specification/DIFFICULTY.md: the change takes effect at once. It is
        // made in the in-game menu.
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Hard;
        let feet = Vec3::new(0.5, 65.0, 0.5);
        put(&mut app, &GLOOMER, feet);
        put(&mut app, &COW, feet);
        set_pause(&mut app, PauseState::Paused);
        assert_eq!(creatures(&mut app), 2);
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Peaceful;
        app.update();
        assert_eq!(creatures(&mut app), 1, "the cow stays");
    }
}

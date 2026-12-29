//! Hostile creatures vanish (`specification/MOBS.md`, Where creatures
//! vanish; `game-mechanics/CREATURES.md`, Creatures: appearing and vanishing,
//! Hostile creatures: daylight fade): far from every player, left alone, in
//! daylight, on peaceful and where a player returns after death. No other
//! creature does, and one that vanishes drops nothing. The script
//! `data/scripts/core/vanishing.lua` says all of that ([`crate::scripting::vanishing`]); here is
//! found out what is around a creature, ticks are counted and what the script says is carried out.

use bevy::prelude::*;

use super::appearing::difficulty_of;
use super::body::{CreatureBody, squares_in};
use super::draws::CreatureDraws;
use super::ground::CreatureWorld;
use super::kinds::kind;
use super::places::is_in_the_open;
use super::{Asleep, Creature, Number};
use crate::combat::damage::Health;
use crate::day_night::PlayTime;
use crate::difficulty::Difficulty;
use crate::light::open_sky_level;
use crate::player::death::Returned;
use crate::player::movement::Body;
use crate::scripting::content::active;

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
    /// How long the fade takes, in ticks.
    fades_for: u32,
}

impl Fading {
    /// A creature in the middle of its fade.
    #[cfg(test)]
    pub(crate) fn half_gone() -> Self {
        Self {
            wait: 0,
            faded: 20,
            fades_for: 40,
        }
    }

    /// One that begins to fade now.
    pub(super) fn begins() -> Self {
        Self {
            wait: 0,
            faded: 0,
            fades_for: active().vanishing().fades_for,
        }
    }

    pub(super) fn fade(&mut self) {
        self.faded += 1;
    }

    /// How much of it still shows: 1 before it fades, 0 when it is gone.
    pub fn shows(&self) -> f32 {
        1.0 - self.faded.min(self.fades_for) as f32 / self.fades_for as f32
    }
}

/// On peaceful every hostile creature vanishes at once, also while the
/// in-game menu, where the difficulty is set, is open. One with no health left
/// has died and does not vanish: its death gives drops.
pub(super) fn vanish_on_difficulty(
    mut commands: Commands,
    difficulty: Option<Res<Difficulty>>,
    creatures: Query<(Entity, &Creature, &Health)>,
) {
    let (rules, difficulty) = (active().vanishing(), difficulty_of(difficulty));
    if rules.all_live_on(difficulty) {
        return;
    }
    for (entity, creature, health) in &creatures {
        let stays = kind(creature.kind).is_none_or(|kind| rules.lives_on(kind.nature, difficulty));
        if !stays && !health.is_gone() {
            commands.entity(entity).despawn();
        }
    }
}

/// When a player has returned after death, every hostile creature close to them
/// vanishes at once. One with no health left has died and does not vanish: its
/// death gives drops.
pub(super) fn vanish_on_return(
    mut commands: Commands,
    mut returned: MessageReader<Returned>,
    players: Query<&Body>,
    creatures: Query<(Entity, &Creature, &CreatureBody, &Health)>,
) {
    let rules = active().vanishing();
    for player in returned.read().filter_map(|to| players.get(to.0).ok()) {
        for (entity, creature, body, health) in &creatures {
            let near = kind(creature.kind).and_then(|kind| rules.near_return(kind.nature));
            if near.is_some_and(|near| player.feet.distance_squared(body.feet) <= near * near)
                && !health.is_gone()
            {
                commands.entity(entity).try_despawn();
            }
        }
    }
}

type Vanishing<'a> = (
    Entity,
    &'a Number,
    &'a Creature,
    &'a CreatureBody,
    &'a Health,
    Option<&'a mut LeftAlone>,
    Option<&'a mut Fading>,
    Has<Asleep>,
);

/// One tick of vanishing far away, left alone and in daylight. A creature with
/// no health left has died and does not vanish: its death gives drops.
pub(super) fn vanish<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<Res<CreatureDraws>>,
    players: Query<&Body>,
    mut creatures: Query<Vanishing>,
) {
    let Some(draws) = draws else { return };
    let rules = active().vanishing();
    let players: Vec<Vec3> = players.iter().map(|body| body.feet).collect();
    if players.is_empty() {
        return;
    }
    let sky = open_sky_level(time.map_or(0, |time| time.time_of_day()));
    for (entity, &number, creature, body, health, alone, fading, asleep) in &mut creatures {
        let Some(nature) = kind(creature.kind).map(|kind| kind.nature) else {
            continue;
        };
        if !rules.is_for(nature) || health.is_gone() {
            continue;
        }
        let mut draws = draws.of_its_own("creatures/vanishing", number);
        let nearest = players
            .iter()
            .map(|player| player.distance_squared(body.feet))
            .fold(f32::INFINITY, f32::min);
        let left_alone = match alone {
            Some(mut alone) => {
                alone.0 = if nearest <= rules.near * rules.near {
                    0
                } else {
                    alone.0.saturating_add(1)
                };
                alone.0 > rules.alone_for
            }
            None => {
                commands.entity(entity).insert(LeftAlone::default());
                false
            }
        };
        let far = nearest > rules.far * rules.far;
        let chance = rules.chance(nature, far, left_alone);
        if chance.is_some_and(|one_in| draws.one_in(one_in)) {
            commands.entity(entity).despawn();
            continue;
        }
        if asleep {
            continue;
        }
        let wet = || squares_in(body.creature_box()).any(|pos| world.is_water(pos));
        let fades = rules.fades(nature, sky, wet, || is_in_the_open(&*world, body));
        match fading {
            None if fades => {
                commands.entity(entity).insert(Fading {
                    wait: draws.between((0, rules.waits_in_daylight)),
                    faded: 0,
                    fades_for: rules.fades_for,
                });
            }
            Some(_) if !fades => {
                commands.entity(entity).remove::<Fading>();
            }
            Some(mut fading) if fading.wait > 0 => fading.wait -= 1,
            Some(mut fading) => {
                fading.fade();
                if fading.faded >= fading.fades_for {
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
    use crate::creatures::health::Dying;
    use crate::creatures::is_hostile;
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
            .init_resource::<crate::creatures::NextNumber>()
            .insert_resource(PlayTime {
                start,
                ticks: 0,
                ..default()
            })
            .insert_resource(CreatureDraws::of(WorldSeed::chosen(5)))
            .add_systems(
                Update,
                (crate::creatures::draws::next_tick, vanish::<Meadow>).chain(),
            );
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
    fn a_hostile_creature_killed_at_the_end_of_its_fade_stays() {
        // specification/MOBS.md, Where creatures vanish: only death gives
        // drops, and this one died before it was gone.
        let mut app = app_at(NOON);
        let [killed, alive] = [2.5, 4.5].map(|x| put_at(&mut app, &GLOOMER, x));
        for gloomer in [killed, alive] {
            app.world_mut().entity_mut(gloomer).insert(Fading {
                wait: 0,
                faded: 39,
                fades_for: 40,
            });
        }
        app.world_mut().entity_mut(killed).insert(Health::of(0.0));
        wait(&mut app, 1);
        assert!(!is_there(&app, alive), "its fade is over");
        assert!(is_there(&app, killed));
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
    fn hostile_creatures_close_to_a_player_who_returns_vanish_at_once() {
        // specification/MOBS.md, Where creatures vanish, The player returns;
        // game-mechanics/CREATURES.md: within 24 blocks of the place. The player
        // arrives late in a frame, and the creatures go in the same one.
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Hard);
        set_pause(&mut app, PauseState::Paused);
        let feet = Vec3::new(0.5, 65.0, 0.5);
        let player = app.world_mut().spawn(Body::at(feet, 0.0)).id();
        let put_at = |app: &mut App, kind, x: f32| {
            put(app, kind, feet + Vec3::X * x);
        };
        for x in [2.0, 23.5, 24.5] {
            put_at(&mut app, &GLOOMER, x);
        }
        put_at(&mut app, &COW, 2.0);
        put_at(&mut app, &WOLF, 3.0);
        app.update();
        assert_eq!(creatures(&mut app), 5, "nobody has returned");
        app.add_systems(PostUpdate, move |mut returned: MessageWriter<Returned>| {
            returned.write(Returned(player));
        });
        app.update();
        let mut left = app.world_mut().query::<(&Creature, &CreatureBody)>();
        let mut hostile = left
            .iter(app.world())
            .filter(|(creature, _)| is_hostile(creature))
            .map(|(_, body)| body.feet.x);
        assert_eq!(
            hostile.next(),
            Some(25.0),
            "only the one farther away stays"
        );
        assert_eq!(hostile.next(), None);
        assert_eq!(creatures(&mut app), 3, "the cow and the wolf stay");
    }

    #[test]
    fn a_hostile_creature_that_has_died_stays_when_a_player_returns() {
        // specification/MOBS.md, Where creatures vanish: only death gives
        // drops, and this one died before the player returned.
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Hard);
        let feet = Vec3::new(0.5, 65.0, 0.5);
        let player = app.world_mut().spawn(Body::at(feet, 0.0)).id();
        let gloomer = put(&mut app, &GLOOMER, feet + Vec3::X * 2.0);
        app.world_mut().entity_mut(gloomer).insert(Health::of(0.0));
        for dying in [false, true] {
            assert_eq!(app.world().get::<Dying>(gloomer).is_some(), dying);
            set_pause(&mut app, PauseState::Paused);
            app.world_mut().write_message(Returned(player));
            app.update();
            assert!(is_there(&app, gloomer), "dying: {dying}");
            set_pause(&mut app, PauseState::Playing);
            app.update();
        }
    }

    #[test]
    fn on_peaceful_every_hostile_creature_vanishes_at_once_even_in_the_menu() {
        // specification/DIFFICULTY.md: the change takes effect at once. It is
        // made in the in-game menu.
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Hard);
        let feet = Vec3::new(0.5, 65.0, 0.5);
        put(&mut app, &GLOOMER, feet);
        put(&mut app, &COW, feet);
        set_pause(&mut app, PauseState::Paused);
        assert_eq!(creatures(&mut app), 2);
        app.insert_resource(Difficulty::Peaceful);
        app.update();
        assert_eq!(creatures(&mut app), 1, "the cow stays");
    }

    #[test]
    fn a_hostile_creature_that_has_died_stays_when_the_world_turns_peaceful() {
        // specification/MOBS.md, Where creatures vanish: only death gives
        // drops, and this one died before the world was set to peaceful.
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Hard);
        let gloomer = put(&mut app, &GLOOMER, Vec3::new(0.5, 65.0, 0.5));
        app.world_mut().entity_mut(gloomer).insert(Health::of(0.0));
        set_pause(&mut app, PauseState::Paused);
        app.insert_resource(Difficulty::Peaceful);
        app.update();
        assert!(is_there(&app, gloomer), "it has not begun to fade");
        set_pause(&mut app, PauseState::Playing);
        app.update();
        assert!(app.world().get::<Dying>(gloomer).is_some());
        app.update();
        assert!(is_there(&app, gloomer), "it goes on fading");
    }
}

//! A creature's health as time passes (`specification/MOBS.md`, Health and
//! death, Air; `game-mechanics/CREATURES.md`, Health and air, Hurt and
//! death): it runs out of air, shows that it is hurt, heals slowly, and dies
//! when no health is left. Everything that hurts it takes its health by the
//! damage rule ([`crate::combat::damage`]); [`live`] sees that health is gone,
//! whatever took it, so a new source of damage needs nothing here.
//!
//! A dying creature falls over and then fades away; only then is it removed
//! and leaves its drops ([`super::drops`]). It is dead: nothing hits it, and it
//! neither walks, heals nor calls.
//!
//! How a creature heals is in the script `data/scripts/core/creature_life.lua`,
//! and how it breathes in `data/scripts/core/air.lua`.

use bevy::prelude::*;

use super::body::{CreatureBody, squares_in};
use super::events::{CreatureDid, CreatureEvent};
use super::ground::CreatureWorld;
use super::kinds::{CreatureKind, kind};
use super::vanishing::Fading;
use super::{Asleep, Creature};
use crate::combat::damage::{Health, Target};
use crate::messages::MessageLog;
use crate::player::air::{Breaths, PlayerAir};
use crate::scripting::creature_life::CreatureLifeScript;
use crate::scripting::stopped::answer;

/// How long a creature shows that it was hurt: 0.5 seconds.
pub const HURT_TICKS: u32 = 10;
/// How long a dying creature takes to fall over: 1 second.
const FALL_OVER_TICKS: u32 = 20;
/// How long it then takes to fade away: 1 second.
const FADE_AWAY_TICKS: u32 = 20;

/// What a creature's health needs beside its points.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Vitals {
    /// Its maximum health.
    most: f32,
    /// Its health at the end of the last tick.
    before: f32,
    /// The ticks for which it still shows that it was hurt.
    hurt: u32,
    /// The ticks since it was whole or last got a point back.
    healing: u32,
    /// Its air, which is as the player's; a creature of the water uses none.
    air: PlayerAir,
    /// The ticks a creature of the water has been out of it.
    out_of_water: u32,
}

impl Vitals {
    /// Those of a creature of `kind` that nothing has hurt.
    pub fn of(kind: &CreatureKind) -> Self {
        Self::hurt_before(kind, kind.health)
    }

    /// Those of a creature of `kind` that has `points` of health left from
    /// before, as one of a save: it does not show a hurt.
    pub fn hurt_before(kind: &CreatureKind, points: f32) -> Self {
        Self {
            most: kind.health,
            before: points,
            hurt: 0,
            healing: 0,
            air: PlayerAir::default(),
            out_of_water: 0,
        }
    }

    /// Raises the maximum health to `most` and `health` by as much.
    pub(super) fn raise_most(&mut self, most: f32, health: &mut Health) {
        health.points += (most - self.most).max(0.0);
        self.most = self.most.max(most);
        self.before = health.points;
    }

    /// Whether it shows now that it was hurt.
    pub fn is_hurt(&self) -> bool {
        self.hurt > 0
    }

    /// It shows a hurt or not, as the game says whose world it is.
    pub(super) fn tell(&mut self, hurt: bool) {
        self.hurt = hurt.into();
    }

    /// One tick of showing a hurt, with `points` of health left. Gives
    /// whether it lost health since the last tick.
    fn notice(&mut self, points: f32) -> bool {
        let lost = points < self.before;
        self.before = points;
        self.hurt = if lost {
            HURT_TICKS
        } else {
            self.hurt.saturating_sub(1)
        };
        lost
    }

    /// One tick of healing. `heals` says how many points come back after how many
    /// ticks, if any.
    fn heal(&mut self, health: &mut Health, heals: impl FnOnce(u32) -> Option<f32>) {
        if health.points >= self.most {
            self.healing = 0;
            return;
        }
        self.healing = self.healing.saturating_add(1);
        if let Some(points) = heals(self.healing).filter(|points| *points > 0.0) {
            self.healing = 0;
            health.points = (health.points + points).min(self.most);
            self.before = health.points;
        }
    }

    /// A creature that was just hurt.
    #[cfg(test)]
    pub(crate) fn just_hurt(kind: &CreatureKind) -> Self {
        Self {
            hurt: HURT_TICKS,
            ..Self::of(kind)
        }
    }
}

/// A creature that has died: it falls over, then fades away.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dying {
    /// The ticks since it died.
    ticks: u32,
}

impl Dying {
    pub fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1);
    }

    /// How far it has fallen over, `fraction` of the way from the last tick to
    /// this one: 0 standing, 1 lying.
    pub fn fallen(&self, fraction: f32) -> f32 {
        ((self.ticks as f32 - 1.0 + fraction) / FALL_OVER_TICKS as f32).clamp(0.0, 1.0)
    }

    /// How much of it still shows: 1 until it lies, 0 when it is gone.
    pub fn shows(&self) -> f32 {
        let faded = self.ticks.saturating_sub(FALL_OVER_TICKS);
        1.0 - faded.min(FADE_AWAY_TICKS) as f32 / FADE_AWAY_TICKS as f32
    }

    /// Whether it has faded away.
    pub(super) fn is_over(&self) -> bool {
        self.ticks >= FALL_OVER_TICKS + FADE_AWAY_TICKS
    }

    /// A creature that lies and has faded by half.
    #[cfg(test)]
    pub(crate) fn half_gone() -> Self {
        Self {
            ticks: FALL_OVER_TICKS + FADE_AWAY_TICKS / 2,
        }
    }
}

/// A creature that lives: not one that is dying or whose surroundings are not
/// loaded.
pub type Living = (Without<Dying>, Without<Asleep>);

/// One tick of air. A creature of the land whose head is under water runs out
/// of air and drowns as the player does; a creature of the water that is out of
/// it for long dies.
pub(super) fn breathe<W: CreatureWorld>(
    world: Res<W>,
    mut breaths: Breaths,
    mut creatures: Query<(&Creature, &CreatureBody, &mut Vitals, &mut Health), Living>,
) {
    for (creature, body, mut vitals, mut health) in &mut creatures {
        if !kind(creature.kind).is_some_and(|kind| kind.swims) {
            // Its head is under water once the top of it is.
            let top = body.feet + Vec3::Y * body.form.height;
            let under_water = world.eye_in_water(top);
            let target = Target::Creature;
            breaths.tick(&mut vitals.air, under_water, target, &mut health);
        } else if squares_in(body.creature_box()).any(|pos| world.is_water(pos)) {
            vitals.out_of_water = 0;
        } else {
            vitals.out_of_water = vitals.out_of_water.saturating_add(1);
            if breaths.dies_out_of_water(vitals.out_of_water) {
                health.points = 0.0;
            }
        }
    }
}

/// A creature, where it is and its health.
type Being = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    &'static mut Vitals,
    &'static mut Health,
);

/// One tick of the health of every creature: one that lost health shows it and
/// cries out, one with none left starts to die, and a hurt one heals.
pub(super) fn live(
    mut commands: Commands,
    mut script: NonSendMut<CreatureLifeScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut creatures: Query<Being, Living>,
    mut dying: Query<(&mut Dying, &mut Vitals), Without<Asleep>>,
    mut events: MessageWriter<CreatureDid>,
) {
    for (mut dying, mut vitals) in &mut dying {
        dying.tick();
        vitals.hurt = vitals.hurt.saturating_sub(1);
    }
    for (entity, creature, body, mut vitals, mut health) in &mut creatures {
        let hurt = vitals.notice(health.points);
        let event = if health.is_gone() {
            // One that was fading in daylight is dead now, and leaves its
            // drops.
            commands
                .entity(entity)
                .insert(Dying::default())
                .remove::<Fading>();
            CreatureEvent::Death
        } else {
            vitals.heal(&mut health, |ticks| {
                answer(script.heal(ticks), &mut messages)
            });
            if !hurt {
                continue;
            }
            CreatureEvent::Hurt
        };
        events.write(CreatureDid {
            kind: creature.kind,
            event,
            at: body.feet + Vec3::Y * body.form.height,
        });
    }
}

/// Removes every creature that has faded away after its death. The player has
/// health too, but is not a creature: the player dies and returns instead
/// (`specification/PLAYER.md`, Death and return).
pub(super) fn remove_dead(mut commands: Commands, dying: Query<(Entity, &Dying), With<Creature>>) {
    for (creature, dying) in &dying {
        if dying.is_over() {
            commands.entity(creature).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::WATER_ID;
    use crate::creatures::body::Steering;
    use crate::creatures::creature;
    use crate::creatures::kinds::{COW, FISH, GLOOMER, WOLF, all};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, creatures, put};

    const ON_THE_GRASS: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    fn wait(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    /// The health of `creature`; `None` once it is removed.
    fn health(app: &App, creature: Entity) -> Option<f32> {
        app.world()
            .get::<Health>(creature)
            .map(|health| health.points)
    }

    fn set_health(app: &mut App, creature: Entity, points: f32) {
        if let Some(mut health) = app.world_mut().get_mut::<Health>(creature) {
            health.points = points;
        }
    }

    /// Water four blocks deep around the middle of the meadow.
    fn flood(app: &mut App) {
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for y in 65..69 {
            for z in -2..=2 {
                for x in -2..=2 {
                    meadow.put(IVec3::new(x, y, z), WATER_ID);
                }
            }
        }
    }

    #[test]
    fn every_kind_starts_with_the_health_of_the_game_spec() {
        // game-mechanics/CREATURES.md, Creatures: health; Horses and boats.
        let table = [
            ("cow", 10.0),
            ("pig", 10.0),
            ("sheep", 8.0),
            ("chicken", 4.0),
            ("wolf", 8.0),
            ("gloomer", 20.0),
            ("murkling", 12.0),
            ("cackler", 16.0),
            ("archer", 16.0),
            ("fish", 4.0),
            ("horse", 20.0),
            // game-mechanics/BIRDS.md, Kinds.
            ("sparrow", 2.0),
            ("blue_tit", 2.0),
            ("robin", 2.0),
            ("blackbird", 2.0),
            ("owl", 4.0),
        ];
        assert_eq!(table.len(), all().len());
        for (name, points) in table {
            let kind = kind(&format!("wanderlands:creature:{name}"));
            let health = kind.map(|kind| creature(kind, false, ON_THE_GRASS, 0.0).4.points);
            assert_eq!(health, Some(points), "{name}");
        }
    }

    #[test]
    fn a_creature_that_loses_health_shows_it_for_half_a_second() {
        // game-mechanics/CREATURES.md, Hurt and death: 10 ticks.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &COW, ON_THE_GRASS);
        app.update();
        set_health(&mut app, cow, 9.0);
        let mut shown = 0;
        for _ in 0..30 {
            app.update();
            let vitals = app.world().get::<Vitals>(cow);
            shown += u32::from(vitals.is_some_and(Vitals::is_hurt));
        }
        assert_eq!(shown, 10);
    }

    #[test]
    fn a_hurt_creature_gets_back_a_point_every_eight_seconds_up_to_its_maximum() {
        // game-mechanics/CREATURES.md, Health and air: 160 ticks a point.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &COW, ON_THE_GRASS);
        set_health(&mut app, cow, 8.5);
        wait(&mut app, 159);
        assert_eq!(health(&app, cow), Some(8.5));
        wait(&mut app, 1);
        assert_eq!(health(&app, cow), Some(9.5));
        wait(&mut app, 160);
        assert_eq!(health(&app, cow), Some(10.0), "never above the maximum");
    }

    #[test]
    fn a_creature_under_water_drowns_once_its_air_is_gone() {
        // game-mechanics/CREATURES.md, Health and air: 15 seconds, then as the
        // player (game-mechanics/PLAYER.md: 2 points in the tick the air runs
        // out, and every 20 ticks).
        let mut app = app_in_the_meadow();
        flood(&mut app);
        let cow = put(&mut app, &COW, ON_THE_GRASS);
        wait(&mut app, 299);
        assert_eq!(health(&app, cow), Some(10.0));
        wait(&mut app, 1);
        assert_eq!(health(&app, cow), Some(8.0));
        wait(&mut app, 80);
        assert!(app.world().get::<Dying>(cow).is_some(), "it drowns");
    }

    #[test]
    fn a_creature_with_its_head_above_the_water_does_not_drown() {
        // specification/MOBS.md, Air. A cow is 1.4 high, the water 1.
        let mut app = app_in_the_meadow();
        app.world_mut()
            .resource_mut::<Meadow>()
            .put(IVec3::new(0, 65, 0), WATER_ID);
        let cow = put(&mut app, &COW, ON_THE_GRASS);
        wait(&mut app, 400);
        assert_eq!(health(&app, cow), Some(10.0));
    }

    #[test]
    fn a_fish_dies_after_eight_seconds_out_of_the_water_and_never_in_it() {
        // game-mechanics/CREATURES.md, Health and air; specification/MOBS.md,
        // Health and death.
        let mut app = app_in_the_meadow();
        flood(&mut app);
        let swims = put(&mut app, &FISH, Vec3::new(0.5, 66.0, 0.5));
        let ashore = put(&mut app, &FISH, Vec3::new(9.5, 65.0, 0.5));
        wait(&mut app, 159);
        assert_eq!(health(&app, ashore), Some(4.0));
        wait(&mut app, 1);
        assert_eq!(health(&app, ashore), Some(0.0));
        wait(&mut app, 400);
        assert_eq!(health(&app, swims), Some(4.0));
    }

    #[test]
    fn a_creature_with_no_health_falls_over_for_a_second_and_fades_for_another() {
        // game-mechanics/CREATURES.md, Hurt and death: 20 ticks and 20 ticks.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &COW, ON_THE_GRASS);
        set_health(&mut app, cow, 0.0);
        app.update();
        let look = |app: &App| {
            app.world()
                .get::<Dying>(cow)
                .map(|dying| (dying.fallen(1.0), dying.shows()))
        };
        assert_eq!(look(&app), Some((0.0, 1.0)), "it stands");
        wait(&mut app, 10);
        assert_eq!(look(&app), Some((0.5, 1.0)), "it falls");
        wait(&mut app, 10);
        assert_eq!(look(&app), Some((1.0, 1.0)), "it lies");
        wait(&mut app, 10);
        assert_eq!(look(&app), Some((1.0, 0.5)), "it fades");
        wait(&mut app, 9);
        assert_eq!(creatures(&mut app), 1);
        wait(&mut app, 1);
        assert_eq!(creatures(&mut app), 0, "it is gone");
    }

    #[test]
    fn a_dying_creature_neither_walks_nor_heals() {
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &COW, ON_THE_GRASS);
        app.world_mut()
            .entity_mut(cow)
            .insert(Steering::walk(Vec2::X, 2.0));
        set_health(&mut app, cow, 0.0);
        app.update();
        let feet = |app: &App| app.world().get::<CreatureBody>(cow).map(|body| body.feet);
        let died_at = feet(&app);
        wait(&mut app, 30);
        assert_eq!(feet(&app), died_at);
        assert_eq!(health(&app, cow), Some(0.0));
    }

    #[test]
    fn a_creature_cries_out_when_it_is_hurt_and_once_when_it_dies() {
        // specification/SOUND.md, Which events make a sound, Creatures.
        let mut app = app_in_the_meadow();
        let wolf = put(&mut app, &WOLF, ON_THE_GRASS);
        let heard = |app: &mut App| {
            let mut heard = Vec::new();
            for _ in 0..30 {
                app.update();
                let mut sounds = app.world_mut().resource_mut::<Messages<CreatureDid>>();
                heard.extend(sounds.drain().map(|sound| (sound.kind, sound.event)));
            }
            heard
        };
        assert_eq!(heard(&mut app), []);
        set_health(&mut app, wolf, 5.0);
        assert_eq!(heard(&mut app), [(WOLF.id, CreatureEvent::Hurt)]);
        set_health(&mut app, wolf, 0.0);
        assert_eq!(heard(&mut app), [(WOLF.id, CreatureEvent::Death)]);
    }

    #[test]
    fn a_hostile_creature_that_dies_as_it_fades_in_daylight_dies_like_any_other() {
        // specification/MOBS.md, Where creatures vanish: only death gives
        // drops, so its dying is not cut short.
        let mut app = app_in_the_meadow();
        app.insert_resource(crate::difficulty::Difficulty::Hard);
        app.world_mut()
            .spawn(crate::player::movement::Body::at(ON_THE_GRASS, 0.0));
        app.insert_resource(crate::creatures::draws::CreatureDraws::of(
            crate::worldgen::WorldSeed::chosen(7),
        ));
        app.world_mut().resource_mut::<Meadow>().loaded = 16;
        let gloomer = put(&mut app, &GLOOMER, Vec3::new(3.5, 65.0, 0.5));
        app.world_mut()
            .entity_mut(gloomer)
            .insert(Fading::half_gone());
        set_health(&mut app, gloomer, 0.0);
        wait(&mut app, 40);
        assert!(app.world().get::<Dying>(gloomer).is_some());
        assert!(app.world().get::<Fading>(gloomer).is_none());
    }

    #[test]
    fn health_that_is_gone_removes_nothing_that_is_no_creature() {
        // specification/PLAYER.md, Death and return: the player dies and
        // returns, so the player's health running out does not remove the
        // player.
        let mut app = app_in_the_meadow();
        let player = app.world_mut().spawn(Health::of(0.0)).id();
        wait(&mut app, 60);
        assert!(app.world().get_entity(player).is_ok());
    }
}

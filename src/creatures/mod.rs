//! Creatures: their kinds, their bodies and their health
//! (`specification/MOBS.md`). Other areas find a creature by its components:
//! the player points at its hit box and hits it, the highlight outlines that
//! box and drawing gives it a look.
//!
//! Not here yet: creatures do not walk, look about, make a sound, attack,
//! breed, are not tamed and are not saved (issue #76): leaving a world ends
//! them. A creature of the land in water sinks instead of swimming.

pub mod body;
pub mod ground;
pub mod health;
pub mod kinds;
pub mod summon;

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::player::fall::{Fall, fall_damage};
use body::{CreatureBody, squares_in};
use ground::CreatureWorld;
use health::remove_dead;
use kinds::{CreatureKind, kind};

/// A creature, of the kind with this full id.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Creature {
    pub kind: &'static str,
    /// Whether it is young.
    pub young: bool,
}

/// Marks a creature in a part of the world that is not loaded: it stands
/// still and is not shown until its chunk is loaded again.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asleep;

/// What a creature is made of. It ends with the player's stay in the world.
pub type CreatureBundle = (
    Creature,
    CreatureBody,
    Health,
    Fall,
    DespawnOnExit<AppState>,
);

/// A creature of `kind`, `young` or grown, standing with its feet at `feet`
/// and facing `yaw`, with the full health of its kind.
pub fn creature(kind: &CreatureKind, young: bool, feet: Vec3, yaw: f32) -> CreatureBundle {
    (
        Creature {
            kind: kind.id,
            young,
        },
        CreatureBody::at(kind.form(young), feet, yaw),
        Health::of(kind.health),
        Fall::at(feet.y),
        DespawnOnExit(AppState::InGame),
    )
}

/// Removes creatures whose health is gone, during play: while the in-game
/// menu is open the world is paused.
pub struct CreaturesPlugin;

impl Plugin for CreaturesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, remove_dead.run_if(playing));
    }
}

/// The creatures in the world `W`: they are summoned into it, and stand and
/// fall on its blocks. The world area adds it for the world it shows.
pub struct CreatureLifePlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for CreatureLifePlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: CreatureWorld> Plugin for CreatureLifePlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_message::<summon::SummonCreature>().add_systems(
            FixedUpdate,
            (
                wake_and_sleep::<W>,
                stand_and_fall::<W>,
                summon::summon::<W>,
            )
                .chain()
                .run_if(playing)
                .run_if(resource_exists::<W>),
        );
    }
}

/// Puts the creatures whose surroundings are no longer loaded to sleep, and
/// wakes those whose surroundings are loaded again.
fn wake_and_sleep<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    creatures: Query<(Entity, &CreatureBody, Has<Asleep>)>,
) {
    for (creature, body, asleep) in &creatures {
        let area = body.creature_box();
        let (low, high) = (area.min.floor().as_ivec3(), area.max.floor().as_ivec3());
        let loaded = [low, high, low.with_x(high.x), low.with_z(high.z)]
            .into_iter()
            .all(|corner| world.is_loaded(corner));
        match (loaded, asleep) {
            (true, true) => {
                commands.entity(creature).remove::<Asleep>();
            }
            (false, false) => {
                commands.entity(creature).insert(Asleep);
            }
            _ => {}
        }
    }
}

/// One tick of every creature's body: it stands on the blocks under it or
/// falls, and a long fall hurts it by the player's rule
/// (`game-mechanics/CREATURES.md`, Friendly creatures and wolves, Moving).
fn stand_and_fall<W: CreatureWorld>(
    world: Res<W>,
    mut creatures: Query<(&Creature, &mut CreatureBody, &mut Fall, &mut Health), Without<Asleep>>,
) {
    for (creature, mut body, mut fall, mut health) in &mut creatures {
        let swims = kind(creature.kind).is_some_and(|kind| kind.swims);
        let wet = squares_in(body.creature_box()).any(|pos| world.is_water(pos));
        let landed = body.tick(swims, wet, |pos| world.collision(pos));
        let fallen = fall.follow(body.feet.y, landed, wet);
        let amount = fall_damage(fallen);
        if amount > 0.0 {
            health.take(
                Target::Creature,
                Damage {
                    source: Source::Fall,
                    amount,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use crate::tick::{TICK, TICKS_PER_SECOND};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    /// A world of ground up to level 64, loaded within `loaded` blocks of
    /// its middle.
    #[derive(Resource)]
    pub(super) struct Meadow {
        pub loaded: i32,
    }

    impl Default for Meadow {
        fn default() -> Self {
            Self { loaded: 64 }
        }
    }

    impl crate::player::ground::Ground for Meadow {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.is_loaded(pos) && pos.y <= 64
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    impl CreatureWorld for Meadow {
        fn is_loaded(&self, pos: IVec3) -> bool {
            pos.x.abs().max(pos.z.abs()) < self.loaded
        }
    }

    /// A test app in play in a meadow, one tick for each update.
    fn app_in_the_meadow() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .init_resource::<Meadow>()
            .add_plugins((CreaturesPlugin, CreatureLifePlugin::<Meadow>::default()));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn set_pause(app: &mut App, pause: PauseState) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(pause);
        app.update();
    }

    fn put(app: &mut App, kind: &CreatureKind, feet: Vec3) -> Entity {
        app.world_mut().spawn(creature(kind, false, feet, 0.0)).id()
    }

    fn creatures(app: &mut App) -> usize {
        let mut creatures = app.world_mut().query::<&Creature>();
        creatures.iter(app.world()).count()
    }

    fn feet_of(app: &App, creature: Entity) -> Option<Vec3> {
        app.world()
            .get::<CreatureBody>(creature)
            .map(|body| body.feet)
    }

    fn put_dying(app: &mut App) {
        let dying = put(app, &kinds::TEST_CUBE, Vec3::new(0.5, 65.0, 0.5));
        app.world_mut().entity_mut(dying).insert(Health::of(0.0));
    }

    #[test]
    fn a_creature_with_no_health_stays_while_the_in_game_menu_is_open() {
        // The operator's decision for this step of issue #32: the world is
        // exactly as it was while the menu is open.
        let mut app = app_in_the_meadow();
        set_pause(&mut app, PauseState::Paused);
        put_dying(&mut app);
        app.update();
        app.update();
        assert_eq!(creatures(&mut app), 1, "nothing is removed behind the menu");
    }

    #[test]
    fn a_creature_with_no_health_is_removed_after_the_in_game_menu_closes() {
        let mut app = app_in_the_meadow();
        set_pause(&mut app, PauseState::Paused);
        put_dying(&mut app);
        app.update();
        set_pause(&mut app, PauseState::Playing);
        app.update();
        assert_eq!(creatures(&mut app), 0);
    }

    #[test]
    fn a_long_fall_hurts_a_creature_as_it_hurts_the_player() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves, Moving;
        // game-mechanics/PLAYER.md: 1 point for each block beyond 3.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 70.0, 0.5));
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(feet_of(&app, cow), Some(Vec3::new(0.5, 65.0, 0.5)));
        let left = app.world().get::<Health>(cow).map(|health| health.points);
        assert_eq!(left, Some(kinds::COW.health - 2.0));
    }

    #[test]
    fn a_creature_where_the_world_is_not_loaded_waits_there() {
        // specification/MOBS.md: friendly creatures stay in the world. The
        // ground of a part that is not loaded is not there to hold them.
        let mut app = app_in_the_meadow();
        let feet = Vec3::new(40.5, 65.0, 0.5);
        let cow = put(&mut app, &kinds::COW, feet);
        app.world_mut().resource_mut::<Meadow>().loaded = 16;
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(feet_of(&app, cow), Some(feet));
        assert!(app.world().get::<Asleep>(cow).is_some());
        app.world_mut().resource_mut::<Meadow>().loaded = 64;
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(feet_of(&app, cow), Some(feet), "its ground is back");
        assert!(app.world().get::<Asleep>(cow).is_none());
    }

    #[test]
    fn a_summoned_creature_is_in_the_world_until_the_player_leaves_it() {
        let mut app = app_in_the_meadow();
        app.world_mut().write_message(summon::SummonCreature {
            kind: kinds::HORSE.id.to_owned(),
            young: true,
            feet: Vec3::new(2.5, 65.0, 2.5),
            yaw: 1.0,
        });
        app.update();
        app.update();
        assert_eq!(creatures(&mut app), 1);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert_eq!(creatures(&mut app), 0, "it does not outlast the world");
    }
}

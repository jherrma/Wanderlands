//! The player's death and return (`specification/PLAYER.md`, Death and
//! return). When the player's health runs out, the death screen opens
//! (`crate::menu::death_screen`) and the player's items are dropped where
//! they died (`crate::inventory::drops`). Returning puts the player at their
//! spawn point, the bed they used last ([`BedSpawn`]) or else the world's
//! own, or at the world's own although a bed holds theirs, when they choose
//! that. They have full health, a full hunger bar and full air, and are neither
//! poisoned nor burning. For a short time after that nothing hurts them, and
//! they cannot start burning or be poisoned ([`Health::safe_for`]). All of this
//! is decided by the script `data/scripts/core/returning.lua`
//! ([`ReturningScript`]), and carried out here.
//!
//! The land at the spawn point may have been unloaded while the player was
//! away, and which place there is free shows only on the land. So the return
//! has two steps: the player goes to the spawn point ([`return_to_world`]),
//! chunk streaming makes the land around them, and then they arrive at the
//! place picked on it ([`arrive`]), all in one frame. While the in-game menu
//! pauses the world no land is made, so they arrive once play goes on. They
//! arrive in a later frame only when no bed turns out to be there, and they
//! go on to the world's original spawn point, or when the search around that
//! one (`super::start_place`) goes on to another chunk.

use bevy::prelude::*;

use crate::app_state::InGameOverlay;
use crate::combat::burning::Burning;
use crate::combat::damage::Health;
use crate::falling::hurt::Buried;
use crate::messages::{MessageLog, ToldAway};
use crate::scripting::returning::ReturningScript;
use crate::scripting::stopped::answer;

use super::air::PlayerAir;
use super::eyes::EyesUnder;
use super::fall::Fall;
use super::ground::Ground;
use super::hunger::PlayerHunger;
use super::input::KeyPresses;
use super::local::LocalPlayer;
use super::movement::Body;
use super::poisoning::Poisoning;
use super::return_place::{self, Arrival};
use super::screens::{OpenScreen, Screens};
use super::spawn::{BED_GONE, BedSpawn};
use super::start_place::{Found, Search};
use super::view::PreviousFeet;

/// The dead `player` asks to return to the world: a button of the death screen
/// sends it.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReturnToWorld {
    pub player: Entity,
    pub to: ReturnTo,
}

/// Where a dead player asks to return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnTo {
    /// At their spawn point.
    AtSpawnPoint,
    /// At the world's original spawn point, also when a bed holds theirs. The
    /// bed goes on holding it.
    AtWorldStart,
}

/// This dead player is back in the world, at the place they chose to return
/// at. They did not walk there.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Returned(pub Entity);

/// The return to the world, so that chunk streaming can follow the player to
/// the spawn point in the same frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReturnsToWorld;

/// The player arrives in the world, after chunk streaming has made the land
/// around the spawn point.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Arrives;

/// The player is on the way back into the world. Until they arrive, no tick
/// moves or hears them: the places they are put at on the way are only for
/// the land there to be made.
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) enum Returning {
    /// To the bed that has a square here.
    ToBed(IVec3),
    /// To the good place nearest to the world's original spawn point.
    ToStart(Search),
}

/// Each player whose health ran out dies: the death screen opens for them.
pub(super) fn die(players: Query<(Entity, &Health), With<Body>>, mut screens: Screens) {
    for (player, health) in &players {
        if health.is_gone() && screens.screen(player) != InGameOverlay::Death {
            screens.open(player, InGameOverlay::Death);
        }
    }
}

/// Sends each dead player who asked to return to the spawn point they chose in
/// the world `G`, still dead, so that the land there is made. They [`arrive`]
/// there once it is.
pub(super) fn return_to_world<G: Ground>(
    mut commands: Commands,
    mut asked: MessageReader<ReturnToWorld>,
    shown: Res<G>,
    mut players: Query<PlayerToReturn, Without<Returning>>,
    mut script: NonSendMut<ReturningScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    // Of several wishes of a player the last one counts.
    let mut wishes: Vec<ReturnToWorld> = Vec::new();
    for &wish in asked.read() {
        wishes.retain(|earlier| earlier.player != wish.player);
        wishes.push(wish);
    }
    for ReturnToWorld { player, to } in wishes {
        let Ok((open, spawn, mut body, mut previous)) = players.get_mut(player) else {
            continue;
        };
        if open.screen() != InGameOverlay::Death {
            continue;
        }
        let bed = spawn.and_then(|spawn| spawn.bed());
        let wants_start = to == ReturnTo::AtWorldStart;
        let at_bed = script.returns_at_bed(bed.is_some(), wants_start);
        let at_bed = answer(at_bed, &mut messages) == Some(true);
        let bed = bed.filter(|_| at_bed);
        let (feet, returning) = if let Some(bed) = bed {
            (bed.as_vec3(), Returning::ToBed(bed))
        } else {
            let start = shown.start_feet();
            let good = answer(script.good_place(), &mut messages);
            (start, Returning::ToStart(Search::from(start, good)))
        };
        *body = Body::at(feet, 0.0);
        previous.0 = feet;
        commands.entity(player).insert(returning);
    }
}

/// The open screen of a player, their spawn point, and where they and the camera are.
type PlayerToReturn = (
    &'static OpenScreen,
    Option<&'static BedSpawn>,
    &'static mut Body,
    &'static mut PreviousFeet,
);

/// Lets the player who returns arrive at a place of the spawn point they chose
/// in the world `G`, with the health, food and air the script gives them, and
/// closes the death screen. For a short time from now on nothing hurts them. At
/// a bed without any room, or at a blocked original spawn point with no good
/// place in reach, they arrive inside blocks, and are hurt there once that time
/// is over (`specification/PLAYER.md`, Death and return, Spawn point).
pub(super) fn arrive<G: Ground>(
    mut commands: Commands,
    (mut returned, mut told_away): (MessageWriter<Returned>, MessageWriter<ToldAway>),
    shown: Res<G>,
    mut players: Query<ReturningPlayer>,
    mut screens: Screens,
    mut script: NonSendMut<ReturningScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    for (
        (player, own),
        mut returning,
        mut at,
        mut health,
        mut fall,
        hunger,
        air,
        poisoning,
        burning,
        mut previous,
        mut presses,
        eyes,
        spawn,
    ) in &mut players
    {
        let found = match &mut *returning {
            Returning::ToBed(bed) => {
                match return_place::at_bed(&*shown, &shown.bed_squares(*bed)) {
                    Some(arrival) => Found::Place(arrival),
                    // The land shows that no bed is there, as in a damaged
                    // save.
                    None => {
                        let start = shown.start_feet();
                        let good = answer(script.good_place(), &mut messages);
                        *returning = Returning::ToStart(Search::from(start, good));
                        Found::NextChunk(Body::at(start, 0.0))
                    }
                }
            }
            Returning::ToStart(search) => search.look(&*shown),
        };
        let Arrival { body, inside } = match found {
            Found::Place(arrival) => arrival,
            // The land there is made in the next frame.
            Found::NextChunk(body) => {
                *at = body;
                previous.0 = body.feet;
                continue;
            }
        };
        if inside {
            commands.entity(player).insert(Buried::around(&body));
        }
        commands.entity(player).remove::<Returning>();
        *at = body;
        if let Some(mut spawn) = spawn
            && *spawn == BedSpawn::Gone
        {
            *spawn = BedSpawn::None;
            let text = BED_GONE;
            // The log is that of the player at this computer.
            if !own {
                told_away.write(ToldAway { player, text });
            } else if let Some(messages) = &mut messages {
                messages.post(text);
            }
        }
        let safe = answer(script.safe(), &mut messages).unwrap_or_default();
        let has = answer(script.has(), &mut messages).unwrap_or_default();
        *health = Health::of(has.health).safe_for(safe);
        *fall = Fall::at(body.feet.y);
        if let Some(mut hunger) = hunger {
            *hunger = has.hunger;
        }
        if let Some(mut air) = air {
            *air = has.air;
        }
        if let Some(mut poisoning) = poisoning.filter(|_| !has.poisoned) {
            *poisoning = poisoning.cured();
        }
        if let Some(mut burning) = burning.filter(|_| !has.burns) {
            *burning = Burning::default();
        }
        previous.0 = body.feet;
        returned.write(Returned(player));
        *presses = KeyPresses::default();
        if let Some(mut eyes) = eyes {
            // The eyes leave no water on the way from the death site.
            *eyes = EyesUnder::default();
        }
        screens.open(player, InGameOverlay::None);
    }
}

/// The player, where they return at, and what arriving in the world resets
/// on them.
type ReturningPlayer = (
    (Entity, Has<LocalPlayer>),
    &'static mut Returning,
    &'static mut Body,
    &'static mut Health,
    &'static mut Fall,
    Option<&'static mut PlayerHunger>,
    Option<&'static mut PlayerAir>,
    Option<&'static mut Poisoning>,
    Option<&'static mut Burning>,
    &'static mut PreviousFeet,
    &'static mut KeyPresses,
    Option<&'static mut EyesUnder>,
    Option<&'static mut BedSpawn>,
);

#[cfg(test)]
mod tests {
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;
    use std::time::Duration;

    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::combat::damage::{Damage, Source, Target};
    use crate::modes::GameMode;
    use crate::player::testing::OwnPlayer;
    use crate::player::{GroundPlugin, PlayerPlugin};
    use crate::world::simulation::{ChunkDistance, DistanceSettings};
    use crate::world::streaming::{ChunkStreamingPlugin, KeepsNothing, MadeWorld, chunk_of_feet};
    use crate::worldgen::WorldSeed;

    /// A test world: solid at level 64 and below, everywhere, and under deep
    /// water west of [`SHORE`].
    #[derive(Resource, Default)]
    struct Floor;

    const SHORE: f32 = -100.0;

    impl Ground for Floor {
        fn is_solid(&self, pos: IVec3) -> bool {
            pos.y <= 64
        }

        fn eye_in_water(&self, eye: Vec3) -> bool {
            eye.x < SHORE
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    /// A test app in the made world, with chunk streaming, the player
    /// standing at its spawn point.
    fn app_in_the_made_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                50,
            )))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(DistanceSettings {
                simulation: ChunkDistance::of_chunks(9),
                view: ChunkDistance::of_chunks(9),
            })
            .insert_resource(MadeWorld::new_world(WorldSeed::chosen(9)))
            .add_plugins((
                PlayerPlugin,
                crate::player::local::OwnInputPlugin,
                GroundPlugin::<MadeWorld>::default(),
                ChunkStreamingPlugin::<KeepsNothing>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// Where the player died in the tests: away from the spawn point.
    const DIED_AT: Vec3 = Vec3::new(20.5, 65.0, -7.5);

    /// A test app in the world, the player standing on the ground.
    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                50,
            )))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<Floor>()
            .add_plugins((
                PlayerPlugin,
                crate::player::local::OwnInputPlugin,
                GroundPlugin::<Floor>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn overlay(app: &App) -> InGameOverlay {
        *app.world().resource::<State<InGameOverlay>>().get()
    }

    fn player(app: &mut App) -> (Body, Health, Option<PlayerHunger>) {
        let mut players = app
            .world_mut()
            .query::<(&Body, &Health, Option<&PlayerHunger>)>();
        let found: Vec<_> = players
            .iter(app.world())
            .map(|(body, health, hunger)| (*body, *health, hunger.copied()))
            .collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    /// Hurts the player to `points` of health, standing at [`DIED_AT`] with
    /// a hunger bar of 3, 5 saturation, 100 units of exhaustion and 40 units
    /// of air, and lets two updates pass.
    fn hurt_to(app: &mut App, points: f32) {
        let mut players = app.world_mut().query::<(
            &mut Body,
            &mut Health,
            &mut PlayerHunger,
            &mut Fall,
            &mut PreviousFeet,
            &mut PlayerAir,
        )>();
        for (mut body, mut health, mut hunger, mut fall, mut previous, mut air) in
            players.iter_mut(app.world_mut())
        {
            *body = Body::at(DIED_AT, 1.0);
            health.points = points;
            hunger.points = 3;
            hunger.saturation = 5;
            hunger.exhaustion = 100;
            air.units = 40;
            *fall = Fall::at(DIED_AT.y);
            previous.0 = DIED_AT;
        }
        app.update();
        app.update();
    }

    /// A test app whose player has died.
    fn app_with_a_dead_player() -> App {
        let mut app = app_in_the_world();
        hurt_to(&mut app, 0.0);
        app
    }

    fn return_to_the_world(app: &mut App) {
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        app.update();
        app.update();
    }

    #[test]
    fn a_player_whose_health_runs_out_sees_the_death_screen() {
        // specification/PLAYER.md, Health: when health runs out, the player
        // dies; Death and return: they see that they died.
        let app = app_with_a_dead_player();
        assert_eq!(overlay(&app), InGameOverlay::Death);
    }

    #[test]
    fn a_player_with_health_left_lives_on() {
        // specification/PLAYER.md, Health: the player dies only when health
        // runs out.
        let mut app = app_in_the_world();
        hurt_to(&mut app, 0.5);
        assert_eq!(overlay(&app), InGameOverlay::None);
    }

    #[test]
    fn returning_puts_the_player_at_the_spawn_point() {
        // specification/PLAYER.md, Death and return: the player returns at
        // their spawn point.
        let mut app = app_with_a_dead_player();
        return_to_the_world(&mut app);
        let (body, _, _) = player(&mut app);
        assert_eq!(body.feet, Floor.start_feet());
    }

    #[test]
    fn returning_gives_full_health() {
        // specification/PLAYER.md, Death and return.
        let mut app = app_with_a_dead_player();
        return_to_the_world(&mut app);
        let (_, health, _) = player(&mut app);
        assert_eq!(health.points, 20.0);
    }

    #[test]
    fn nothing_hurts_a_player_for_5_seconds_after_returning() {
        // specification/PLAYER.md, Death and return: for a short time after
        // returning nothing can hurt the player; game-mechanics/PLAYER.md,
        // Player: death and return: 5 seconds, which are 100 ticks.
        let mut app = app_with_a_dead_player();
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        app.update();
        let hit = Damage {
            source: Source::Hit,
            amount: 1.0,
        };
        // Each update is a tick.
        let first = (1..=200).find(|_| {
            app.update();
            let mut players = app.world_mut().query::<&mut Health>();
            players
                .iter_mut(app.world_mut())
                .any(|mut health| health.take(Target::Player(GameMode::Survival), hit))
        });
        assert_eq!(first, Some(100), "the first tick in which a hit hurts");
    }

    #[test]
    fn returning_gives_a_full_hunger_bar() {
        // specification/PLAYER.md, Death and return;
        // specification/FOOD-AND-HUNGER.md.
        let mut app = app_with_a_dead_player();
        return_to_the_world(&mut app);
        let (_, _, hunger) = player(&mut app);
        assert_eq!(hunger.map(|hunger| hunger.points), Some(20));
    }

    #[test]
    fn returning_gives_full_air() {
        // specification/PLAYER.md, Death and return: the player returns with
        // full air.
        let mut app = app_with_a_dead_player();
        return_to_the_world(&mut app);
        let mut airs = app.world_mut().query::<&PlayerAir>();
        let found: Vec<_> = airs.iter(app.world()).copied().collect();
        assert_eq!(found, [PlayerAir::default()]);
    }

    #[test]
    fn a_player_who_returns_is_no_longer_poisoned() {
        // specification/PLAYER.md, Death and return: returning takes away
        // poisoning.
        let mut app = app_with_a_dead_player();
        let mut players = app.world_mut().query::<&mut Poisoning>();
        for mut poisoning in players.iter_mut(app.world_mut()) {
            poisoning.left = 60;
        }
        return_to_the_world(&mut app);
        let mut players = app.world_mut().query::<&Poisoning>();
        let left: Vec<_> = players.iter(app.world()).map(|p| p.left).collect();
        assert_eq!(left, [0]);
    }

    #[test]
    fn a_player_who_returns_no_longer_burns() {
        // specification/PLAYER.md, Death and return: returning takes away
        // burning.
        let mut app = app_with_a_dead_player();
        let mut players = app.world_mut().query::<&mut Burning>();
        for mut burning in players.iter_mut(app.world_mut()) {
            burning.left = 200;
        }
        return_to_the_world(&mut app);
        let mut players = app.world_mut().query::<&Burning>();
        let left: Vec<_> = players.iter(app.world()).map(|b| b.left).collect();
        assert_eq!(left, [0]);
    }

    #[test]
    fn a_player_returns_alive_when_the_script_is_broken() {
        // AGENTS.md rule 28. No spec says what they have then: here it is what
        // a new player has.
        let mut app = app_with_a_dead_player();
        let broken = ReturningScript::of("this is not lua");
        app.world_mut().insert_non_send(broken);
        return_to_the_world(&mut app);
        let (body, health, hunger) = player(&mut app);
        assert_eq!((body.feet, health.points), (Floor.start_feet(), 20.0));
        assert_eq!(hunger.map(|hunger| hunger.points), Some(20));
        assert_eq!(overlay(&app), InGameOverlay::None);
    }

    #[test]
    fn a_player_who_returns_has_what_the_script_gives() {
        // AGENTS.md rule 62.
        let mut app = app_with_a_dead_player();
        let mut players = app.world_mut().query::<(&mut Poisoning, &mut Burning)>();
        for (mut poisoning, mut burning) in players.iter_mut(app.world_mut()) {
            (poisoning.left, burning.left) = (60, 200);
        }
        let given =
            "health = 7, hunger = 5, saturation = 2, air = 600, poisoned = true, burns = true";
        app.world_mut()
            .insert_non_send(ReturningScript::of(&format!(
                "function returns_at() return 'world_start' end
             function good_place() return 0, 0, 0, 0 end
             function safe() return 0 end
             function has() return {{ {given} }} end"
            )));
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        app.update();
        let mut players = app
            .world_mut()
            .query::<(&Health, &PlayerHunger, &PlayerAir, &Poisoning, &Burning)>();
        let found: Vec<_> = players
            .iter(app.world())
            .map(|(health, hunger, air, poisoning, burning)| {
                let food = (hunger.points, hunger.saturation);
                let goes_on = (poisoning.left > 0, burning.left > 0);
                (health.points, food, air.units, goes_on)
            })
            .collect();
        assert_eq!(found, [(7.0, (5, 2), 600, (true, true))]);
    }

    #[test]
    fn returning_closes_the_death_screen() {
        // specification/PLAYER.md, Death and return: the player can return
        // to the world.
        let mut app = app_with_a_dead_player();
        return_to_the_world(&mut app);
        assert_eq!(overlay(&app), InGameOverlay::None);
    }

    #[test]
    fn returning_from_far_away_stands_on_ground_that_is_made() {
        // specification/PLAYER.md, Death and return: the player returns at
        // their spawn point, which is where the player stands on the ground,
        // also when the chunks there were unloaded while the player was far
        // away.
        let mut app = app_in_the_made_world();
        let spawn = app.world().resource::<MadeWorld>().start_feet();
        let far = Vec3::new(4000.5, 120.0, 4000.5);
        let mut players = app.world_mut().query::<(&mut Body, &mut Health)>();
        for (mut body, mut health) in players.iter_mut(app.world_mut()) {
            *body = Body::at(far, 0.0);
            health.points = 0.0;
        }
        app.update();
        app.update();
        let spawn_chunk = chunk_of_feet(spawn);
        assert!(
            !app.world().resource::<MadeWorld>().is_made(spawn_chunk),
            "the spawn chunk is unloaded while the player is far away"
        );
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        app.update();
        assert!(
            app.world().resource::<MadeWorld>().is_made(spawn_chunk),
            "the spawn chunk is made in the frame of the return"
        );
        for _ in 0..5 {
            app.update();
        }
        let mut bodies = app.world_mut().query::<&Body>();
        let feet: Vec<Vec3> = bodies.iter(app.world()).map(|body| body.feet).collect();
        assert_eq!(feet, vec![spawn], "standing on the surface, not sunk in it");
    }

    #[test]
    fn returning_from_under_water_is_not_heard_as_coming_out_of_it() {
        // Our reading of specification/SOUND.md, Water: the eyes come out of
        // the water through its surface, not on the way to the spawn point.
        use crate::player::events::{PlayerDid, PlayerEvent};
        let mut app = app_in_the_world();
        let mut heard = Vec::new();
        let mut run = |app: &mut App| {
            for _ in 0..3 {
                app.update();
                heard.extend(
                    app.world_mut()
                        .resource_mut::<Messages<PlayerDid>>()
                        .drain()
                        .map(|did| did.event),
                );
            }
        };
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet.x = SHORE - 50.0;
        }
        run(&mut app);
        let mut lives = app.world_mut().query::<&mut Health>();
        for mut health in lives.iter_mut(app.world_mut()) {
            health.points = 0.0;
        }
        run(&mut app);
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        run(&mut app);
        assert_eq!(player(&mut app).0.feet, Floor.start_feet(), "returned");
        assert_eq!(heard, [PlayerEvent::EyesUnder]);
    }

    #[test]
    fn a_living_player_is_not_sent_back_to_the_spawn_point() {
        // specification/PLAYER.md, Death and return: only a dead player
        // returns.
        let mut app = app_in_the_world();
        hurt_to(&mut app, 5.0);
        return_to_the_world(&mut app);
        let (body, health, _) = player(&mut app);
        assert_eq!((body.feet, health.points), (DIED_AT, 5.0));
    }
}

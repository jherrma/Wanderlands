//! The player: a body that walks and falls in the shown world, seen from its
//! eyes. This file adds the systems of the files below to the game.

pub mod air;
pub mod breaking;
pub mod cursor;
pub mod death;
pub mod eating;
pub mod fall;
pub mod ground;
pub mod health;
pub mod hitting;
pub mod hunger;
pub mod input;
pub mod movement;
pub mod placing;
pub mod pointing;
pub mod view;

#[cfg(target_os = "macos")]
mod mac_mouse;

use std::marker::PhantomData;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::app_state::{
    AppState, InGameOverlay, OpensOverlay, PauseState, overlay_open, player_controls, playing,
};
use crate::modes::GameMode;
use crate::tick::TICKS_PER_SECOND;
use breaking::{BlockBroken, BreakProgress};
use cursor::{hold_cursor, hold_cursor_again, release_cursor};
use ground::{BlockEditor, Ground};
use input::{ForwardPresses, move_input};
use movement::{Body, tick};
use view::{MouseCounts, PointerHeld, PreviousFeet, camera_transform, look_around, place_camera};

/// The player's plugins for this build: [`PlayerPlugin`], on the web the
/// reader of the browser's pointer hold with it, and on macOS the reader of
/// the mouse's own movement. The game adds this one, and so does the test of
/// the web reader, so both register the same thing.
pub struct PlayerPlugins;

impl PluginGroup for PlayerPlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>().add(PlayerPlugin);
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let group = group.add(view::BrowserPointerPlugin::<view::WebPage>::default());
        #[cfg(target_os = "macos")]
        let group = group.add(mac_mouse::MacMousePlugin);
        group
    }
}

/// Whether `plugins` hold everything [`PlayerPlugins`] adds for this build.
/// Only the game's own test uses it, so the private readers stay private.
#[cfg(test)]
pub(crate) fn has_the_player(plugins: &PluginGroupBuilder) -> bool {
    let has = plugins.contains::<PlayerPlugin>();
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    let has = has && plugins.contains::<view::BrowserPointerPlugin<view::WebPage>>();
    #[cfg(target_os = "macos")]
    let has = has && plugins.contains::<mac_mouse::MacMousePlugin>();
    has
}

/// The player: a body seen from its eyes. The systems that read the world it
/// stands in are added by [`GroundPlugin`].
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_resource::<PointerHeld>()
            .init_resource::<MouseCounts>()
            .init_resource::<GameMode>()
            .init_resource::<BreakProgress>()
            .add_message::<BlockBroken>()
            // Eating asks for its bites to be heard (registered by the sound
            // area too, which plays them).
            .add_message::<crate::sound::play::PlayerSound>()
            // Eating fills the bar, and time makes hunger fall, an empty bar
            // hurt and a fed player heal, in the ticks of the world, which the
            // in-game menu pauses. A bar emptied in a tick starts counting
            // toward the hurt in that same tick, and a point healed is spent
            // by the next tick's exhaust.
            .add_systems(
                FixedUpdate,
                (eating::eat, hunger::exhaust, hunger::starve, hunger::heal)
                    .chain()
                    .run_if(playing),
            )
            .add_systems(OnEnter(AppState::InGame), hold_cursor)
            .add_systems(OnExit(AppState::InGame), (release_cursor, forget_progress))
            // The in-game menu gives the pointer back for its buttons, and
            // closing it holds the pointer again for play.
            .add_systems(OnEnter(PauseState::Paused), release_cursor)
            .add_systems(OnExit(PauseState::Paused), hold_cursor)
            .add_systems(
                Update,
                (
                    hold_cursor_again.run_if(playing),
                    look_around.run_if(player_controls),
                    place_camera,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
        app.add_plugins(pointing::PointingPlugin);
    }
}

/// The player in the world `G`: it starts on it, walks and falls in it,
/// points at its blocks and its creatures, and hits the creatures. The world
/// area adds it for the world it shows.
pub struct GroundPlugin<G>(PhantomData<fn() -> G>);

impl<G> Default for GroundPlugin<G> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<G: Ground> Plugin for GroundPlugin<G> {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_player::<G>)
            .add_systems(
                FixedUpdate,
                // The world, the player's body included, is paused while the
                // in-game menu is open. Breathing reads where the body ended
                // the tick, and healing comes after breathing, so that it
                // stops in the tick the air runs out. Breathing comes after
                // starving, so that a drowning hit and a starving hit in one
                // tick always land in the same order.
                (
                    move_player::<G>,
                    air::breathe::<G>.after(hunger::starve).before(hunger::heal),
                )
                    .chain()
                    .run_if(playing),
            )
            // The player dies when their health runs out, and returns to the
            // world from the death screen (`specification/PLAYER.md`).
            .add_message::<death::ReturnToWorld>()
            .add_systems(
                Update,
                (
                    death::die.run_if(playing),
                    death::return_to_world::<G>
                        .in_set(death::ReturnsToWorld)
                        .run_if(in_state(InGameOverlay::Death)),
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                note_forward_presses
                    .run_if(player_controls)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    pointing::update_pointed::<G>,
                    hitting::hit_pointed.run_if(player_controls),
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// The player breaks and places the blocks of the world `G`. The world area
/// adds it for the world it shows.
pub struct BlockEditingPlugin<G>(PhantomData<fn() -> G>);

impl<G> Default for BlockEditingPlugin<G> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<G: BlockEditor> Plugin for BlockEditingPlugin<G> {
    fn build(&self, app: &mut App) {
        app.add_message::<placing::BlockPlaced>()
            .add_systems(
                FixedUpdate,
                breaking::break_pointed::<G>.run_if(player_controls),
            )
            .add_systems(
                Update,
                placing::place_pointed::<G>
                    .after(pointing::update_pointed::<G>)
                    .in_set(OpensOverlay)
                    .run_if(player_controls),
            )
            // A right click that placing used, on a usable block or to
            // plant, starts no eating.
            .add_systems(
                Update,
                eating::start_eating
                    .after(placing::place_pointed::<G>)
                    .run_if(player_controls),
            );
    }
}

/// Breaking progress does not outlast the world it was made in.
fn forget_progress(mut progress: ResMut<BreakProgress>) {
    *progress = BreakProgress::default();
}

/// Where the player enters the world when it is not the ground's start: the
/// body a saved world puts the player back in (`specification/WORLD.md`,
/// Saves). It is used once, when the player enters.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct EnterAt(pub Body);

/// The player's health, hunger and air: what a saved world keeps of the
/// player besides the body (`specification/WORLD.md`, Saves;
/// `specification/FOOD-AND-HUNGER.md`, Hunger and Saturation;
/// `specification/FLUIDS.md`, Air under water).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vitals {
    pub health: crate::combat::damage::Health,
    pub hunger: hunger::PlayerHunger,
    pub air: air::PlayerAir,
}

/// The health, hunger and air a saved world puts the player back in; without it
/// the player enters as a new player. It is used once, when the player
/// enters.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct EnterWith(pub Vitals);

/// The sky the camera of play starts with, and its fog: the day's blue. The
/// sky then follows the time of day (`crate::render::sky`).
const DAY_SKY: Color = crate::render::sky::DAY_SKY;

fn spawn_player<G: Ground>(
    mut commands: Commands,
    shown: Res<G>,
    enter_at: Option<Res<EnterAt>>,
    enter_with: Option<Res<EnterWith>>,
) {
    let body = match enter_at {
        Some(at) => {
            commands.remove_resource::<EnterAt>();
            at.0
        }
        None => Body::at(shown.start_feet(), 0.0),
    };
    // A new player has full health, a full hunger bar, no saturation
    // (`specification/FOOD-AND-HUNGER.md`) and full air.
    let vitals = match enter_with {
        Some(with) => {
            commands.remove_resource::<EnterWith>();
            with.0
        }
        None => Vitals {
            health: health::full_health(),
            hunger: hunger::PlayerHunger::default(),
            air: air::PlayerAir::default(),
        },
    };
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(DAY_SKY),
            ..default()
        },
        // The land fades into the sky before the edge of the shown world
        // (`game-mechanics/WORLD.md`, Distance fog).
        crate::render::view_fog::edge_fog(DAY_SKY),
        body,
        vitals.health,
        fall::Fall::at(body.feet.y),
        vitals.hunger,
        vitals.air,
        ForwardPresses::default(),
        PreviousFeet(body.feet),
        camera_transform(&body, body.feet, 0.0),
    ));
}

/// Counts the presses of W as the frames report them, so that a tick sees
/// every press, even one let go again before the tick.
fn note_forward_presses(keys: Res<ButtonInput<KeyCode>>, mut players: Query<&mut ForwardPresses>) {
    for mut presses in &mut players {
        presses.see_frame(
            keys.just_pressed(KeyCode::KeyW),
            keys.pressed(KeyCode::KeyW),
        );
    }
}

/// What a tick of the body reads and changes on the player.
type MovingPlayer<'a> = (
    &'a mut Body,
    &'a mut PreviousFeet,
    &'a mut ForwardPresses,
    Option<&'a mut hunger::PlayerHunger>,
    &'a mut fall::Fall,
    &'a mut crate::combat::damage::Health,
);

fn move_player<G: Ground>(
    keys: Res<ButtonInput<KeyCode>>,
    shown: Res<G>,
    mode: Res<GameMode>,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut players: Query<MovingPlayer>,
) {
    // While an overlay such as the inventory is open, the body still falls
    // and slows down, but the keys do not move it.
    let keys_held = if overlay_open(overlay.as_deref()) {
        movement::MoveInput::default()
    } else {
        move_input(&keys)
    };
    for (mut body, mut previous, mut presses, mut hunger, mut fall, mut health) in &mut players {
        let input = movement::MoveInput {
            start_running: presses.double_pressed(),
            too_hungry_to_run: hunger
                .as_deref()
                .is_some_and(|hunger| hunger.too_low_to_run(*mode)),
            ..keys_held
        };
        previous.0 = body.feet;
        let landed = tick(&mut body, input, |pos| shown.collision(pos));
        if let Some(hunger) = hunger.as_deref_mut() {
            hunger.note_movement(&body, previous.0);
        }
        fall::hurt_by_fall(&mut fall, &mut health, *mode, &body, landed);
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::app::Plugins;
    use bevy::input::InputPlugin;
    use bevy::input::mouse::{AccumulatedMouseMotion, MouseMotion};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
    use std::any::TypeId;
    use std::collections::HashMap;
    use std::time::Duration;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::view::look;
    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::state::{BlockStates, ORIENTATION};
    use crate::items::stack::ItemStack;
    use crate::player::ground::Collision;

    /// A test world: solid at level 64 and below, everywhere.
    #[derive(Resource, Default)]
    struct Floor;

    impl Ground for Floor {
        fn is_solid(&self, pos: IVec3) -> bool {
            pos.y <= 64
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    /// How much game time each update of a test app lets pass, so that no test
    /// depends on how long it takes to run.
    const UPDATE_STEP: Duration = Duration::from_millis(75);

    /// A test app in the world whose input state the test sets directly.
    fn app_in_the_world() -> App {
        app_in_the_world_with(PlayerPlugin)
    }

    fn app_in_the_world_with<M>(player: impl Plugins<M>) -> App {
        let mut app = App::new();
        app.init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>();
        enter_the_world(app, player)
    }

    /// A test app in the world that, like the game, gets its input from the
    /// mouse and keyboard messages the window sends.
    fn app_in_the_world_with_input_messages() -> App {
        let mut app = App::new();
        app.add_plugins(InputPlugin);
        enter_the_world(app, PlayerPlugin)
    }

    fn enter_the_world<M>(mut app: App, player: impl Plugins<M>) -> App {
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .init_state::<AppState>()
            .init_resource::<Floor>()
            .add_plugins((player, GroundPlugin::<Floor>::default()));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    fn cursor(app: &mut App) -> CursorOptions {
        let mut cursors = app
            .world_mut()
            .query_filtered::<&CursorOptions, With<PrimaryWindow>>();
        let found: Vec<_> = cursors.iter(app.world()).cloned().collect();
        assert_eq!(found.len(), 1, "one primary window");
        found[0].clone()
    }

    #[test]
    fn the_camera_sits_at_the_players_eye_height() {
        let mut app = app_in_the_world();
        let mut cameras = app
            .world_mut()
            .query_filtered::<(&Body, &Transform), With<Camera3d>>();
        let found: Vec<_> = cameras.iter(app.world()).collect();
        assert_eq!(found.len(), 1, "one player camera in the world");
        let (body, transform) = found[0];
        // 1.62 blocks above the feet while standing (game-mechanics/PLAYER.md,
        // Player: movement).
        assert_eq!(transform.translation, body.feet + Vec3::new(0.0, 1.62, 0.0));
    }

    #[test]
    fn the_fog_of_play_has_the_colour_of_the_sky() {
        // game-mechanics/WORLD.md, Distance fog: the fog is always the colour
        // of the sky, so the land fades into the sky.
        let mut app = app_in_the_world();
        let mut cameras = app.world_mut().query_filtered::<(&Camera, &DistanceFog), (
            With<Body>,
            With<crate::render::view_fog::EdgeFog>,
        )>();
        let found: Vec<_> = cameras
            .iter(app.world())
            .map(|(camera, fog)| (camera.clear_color, fog.color))
            .collect();
        assert_eq!(found.len(), 1, "the player's camera has the fog of play");
        let (sky, fog) = found[0];
        assert!(
            matches!(sky, ClearColorConfig::Custom(sky) if sky == fog),
            "the fog {fog:?} is not the sky {sky:?}"
        );
    }

    #[test]
    fn the_player_enters_the_world_with_full_health() {
        // game-mechanics/PLAYER.md: maximum health 20 points.
        let mut app = app_in_the_world();
        let mut players = app
            .world_mut()
            .query_filtered::<&crate::combat::damage::Health, With<Body>>();
        let found: Vec<_> = players.iter(app.world()).copied().collect();
        assert_eq!(found, vec![crate::combat::damage::Health { points: 20.0 }]);
    }

    #[test]
    fn the_mouse_pointer_is_hidden_and_held_while_playing() {
        let mut app = app_in_the_world();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "held");
        assert!(!cursor.visible, "hidden");
    }

    fn player_camera(app: &mut App) -> Transform {
        let mut cameras = app
            .world_mut()
            .query_filtered::<&Transform, With<Camera3d>>();
        let found: Vec<_> = cameras.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player camera in the world");
        found[0]
    }

    #[test]
    fn moving_the_mouse_right_in_the_world_turns_the_camera_right() {
        let mut app = app_in_the_world_with_input_messages();
        let before = player_camera(&mut app);
        app.world_mut().write_message(MouseMotion {
            delta: Vec2::new(50.0, 0.0),
        });
        app.update();
        let after = player_camera(&mut app);
        // The mouse looks around (specification/CONTROLS.md); that moving it
        // right turns the view right is the turning rule's documented
        // behaviour (`look`). The camera now faces partly towards where its
        // right side was.
        assert!(
            after.forward().dot(*before.right()) > 0.0,
            "the camera turned from {} to {}",
            before.forward(),
            after.forward()
        );
    }

    #[test]
    fn a_walking_players_camera_covers_the_walking_speed_in_the_game_time_that_passes() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        // Let the walk start, so every tick below walks at full speed.
        for _ in 0..5 {
            app.update();
        }
        let from = player_camera(&mut app).translation;
        let updates: u32 = 20;
        for _ in 0..updates {
            app.update();
        }
        let to = player_camera(&mut app).translation;
        // The camera is drawn between the last two ticks (AGENTS.md, Game tick
        // and movement), so over a stretch of game time it covers the walking
        // speed of 4.317 blocks per second (game-mechanics/PLAYER.md, Player:
        // movement) times that time. The time is what each update lets pass,
        // so a game time that follows the real clock covers almost nothing.
        let expected = 4.317 * UPDATE_STEP.as_secs_f32() * updates as f32;
        let covered = (to - from).length();
        assert!(
            (covered - expected).abs() < 0.01,
            "the camera covered {covered} blocks in {updates} updates, expected {expected}"
        );
    }

    fn player_body(app: &mut App) -> Body {
        let mut bodies = app.world_mut().query_filtered::<&Body, With<Camera3d>>();
        let found: Vec<_> = bodies.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player in the world");
        found[0]
    }

    fn move_the_mouse(app: &mut App, delta: Vec2) {
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = delta;
        app.update();
    }

    #[test]
    fn where_the_mouses_own_movement_is_read_apart_the_view_turns_by_it() {
        let mut app = app_in_the_world();
        let mut expected = player_body(&mut app);
        let counts = Vec2::new(40.0, -10.0);
        // As on macOS: the window reports the pointer, which the system's
        // acceleration moved further than the mouse's own counts.
        app.insert_resource(MouseCounts(Some(counts)));
        move_the_mouse(&mut app, counts * 3.0);
        // One movement turns the view equally far on every platform
        // (specification/PLATFORMS.md, issue #307): by the mouse's own counts,
        // through the turning rule (`look`).
        look(&mut expected, counts);
        let after = player_body(&mut app);
        assert_eq!(
            (after.yaw, after.pitch),
            (expected.yaw, expected.pitch),
            "the view turned by the mouse's own counts, not by the pointer's movement"
        );
    }

    /// How far the view turns, left and up, in an app whose mouse sensitivity
    /// is `percent`, for one mouse movement of `delta`.
    fn turn_with_sensitivity(percent: u32, delta: Vec2) -> (f32, f32) {
        let mut app = app_in_the_world();
        let mut settings = crate::settings::Settings::default();
        settings.set_mouse_sensitivity(percent);
        app.insert_resource(settings);
        let before = player_body(&mut app);
        move_the_mouse(&mut app, delta);
        let after = player_body(&mut app);
        (after.yaw - before.yaw, after.pitch - before.pitch)
    }

    #[test]
    fn the_mouse_sensitivity_sets_how_far_one_mouse_movement_turns_the_view() {
        use crate::settings::{MAX_SENSITIVITY, MIN_SENSITIVITY, STARTING_SENSITIVITY};
        // Issue #646: the same movement turns the view further at a higher
        // sensitivity, in proportion, sideways and up and down alike.
        let delta = Vec2::new(-20.0, -10.0);
        let (low, start, high) = (
            turn_with_sensitivity(MIN_SENSITIVITY, delta),
            turn_with_sensitivity(STARTING_SENSITIVITY, delta),
            turn_with_sensitivity(MAX_SENSITIVITY, delta),
        );
        assert!(
            low.0 > 0.0 && low.1 > 0.0,
            "the lowest still turns: {low:?}"
        );
        assert!(
            low.0 < start.0 && start.0 < high.0,
            "{low:?} {start:?} {high:?}"
        );
        assert!(
            low.1 < start.1 && start.1 < high.1,
            "{low:?} {start:?} {high:?}"
        );
        let ratio = MAX_SENSITIVITY as f32 / STARTING_SENSITIVITY as f32;
        assert!(
            (high.0 / start.0 - ratio).abs() < 1e-3,
            "{start:?} {high:?}"
        );
        assert!(
            (high.1 / start.1 - ratio).abs() < 1e-3,
            "{start:?} {high:?}"
        );
        // At the starting sensitivity the view turns as the turning rule
        // (`look`) turns it, as before the setting existed.
        let mut expected = player_body(&mut app_in_the_world());
        let (yaw, pitch) = (expected.yaw, expected.pitch);
        look(&mut expected, delta);
        assert!((start.0 - (expected.yaw - yaw)).abs() < 1e-6, "{start:?}");
        assert!(
            (start.1 - (expected.pitch - pitch)).abs() < 1e-6,
            "{start:?}"
        );
    }

    #[test]
    fn the_view_does_not_turn_while_the_pointer_is_not_held() {
        let mut app = app_in_the_world();
        let before = player_camera(&mut app);
        // The browser let go of the pointer (Escape), and the player moves
        // the now free pointer across the page.
        app.insert_resource(PointerHeld(false));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        let after = player_camera(&mut app);
        assert_eq!(after.rotation, before.rotation, "the view did not turn");
    }

    #[test]
    fn once_the_pointer_is_held_again_the_view_turns_from_where_it_was() {
        let mut app = app_in_the_world();
        let let_go = player_body(&mut app);
        app.insert_resource(PointerHeld(false));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        // The frame in which the hold begins sums movement made before it,
        // with the free pointer: it does not turn the view.
        app.insert_resource(PointerHeld(true));
        move_the_mouse(&mut app, Vec2::new(20.0, 0.0));
        move_the_mouse(&mut app, Vec2::new(30.0, 0.0));
        // Only the movement made while the pointer is held turns the view,
        // from the facing the player had when the pointer was let go.
        let mut expected = let_go;
        look(&mut expected, Vec2::new(30.0, 0.0));
        assert_eq!(
            player_camera(&mut app).rotation,
            camera_transform(&expected, expected.feet, 0.0).rotation
        );
    }

    /// A browser page for the tests, which holds the pointer when the test
    /// says so, and is of the pixel density and browser kind the test says: the
    /// browser in the web tests cannot hold the pointer or be asked.
    #[derive(Resource, Clone)]
    struct TestPage {
        holds_pointer: bool,
        pixel_density: f32,
        chromium: bool,
        /// How often the browser was asked for unaccelerated movement.
        asked_for_unaccelerated_movement: usize,
    }

    impl Default for TestPage {
        fn default() -> Self {
            Self {
                holds_pointer: false,
                pixel_density: 1.0,
                chromium: false,
                asked_for_unaccelerated_movement: 0,
            }
        }
    }

    impl view::BrowserPage for TestPage {
        fn holds_pointer(&self) -> bool {
            self.holds_pointer
        }

        fn pixel_density(&self) -> f32 {
            self.pixel_density
        }

        fn is_chromium(&self) -> bool {
            self.chromium
        }

        fn ask_for_unaccelerated_movement(&mut self) {
            self.asked_for_unaccelerated_movement += 1;
        }
    }

    /// A test app in the world of the web version, in a browser page the test
    /// controls.
    fn app_in_a_browser_page() -> App {
        app_in_a_browser_page_like(TestPage::default())
    }

    /// A test app in the world of the web version, in the given browser page
    /// from the first frame: the game reads the browser kind only once.
    fn app_in_a_browser_page_like(page: TestPage) -> App {
        app_in_the_world_with((
            PlayerPlugin,
            move |app: &mut App| {
                app.insert_resource(page.clone());
            },
            view::BrowserPointerPlugin::<TestPage>::default(),
        ))
    }

    /// The browser takes or lets go of the pointer, in a frame without mouse
    /// movement.
    fn browser_holds_the_pointer(app: &mut App, holds: bool) {
        app.world_mut().resource_mut::<TestPage>().holds_pointer = holds;
        move_the_mouse(app, Vec2::ZERO);
    }

    #[test]
    fn on_the_web_the_view_turns_from_where_it_was_once_the_browser_holds_the_pointer_again() {
        let mut app = app_in_a_browser_page();
        browser_holds_the_pointer(&mut app, true);
        let start = player_body(&mut app);
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        let let_go = player_body(&mut app);
        assert_ne!(
            (let_go.yaw, let_go.pitch),
            (start.yaw, start.pitch),
            "the view turns while the browser holds the pointer"
        );
        // The player presses Escape and moves the free pointer across the
        // page, then clicks back into the game.
        browser_holds_the_pointer(&mut app, false);
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        browser_holds_the_pointer(&mut app, true);
        move_the_mouse(&mut app, Vec2::new(30.0, 0.0));
        // The movement made while the pointer is held again turns the view,
        // from the facing the player had when the pointer was let go.
        let mut expected = let_go;
        look(&mut expected, Vec2::new(30.0, 0.0));
        let after = player_body(&mut app);
        assert_eq!((after.yaw, after.pitch), (expected.yaw, expected.pitch));
    }

    /// How the view turns in the one frame in which a held pointer moves, in a
    /// browser of the given kind on a screen of the given pixel density, when
    /// winit hands on `motion`: the facing before and after.
    fn view_turned_by_one_frame_of_movement(
        pixel_density: f32,
        chromium: bool,
        motion: Vec2,
    ) -> (Body, Body) {
        let mut app = app_in_a_browser_page_like(TestPage {
            holds_pointer: true,
            pixel_density,
            chromium,
            ..TestPage::default()
        });
        move_the_mouse(&mut app, Vec2::ZERO);
        let before = player_body(&mut app);
        move_the_mouse(&mut app, motion);
        (before, player_body(&mut app))
    }

    #[test]
    fn on_the_web_a_browser_that_is_not_a_chromium_one_turns_the_view_equally_far_at_every_pixel_density()
     {
        // The same hand movement, which counts `movement` at a pixel density of
        // 1: winit multiplies it by the density in such a browser.
        let movement = Vec2::new(12.0, -5.0);
        let (start, _) = view_turned_by_one_frame_of_movement(1.0, false, movement);
        let mut expected = start;
        look(&mut expected, movement);
        assert_ne!(
            (expected.yaw, expected.pitch),
            (start.yaw, start.pitch),
            "the movement turns the view"
        );
        for density in [1.0, 1.5, 2.0] {
            let (_, after) =
                view_turned_by_one_frame_of_movement(density, false, movement * density);
            assert_eq!(
                (after.yaw, after.pitch),
                (expected.yaw, expected.pitch),
                "at a pixel density of {density}"
            );
        }
    }

    #[test]
    fn on_the_web_a_chromium_browser_turns_the_view_equally_far_at_every_pixel_density() {
        // The same hand movement, which counts `movement` at a pixel density of
        // 1: winit hands on a Chromium browser's as it is.
        let movement = Vec2::new(12.0, -5.0);
        let (start, _) = view_turned_by_one_frame_of_movement(1.0, true, movement);
        let mut expected = start;
        look(&mut expected, movement);
        assert_ne!(
            (expected.yaw, expected.pitch),
            (start.yaw, start.pitch),
            "the movement turns the view"
        );
        for density in [1.0, 1.5, 2.0] {
            let (_, after) = view_turned_by_one_frame_of_movement(density, true, movement);
            assert_eq!(
                (after.yaw, after.pitch),
                (expected.yaw, expected.pitch),
                "at a pixel density of {density}"
            );
        }
    }

    #[test]
    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn on_the_web_the_pixel_density_is_taken_out_before_the_view_turns() {
        // `read_browser_counts` and `look_around` conflict on `MouseCounts`: the
        // order that takes the density out before the view turns comes from the
        // schedule alone, so no pair of the two may be left unordered.
        fn type_of<M>(system: impl IntoSystem<(), (), M>) -> TypeId {
            IntoSystem::into_system(system).system_type()
        }
        let reads = type_of(view::read_browser_counts::<TestPage>);
        let turns = type_of(look_around);
        let app = app_in_a_browser_page();
        let schedule = app
            .world()
            .resource::<Schedules>()
            .get(Update)
            .expect("the app has an Update schedule");
        let types: HashMap<_, _> = schedule
            .systems()
            .expect("the Update schedule is built")
            .map(|(key, system)| (key, system.system_type()))
            .collect();
        for system in [reads, turns] {
            assert!(
                types.values().any(|found| *found == system),
                "both systems run in the Update schedule"
            );
        }
        let unordered = schedule
            .graph()
            .conflicting_systems()
            .iter()
            .any(|(a, b, _)| {
                let pair = (types[a], types[b]);
                pair == (reads, turns) || pair == (turns, reads)
            });
        assert!(!unordered, "the two systems are left in no order");
    }

    fn asks_so_far(app: &App) -> usize {
        app.world()
            .resource::<TestPage>()
            .asked_for_unaccelerated_movement
    }

    /// A test app whose browser has held the pointer for some frames, so that
    /// the request made when the hold began is behind it.
    fn app_in_a_browser_page_that_holds_the_pointer() -> App {
        let mut app = app_in_a_browser_page();
        browser_holds_the_pointer(&mut app, true);
        move_the_mouse(&mut app, Vec2::ZERO);
        app
    }

    /// Presses the left button for one update, the frame of the click. The
    /// button is let go afterwards, so the click is over in the next frame.
    fn press_left_button(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Left);
        mouse.clear();
    }

    #[test]
    fn on_the_web_a_click_while_the_browser_holds_the_pointer_asks_again_for_unaccelerated_movement()
     {
        let mut app = app_in_a_browser_page_that_holds_the_pointer();
        let before = asks_so_far(&app);
        press_left_button(&mut app);
        app.update();
        assert_eq!(
            asks_so_far(&app),
            before + 1,
            "the click, which asks for the hold again, leads to one new request"
        );
    }

    #[test]
    fn on_the_web_the_request_after_a_click_is_made_in_the_frame_after_it() {
        let mut app = app_in_a_browser_page_that_holds_the_pointer();
        let before = asks_so_far(&app);
        press_left_button(&mut app);
        // The window applies the request for the hold only after the frame
        // of the click, so a request made in that frame would be lost to it.
        assert_eq!(
            asks_so_far(&app),
            before,
            "no request in the frame of the click"
        );
        app.update();
        assert_eq!(
            asks_so_far(&app),
            before + 1,
            "the request comes in the frame after the click"
        );
    }

    /// A test app whose browser let go of the pointer (Escape, another tab)
    /// after it held it, as before the player clicks back into the game.
    fn app_in_a_browser_page_that_let_go_of_the_pointer() -> App {
        let mut app = app_in_a_browser_page_that_holds_the_pointer();
        browser_holds_the_pointer(&mut app, false);
        app
    }

    #[test]
    fn on_the_web_a_click_back_into_the_game_asks_once_when_the_browser_holds_the_pointer_later() {
        let mut app = app_in_a_browser_page_that_let_go_of_the_pointer();
        let before = asks_so_far(&app);
        press_left_button(&mut app);
        // The browser grants the hold asynchronously: it still holds nothing
        // in the frame after the click, and holds the pointer in the next.
        app.update();
        assert_eq!(asks_so_far(&app), before, "nothing to ask while not held");
        browser_holds_the_pointer(&mut app, true);
        assert_eq!(
            asks_so_far(&app),
            before + 1,
            "the hold that begins after the click leads to one request"
        );
    }

    #[test]
    fn on_the_web_a_click_back_into_the_game_asks_once_when_the_browser_holds_the_pointer_at_once()
    {
        let mut app = app_in_a_browser_page_that_let_go_of_the_pointer();
        let before = asks_so_far(&app);
        press_left_button(&mut app);
        // The hold begins in the frame after the click, which also reads the
        // click's request for the hold: both lead to the same one request.
        browser_holds_the_pointer(&mut app, true);
        assert_eq!(
            asks_so_far(&app),
            before + 1,
            "the hold and the click's request together lead to one request"
        );
    }

    /// In the web version nothing holds the pointer, in a headless browser or
    /// under Node.js, so the reader of the browser's hold must keep the view
    /// from turning.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    #[test]
    fn on_the_web_the_view_does_not_turn_while_the_browser_holds_no_pointer() {
        let mut app = app_in_the_world_with(PlayerPlugins);
        let before = player_camera(&mut app);
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        let after = player_camera(&mut app);
        assert_eq!(after.rotation, before.rotation, "the view did not turn");
    }

    /// Whether the window's cursor options were marked changed in the last
    /// update, which is what makes the window apply them again.
    #[derive(Resource, Default)]
    struct CursorMarked(bool);

    fn note_cursor_marked(
        cursors: Query<Ref<CursorOptions>, With<PrimaryWindow>>,
        mut marked: ResMut<CursorMarked>,
    ) {
        marked.0 = cursors.iter().any(|cursor| cursor.is_changed());
    }

    /// A test app in the world that, like the game, has the in-game menu's
    /// pause state; the menu itself is the menu area's.
    fn app_in_the_world_that_can_pause() -> App {
        app_in_the_world_with((PlayerPlugin, |app: &mut App| {
            app.add_sub_state::<PauseState>();
        }))
    }

    fn set_pause(app: &mut App, pause: PauseState) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(pause);
        app.update();
    }

    #[test]
    fn time_in_the_world_makes_hunger_fall() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: time
        // adds exhaustion, also standing still.
        let mut app = app_in_the_world_that_can_pause();
        let before = units(&mut app);
        for _ in 0..20 {
            app.update();
        }
        assert!(units(&mut app) > before);
    }

    #[test]
    fn hunger_does_not_fall_while_the_in_game_menu_is_open() {
        // specification/FOOD-AND-HUNGER.md, How hunger falls: not while paused.
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        let before = units(&mut app);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(units(&mut app), before);
    }

    /// The world on hard, with the player's bar empty.
    fn starve_on_hard(app: &mut App) {
        app.insert_resource(crate::save::open_world::OpenWorld {
            id: None,
            name: "test".into(),
            difficulty: crate::difficulty::Difficulty::Hard,
            time_of_day: 0,
        });
        set_hunger(app, 0);
    }

    #[test]
    fn an_empty_hunger_bar_in_the_world_hurts_the_player() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: 1
        // point every 4 seconds on hard.
        let mut app = app_in_the_world_that_can_pause();
        starve_on_hard(&mut app);
        for _ in 0..200 {
            app.update();
        }
        assert!(player_health(&mut app) < 20.0);
    }

    #[test]
    fn starving_does_not_hurt_while_the_in_game_menu_is_open() {
        // specification/FOOD-AND-HUNGER.md, How hunger falls: not while paused.
        let mut app = app_in_the_world_that_can_pause();
        starve_on_hard(&mut app);
        set_pause(&mut app, PauseState::Paused);
        for _ in 0..200 {
            app.update();
        }
        assert_eq!(player_health(&mut app), 20.0);
    }

    /// The world on hard, with the player at 10 health and a full bar.
    fn hurt_on_hard(app: &mut App) {
        app.insert_resource(crate::save::open_world::OpenWorld {
            id: None,
            name: "test".into(),
            difficulty: crate::difficulty::Difficulty::Hard,
            time_of_day: 0,
        });
        let mut healths = app
            .world_mut()
            .query_filtered::<&mut crate::combat::damage::Health, With<Camera3d>>();
        for mut health in healths.iter_mut(app.world_mut()) {
            health.points = 10.0;
        }
    }

    #[test]
    fn a_fed_player_in_the_world_heals() {
        // game-mechanics/PLAYER.md, Player: health and healing, Healing while fed:
        // 1 point every 4 seconds while the bar is at 18 or more; 200 updates of
        // 75 ms are 300 ticks, and the bar falls below 18 after the second point.
        let mut app = app_in_the_world_that_can_pause();
        hurt_on_hard(&mut app);
        for _ in 0..200 {
            app.update();
        }
        assert!(player_health(&mut app) > 10.0);
    }

    #[test]
    fn healing_does_not_happen_while_the_in_game_menu_is_open() {
        // specification/FOOD-AND-HUNGER.md, How hunger falls: not while paused;
        // the same ticks that stop hunger stop healing.
        let mut app = app_in_the_world_that_can_pause();
        hurt_on_hard(&mut app);
        set_pause(&mut app, PauseState::Paused);
        for _ in 0..200 {
            app.update();
        }
        assert_eq!(player_health(&mut app), 10.0);
    }

    #[test]
    fn the_mouse_pointer_is_given_back_while_the_in_game_menu_is_open() {
        // The menu's buttons are pressed with the pointer
        // (`specification/MENUS.md`, The main menu, which submenus share).
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::None, "not held");
        assert!(cursor.visible, "shown");
    }

    #[test]
    fn closing_the_in_game_menu_holds_the_mouse_pointer_again() {
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        set_pause(&mut app, PauseState::Playing);
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "held");
        assert!(!cursor.visible, "hidden");
    }

    #[test]
    fn leaving_the_world_from_the_in_game_menu_gives_the_mouse_pointer_back() {
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::None, "not held");
        assert!(cursor.visible, "shown");
    }

    #[test]
    fn the_view_does_not_turn_while_the_in_game_menu_is_open() {
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        let before = player_camera(&mut app);
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        let after = player_camera(&mut app);
        assert_eq!(after.rotation, before.rotation, "the view did not turn");
    }

    #[test]
    fn the_keys_do_not_walk_while_the_in_game_menu_is_open() {
        let mut app = app_in_the_world_that_can_pause();
        // Let the player settle on the floor first.
        for _ in 0..10 {
            app.update();
        }
        set_pause(&mut app, PauseState::Paused);
        let before = player_body(&mut app).feet;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        for _ in 0..10 {
            app.update();
        }
        let after = player_body(&mut app).feet;
        assert_eq!(
            (after.x, after.z),
            (before.x, before.z),
            "W held behind the menu did not walk"
        );
    }

    fn keys(app: &mut App) -> Mut<'_, ButtonInput<KeyCode>> {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>()
    }

    /// One update with `key` newly pressed, as the input plugin of the game
    /// would report it for that frame.
    fn press_for_a_frame(app: &mut App, key: KeyCode) {
        keys(app).press(key);
        app.update();
        keys(app).clear();
    }

    /// W pressed, let go, and pressed again `updates` updates later, then
    /// held for a while; the distance the player covers per second of game
    /// time while W is held after that.
    fn speed_after_two_presses_of_w(app: &mut App, updates: u32) -> f32 {
        // Let the player settle on the floor first.
        for _ in 0..10 {
            app.update();
        }
        press_for_a_frame(app, KeyCode::KeyW);
        keys(app).release(KeyCode::KeyW);
        for _ in 0..updates {
            app.update();
        }
        press_for_a_frame(app, KeyCode::KeyW);
        for _ in 0..5 {
            app.update();
        }
        let from = player_body(app).feet;
        let measured: u32 = 20;
        for _ in 0..measured {
            app.update();
        }
        let to = player_body(app).feet;
        (to - from).length() / (UPDATE_STEP.as_secs_f32() * measured as f32)
    }

    fn set_hunger(app: &mut App, points: u32) {
        let mut hungers = app.world_mut().query::<&mut hunger::PlayerHunger>();
        let mut found = 0;
        for mut hunger in hungers.iter_mut(app.world_mut()) {
            hunger.points = points;
            found += 1;
        }
        assert_eq!(found, 1, "the player has a hunger bar");
    }

    /// Running speed (game-mechanics/PLAYER.md, Player: movement).
    const RUN_SPEC: f32 = 7.0;
    /// Walking speed (game-mechanics/PLAYER.md, Player: movement).
    const WALK_SPEC: f32 = 4.317;

    fn assert_speed(speed: f32, expected: f32, what: &str) {
        assert!(
            (speed - expected).abs() < 0.01,
            "{what}: {speed} blocks per second, expected {expected}"
        );
    }

    #[test]
    fn w_pressed_twice_quickly_makes_the_player_run() {
        // One update between the presses: 75 ms, within the window of 7
        // ticks (game-mechanics/CONTROLLER.md).
        let mut app = app_in_the_world();
        let speed = speed_after_two_presses_of_w(&mut app, 1);
        assert_speed(speed, RUN_SPEC, "pressed twice quickly");
    }

    #[test]
    fn w_pressed_twice_slowly_walks() {
        // Ten updates between the presses: 750 ms, beyond the window of 7
        // ticks (game-mechanics/CONTROLLER.md).
        let mut app = app_in_the_world();
        let speed = speed_after_two_presses_of_w(&mut app, 10);
        assert_speed(speed, WALK_SPEC, "pressed twice slowly");
    }

    #[test]
    fn with_the_hunger_bar_at_6_the_player_cannot_run() {
        // game-mechanics/FOOD.md: no running at 6 or below.
        let mut app = app_in_the_world();
        set_hunger(&mut app, 6);
        let speed = speed_after_two_presses_of_w(&mut app, 1);
        assert_speed(speed, WALK_SPEC, "too hungry to run");
    }

    #[test]
    fn in_creative_an_empty_hunger_bar_does_not_stop_running() {
        // specification/GAME-MODES.md: in creative mode hunger has no effect.
        let mut app = app_in_the_world();
        app.insert_resource(GameMode::Creative);
        set_hunger(&mut app, 0);
        let speed = speed_after_two_presses_of_w(&mut app, 1);
        assert_speed(speed, RUN_SPEC, "creative");
    }

    /// How high the camera sits above the player's feet.
    fn camera_above_feet(app: &mut App) -> f32 {
        player_camera(app).translation.y - player_body(app).feet.y
    }

    #[test]
    fn holding_control_lowers_the_camera_to_the_ducking_eye_height() {
        // game-mechanics/PLAYER.md, Player: movement: eyes 1.62 blocks above
        // the feet standing, 1.27 ducking.
        let mut app = app_in_the_world();
        for _ in 0..10 {
            app.update();
        }
        keys(&mut app).press(KeyCode::ControlLeft);
        for _ in 0..5 {
            app.update();
        }
        let ducking = camera_above_feet(&mut app);
        assert!((ducking - 1.27).abs() < 1.0e-4, "ducking: {ducking}");
        keys(&mut app).release(KeyCode::ControlLeft);
        for _ in 0..5 {
            app.update();
        }
        let standing = camera_above_feet(&mut app);
        assert!((standing - 1.62).abs() < 1.0e-4, "standing: {standing}");
    }

    /// Lifts the player `height` blocks into the air.
    fn lift_player(app: &mut App, height: f32) {
        let mut players = app
            .world_mut()
            .query_filtered::<(&mut Body, &mut PreviousFeet), With<Camera3d>>();
        for (mut body, mut previous) in players.iter_mut(app.world_mut()) {
            body.feet.y += height;
            previous.0 = body.feet;
        }
    }

    #[test]
    fn the_player_does_not_fall_while_the_in_game_menu_is_open() {
        // The operator's decision for this step of issue #32: the world is
        // paused while the menu is open, the player's body included.
        let mut app = app_in_the_world_that_can_pause();
        lift_player(&mut app, 5.0);
        set_pause(&mut app, PauseState::Paused);
        let before = player_body(&mut app);
        for _ in 0..10 {
            app.update();
        }
        let after = player_body(&mut app);
        assert_eq!(after.feet, before.feet, "the player hangs where they were");
    }

    #[test]
    fn the_player_falls_on_after_the_in_game_menu_closes() {
        let mut app = app_in_the_world_that_can_pause();
        lift_player(&mut app, 5.0);
        set_pause(&mut app, PauseState::Paused);
        let before = player_body(&mut app).feet;
        set_pause(&mut app, PauseState::Playing);
        for _ in 0..10 {
            app.update();
        }
        let after = player_body(&mut app).feet;
        assert!(after.y < before.y, "the player falls again");
    }

    #[test]
    fn a_click_while_playing_asks_for_the_mouse_pointer_to_be_held_again() {
        let mut app = app_in_the_world();
        app.init_resource::<CursorMarked>()
            .add_systems(Update, note_cursor_marked.after(hold_cursor_again));
        app.update();
        app.update();
        assert!(
            !app.world().resource::<CursorMarked>().0,
            "nothing asks without a click"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(
            app.world().resource::<CursorMarked>().0,
            "the click marks the cursor options changed"
        );
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "still held");
        assert!(!cursor.visible, "still hidden");
    }

    #[test]
    fn the_mouse_pointer_comes_back_after_leaving_the_world() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::None, "free");
        assert!(cursor.visible, "shown");
    }

    /// Spawns a placeholder creature in front of the player at the start of
    /// `Floor`, looking along -Z, its near face `distance` blocks from the
    /// eyes and its box level with them.
    fn creature_ahead(app: &mut App, distance: f32) -> Entity {
        let start = Floor.start_feet();
        let kind = crate::creatures::kinds::PLACEHOLDER_CUBE;
        let feet = Vec3::new(
            start.x,
            start.y + movement::EYE_HEIGHT - kind.height / 2.0,
            start.z - distance - kind.width / 2.0,
        );
        app.world_mut()
            .spawn(crate::creatures::creature(&kind, feet))
            .id()
    }

    fn pointed(app: &App) -> pointing::Pointed<Entity> {
        app.world().resource::<pointing::PointedAt>().0
    }

    fn health(app: &App, creature: Entity) -> Option<f32> {
        app.world()
            .get::<crate::combat::damage::Health>(creature)
            .map(|health| health.points)
    }

    /// One left click: pressed for one update, then let go.
    fn click(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Left);
        mouse.clear();
        app.update();
    }

    #[test]
    fn a_creature_in_the_world_within_the_reach_for_hitting_is_pointed_at() {
        let mut app = app_in_the_world();
        // 2 blocks: within the survival reach for hitting, 3 blocks
        // (game-mechanics/PLAYER.md, Reach).
        let creature = creature_ahead(&mut app, 2.0);
        app.update();
        assert_eq!(pointed(&app), pointing::Pointed::Creature(creature));
    }

    #[test]
    fn in_survival_a_creature_in_the_world_4_blocks_away_is_not_pointed_at() {
        let mut app = app_in_the_world();
        creature_ahead(&mut app, 4.0);
        app.update();
        assert_eq!(pointed(&app), pointing::Pointed::Nothing);
    }

    /// Gives `creature` `points` of health, more than any one hit takes.
    fn set_health(app: &mut App, creature: Entity, points: f32) {
        app.world_mut()
            .entity_mut(creature)
            .insert(crate::combat::damage::Health { points });
    }

    /// Puts the player `blocks` above the floor of the test world, where a
    /// fall starts, and lets them fall until they stand on it again.
    fn fall_onto_the_floor(app: &mut App, blocks: f32) {
        let mut bodies = app
            .world_mut()
            .query_filtered::<(&mut Body, &mut fall::Fall), With<Camera3d>>();
        for (mut body, mut fall) in bodies.iter_mut(app.world_mut()) {
            body.feet.y = 65.0 + blocks;
            body.vertical_speed = 0.0;
            *fall = fall::Fall::at(body.feet.y);
        }
        for _ in 0..100 {
            app.update();
            if player_body(app).feet.y == 65.0 {
                break;
            }
        }
        assert_eq!(player_body(app).feet.y, 65.0, "the player landed");
        app.update();
    }

    fn player_health(app: &mut App) -> f32 {
        let mut healths = app
            .world_mut()
            .query_filtered::<&crate::combat::damage::Health, With<Camera3d>>();
        let found: Vec<_> = healths.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(found.len(), 1, "one player in the world");
        found[0]
    }

    #[test]
    fn a_fall_of_ten_blocks_onto_the_ground_takes_seven_points() {
        // Issue #55: a fall of 10 blocks gives 7 points; the player starts
        // with 20 (game-mechanics/PLAYER.md).
        let mut app = app_in_the_world();
        fall_onto_the_floor(&mut app, 10.0);
        assert_eq!(player_health(&mut app), 13.0);
    }

    #[test]
    fn in_creative_a_fall_takes_no_health() {
        // specification/TOOLS-AND-WEAPONS.md, Creative mode: no fall damage.
        let mut app = app_in_the_world();
        app.insert_resource(GameMode::Creative);
        fall_onto_the_floor(&mut app, 10.0);
        assert_eq!(player_health(&mut app), 20.0);
    }

    #[test]
    fn in_creative_a_click_on_the_pointed_creature_still_hurts_it() {
        // specification/TOOLS-AND-WEAPONS.md, Creative mode: creatures
        // follow the damage rule in both modes; the bare hand deals 1 HP.
        let mut app = app_in_the_world();
        app.insert_resource(GameMode::Creative);
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0));
    }

    #[test]
    fn a_click_by_hand_on_the_pointed_creature_takes_one_point() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures: the bare
        // hand deals 1 HP.
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0));
    }

    #[test]
    fn a_click_with_an_iron_sword_in_hand_takes_six_points() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures, Sword
        // damage: iron 6.
        let mut app = app_in_the_world();
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:iron_sword", 1))],
            0,
        );
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        assert_eq!(health(&app, creature), Some(14.0));
    }

    #[test]
    fn a_click_with_the_scissors_or_an_item_that_is_no_tool_takes_the_placeholder_damage() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures: open for
        // the scissors and for any other item.
        for id in [crate::crafting::recipes::SCISSORS_ID, "wanderlands:dirt"] {
            let mut app = app_in_the_world();
            holding(&mut app, &[(0, ItemStack::new(id, 1))], 0);
            let creature = creature_ahead(&mut app, 2.0);
            set_health(&mut app, creature, 20.0);
            app.update();
            click(&mut app);
            assert_eq!(
                health(&app, creature),
                Some(20.0 - crate::combat::PLACEHOLDER_OTHER_ITEM_DAMAGE),
                "{id}"
            );
        }
    }

    #[test]
    fn a_sword_in_a_hotbar_slot_not_in_hand_leaves_the_hit_to_the_hand() {
        // specification/TOOLS-AND-WEAPONS.md: tools and weapons are used from
        // the hotbar slot in hand; the bare hand deals 1 HP.
        let mut app = app_in_the_world();
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:iron_sword", 1))],
            1,
        );
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0));
    }

    #[test]
    fn a_click_on_a_creature_beyond_the_reach_for_hitting_does_not_hurt_it() {
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 4.0);
        app.update();
        let before = health(&app, creature);
        click(&mut app);
        assert_eq!(health(&app, creature), before);
    }

    #[test]
    fn a_creature_hit_until_its_health_is_gone_is_removed() {
        let mut app = app_in_the_world_with((PlayerPlugin, crate::creatures::CreaturesPlugin));
        let creature = creature_ahead(&mut app, 2.0);
        app.update();
        // Hits by hand, 1 HP each (game-mechanics/TOOLS-AND-WEAPONS.md).
        let hits = crate::creatures::kinds::PLACEHOLDER_CUBE.health.ceil() as usize;
        for _ in 1..hits {
            click(&mut app);
        }
        assert!(
            app.world().get_entity(creature).is_ok(),
            "one hit short of its health, the creature is still there"
        );
        click(&mut app);
        assert!(
            app.world().get_entity(creature).is_err(),
            "the creature is removed"
        );
    }

    /// A test world the player can change: dirt at level 64 and below,
    /// everywhere, with the changed places in `changed` (`None` is air) and
    /// the states of their blocks in `states`.
    #[derive(Resource, Default)]
    struct Yard {
        changed: std::collections::HashMap<IVec3, Option<String>>,
        states: std::collections::HashMap<IVec3, BlockStates>,
        /// The items dropped so far, with the place each was dropped at.
        dropped: Vec<(IVec3, ItemStack)>,
    }

    impl Yard {
        fn at(&self, pos: IVec3) -> Option<&str> {
            match self.changed.get(&pos) {
                Some(block) => block.as_deref(),
                None => (pos.y <= 64).then_some("wanderlands:dirt"),
            }
        }

        fn set(&mut self, pos: IVec3, id: Option<&str>) {
            self.changed.insert(pos, id.map(str::to_owned));
        }
    }

    impl Ground for Yard {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.at(pos)
                .is_some_and(|id| id != crate::blocks::breaking::WATER_ID)
        }

        fn collision(&self, pos: IVec3) -> Collision {
            self.at(pos)
                .map_or(Collision::Passable, crate::world::block_kinds::collision_of)
        }

        fn eye_in_water(&self, eye: Vec3) -> bool {
            self.at(eye.floor().as_ivec3()) == Some(crate::blocks::breaking::WATER_ID)
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    impl BlockAccess for Yard {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.at(pos)
        }

        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.states.get(&pos).cloned().unwrap_or_default()
        }

        fn holds(&self, _pos: IVec3) -> bool {
            true
        }

        fn remove_block(&mut self, pos: IVec3) -> bool {
            let had = self.at(pos).is_some();
            self.set(pos, None);
            // A removed block takes its states with it, as in the made world.
            self.states.remove(&pos);
            had
        }

        fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
            if self.at(pos).is_some() {
                return false;
            }
            self.set(pos, Some(id));
            true
        }

        /// The yard keeps the items dropped in `dropped`; the broken blocks'
        /// drops are also seen through `BlockBroken`.
        fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
            self.dropped.push((pos, stack));
        }
    }

    impl BlockEditor for Yard {
        fn put_block_with_states(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
            if !self.put_block(pos, id) {
                return false;
            }
            if !states.is_empty() {
                self.states.insert(pos, states.clone());
            }
            true
        }
    }

    /// The block under the player's feet at the start of `Yard`.
    const UNDER_FEET: IVec3 = IVec3::new(0, 64, 0);

    /// The ticks run so far, and every block broken so far.
    #[derive(Resource, Default)]
    struct Seen {
        ticks: u32,
        broken: Vec<breaking::BlockBroken>,
    }

    fn see(mut seen: ResMut<Seen>, mut broken: MessageReader<breaking::BlockBroken>) {
        seen.ticks += 1;
        seen.broken.extend(broken.read().cloned());
    }

    /// A test app with the player in `Yard`, in `mode`; each update runs one
    /// tick.
    fn app_in_the_yard(mode: GameMode, yard: Yard) -> App {
        app_in_the_yard_with(mode, yard, ())
    }

    /// [`app_in_the_yard`] with the further plugins `extra`, added before
    /// the player enters the world.
    fn app_in_the_yard_with<M>(mode: GameMode, yard: Yard, extra: impl Plugins<M>) -> App {
        let mut app = App::new();
        app.init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .init_state::<AppState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(yard)
            .insert_resource(mode)
            .init_resource::<Seen>()
            .add_plugins((
                PlayerPlugin,
                GroundPlugin::<Yard>::default(),
                BlockEditingPlugin::<Yard>::default(),
            ))
            .add_plugins(extra)
            .add_systems(FixedUpdate, see.after(breaking::break_pointed::<Yard>));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    /// Turns the player to `yaw` and `pitch` and lets pointing follow.
    fn face(app: &mut App, yaw: f32, pitch: f32) {
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.yaw = yaw;
            body.pitch = pitch;
        }
        app.update();
    }

    fn look_down(app: &mut App) {
        face(app, 0.0, -std::f32::consts::FRAC_PI_2);
    }

    /// Looks east (+X), level: yaw -90 degrees turns from -Z to +X.
    fn look_east(app: &mut App) {
        face(app, -std::f32::consts::FRAC_PI_2, 0.0);
    }

    /// Holds the left mouse button for `ticks` more ticks.
    fn hold_left(app: &mut App, ticks: u32) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        let until = app.world().resource::<Seen>().ticks + ticks;
        while app.world().resource::<Seen>().ticks < until {
            app.update();
        }
    }

    fn release_left(app: &mut App) {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Left);
        mouse.clear();
    }

    fn block(app: &App, pos: IVec3) -> Option<String> {
        app.world().resource::<Yard>().at(pos).map(str::to_owned)
    }

    fn broken(app: &App) -> Vec<breaking::BlockBroken> {
        app.world().resource::<Seen>().broken.clone()
    }

    /// The ticks a breaking time of `millis` milliseconds lasts, one tick
    /// being 0.05 s (`game-mechanics/BREAKING-TIMES.md`, Time).
    fn ticks_of(millis: u32) -> u32 {
        millis / 50
    }

    fn yard_with(pos: IVec3, id: &str) -> Yard {
        let mut yard = Yard::default();
        yard.set(pos, Some(id));
        yard
    }

    /// Holds the left button on the block under the feet for one tick less
    /// than `millis`, checks it is still there, then one more tick and checks
    /// it is gone: a block whose breaking time is T ticks breaks on the T-th
    /// tick the button is held (`game-mechanics/BREAKING-TIMES.md`, Break
    /// progress: Break tick).
    fn breaks_after(app: &mut App, millis: u32) {
        look_down(app);
        let before = block(app, UNDER_FEET);
        assert!(before.is_some(), "a block is under the feet");
        hold_left(app, ticks_of(millis) - 1);
        assert_eq!(block(app, UNDER_FEET), before, "not yet broken");
        hold_left(app, 1);
        assert_eq!(block(app, UNDER_FEET), None, "broken after {millis} ms");
    }

    /// The exhaustion the player has taken on and not yet spent, in units.
    fn units(app: &mut App) -> u32 {
        let mut hungers = app.world_mut().query::<&hunger::PlayerHunger>();
        let found: Vec<_> = hungers.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player");
        found[0].exhaustion + found[0].work
    }

    /// The exhaustion taken on since `before` (a [`units`] and the ticks run
    /// then), time's steady 10 units a tick left out. Only for spans in which
    /// no saturation point is used up and the bar stays full.
    fn work_since(app: &mut App, before: (u32, u32)) -> u32 {
        let ticks = app.world().resource::<Seen>().ticks - before.1;
        units(app) - before.0 - 10 * ticks
    }

    fn now(app: &mut App) -> (u32, u32) {
        (units(app), app.world().resource::<Seen>().ticks)
    }

    #[test]
    fn breaking_a_block_by_hand_adds_0_005_exhaustion() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: break
        // a block 0.005, which is 15 units of 1/3000.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        look_down(&mut app);
        let before = now(&mut app);
        hold_left(&mut app, ticks_of(750));
        release_left(&mut app);
        assert_eq!(block(&app, UNDER_FEET), None, "the block broke");
        assert_eq!(work_since(&mut app, before), 15);
    }

    #[test]
    fn a_click_on_a_creature_adds_0_1_exhaustion() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: hit
        // 0.1, which is 300 units.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        let before = now(&mut app);
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0), "the hit landed");
        assert_eq!(work_since(&mut app, before), 300);
    }

    #[test]
    fn a_jump_adds_0_05_exhaustion() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: jump
        // 0.05, which is 150 units.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        let before = now(&mut app);
        keys(&mut app).press(KeyCode::Space);
        app.update();
        keys(&mut app).release(KeyCode::Space);
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(work_since(&mut app, before), 150);
    }

    #[test]
    fn running_adds_0_1_exhaustion_per_block_run() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger:
        // running 0.1 per block, which is 300 units.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        look_east(&mut app);
        press_for_a_frame(&mut app, KeyCode::KeyW);
        keys(&mut app).release(KeyCode::KeyW);
        app.update();
        press_for_a_frame(&mut app, KeyCode::KeyW);
        // Running now; the run is measured from here.
        for _ in 0..3 {
            app.update();
        }
        let ticks = 10;
        let from = player_body(&mut app).feet;
        let before = now(&mut app);
        for _ in 0..ticks {
            app.update();
        }
        let body = player_body(&mut app);
        assert!(body.running, "the player runs");
        let blocks = Vec2::new(body.feet.x - from.x, body.feet.z - from.z).length();
        let work = work_since(&mut app, before) as f32;
        // Each tick's run is rounded to a whole unit.
        assert!(
            (work - blocks * 300.0).abs() <= ticks as f32 / 2.0 + 1.0,
            "{work} units for {blocks} blocks"
        );
    }

    #[test]
    fn holding_left_click_on_dirt_by_hand_breaks_it_after_0_75_s() {
        // game-mechanics/BREAKING-TIMES.md, row "Dirt, sand", Hand: 0.75.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        breaks_after(&mut app, 750);
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "one block broken");
        assert_eq!(broken[0].drops, vec![ItemStack::new("wanderlands:dirt", 1)]);
    }

    #[test]
    fn a_broken_log_gives_the_item_of_its_tree_type() {
        // specification/ITEMS.md, Wood and planks: a birch log gives birch
        // wood, one item kind with a tree-type state; the orientation is a
        // state of the placed block only.
        let log = crate::blocks::kinds::wood::WoodKind::Log.id();
        let item = crate::blocks::state::tree_states("birch");
        let placed = item.clone().with(ORIENTATION, "x");
        assert!(placed.is_ok(), "x is a valid orientation");
        let placed = placed.unwrap_or_default();
        let mut yard = yard_with(UNDER_FEET, log);
        yard.states.insert(UNDER_FEET, placed);
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        look_down(&mut app);
        hold_left(&mut app, 1);
        let wood = ItemStack::new(log, 1).with_states(item);
        assert_eq!(broken(&app)[0].drops, vec![wood]);
    }

    /// A place where the drop roll of `breaking` gives a sapling to leaves
    /// broken with the scissors.
    const SAPLING_PLACE: IVec3 = IVec3::new(2, 66, 1);

    /// Turns the player to look at the middle of the block at `pos`, from
    /// the eyes of the player standing at the start of `Yard`.
    fn look_at(app: &mut App, pos: IVec3) {
        let eyes = Vec3::new(0.5, 66.62, 0.5);
        let to = pos.as_vec3() + Vec3::splat(0.5) - eyes;
        face(app, (-to.x).atan2(-to.z), to.y.atan2(to.x.hypot(to.z)));
    }

    /// What breaking birch leaves at `SAPLING_PLACE` in the player's hand
    /// gives, with `stacks` in the hotbar and the first slot in hand.
    fn leaves_broken_holding(stacks: &[(usize, ItemStack)]) -> Vec<ItemStack> {
        let mut yard = yard_with(SAPLING_PLACE, crate::blocks::kinds::leaves::ID);
        yard.states
            .insert(SAPLING_PLACE, crate::blocks::state::tree_states("birch"));
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        holding(&mut app, stacks, 0);
        look_at(&mut app, SAPLING_PLACE);
        hold_left(&mut app, 1);
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "the leaves are broken");
        broken[0].drops.clone()
    }

    #[test]
    fn leaves_broken_with_the_scissors_in_hand_give_their_drop() {
        // Issue #608. specification/BLOCKS.md, Breaking rules: leaves give
        // their drop to the scissors; game-mechanics/MISC.md, Trees: leaves
        // and saplings. At this place the roll gives a sapling.
        let birch = crate::blocks::state::tree_states("birch");
        let drops = leaves_broken_holding(&[(0, ItemStack::new("wanderlands:scissors", 1))]);
        assert_eq!(
            drops,
            vec![ItemStack::new("wanderlands:sapling", 1).with_states(birch)]
        );
    }

    #[test]
    fn leaves_broken_by_hand_give_nothing() {
        // specification/BLOCKS.md, Breaking rules: the hand gets no drop
        // from leaves, at the place where the scissors get a sapling.
        assert_eq!(leaves_broken_holding(&[]), vec![]);
    }

    #[test]
    fn holding_left_click_on_stone_by_hand_breaks_it_after_7_5_s_with_no_drop() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Hand: 7.5, no drop.
        let yard = yard_with(UNDER_FEET, "wanderlands:stone");
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        breaks_after(&mut app, 7500);
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "one block broken");
        assert_eq!(broken[0].drops, vec![], "stone by hand gives nothing");
    }

    #[test]
    fn holding_left_click_on_stone_with_a_wooden_pickaxe_breaks_it_after_1_15_s() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Wood: 1.15.
        let yard = yard_with(UNDER_FEET, "wanderlands:stone");
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:wood_pickaxe", 1))],
            0,
        );
        breaks_after(&mut app, 1150);
        assert_eq!(
            broken(&app)[0].drops,
            vec![ItemStack::new("wanderlands:cobblestone", 1)],
            "a pickaxe collects stone"
        );
    }

    #[test]
    fn a_pickaxe_in_a_hotbar_slot_not_in_hand_leaves_stone_to_the_hand() {
        // specification/ITEMS.md, Tools: the tool in hand breaks faster;
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Hand: 7.5, no drop.
        let yard = yard_with(UNDER_FEET, "wanderlands:stone");
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:wood_pickaxe", 1))],
            1,
        );
        breaks_after(&mut app, 7500);
        assert_eq!(broken(&app)[0].drops, vec![], "stone by hand gives nothing");
    }

    #[test]
    fn in_creative_a_breakable_block_breaks_at_once() {
        // specification/GAME-MODES.md, Creative: one tick of holding.
        let yard = yard_with(UNDER_FEET, "wanderlands:stone");
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        look_down(&mut app);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, UNDER_FEET), None);
    }

    #[test]
    fn bedrock_never_breaks_in_survival_or_creative() {
        for mode in [GameMode::Survival, GameMode::Creative] {
            let yard = yard_with(UNDER_FEET, "wanderlands:bedrock");
            let mut app = app_in_the_yard(mode, yard);
            look_down(&mut app);
            // 20 s: longer than any breaking time but obsidian's.
            hold_left(&mut app, ticks_of(20_000));
            assert_eq!(
                block(&app, UNDER_FEET).as_deref(),
                Some("wanderlands:bedrock"),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn a_block_beyond_the_reach_for_blocks_is_not_broken() {
        // Its near face is 5.5 blocks from the eyes, beyond the survival
        // reach of 4.5 (game-mechanics/PLAYER.md, Reach).
        let far = IVec3::new(6, 66, 0);
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(far, "wanderlands:dirt"));
        look_east(&mut app);
        hold_left(&mut app, ticks_of(750) * 2);
        assert_eq!(block(&app, far).as_deref(), Some("wanderlands:dirt"));
    }

    #[test]
    fn letting_go_of_the_button_loses_the_breaking_progress() {
        // The choice where specification/PLAYER.md is silent: progress is
        // not kept. Dirt by hand takes 0.75 s.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        look_down(&mut app);
        hold_left(&mut app, ticks_of(750) - 1);
        release_left(&mut app);
        app.update();
        hold_left(&mut app, ticks_of(750) - 1);
        assert!(block(&app, UNDER_FEET).is_some(), "progress started again");
        hold_left(&mut app, 1);
        assert_eq!(block(&app, UNDER_FEET), None);
    }

    /// A block east of the player at eye level, three places away.
    const AHEAD: IVec3 = IVec3::new(3, 66, 0);
    /// The place on its west side, which the player looks at.
    const BEFORE_AHEAD: IVec3 = IVec3::new(2, 66, 0);

    fn right_click(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Right);
        mouse.clear();
        app.update();
    }

    const COBBLESTONE: &str = "wanderlands:cobblestone";

    /// Gives the player an inventory with `stacks` in the hotbar slots of
    /// their numbers and the hotbar slot `selected` in hand.
    fn holding(app: &mut App, stacks: &[(usize, ItemStack)], selected: usize) {
        let mut hotbar: [Option<ItemStack>; crate::inventory::HOTBAR_SLOTS] = Default::default();
        for (slot, stack) in stacks {
            hotbar[*slot] = Some(stack.clone());
        }
        app.insert_resource(crate::inventory::Inventory::from_slots(
            hotbar,
            Default::default(),
            selected,
        ));
    }

    fn hotbar_slot(app: &App, slot: usize) -> Option<ItemStack> {
        app.world()
            .resource::<crate::inventory::Inventory>()
            .hotbar()[slot]
            .clone()
    }

    #[test]
    fn a_right_click_places_the_block_in_hand_against_the_side_looked_at() {
        // specification/PLAYER.md, Breaking and placing blocks: the block in
        // hand goes against the side of the block looked at.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, ItemStack::new(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(COBBLESTONE));
    }

    #[test]
    fn in_survival_placing_a_block_uses_up_one_item() {
        // specification/GAME-MODES.md, Survival: placing a block uses up one
        // item of it.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, ItemStack::new(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(COBBLESTONE, 2)));
    }

    #[test]
    fn in_survival_placing_the_last_item_empties_the_slot() {
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, ItemStack::new(COBBLESTONE, 1))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(COBBLESTONE));
        assert_eq!(hotbar_slot(&app, 0), None);
    }

    #[test]
    fn in_creative_placing_a_block_uses_up_no_item() {
        // specification/GAME-MODES.md, Creative: placing a block does not
        // use up the item.
        let mut app = app_in_the_yard(GameMode::Creative, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, ItemStack::new(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(COBBLESTONE));
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(COBBLESTONE, 3)));
    }

    #[test]
    fn the_block_placed_is_the_one_in_the_selected_hotbar_slot() {
        // specification/ITEMS.md: the item in the chosen hotbar slot is the
        // item in hand. Planks keep their tree type when placed.
        let birch = crate::blocks::state::tree_states("birch");
        let planks = ItemStack::new("wanderlands:planks", 4).with_states(birch.clone());
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(
            &mut app,
            &[(0, ItemStack::new(COBBLESTONE, 3)), (4, planks)],
            4,
        );
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(
            block(&app, BEFORE_AHEAD).as_deref(),
            Some("wanderlands:planks")
        );
        let yard = app.world().resource::<Yard>();
        assert_eq!(yard.block_states(BEFORE_AHEAD), birch, "birch planks");
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(COBBLESTONE, 3)));
    }

    #[test]
    fn a_placed_log_lies_along_the_direction_away_from_the_player() {
        // specification/BLOCKS.md, Log orientation: a log placed east of the
        // player, out of their column, lies along x.
        let log = crate::blocks::kinds::wood::WoodKind::Log.id();
        let item = ItemStack::new(log, 1).with_states(crate::blocks::state::tree_states("oak"));
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, item)], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(log));
        let states = app.world().resource::<Yard>().block_states(BEFORE_AHEAD);
        assert_eq!(states.get(crate::blocks::state::TREE_TYPE), Some("oak"));
        assert_eq!(states.get(ORIENTATION), Some("x"));
    }

    const TILLED_DIRT: &str = "wanderlands:tilled_dirt";

    fn iron_hoe() -> ItemStack {
        ItemStack::new("wanderlands:iron_hoe", 1)
    }

    #[test]
    fn a_hoe_turns_dirt_into_tilled_dirt_and_is_kept() {
        // specification/ITEMS.md, Hoe; issue #712.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, iron_hoe())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD).as_deref(), Some(TILLED_DIRT));
        assert_eq!(block(&app, BEFORE_AHEAD), None, "nothing is placed");
        assert_eq!(hotbar_slot(&app, 0), Some(iron_hoe()));
    }

    #[test]
    fn a_hoe_turns_a_grass_block_into_tilled_dirt_and_leaves_stone() {
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:grass_block"),
        );
        holding(&mut app, &[(0, iron_hoe())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD).as_deref(), Some(TILLED_DIRT));
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, COBBLESTONE));
        holding(&mut app, &[(0, iron_hoe())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD).as_deref(), Some(COBBLESTONE));
    }

    #[test]
    fn wheat_seeds_used_on_tilled_dirt_grow_into_a_planted_wheat_crop() {
        // specification/BLOCKS.md, Crops: wheat is planted from wheat seeds
        // on tilled dirt; planting uses up one seeds in survival.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, TILLED_DIRT));
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:wheat_seeds", 3))],
            0,
        );
        look_east(&mut app);
        right_click(&mut app);
        let above = AHEAD + IVec3::Y;
        assert_eq!(
            block(&app, above).as_deref(),
            Some("wanderlands:wheat_crop")
        );
        let states = app.world().resource::<Yard>().block_states(above);
        assert_eq!(states.get(crate::blocks::state::GROWTH_STAGE), Some("0"));
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::new("wanderlands:wheat_seeds", 2))
        );
    }

    #[test]
    fn a_potato_is_not_planted_on_plain_dirt() {
        // specification/BLOCKS.md, Crops: only on tilled dirt.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, ItemStack::new("wanderlands:potato", 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD + IVec3::Y), None);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::new("wanderlands:potato", 3))
        );
    }

    /// Holds the right mouse button down over `updates` updates after the
    /// update of the press.
    fn hold_right(app: &mut App, updates: u32) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        for _ in 0..updates {
            app.update();
        }
    }

    fn hunger_points(app: &mut App) -> u32 {
        let mut hungers = app.world_mut().query::<&hunger::PlayerHunger>();
        let found: Vec<u32> = hungers.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    fn is_eating(app: &mut App) -> bool {
        let mut eating = app.world_mut().query::<&eating::Eating>();
        eating.iter(app.world()).next().is_some()
    }

    fn air_units(app: &mut App) -> u32 {
        let mut airs = app.world_mut().query::<&air::PlayerAir>();
        let found: Vec<u32> = airs.iter(app.world()).map(|air| air.units).collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    #[test]
    fn a_player_with_the_eyes_under_water_in_a_world_runs_out_of_air() {
        // specification/FLUIDS.md, Air under water: air lasts 15 seconds, 300
        // ticks, with the eyes under water; the player's air runs in the
        // ticks of the world the player stands in.
        let mut yard = Yard::default();
        for level in 65..=67 {
            yard.set(
                IVec3::new(0, level, 0),
                Some(crate::blocks::breaking::WATER_ID),
            );
        }
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        for _ in 0..300 {
            app.update();
        }
        assert_eq!(air_units(&mut app), 0);
    }

    #[test]
    fn no_point_heals_in_the_tick_the_air_runs_out() {
        // game-mechanics/PLAYER.md, Player: falls, air and drowning: no
        // healing while air is empty and the eyes are under water, and the
        // first drowning hit of 2 points comes in the tick air runs out. On
        // peaceful a point heals every 10 ticks (2 points a second, Player:
        // health and healing); this player is one tick short of the next
        // one, with air for one last tick (15 seconds of air are 300 ticks,
        // specification/FLUIDS.md, Air under water).
        let mut yard = Yard::default();
        for level in 65..=67 {
            yard.set(
                IVec3::new(0, level, 0),
                Some(crate::blocks::breaking::WATER_ID),
            );
        }
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        app.insert_resource(crate::save::open_world::OpenWorld {
            id: None,
            name: "test".into(),
            difficulty: crate::difficulty::Difficulty::Peaceful,
            time_of_day: 0,
        });
        let mut players = app.world_mut().query_filtered::<(
            &mut crate::combat::damage::Health,
            &mut hunger::PlayerHunger,
            &mut air::PlayerAir,
        ), With<Camera3d>>();
        for (mut health, mut hunger, mut air) in players.iter_mut(app.world_mut()) {
            health.points = 10.0;
            hunger.healing = 9;
            air.units = air::FULL_AIR / 300;
        }
        app.update();
        assert_eq!(air_units(&mut app), 0, "the air ran out in this tick");
        let mut healths = app
            .world_mut()
            .query_filtered::<&crate::combat::damage::Health, With<Camera3d>>();
        let found: Vec<f32> = healths.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(found, vec![8.0], "the hit, and no point healed");
    }

    #[test]
    fn a_starving_hit_lands_before_a_drowning_hit_in_the_same_tick() {
        // No spec line orders two hits in one tick, so this pins the order
        // the game chose (starving, then drowning), which keeps the result
        // the same on every run. Starving on easy stops at 10 health and
        // takes 1 point every 4 seconds (80 ticks); the first drowning hit
        // takes 2 points in the tick air runs out (game-mechanics/PLAYER.md,
        // Player: health and healing, Starving; Player: falls, air and
        // drowning). This player is one tick short of a starving hit, with
        // air for one last tick (15 seconds of air are 300 ticks,
        // specification/FLUIDS.md, Air under water): 11, then 10, then 8.
        let mut yard = Yard::default();
        for level in 65..=67 {
            yard.set(
                IVec3::new(0, level, 0),
                Some(crate::blocks::breaking::WATER_ID),
            );
        }
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        app.insert_resource(crate::save::open_world::OpenWorld {
            id: None,
            name: "test".into(),
            difficulty: crate::difficulty::Difficulty::Easy,
            time_of_day: 0,
        });
        let mut players = app.world_mut().query_filtered::<(
            &mut crate::combat::damage::Health,
            &mut hunger::PlayerHunger,
            &mut air::PlayerAir,
        ), With<Camera3d>>();
        for (mut health, mut hunger, mut air) in players.iter_mut(app.world_mut()) {
            health.points = 11.0;
            hunger.points = 0;
            hunger.saturation = 0;
            hunger.starving = 4 * 20 - 1;
            air.units = air::FULL_AIR / 300;
        }
        app.update();
        let mut healths = app
            .world_mut()
            .query_filtered::<&crate::combat::damage::Health, With<Camera3d>>();
        let found: Vec<f32> = healths.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(
            found,
            vec![8.0],
            "the starving point, then the drowning hit"
        );
    }

    #[test]
    fn a_new_player_has_full_air() {
        // specification/FLUIDS.md, Air under water: air runs down only while
        // the eyes are under water, so a player who never was has full air.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        assert_eq!(air_units(&mut app), air::FULL_AIR);
    }

    #[test]
    fn a_potato_on_tilled_dirt_is_planted_and_not_eaten() {
        // specification/CONTROLS.md and FOOD-AND-HUNGER.md, Eating: pointing
        // at tilled dirt where it can be planted, a potato is planted and
        // nothing is eaten, also when the hunger bar is not full.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, TILLED_DIRT));
        set_hunger(&mut app, 10);
        holding(&mut app, &[(0, ItemStack::new("wanderlands:potato", 3))], 0);
        look_east(&mut app);
        hold_right(&mut app, 4 * eating::EATING_TICKS);
        assert_eq!(
            block(&app, AHEAD + IVec3::Y).as_deref(),
            Some("wanderlands:potato_crop"),
            "planted"
        );
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::new("wanderlands:potato", 2)),
            "one potato planted, none eaten"
        );
        assert_eq!(hunger_points(&mut app), 10, "the bar did not fill");
    }

    #[test]
    fn a_potato_pointing_at_plain_dirt_starts_eating() {
        // specification/CONTROLS.md: pointing at anything else, a potato is
        // food like any other (FOOD-AND-HUNGER.md, Eating).
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        set_hunger(&mut app, 10);
        holding(&mut app, &[(0, ItemStack::new("wanderlands:potato", 3))], 0);
        look_east(&mut app);
        hold_right(&mut app, 0);
        assert!(is_eating(&mut app));
    }

    #[test]
    fn bread_at_a_workbench_opens_it_and_starts_no_eating() {
        // specification/CONTROLS.md, the right mouse button: pointing at a
        // usable block, it uses that block and eats nothing with food in
        // hand (specification/FOOD-AND-HUNGER.md, Eating).
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, WORKBENCH));
        set_hunger(&mut app, 10);
        holding(
            &mut app,
            &[(0, ItemStack::new(crate::food::BREAD_ID, 3))],
            0,
        );
        look_east(&mut app);
        hold_right(&mut app, 0);
        assert!(
            !is_eating(&mut app),
            "the click that opens it starts no eating"
        );
        app.update();
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::Workbench);
    }

    const SNOW: &str = "wanderlands:snow";

    fn layers_at(app: &App, pos: IVec3) -> Option<&'static str> {
        let states = app.world().resource::<Yard>().block_states(pos);
        ["1", "2", "3", "4", "5", "6", "7", "8"]
            .into_iter()
            .find(|n| states.get(crate::blocks::state::LAYERS) == Some(*n))
    }

    #[test]
    fn snow_placed_on_a_block_lies_there_as_one_layer() {
        // specification/BLOCKS.md, Snow.
        let mut yard = yard_with(AHEAD, "wanderlands:dirt");
        let placed = BEFORE_AHEAD;
        yard.changed
            .insert(placed - IVec3::Y, Some("wanderlands:dirt".to_owned()));
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, ItemStack::new(SNOW, 4))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, placed).as_deref(), Some(SNOW));
        assert_eq!(layers_at(&app, placed), Some("1"));
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(SNOW, 3)));
    }

    #[test]
    fn snow_is_not_placed_over_air() {
        // specification/BLOCKS.md, Snow: it lies on a solid block.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, ItemStack::new(SNOW, 4))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(SNOW, 4)));
    }

    #[test]
    fn snow_used_on_snow_adds_a_layer_and_eight_is_the_most() {
        // game-mechanics/BLOCKS.md, Blocks: snow: up to 8 layers.
        let mut yard = yard_with(AHEAD, SNOW);
        yard.states
            .insert(AHEAD, crate::blocks::kinds::snow::layer_states(7));
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, ItemStack::new(SNOW, 4))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(layers_at(&app, AHEAD), Some("8"));
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(SNOW, 3)));
        right_click(&mut app);
        assert_eq!(layers_at(&app, AHEAD), Some("8"), "no ninth layer");
        assert_eq!(
            block(&app, BEFORE_AHEAD),
            None,
            "nothing in the air beside it"
        );
    }

    #[test]
    fn with_an_empty_hand_a_right_click_places_nothing() {
        for mode in [GameMode::Survival, GameMode::Creative] {
            let mut app = app_in_the_yard(mode, yard_with(AHEAD, "wanderlands:dirt"));
            holding(&mut app, &[(1, ItemStack::new(COBBLESTONE, 3))], 0);
            look_east(&mut app);
            right_click(&mut app);
            assert_eq!(block(&app, BEFORE_AHEAD), None, "{mode:?}");
        }
    }

    #[test]
    fn an_item_that_is_not_a_block_is_not_placed() {
        let stick = ItemStack::new(crate::crafting::recipes::STICK_ID, 4);
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, stick.clone())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
        assert_eq!(hotbar_slot(&app, 0), Some(stick), "nothing used up");
    }

    #[test]
    fn a_right_click_places_nothing_where_the_player_stands() {
        let mut app = app_in_the_yard(GameMode::Creative, Yard::default());
        holding(&mut app, &[(0, ItemStack::new(COBBLESTONE, 3))], 0);
        look_down(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, UNDER_FEET + IVec3::Y), None);
        assert_eq!(
            app.world().resource::<Yard>().changed.len(),
            0,
            "nothing placed"
        );
    }

    #[test]
    fn a_right_click_places_nothing_where_a_creature_stands() {
        let mut app = app_in_the_yard(GameMode::Creative, yard_with(AHEAD, "wanderlands:dirt"));
        holding(&mut app, &[(0, ItemStack::new(COBBLESTONE, 3))], 0);
        // A cube that fills part of the place before the block, beside the
        // line of view so the block stays pointed at.
        app.world_mut().spawn(crate::creatures::creature(
            &crate::creatures::kinds::PLACEHOLDER_CUBE,
            Vec3::new(2.5, 65.7, -0.45),
        ));
        look_east(&mut app);
        assert_eq!(pointed(&app), pointing::Pointed::Block(AHEAD));
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
    }

    const WORKBENCH: &str = crate::blocks::kinds::workbench::WORKBENCH_ID;

    #[test]
    fn a_right_click_on_a_workbench_opens_the_workbench_screen() {
        // specification/BLOCKS.md, Workbench: using it opens the larger
        // crafting grid; the player uses a block with the right button.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, WORKBENCH));
        look_east(&mut app);
        right_click(&mut app);
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::Workbench);
    }

    #[test]
    fn a_right_click_on_a_furnace_opens_the_screen_of_that_furnace() {
        // specification/BLOCKS.md, Furnace: using it opens its screen; the
        // player uses a block with the right button. The screen shows the
        // slots of the furnace used.
        let furnace = crate::blocks::kinds::furnace::FURNACE_ID;
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, furnace));
        look_east(&mut app);
        right_click(&mut app);
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::Furnace);
        assert_eq!(
            app.world().get_resource::<crate::app_state::UsedBlock>(),
            Some(&crate::app_state::UsedBlock(AHEAD))
        );
    }

    #[test]
    fn a_right_click_on_a_workbench_with_escape_leaves_no_screen_open_after_resume() {
        // specification/CONTROLS.md: Escape opens the in-game menu during
        // play and closes whatever screen is open. Issue #583: a right click
        // on a workbench in the same frame left its screen open behind the
        // menu.
        let mut app = app_in_the_yard_with(
            GameMode::Survival,
            yard_with(AHEAD, WORKBENCH),
            crate::menu::pause_menu::PauseMenuPlugin,
        );
        look_east(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Right);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Escape);
        app.update();
        assert_eq!(
            *app.world().resource::<State<PauseState>>().get(),
            PauseState::Paused,
            "Escape opened the menu"
        );
        assert_eq!(
            *app.world().resource::<State<InGameOverlay>>().get(),
            InGameOverlay::None,
            "no screen open behind the menu"
        );
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(PauseState::Playing);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<InGameOverlay>>().get(),
            InGameOverlay::None,
            "no screen open after Resume"
        );
    }

    #[test]
    fn in_creative_a_right_click_on_a_workbench_places_nothing() {
        // specification/CONTROLS.md: pointing at a usable block, the right
        // button uses it and places nothing, whatever is in hand.
        let mut app = app_in_the_yard(GameMode::Creative, yard_with(AHEAD, WORKBENCH));
        holding(&mut app, &[(0, ItemStack::new(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
    }

    const TORCH: &str = crate::blocks::kinds::torch::ID;

    /// The torch states of the block at `pos` read back: its `facing`.
    fn facing_at(app: &App, pos: IVec3) -> Option<String> {
        let yard = app.world().resource::<Yard>();
        yard.block_states(pos)
            .get(crate::blocks::state::FACING)
            .map(str::to_owned)
    }

    /// An app in survival with a torch in hand and the player looking at
    /// `pos`, which `yard` makes of dirt.
    fn torch_in_hand_looking_at(yard: Yard, pos: IVec3) -> App {
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, ItemStack::new(TORCH, 3))], 0);
        look_at(&mut app, pos);
        app
    }

    #[test]
    fn a_torch_is_placed_on_the_top_of_a_block() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states: the side the torch
        // is set on is a state; specification/BLOCKS.md, Torch: it can be placed on
        // the top of a solid block.
        let below = IVec3::new(1, 64, 0);
        let mut app = torch_in_hand_looking_at(Yard::default(), below);
        right_click(&mut app);
        assert_eq!(block(&app, below + IVec3::Y).as_deref(), Some(TORCH));
        assert_eq!(facing_at(&app, below + IVec3::Y).as_deref(), Some("up"));
    }

    #[test]
    fn a_torch_is_placed_on_a_side_of_a_block_facing_away_from_it() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states: the side the torch
        // is set on is a state. The torch east of nothing: it stands west of the
        // block it is set on, so its state names west.
        let mut app = torch_in_hand_looking_at(yard_with(AHEAD, "wanderlands:dirt"), AHEAD);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(TORCH));
        assert_eq!(facing_at(&app, BEFORE_AHEAD).as_deref(), Some("west"));
    }

    #[test]
    fn in_survival_placing_a_torch_uses_up_one_torch() {
        // specification/GAME-MODES.md, Survival: placing a block uses up one
        // item of it.
        let mut app = torch_in_hand_looking_at(yard_with(AHEAD, "wanderlands:dirt"), AHEAD);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(TORCH, 2)));
    }

    #[test]
    fn a_torch_is_not_placed_under_a_block() {
        // specification/BLOCKS.md, Torch: set on the top or a side of a
        // block, never under one.
        let above = IVec3::new(1, 68, 0);
        let mut app = torch_in_hand_looking_at(yard_with(above, "wanderlands:dirt"), above);
        assert_eq!(pointed(&app), pointing::Pointed::Block(above));
        right_click(&mut app);
        assert_eq!(block(&app, above - IVec3::Y), None, "no torch under it");
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(TORCH, 3)));
    }

    #[test]
    fn a_torch_is_not_set_against_a_block_that_can_be_walked_through() {
        // specification/BLOCKS.md, Torch: set on a solid block;
        // game-mechanics/BLOCKS.md, Blocks: properties: a sapling and a torch
        // are passable.
        for passable in ["wanderlands:sapling", TORCH] {
            let mut app = torch_in_hand_looking_at(yard_with(AHEAD, passable), AHEAD);
            look_east(&mut app);
            assert_eq!(pointed(&app), pointing::Pointed::Block(AHEAD), "{passable}");
            right_click(&mut app);
            assert_eq!(block(&app, BEFORE_AHEAD), None, "{passable}");
            assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(TORCH, 3)));
        }
    }

    #[test]
    fn a_torch_put_into_water_is_destroyed_into_a_torch_item() {
        // specification/BLOCKS.md, Torch: a torch placed in water is destroyed
        // and the water drops it as an item. No block is put there.
        let mut yard = yard_with(AHEAD, "wanderlands:dirt");
        yard.set(BEFORE_AHEAD, Some(crate::blocks::breaking::WATER_ID));
        let mut app = torch_in_hand_looking_at(yard, AHEAD);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(
            block(&app, BEFORE_AHEAD).as_deref(),
            Some(crate::blocks::breaking::WATER_ID),
            "the water stays and no torch is there"
        );
        let dropped = app.world().resource::<Yard>().dropped.clone();
        assert_eq!(dropped, vec![(BEFORE_AHEAD, ItemStack::new(TORCH, 1))]);
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::new(TORCH, 2)));
    }

    #[test]
    fn a_torch_breaks_at_once_by_hand_in_survival_and_drops_one_torch() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass, sapling, torch": at
        // once; game-mechanics/BLOCKS.md, Blocks: drops and tools: a torch
        // drops itself.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, TORCH));
        look_east(&mut app);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, AHEAD), None, "broken on the first tick");
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "one block broken");
        assert_eq!(broken[0].drops, vec![ItemStack::new(TORCH, 1)]);
    }
}

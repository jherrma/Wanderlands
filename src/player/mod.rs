//! The player: a body that walks and falls in the shown world, seen from its
//! eyes. This file adds the systems of the files below to the game.

pub mod cursor;
pub mod ground;
pub mod input;
pub mod movement;
pub mod pointing;
pub mod view;

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::tick::TICKS_PER_SECOND;
use cursor::{hold_cursor, hold_cursor_again, release_cursor};
use ground::Ground;
use input::move_input;
use movement::{Body, tick};
use view::{PreviousFeet, camera_transform, look_around, place_camera};

/// The player: a body seen from its eyes. The systems that read the world it
/// stands in are added by [`GroundPlugin`].
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .add_systems(OnEnter(AppState::InGame), hold_cursor)
            .add_systems(OnExit(AppState::InGame), release_cursor)
            .add_systems(
                Update,
                (hold_cursor_again, look_around, place_camera)
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
        app.add_plugins(pointing::PointingPlugin);
    }
}

/// The player in the world `G`: it starts on it, walks and falls in it, and
/// points at its blocks. The world area adds it for the world it shows.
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
                move_player::<G>.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                pointing::update_pointed::<G>.run_if(in_state(AppState::InGame)),
            );
    }
}

fn spawn_player<G: Ground>(mut commands: Commands, shown: Res<G>) {
    let body = Body::at(shown.start_feet(), 0.0);
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Camera3d::default(),
        body,
        PreviousFeet(body.feet),
        camera_transform(&body, body.feet, 0.0),
    ));
}

fn move_player<G: Ground>(
    keys: Res<ButtonInput<KeyCode>>,
    shown: Res<G>,
    mut players: Query<(&mut Body, &mut PreviousFeet)>,
) {
    let input = move_input(&keys);
    for (mut body, mut previous) in &mut players {
        previous.0 = body.feet;
        tick(&mut body, input, |pos| shown.is_solid(pos));
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::input::InputPlugin;
    use bevy::input::mouse::{AccumulatedMouseMotion, MouseMotion};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
    use std::time::Duration;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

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
        let mut app = App::new();
        app.init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>();
        enter_the_world(app)
    }

    /// A test app in the world that, like the game, gets its input from the
    /// mouse and keyboard messages the window sends.
    fn app_in_the_world_with_input_messages() -> App {
        let mut app = App::new();
        app.add_plugins(InputPlugin);
        enter_the_world(app)
    }

    fn enter_the_world(mut app: App) -> App {
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .init_state::<AppState>()
            .init_resource::<Floor>()
            .add_plugins((PlayerPlugin, GroundPlugin::<Floor>::default()));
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
}

//! The death screen (`specification/PLAYER.md`, Death and return): when the
//! player dies they see that they died and can return to the world. It
//! shows "You died" and one button, **Return to the world**, which the
//! mouse and Enter press (`specification/MENUS.md`). Space, the jump key,
//! does not: a tap in play must not skip the screen. Only returning closes
//! it; the player's death and return themselves are in
//! `crate::player::death`.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Activate};

use super::buttons::{button_colour, menu_button};
use super::submenu::submenu_screen;
use crate::app_state::InGameOverlay;
use crate::player::cursor::{hold_cursor_in_play, release_cursor};
use crate::player::death::ReturnToWorld;
use crate::text::font::interface_text;

/// The text that tells the player they died. No spec states its wording.
pub const DIED_TEXT: &str = "You died";
/// The label of the button that returns the player to the world. No spec
/// states its wording.
pub const RETURN_LABEL: &str = "Return to the world";

/// The death screen.
#[derive(Component)]
pub struct DeathScreen;

/// The button that returns the player to the world.
#[derive(Component)]
pub struct ReturnButton;

/// Adds the death screen.
pub struct DeathScreenPlugin;

impl Plugin for DeathScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ReturnToWorld>()
            .add_systems(
                OnEnter(InGameOverlay::Death),
                (spawn_death_screen, release_cursor),
            )
            .add_systems(OnExit(InGameOverlay::Death), hold_cursor_in_play)
            .add_systems(
                Update,
                (return_with_keys, show_button_state).run_if(in_state(InGameOverlay::Death)),
            )
            .add_observer(on_return);
    }
}

fn spawn_death_screen(mut commands: Commands) {
    commands.spawn((
        DeathScreen,
        DespawnOnExit(InGameOverlay::Death),
        submenu_screen(),
        children![
            (Text::new(DIED_TEXT), interface_text(2.0)),
            menu_button(ReturnButton, RETURN_LABEL),
        ],
    ));
}

/// Enter presses the one button, which is always the selected one. Space
/// does not: it is the jump key, tapped in play when the screen opens.
fn return_with_keys(keys: Res<ButtonInput<KeyCode>>, mut asked: MessageWriter<ReturnToWorld>) {
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        asked.write(ReturnToWorld);
    }
}

/// A click on the button returns the player to the world.
fn on_return(
    activate: On<Activate>,
    buttons: Query<(), With<ReturnButton>>,
    mut asked: MessageWriter<ReturnToWorld>,
) {
    if buttons.contains(activate.entity) {
        asked.write(ReturnToWorld);
    }
}

/// The one button is the selected one and has the strongest colour;
/// hovering and pressing it give visible feedback, as on the other menus.
fn show_button_state(
    mut buttons: Query<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<ReturnButton>>,
) {
    for (hovered, pressed, mut colour) in &mut buttons {
        colour.set_if_neq(BackgroundColor(button_colour(true, hovered.get(), pressed)));
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::app_state::{AppState, PauseState};

    /// How many times the player asked to return to the world.
    #[derive(Resource, Default)]
    struct Asked(usize);

    fn count_asks(mut asked: MessageReader<ReturnToWorld>, mut count: ResMut<Asked>) {
        count.0 += asked.read().count();
    }

    /// A test app in the world with the death screen open.
    fn app_with_the_death_screen_open() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Asked>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins(DeathScreenPlugin)
            .add_systems(Last, count_asks);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Death);
        app.update();
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    fn asked(app: &App) -> usize {
        app.world().resource::<Asked>().0
    }

    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    #[test]
    fn the_death_screen_shows_that_the_player_died() {
        // specification/PLAYER.md, Death and return: the player sees that
        // they died. No spec states the wording.
        let mut app = app_with_the_death_screen_open();
        assert!(texts(&mut app).contains(&DIED_TEXT.to_string()));
    }

    #[test]
    fn the_button_returns_the_player_to_the_world() {
        // specification/PLAYER.md, Death and return: the player can return
        // to the world.
        let mut app = app_with_the_death_screen_open();
        let mut buttons = app
            .world_mut()
            .query_filtered::<Entity, With<ReturnButton>>();
        let found: Vec<Entity> = buttons.iter(app.world()).collect();
        assert_eq!(found.len(), 1, "one return button");
        app.world_mut().trigger(Activate { entity: found[0] });
        app.update();
        assert_eq!(asked(&app), 1);
    }

    #[test]
    fn enter_returns_the_player_to_the_world() {
        // specification/MENUS.md: the keyboard can use every menu; Enter
        // presses the selected button, and the one button is selected.
        let mut app = app_with_the_death_screen_open();
        tap(&mut app, KeyCode::Enter);
        assert_eq!(asked(&app), 1);
    }

    #[test]
    fn space_does_not_return_the_player() {
        // specification/CONTROLS.md: Space is the jump key, tapped in play
        // when the screen opens; it must not skip the screen.
        let mut app = app_with_the_death_screen_open();
        tap(&mut app, KeyCode::Space);
        assert_eq!(asked(&app), 0);
    }

    #[test]
    fn other_keys_do_not_return_the_player() {
        // specification/PLAYER.md, Death and return: the player returns by
        // choosing to; only the keys that press a button do.
        let mut app = app_with_the_death_screen_open();
        tap(&mut app, KeyCode::KeyW);
        assert_eq!(asked(&app), 0);
    }

    #[test]
    fn the_death_screen_closes_when_the_player_returns() {
        // specification/PLAYER.md, Death and return.
        let mut app = app_with_the_death_screen_open();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::None);
        app.update();
        let mut screens = app.world_mut().query_filtered::<(), With<DeathScreen>>();
        assert_eq!(screens.iter(app.world()).count(), 0);
    }

    #[test]
    fn the_return_button_has_the_strongest_colour() {
        // specification/MENUS.md: the selected button has the strongest
        // colour; the one button is the selected one.
        let mut app = app_with_the_death_screen_open();
        app.update();
        let mut colours = app
            .world_mut()
            .query_filtered::<&BackgroundColor, With<ReturnButton>>();
        let found: Vec<Color> = colours.iter(app.world()).map(|c| c.0).collect();
        assert_eq!(found, vec![button_colour(true, false, false)]);
    }
}

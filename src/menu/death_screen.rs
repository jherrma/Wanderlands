//! The death screen (`specification/PLAYER.md`, Death and return;
//! `specification/INTERFACE.md`, Death screen): when the player dies they see that they died and can return to the world. It
//! shows "You died" and one button, **Return to the world**, which the
//! mouse and Enter press (`specification/MENUS.md`). Space, the jump key,
//! does not: a tap in play must not skip the screen. Only returning closes
//! it; the player's death and return themselves are in
//! `crate::player::death`.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Activate};

use super::buttons::{ControlState, death_button};
use super::pause_menu::SaveInProgress;
use super::submenu::{panel_over, world_screen};
use crate::app_state::InGameOverlay;
use crate::controls::{Action, Controls};
use crate::player::cursor::{hold_cursor_in_play, release_cursor};
use crate::player::death::{ReturnToWorld, ReturnsToWorld};
use crate::text::font::interface_text;
use crate::theme::{Paint, TextStyle};

/// The text that tells the player they died. The words of this screen are
/// recorded in `FEATURE-NAMES.md`.
pub const DIED_TEXT: &str = "You died";
/// The label of the button that returns the player to the world.
pub const RETURN_LABEL: &str = "Return to the world";

/// The size of the panel (`game-mechanics/INTERFACE.md`, Interface: screens).
const PANEL_SIZE: Vec2 = Vec2::new(420.0, 196.0);
/// The room above the text and that under the button, less the panel's own,
/// as the approved mockups draw them (`assets-src/ui-mockups/`).
const ABOVE_TEXT: f32 = 16.0;
const UNDER_BUTTON: f32 = 8.0;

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
                (
                    // While the closing game saves the world, the player
                    // stays on the screen, which says how the save goes. The
                    // return follows in the same frame, so that no save starts
                    // in between.
                    return_with_keys
                        .before(ReturnsToWorld)
                        .run_if(not(resource_exists::<SaveInProgress>)),
                    show_button_state,
                )
                    .run_if(in_state(InGameOverlay::Death)),
            )
            .add_observer(on_return);
    }
}

fn spawn_death_screen(mut commands: Commands) {
    commands.spawn((
        DeathScreen,
        DespawnOnExit(InGameOverlay::Death),
        world_screen(Paint::DeathWash),
        children![(
            panel_over(Paint::DeathWash, PANEL_SIZE.x, px(PANEL_SIZE.y)),
            children![(
                Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    padding: UiRect {
                        top: px(ABOVE_TEXT),
                        bottom: px(UNDER_BUTTON),
                        ..default()
                    },
                    ..default()
                },
                children![
                    (Text::new(DIED_TEXT), interface_text(TextStyle::Died)),
                    death_button(ReturnButton, RETURN_LABEL),
                ],
            )],
        )],
    ));
}

/// Enter, or the confirm button of a controller, presses the one button, which is always the selected one. Space
/// does not: it is the jump key, tapped in play when the screen opens.
fn return_with_keys(controls: Controls, mut asked: MessageWriter<ReturnToWorld>) {
    if controls.just_pressed(Action::ConfirmWithoutSpace) {
        asked.write(ReturnToWorld);
    }
}

/// A click on the button returns the player to the world.
fn on_return(
    activate: On<Activate>,
    buttons: Query<(), With<ReturnButton>>,
    saving: Option<Res<SaveInProgress>>,
    mut asked: MessageWriter<ReturnToWorld>,
) {
    if saving.is_none() && buttons.contains(activate.entity) {
        asked.write(ReturnToWorld);
    }
}

/// The one button is always the selected one;
/// hovering and pressing it give visible feedback, as on the other menus.
fn show_button_state(
    mut buttons: Query<(&Hovered, Has<Pressed>, &mut ControlState), With<ReturnButton>>,
) {
    for (hovered, pressed, mut state) in &mut buttons {
        state.set_if_neq(ControlState {
            focused: true,
            hovered: hovered.get(),
            pressed,
            current: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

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
    fn the_world_stays_sharp_behind_the_death_screen() {
        // specification/INTERFACE.md, Backdrops.
        use crate::glass::{Glass, GlassKind};
        let mut app = app_with_the_death_screen_open();
        let mut glasses = app.world_mut().query::<&Glass>();
        let kinds: Vec<_> = glasses.iter(app.world()).map(|glass| glass.kind).collect();
        assert_eq!(kinds, [GlassKind::Panel], "only the panel blurs the world");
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
    fn the_confirm_button_returns_the_player_and_the_cancel_button_does_not() {
        // specification/MENUS.md, The death screen.
        use crate::controls::simulated::{connect, tap as press};
        let mut app = app_with_the_death_screen_open();
        let pad = connect(&mut app);
        press(&mut app, pad, GamepadButton::East);
        assert_eq!(asked(&app), 0);
        press(&mut app, pad, GamepadButton::South);
        assert_eq!(asked(&app), 1);
    }
}

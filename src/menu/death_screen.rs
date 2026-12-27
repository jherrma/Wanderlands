//! The death screen (`specification/PLAYER.md`, Death and return;
//! `specification/INTERFACE.md`, Death screen): when the player dies they see
//! that they died and can return to the world. It shows "You died" and the
//! button **Return to the world**, and, while the player's spawn point is a
//! bed, below it **Return to the world's start**
//! (`specification/MENUS.md`, The death screen). The mouse and Enter press a
//! button. Space, the jump key, does not: a tap in play must not skip the
//! screen. For the same reason a click and a controller button do nothing for a
//! moment after it opens. Only returning closes it; the player's death and return
//! themselves are in `crate::player::death`.

use std::time::Duration;

use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;

use super::buttons::death_button;
use super::navigation::{
    MenuSelection, pointer_moved, press_selected, select_hovered, selection_step,
    show_button_state, stepped,
};
use super::submenu::{panel_over, world_screen};
use crate::app_state::InGameOverlay;
use crate::controls::{Action, Controls};
use crate::player::cursor::{hold_cursor_in_play, release_cursor};
use crate::player::death::{ReturnTo, ReturnToWorld};
use crate::player::local::LocalPlayer;
use crate::player::spawn::BedSpawn;
use crate::text::font::interface_text;
use crate::theme::{Paint, TextStyle};

/// The text that tells the player they died. The words of this screen are
/// recorded in `FEATURE-NAMES.md`.
pub const DIED_TEXT: &str = "You died";
/// The label of the button that returns the player at their spawn point.
pub const RETURN_LABEL: &str = "Return to the world";
/// The label of the button that returns the player at the world's original
/// spawn point.
pub const RETURN_TO_START_LABEL: &str = "Return to the world's start";

/// The width of the panel, its height with one button and with two, and the
/// room between the two (`game-mechanics/INTERFACE.md`, Interface: screens).
const PANEL_WIDTH: f32 = 420.0;
const HEIGHT_WITH_ONE: f32 = 196.0;
const HEIGHT_WITH_TWO: f32 = 250.0;
const BETWEEN_BUTTONS: f32 = 10.0;
/// The room above the text and that under the buttons, less the panel's own,
/// as the approved mockups draw them.
const ABOVE_TEXT: f32 = 16.0;
const UNDER_BUTTON: f32 = 8.0;

/// How long after the screen opens clicks and controller buttons do nothing
/// (`game-mechanics/INTERFACE.md`, Interface: screens).
const TOO_EARLY: Duration = Duration::from_millis(700);

/// The death screen.
#[derive(Component)]
pub struct DeathScreen;

/// When the screen opened, in the time since the game started.
#[derive(Component)]
struct OpenedAt(Duration);

/// The panel of the death screen.
#[derive(Component)]
struct DeathPanel;

/// A button of the death screen, by where it returns the player.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReturnButton(pub ReturnTo);

/// The selected button of the death screen: the one Enter presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct DeathSelection(ReturnButton);

impl Default for DeathSelection {
    fn default() -> Self {
        Self(ReturnButton(ReturnTo::AtSpawnPoint))
    }
}

impl MenuSelection for DeathSelection {
    type Action = ReturnButton;

    fn selected(&self) -> ReturnButton {
        self.0
    }

    fn select(&mut self, action: ReturnButton) {
        self.0 = action;
    }
}

/// Adds the death screen.
pub struct DeathScreenPlugin;

impl Plugin for DeathScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ReturnToWorld>()
            .init_resource::<DeathSelection>()
            .add_systems(
                OnEnter(InGameOverlay::Death),
                (spawn_death_screen, release_cursor),
            )
            .add_systems(OnExit(InGameOverlay::Death), hold_cursor_in_play)
            .add_systems(
                Update,
                (
                    take_away_the_start,
                    // The pointer rests where it was held in play, maybe on a
                    // button. The first look only notes where that is: no
                    // button is hovered yet in the frame the screen opens.
                    select_hovered::<DeathSelection>.run_if(pointer_moved),
                    navigate_with_keys,
                    // After the keys: a press read in this frame is from
                    // before it, for the controller as for the mouse.
                    take_clicks_after_a_moment,
                    show_button_state::<DeathSelection>,
                )
                    .chain()
                    .run_if(in_state(InGameOverlay::Death)),
            )
            .add_observer(on_return);
    }
}

/// Whether the spawn point of the player at this computer is a bed that still stands.
fn at_a_bed(own: &Query<&BedSpawn, With<LocalPlayer>>) -> bool {
    own.iter().any(|spawn| spawn.bed().is_some())
}

fn spawn_death_screen(
    mut commands: Commands,
    mut selection: ResMut<DeathSelection>,
    own: Query<&BedSpawn, With<LocalPlayer>>,
    time: Res<Time<Real>>,
) {
    *selection = DeathSelection::default();
    let two = at_a_bed(&own);
    let height = if two {
        HEIGHT_WITH_TWO
    } else {
        HEIGHT_WITH_ONE
    };
    let buttons = Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(BETWEEN_BUTTONS),
        ..default()
    };
    let content = Node {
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
    };
    commands
        .spawn((
            DeathScreen,
            OpenedAt(time.elapsed()),
            DespawnOnExit(InGameOverlay::Death),
            world_screen(Paint::DeathWash),
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    DeathPanel,
                    panel_over(Paint::DeathWash, PANEL_WIDTH, px(height)),
                ))
                .with_children(|panel| {
                    panel.spawn(content).with_children(|content| {
                        content.spawn((Text::new(DIED_TEXT), interface_text(TextStyle::Died)));
                        content.spawn(buttons).with_children(|buttons| {
                            let button = |to, label| {
                                let button = death_button(ReturnButton(to), label);
                                // Dimmed too, as every control that takes no
                                // clicks (`specification/INTERFACE.md`).
                                (button, InteractionDisabled)
                            };
                            buttons.spawn(button(ReturnTo::AtSpawnPoint, RETURN_LABEL));
                            if two {
                                let start = ReturnTo::AtWorldStart;
                                buttons.spawn(button(start, RETURN_TO_START_LABEL));
                            }
                        });
                    });
                });
        });
}

/// A click still coming from the fight presses nothing: the buttons take clicks
/// only a moment after the screen opened. One that began before does nothing
/// when it ends, either.
fn take_clicks_after_a_moment(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screens: Query<&OpenedAt>,
    early: Query<Entity, (With<ReturnButton>, With<InteractionDisabled>)>,
) {
    let open_for = |opened: &OpenedAt| time.elapsed().saturating_sub(opened.0);
    if screens.iter().all(|opened| open_for(opened) >= TOO_EARLY) {
        for button in &early {
            commands.entity(button).remove::<InteractionDisabled>();
        }
    }
}

/// When the bed goes while the screen is open, **Return to the world's start**
/// goes too, and the other button has the focus.
fn take_away_the_start(
    mut commands: Commands,
    mut selection: ResMut<DeathSelection>,
    own: Query<&BedSpawn, With<LocalPlayer>>,
    buttons: Query<(Entity, &ReturnButton)>,
    mut panels: Query<&mut Node, With<DeathPanel>>,
) {
    if at_a_bed(&own) {
        return;
    }
    for (button, action) in &buttons {
        if action.0 == ReturnTo::AtWorldStart {
            commands.entity(button).despawn();
            *selection = DeathSelection::default();
            for mut panel in &mut panels {
                panel.height = px(HEIGHT_WITH_ONE);
            }
        }
    }
}

/// The arrow keys, Tab and a controller move between the buttons; Enter, or
/// the confirm button of a controller, presses the selected one. Space does
/// not: it is the jump key, tapped in play when the screen opens. While the
/// buttons take no clicks, the confirm button does nothing either.
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut selection: ResMut<DeathSelection>,
    buttons: Query<(Entity, &ReturnButton)>,
    early: Query<(), (With<ReturnButton>, With<InteractionDisabled>)>,
    own: Query<&BedSpawn, With<LocalPlayer>>,
) {
    let step = selection_step(&controls, true);
    if step != 0 && at_a_bed(&own) {
        let both = [ReturnTo::AtSpawnPoint, ReturnTo::AtWorldStart].map(ReturnButton);
        selection.0 = stepped(&both, selection.0, step);
    }
    let confirm = Action::ConfirmWithoutSpace;
    if controls.just_pressed_on_keyboard_or_mouse(confirm)
        || early.is_empty() && controls.just_pressed_on_controller(confirm)
    {
        press_selected(&mut commands, &buttons, &selection.0);
    }
}

/// A pressed button returns the player to the world.
fn on_return(
    activate: On<Activate>,
    buttons: Query<&ReturnButton>,
    own: Option<Single<Entity, With<LocalPlayer>>>,
    mut asked: MessageWriter<ReturnToWorld>,
) {
    if let (Ok(button), Some(player)) = (buttons.get(activate.entity), own) {
        asked.write(ReturnToWorld {
            player: *player,
            to: button.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerClick, PointerPress, PointerRelease};
    use bevy::picking::hover::Hovered;
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui_widgets::ButtonPlugin;
    use bevy::window::PrimaryWindow;

    use super::super::buttons::ControlState;
    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::controls::simulated::{connect, set_button, tap as press};
    use crate::player::death::ReturnTo::{AtSpawnPoint, AtWorldStart};

    /// The spawn point of a player who used a bed.
    const BED: BedSpawn = BedSpawn::At(IVec3::new(3, 70, 5));

    /// How the player asked to return to the world, each time.
    #[derive(Resource, Default)]
    struct Asked(Vec<ReturnTo>);

    fn note_asks(mut asked: MessageReader<ReturnToWorld>, mut noted: ResMut<Asked>) {
        noted.0.extend(asked.read().map(|asked| asked.to));
    }

    /// A test app in the world with the death screen open, for a player who
    /// used no bed.
    fn app_with_the_death_screen_open() -> App {
        app_with_a_dead_player(BedSpawn::None)
    }

    /// A test app in the world with the death screen open, for a player with
    /// this spawn point. No time passes until a test [`wait`]s.
    fn app_with_a_dead_player(spawn: BedSpawn) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, ButtonPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Asked>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins(DeathScreenPlugin)
            .add_systems(Last, note_asks);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.world_mut().spawn((LocalPlayer, spawn));
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Death);
        app.update();
        app
    }

    /// Lets this many milliseconds pass.
    fn wait(app: &mut App, millis: u64) {
        let passes = |time| TimeUpdateStrategy::ManualDuration(Duration::from_millis(time));
        app.insert_resource(passes(millis));
        app.update();
        app.insert_resource(passes(0));
    }

    /// Presses the mouse on `button`, or lets go of it there, which is a click.
    fn set_mouse(app: &mut App, button: Entity, held: bool) {
        // A pointer event goes from a node up to its window.
        app.world_mut().register_component::<Window>();
        let location = Location {
            target: bevy::camera::NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::ZERO,
        };
        let pointer = Pointer::new(PointerId::Mouse, location);
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
        if held {
            app.world_mut().trigger(PointerPress {
                entity: button,
                pointer,
                button: PointerButton::Primary,
                hit,
                count: 1,
            });
        } else {
            app.world_mut().trigger(PointerClick {
                entity: button,
                pointer: pointer.clone(),
                button: PointerButton::Primary,
                hit: hit.clone(),
                duration: Duration::ZERO,
                count: 1,
            });
            app.world_mut().trigger(PointerRelease {
                entity: button,
                pointer,
                button: PointerButton::Primary,
                hit,
            });
        }
        app.update();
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

    fn asked(app: &App) -> &[ReturnTo] {
        &app.world().resource::<Asked>().0
    }

    /// The buttons of the screen, the upper one first.
    fn buttons(app: &mut App) -> Vec<(Entity, ReturnTo)> {
        let mut parents = app
            .world_mut()
            .query_filtered::<&ChildOf, With<ReturnButton>>();
        let Some(parent) = parents.iter(app.world()).next().map(ChildOf::parent) else {
            return Vec::new();
        };
        let children = app.world().get::<Children>(parent);
        children
            .into_iter()
            .flat_map(|children| children.iter())
            .filter_map(|child| Some((child, app.world().get::<ReturnButton>(child)?.0)))
            .collect()
    }

    /// Where the button with the focus returns the player.
    fn focused(app: &mut App) -> Vec<ReturnTo> {
        let mut buttons = app.world_mut().query::<(&ReturnButton, &ControlState)>();
        let focused = buttons.iter(app.world()).filter(|(_, state)| state.focused);
        focused.map(|(button, _)| button.0).collect()
    }

    fn panel_height(app: &mut App) -> Vec<Val> {
        let mut panels = app.world_mut().query_filtered::<&Node, With<DeathPanel>>();
        panels.iter(app.world()).map(|node| node.height).collect()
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
        let found = buttons(&mut app);
        assert_eq!(found.len(), 1, "one return button");
        app.world_mut().trigger(Activate { entity: found[0].0 });
        app.update();
        assert_eq!(asked(&app), [AtSpawnPoint]);
    }

    #[test]
    fn enter_returns_the_player_to_the_world() {
        // specification/MENUS.md: the keyboard can use every menu; Enter
        // presses the selected button, and the one button is selected.
        // Moving on from it stays on it.
        let mut app = app_with_the_death_screen_open();
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(asked(&app), [AtSpawnPoint]);
    }

    #[test]
    fn space_does_not_return_the_player() {
        // specification/CONTROLS.md: Space is the jump key, tapped in play
        // when the screen opens; it must not skip the screen.
        let mut app = app_with_the_death_screen_open();
        tap(&mut app, KeyCode::Space);
        assert_eq!(asked(&app), []);
    }

    #[test]
    fn the_confirm_button_returns_the_player_and_the_cancel_button_does_not() {
        // specification/MENUS.md, The death screen.
        let mut app = app_with_the_death_screen_open();
        let pad = connect(&mut app);
        wait(&mut app, 700);
        press(&mut app, pad, GamepadButton::East);
        assert_eq!(asked(&app), []);
        press(&mut app, pad, GamepadButton::South);
        assert_eq!(asked(&app), [AtSpawnPoint]);
    }

    // specification/MENUS.md, The death screen: for a short moment after the
    // screen opens a click does nothing, also one that ends after it;
    // game-mechanics/INTERFACE.md: 0.7 seconds.
    #[test]
    fn a_click_from_the_fight_presses_no_button() {
        let mut app = app_with_a_dead_player(BED);
        let second = buttons(&mut app)[1].0;
        wait(&mut app, 690);
        set_mouse(&mut app, second, true);
        set_mouse(&mut app, second, false);
        assert_eq!(asked(&app), [], "a click in that moment");
        set_mouse(&mut app, second, true);
        wait(&mut app, 10);
        set_mouse(&mut app, second, false);
        assert_eq!(asked(&app), [], "a click that began in that moment");
        set_mouse(&mut app, second, true);
        set_mouse(&mut app, second, false);
        assert_eq!(asked(&app), [AtWorldStart]);
    }

    // The same rule for a controller, whose button may also be held since the
    // fight. Enter is no key of the fight and works at once.
    #[test]
    fn a_controller_button_from_the_fight_presses_no_button() {
        let mut app = app_with_the_death_screen_open();
        let pad = connect(&mut app);
        wait(&mut app, 690);
        set_button(&mut app, pad, GamepadButton::South, true);
        wait(&mut app, 10);
        app.update();
        assert_eq!(asked(&app), []);
        set_button(&mut app, pad, GamepadButton::South, false);
        app.update();
        press(&mut app, pad, GamepadButton::South);
        assert_eq!(asked(&app), [AtSpawnPoint]);

        let mut app = app_with_the_death_screen_open();
        tap(&mut app, KeyCode::Enter);
        assert_eq!(asked(&app), [AtSpawnPoint]);
    }

    // specification/MENUS.md, The death screen: when the spawn point is a bed
    // that is still there, the screen also shows "Return to the world's start",
    // below the other button (specification/INTERFACE.md, Death screen).
    #[test]
    fn a_player_with_a_bed_can_also_return_to_the_start() {
        let start = RETURN_TO_START_LABEL.to_string();
        for spawn in [BedSpawn::None, BedSpawn::Gone] {
            let mut app = app_with_a_dead_player(spawn);
            assert!(!texts(&mut app).contains(&start), "{spawn:?}");
            assert_eq!(panel_height(&mut app), [px(196)], "{spawn:?}");
        }
        let mut app = app_with_a_dead_player(BED);
        assert!(texts(&mut app).contains(&start));
        // game-mechanics/INTERFACE.md, Interface: screens.
        assert_eq!(panel_height(&mut app), [px(250)]);
        let found = buttons(&mut app);
        let to: Vec<_> = found.iter().map(|(_, to)| *to).collect();
        assert_eq!(to, [AtSpawnPoint, AtWorldStart]);
        app.world_mut().trigger(Activate { entity: found[1].0 });
        app.update();
        assert_eq!(asked(&app), [AtWorldStart]);
    }

    // The same section: "Return to the world" has the focus when the screen
    // opens, and the player moves between the buttons as on other menu screens.
    #[test]
    fn the_keys_move_between_the_two_buttons() {
        let mut app = app_with_a_dead_player(BED);
        app.update();
        assert_eq!(focused(&mut app), [AtSpawnPoint]);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(focused(&mut app), [AtWorldStart]);
        tap(&mut app, KeyCode::Space);
        assert_eq!(asked(&app), [], "Space presses neither");
        tap(&mut app, KeyCode::Enter);
        assert_eq!(asked(&app), [AtWorldStart]);
        tap(&mut app, KeyCode::Tab);
        assert_eq!(focused(&mut app), [AtSpawnPoint]);
    }

    // The same section: the next time the screen opens, the first button has
    // the focus again.
    #[test]
    fn the_screen_opens_with_the_first_button_selected() {
        let mut app = app_with_a_dead_player(BED);
        tap(&mut app, KeyCode::ArrowDown);
        for overlay in [InGameOverlay::None, InGameOverlay::Death] {
            app.world_mut()
                .resource_mut::<NextState<InGameOverlay>>()
                .set(overlay);
            app.update();
        }
        app.update();
        assert_eq!(focused(&mut app), [AtSpawnPoint]);
    }

    // The same section: a pointer that rests on the second button as the screen
    // opens does not take the focus from the first; one that moves there does.
    #[test]
    fn a_resting_pointer_leaves_the_focus_on_the_first_button() {
        let mut app = app_with_a_dead_player(BED);
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(640.0, 430.0)));
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        for overlay in [InGameOverlay::None, InGameOverlay::Death] {
            app.world_mut()
                .resource_mut::<NextState<InGameOverlay>>()
                .set(overlay);
            app.update();
        }
        let second = buttons(&mut app)[1].0;
        app.world_mut().entity_mut(second).insert(Hovered(true));
        app.update();
        app.update();
        assert_eq!(focused(&mut app), [AtSpawnPoint]);
        if let Some(mut window) = app.world_mut().get_mut::<Window>(window) {
            window.set_cursor_position(Some(Vec2::new(641.0, 430.0)));
        }
        app.update();
        assert_eq!(focused(&mut app), [AtWorldStart]);
    }

    // The same section: if the bed goes while the screen is open, the second
    // button goes too, and the first one has the focus.
    #[test]
    fn the_second_button_goes_with_the_bed() {
        let mut app = app_with_a_dead_player(BED);
        tap(&mut app, KeyCode::ArrowDown);
        let mut spawns = app.world_mut().query::<&mut BedSpawn>();
        for mut spawn in spawns.iter_mut(app.world_mut()) {
            *spawn = BedSpawn::Gone;
        }
        app.update();
        app.update();
        let left: Vec<_> = buttons(&mut app).iter().map(|(_, to)| *to).collect();
        assert_eq!(left, [AtSpawnPoint]);
        assert_eq!(focused(&mut app), [AtSpawnPoint]);
        assert_eq!(panel_height(&mut app), [px(196)]);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(asked(&app), [AtSpawnPoint]);
    }
}

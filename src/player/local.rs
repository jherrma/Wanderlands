//! The player at this computer: the pointer the window holds, the mouse and the
//! stick that turn the view, and the camera at the eyes. The rules do without
//! it ([`PlayerPlugin`](super::PlayerPlugin)), so they run without a window.

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::app_state::{
    AppState, InGameOverlay, PauseState, menu_closed, overlay_open, player_controls,
};
use crate::controls::{Action, Controls};
use crate::inventory::HOTBAR_SLOTS;

use super::cursor::{hold_cursor, hold_cursor_again, release_cursor};
use super::input::PlayerInput;
use super::screens::{ScreensTurn, add_screens};
use super::view::{
    MouseCounts, PointerHeld, TurnSpeeds, TurnsView, look_around, look_with_stick, place_camera,
};

/// Marks the player this game belongs to: the one at this computer, whose eyes
/// the picture is drawn from, whose bars and items are on the screen and whose
/// menus are open. A world may hold other players beside them
/// (`specification/MULTIPLAYER.md`, Playing together).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LocalPlayer;

/// What the player at this computer has of `T`, for what shows it to them. Where
/// there may be no such player yet, ask for an `Option` of it.
pub type Own<'w, 's, T> = Single<'w, 's, Ref<'static, T>, With<LocalPlayer>>;

/// [`Own`], to be changed.
pub type OwnMut<'w, 's, T> = Single<'w, 's, &'static mut T, With<LocalPlayer>>;

/// What the player at this computer needs in this build: [`LocalPlayerPlugin`],
/// and on macOS the reader of the mouse's own movement with it.
pub struct LocalPlayerPlugins;

impl PluginGroup for LocalPlayerPlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>().add(LocalPlayerPlugin);
        #[cfg(target_os = "macos")]
        let group = group.add(super::mac_mouse::MacMousePlugin);
        group
    }
}

/// Whether `plugins` hold everything [`LocalPlayerPlugins`] adds for this
/// build. Only the game's own test uses it, so the private readers stay
/// private.
#[cfg(test)]
pub(crate) fn has_the_local_player(plugins: &PluginGroupBuilder) -> bool {
    let has = plugins.contains::<LocalPlayerPlugin>();
    #[cfg(target_os = "macos")]
    let has = has && plugins.contains::<super::mac_mouse::MacMousePlugin>();
    has
}

/// Holds the pointer during play, turns the view and sees the world from the
/// player's eyes.
pub struct LocalPlayerPlugin;

impl Plugin for LocalPlayerPlugin {
    fn build(&self, app: &mut App) {
        // The player enters with the camera, in the same step.
        app.add_plugins(OwnInputPlugin)
            .register_required_components::<LocalPlayer, Camera3d>()
            .init_resource::<PointerHeld>()
            .init_resource::<TurnSpeeds>()
            .init_resource::<MouseCounts>()
            .add_systems(OnEnter(AppState::InGame), hold_cursor)
            .add_systems(OnExit(AppState::InGame), release_cursor)
            // The in-game menu gives the pointer back for its buttons, and
            // closing it holds the pointer again for play.
            .add_systems(OnEnter(PauseState::Paused), release_cursor)
            .add_systems(OnExit(PauseState::Paused), hold_cursor)
            .add_systems(
                Update,
                (
                    hold_cursor_again.run_if(menu_closed),
                    look_around.in_set(TurnsView).run_if(player_controls),
                    look_with_stick.in_set(TurnsView).run_if(player_controls),
                    place_camera,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Hands what the player at this computer does with the keyboard, the mouse and
/// the controllers to the rules, as the [`PlayerInput`] of that player.
pub struct OwnInputPlugin;

impl Plugin for OwnInputPlugin {
    fn build(&self, app: &mut App) {
        add_screens(app);
        // Before the ticks of the frame, and after a screen has opened or
        // closed for it.
        app.add_systems(
            RunFixedMainLoop,
            read_own_input
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                .after(ScreensTurn)
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// The actions the rules ask for, but for those of [`works_on_screens`].
const IN_PLAY: [Action; 13] = [
    Action::Forward,
    Action::Back,
    Action::Left,
    Action::Right,
    Action::Jump,
    Action::Duck,
    Action::KeepFooting,
    Action::Run,
    Action::Break,
    Action::Use,
    Action::WholeStack,
    Action::PreviousSlot,
    Action::NextSlot,
];

/// The actions the rules ask for that a key also does while a screen is open
/// ([`Controls::just_pressed_behind`]).
fn works_on_screens() -> impl Iterator<Item = Action> {
    let slots = (0..HOTBAR_SLOTS as u8).map(Action::Slot);
    [Action::Inventory, Action::Drop].into_iter().chain(slots)
}

/// While a screen is open, what is held or triggered belongs to it, but for the
/// few actions that also work there and the key held to drop a whole stack.
fn read_own_input(
    controls: Controls,
    overlay: Option<Res<State<InGameOverlay>>>,
    pause: Option<Res<State<PauseState>>>,
    mut players: Query<&mut PlayerInput, With<LocalPlayer>>,
) {
    let mut input = PlayerInput::default();
    // The in-game menu leaves nothing to the world, which may go on behind it, who
    // sleeps does nothing, and in the message area the keys write.
    let paused = pause.is_some_and(|pause| *pause.get() == PauseState::Paused);
    let alone = [InGameOverlay::Sleep, InGameOverlay::Messages];
    let takes_all = (overlay.as_deref()).is_some_and(|overlay| alone.contains(overlay.get()));
    if paused || takes_all {
        for mut own in &mut players {
            own.set_if_neq(input.clone());
        }
        return;
    }
    let on_screen = overlay_open(overlay.as_deref());
    for action in IN_PLAY {
        if on_screen && action != Action::WholeStack {
            continue;
        }
        if controls.pressed(action) {
            input.hold(action);
        }
        input.trigger(action, controls.times_pressed(action));
    }
    for action in works_on_screens() {
        let pressed = controls.just_pressed_behind(action, overlay.as_deref());
        input.trigger(action, i32::from(pressed));
    }
    if !on_screen {
        input.push(controls.move_stick());
    }
    for mut own in &mut players {
        own.set_if_neq(input.clone());
    }
}

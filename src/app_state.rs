//! The top-level states of the client and the game's window title.

use bevy::prelude::*;

use crate::player::local::LocalPlayer;
use crate::player::movement::Body;

/// The window title on every platform, and the game's name on the main menu.
pub const WINDOW_TITLE: &str = "Wanderlands";

/// The top-level states of the client.
#[derive(States, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    InGame,
}

/// Whether the player at this computer has the in-game menu (the pause menu)
/// open. It exists only while
/// the player is in a world, and every world starts with the menu closed.
#[derive(SubStates, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[source(AppState = AppState::InGame)]
pub enum PauseState {
    #[default]
    Playing,
    Paused,
}

/// Which in-game overlay the player at this computer has open over the running
/// world, and what any player may have open ([`OpenScreen`](crate::player::screens::OpenScreen)): a screen such as
/// the inventory that, unlike the pause menu, does not pause the world. It
/// exists only while the player is in a world, and every world starts with
/// none open.
///
/// [`moves_on`] does not read this state, so an open overlay never pauses
/// the world: only [`PauseState::Paused`] does, and only for a player who is
/// alone. Escape is not handled by an
/// overlay: the in-game menu's Escape handler closes whatever overlay is
/// open and opens the in-game menu in its place, except for the message
/// area, which it only closes, the death screen, which stays open, and sleep,
/// which goes on under the menu.
#[derive(SubStates, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[source(AppState = AppState::InGame)]
pub enum InGameOverlay {
    #[default]
    None,
    /// The inventory screen (`crate::inventory`, `crate::hud`).
    Inventory,
    /// The screen of a used workbench: the inventory screen with the
    /// workbench's 3 by 3 crafting grid in place of the inventory's own
    /// (`crate::blocks::kinds::workbench`, `crate::hud`).
    Workbench,
    /// The screen of a used furnace: its input, fuel and output slots and
    /// its progress indicator over the player's own slots
    /// (`crate::blocks::kinds::furnace`, `crate::hud`). [`UsedBlock`] holds
    /// the furnace's place.
    Furnace,
    /// The screen of a used chest: its slots over the player's own
    /// (`crate::blocks::kinds::chest`, `crate::hud`).
    /// [`UsedChest`](crate::blocks::kinds::chest::UsedChest) holds the places
    /// of its blocks.
    Chest,
    /// The side panel of the debug world generation tool, in debug builds
    /// only (`specification/MENUS.md`, Debug world generation).
    WorldGenPanel,
    /// The death screen, from the player's death until they return to the
    /// world (`specification/PLAYER.md`, Death and return;
    /// `crate::player::death`, `crate::menu::death_screen`). Only returning
    /// closes it: Escape, the inventory key and the panel key leave it open.
    Death,
    /// The player sleeps (`specification/PLAYER.md`, Sleeping; `crate::player::sleeping`,
    /// `crate::hud::sleep_view`). Only waking closes it.
    Sleep,
    /// The message area, opened to read the older messages
    /// (`specification/MENUS.md`, Messages; `crate::hud::messages`).
    Messages,
}

/// The place of the block whose screen a player has open, such as the furnace whose
/// slots the furnace screen shows. Set when the player uses the block; a chest
/// sets [`UsedChest`](crate::blocks::kinds::chest::UsedChest) instead.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsedBlock(pub IVec3);

/// There while the world is shared with other games, also while nobody else is in
/// it (`specification/MULTIPLAYER.md`, Opening a world and Playing together).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedWorld {
    /// Others can come to the world of this game.
    Hosted,
    /// The world of a server while nobody is on it. It stands still
    /// (`specification/SERVER.md`), and nobody plays it at this computer.
    Empty,
    /// The world is that of another game or of a server, which decides what
    /// happens in it: this one shows it and leaves its rules alone.
    Visited,
}

/// The players at other computers.
pub type Others<'w, 's> = Query<'w, 's, (), (With<Body>, Without<LocalPlayer>)>;

/// True while the rules of the world run here: while it moves on ([`moves_on`])
/// and is not another's ([`SharedWorld::Visited`]).
pub fn playing(
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    others: Others,
    shared: Option<Res<SharedWorld>>,
) -> bool {
    let here = shared.as_deref() != Some(&SharedWorld::Visited);
    here && moves_on(app, pause, others, shared)
}

/// True unless the world is another's ([`SharedWorld::Visited`]), whose rules run
/// there. It is for what also has to happen while the world stands still.
pub fn rules_run_here(shared: Option<Res<SharedWorld>>) -> bool {
    shared.is_none_or(|shared| *shared != SharedWorld::Visited)
}

/// True while the world moves on. The in-game menu pauses the world of a player
/// who is alone in it, and stops nothing for other players
/// (`specification/MULTIPLAYER.md`, Playing together). An app that has no
/// [`PauseState`] never pauses. An open [`InGameOverlay`] does not pause the
/// world.
pub fn moves_on(
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    others: Others,
    shared: Option<Res<SharedWorld>>,
) -> bool {
    in_game(app) && !stands_still(pause, others, shared)
}

/// True while the world stands still: the only player in it has the in-game menu
/// open, and nobody else can come, or it is a server's and nobody is there.
pub fn stands_still(
    pause: Option<Res<State<PauseState>>>,
    others: Others,
    shared: Option<Res<SharedWorld>>,
) -> bool {
    match shared.as_deref() {
        Some(shared) => *shared == SharedWorld::Empty,
        None => is_paused(pause.as_deref()) && others.is_empty(),
    }
}

/// True while the player at this computer is in a world and has the in-game menu
/// closed. For the rules of the world ask [`playing`].
pub fn menu_closed(
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
) -> bool {
    in_game(app) && !is_paused(pause.as_deref())
}

fn in_game(app: Option<Res<State<AppState>>>) -> bool {
    app.is_some_and(|app| *app.get() == AppState::InGame)
}

/// The systems that open an in-game overlay from the player's input, such
/// as the inventory key and a right click on a workbench. The in-game
/// menu's Escape handler runs after them, so Escape pressed in the same
/// frame always wins: no overlay it opens in that frame stays open
/// (issue #583).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpensOverlay;

/// True while the player at this computer has neither the in-game menu nor an
/// in-game overlay open: the time in which their input looks around, walks, breaks
/// and places. For any player of the world ask [`OpenScreen::acts`](crate::player::screens::OpenScreen::acts).
/// While the inventory is open the world keeps running, but the player's
/// view, walking, breaking and placing wait until it closes. An app that has
/// no [`InGameOverlay`] never has one open.
pub fn player_controls(
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    overlay: Option<Res<State<InGameOverlay>>>,
) -> bool {
    menu_closed(app, pause) && !overlay_open(overlay.as_deref())
}

/// True while an in-game overlay such as the inventory is open.
pub fn overlay_open(overlay: Option<&State<InGameOverlay>>) -> bool {
    overlay.is_some_and(|overlay| *overlay.get() != InGameOverlay::None)
}

impl InGameOverlay {
    /// The screens with slots.
    pub const WITH_SLOTS: [InGameOverlay; 4] = [
        InGameOverlay::Inventory,
        InGameOverlay::Workbench,
        InGameOverlay::Furnace,
        InGameOverlay::Chest,
    ];
}

/// True while a screen with slots is open.
pub fn slots_open(overlay: Option<Res<State<InGameOverlay>>>) -> bool {
    overlay.is_some_and(|overlay| InGameOverlay::WITH_SLOTS.contains(overlay.get()))
}

/// True while the in-game menu is open.
fn is_paused(pause: Option<&State<PauseState>>) -> bool {
    pause.is_some_and(|pause| *pause.get() == PauseState::Paused)
}

#[cfg(test)]
mod tests {
    use super::*;

    use bevy::state::app::StatesPlugin;

    #[test]
    fn the_game_starts_on_the_main_menu() {
        assert_eq!(AppState::default(), AppState::MainMenu);
    }

    /// Whether `playing` holds in `app` now.
    fn is_playing(app: &mut App) -> bool {
        app.world_mut()
            .run_system_cached(playing)
            .unwrap_or_default()
    }

    /// A test app in a world, with the pause state and the overlay state.
    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>();
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn set<S: bevy::state::state::FreelyMutableState>(app: &mut App, state: S) {
        app.world_mut().resource_mut::<NextState<S>>().set(state);
        app.update();
    }

    #[test]
    fn the_main_menu_is_not_play() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>();
        app.update();
        assert!(!is_playing(&mut app));
    }

    #[test]
    fn a_world_with_the_menu_closed_is_play() {
        let mut app = app_in_the_world();
        assert!(is_playing(&mut app));
    }

    #[test]
    fn the_pause_menu_pauses_the_world() {
        let mut app = app_in_the_world();
        set(&mut app, PauseState::Paused);
        assert!(!is_playing(&mut app));
        set(&mut app, PauseState::Playing);
        assert!(is_playing(&mut app));
    }

    // specification/MULTIPLAYER.md, Playing together: the server decides what
    // happens, and no menu stops the world for others.
    #[test]
    fn a_guests_game_runs_no_rules_and_its_menu_stops_nothing() {
        let mut app = app_in_the_world();
        app.insert_resource(SharedWorld::Visited);
        for pause in [PauseState::Playing, PauseState::Paused] {
            set(&mut app, pause);
            assert!(!is_playing(&mut app), "{pause:?}");
            let moves = app.world_mut().run_system_cached(moves_on);
            assert!(moves.is_ok_and(|moves| moves), "{pause:?}");
        }
    }

    #[test]
    fn an_open_inventory_does_not_pause_the_world() {
        // The user's decision: the world keeps running while the inventory
        // is open; only the pause menu pauses it.
        let mut app = app_in_the_world();
        set(&mut app, InGameOverlay::Inventory);
        assert!(is_playing(&mut app));
        assert_eq!(
            *app.world().resource::<State<PauseState>>().get(),
            PauseState::Playing
        );
    }

    #[test]
    fn an_open_inventory_freezes_the_players_own_controls() {
        // The world runs on, but the player's view, walking, breaking and
        // placing wait while the inventory is open.
        let mut app = app_in_the_world();
        let controls = |app: &mut App| {
            app.world_mut()
                .run_system_cached(player_controls)
                .unwrap_or_default()
        };
        assert!(controls(&mut app));
        set(&mut app, InGameOverlay::Inventory);
        assert!(!controls(&mut app));
        set(&mut app, InGameOverlay::None);
        assert!(controls(&mut app));
    }

    #[test]
    fn every_world_starts_with_no_overlay_open() {
        let app = app_in_the_world();
        assert_eq!(
            *app.world().resource::<State<InGameOverlay>>().get(),
            InGameOverlay::None
        );
    }
}

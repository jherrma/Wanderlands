//! The screen of the in-game menu for playing with others (`specification/MENUS.md`,
//! The in-game menu with other players). While nobody else can come, it asks for a
//! password, which may stay empty, and for a username if the player has none, and
//! **Open** opens the world to the local network. From then on it says where the world
//! is found, lists the players, removes one of them or closes the world again.

use std::net::{Ipv4Addr, SocketAddr};

use bevy::{
    ecs::message::Messages, input::keyboard::KeyboardInput, prelude::*, ui_widgets::Activate,
    ui_widgets::Button,
};

use super::buttons::{foot_button, primary_foot_button};
use super::fit::{WINDOW_ROOM, fit_window, full_size};
use super::navigation::{
    MenuSelection, press_selected, press_selected_on_confirm, selection_step, show_button_state,
    stepped,
};
use super::new_world::label_line;
use super::pause_menu::PauseScreen;
use super::submenu::{
    BACK_LABEL, ProblemText, panel_foot, panel_head, panel_over, problem_text, show_problem,
    world_screen,
};
use super::text_field::{TextField, Typing, add_typing, text_field, type_key};
use crate::controls::{Action, Controls};
use crate::multiplayer::address::{ServerAddress, own_addresses};
use crate::multiplayer::host::{Host, remove_player};
use crate::player::username::Username;
use crate::protocol::{Password, Secret, Text as Limited};
use crate::settings::{Settings, store_settings};
use crate::storage::DataFolder;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{Paint, SPACE_SMALL, TextStyle};

/// The labels, recorded in `FEATURE-NAMES.md`.
pub const OPEN_TO_NETWORK_LABEL: &str = "Open to network";
pub const PLAYERS_LABEL: &str = "Players";
pub const USERNAME_LABEL: &str = "Username";
pub const PASSWORD_LABEL: &str = "Password";
const OPEN_LABEL: &str = "Open";
const CLOSE_LABEL: &str = "Close to network";
const REMOVE_LABEL: &str = "Remove";

const NO_PASSWORD: &str = "None: everybody can join";
const OPEN_HINT: &str = "Others on your network can then join this world. Whoever enters another \
                         player's username is taken for them. Do not use a password you use \
                         elsewhere.";
/// What a username has to be.
pub const USERNAME_FORM: &str = "A username has 2 to 64 letters, digits, _ or -.";
const CANNOT_OPEN: &str = "The world could not be opened.";

/// The width of the panel, as wide as that of the in-game menu, and the smallest window
/// that holds it with as many players as there can be. Placeholders: the game spec gives
/// no sizes for this screen.
const PANEL_WIDTH: f32 = 420.0;
const SCREEN_NEEDS: Vec2 = Vec2::new(
    PANEL_WIDTH + 2.0 * WINDOW_ROOM,
    PANEL_HEIGHT + 2.0 * WINDOW_ROOM,
);
const PANEL_HEIGHT: f32 = 630.0;
/// The most addresses shown, so that they fit: the likeliest come first.
const MOST_ADDRESSES: usize = 3;
const ROW_HEIGHT: f32 = 44.0;
const UNDER_PARTS: f32 = 20.0;

/// What a control of the screen is for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkAction {
    /// The fields: the keys type into the selected one.
    Username,
    Password,
    Open,
    /// Sends this player away.
    Remove(Entity),
    Close,
    #[default]
    Back,
}

/// What the player has given so far, and the selected control.
#[derive(Resource, Default)]
struct NetworkForm {
    selected: NetworkAction,
    /// The typed username, if one is asked for.
    username: Option<String>,
    password: String,
    problem: Option<&'static str>,
}

impl MenuSelection for NetworkForm {
    type Action = NetworkAction;

    fn selected(&self) -> NetworkAction {
        self.selected
    }

    fn select(&mut self, action: NetworkAction) {
        self.selected = action;
    }
}

/// The players of an open world, by name; the host has no entity.
type Players = Vec<(String, Option<Entity>)>;

/// The root of the screen, which shows these players, or asks how to open the world.
#[derive(Component, Debug, PartialEq)]
struct NetworkScreen(Option<Players>);

impl NetworkForm {
    /// The controls, in the order the selection moves through them.
    fn controls(&self, players: Option<&Players>) -> Vec<NetworkAction> {
        let own = match players {
            None => {
                let username = self.username.as_ref().map(|_| NetworkAction::Username);
                let others = [NetworkAction::Password, NetworkAction::Open];
                username.into_iter().chain(others).collect()
            }
            Some(players) => {
                let guests = players.iter().filter_map(|(_, player)| *player);
                let removes = guests.map(NetworkAction::Remove);
                removes.chain([NetworkAction::Close]).collect::<Vec<_>>()
            }
        };
        own.into_iter().chain([NetworkAction::Back]).collect()
    }

    /// The field the keys type into.
    fn field(&mut self) -> Option<&mut String> {
        match self.selected {
            NetworkAction::Username => self.username.as_mut(),
            NetworkAction::Password => Some(&mut self.password),
            _ => None,
        }
    }

    /// The host the player asks for. A username that was typed is theirs from now on.
    fn host(
        &mut self,
        settings: &mut Settings,
        folder: Option<&DataFolder>,
    ) -> Result<Host, &'static str> {
        if let Some(typed) = &self.username {
            let Some(username) = Username::new(typed) else {
                self.selected = NetworkAction::Username;
                return Err(USERNAME_FORM);
            };
            settings.username = Some(username);
            store_settings(folder, settings);
        }
        let username = settings.username.clone().ok_or(USERNAME_FORM)?;
        let folder = folder.and_then(DataFolder::folder);
        Host::open_to_network(username, password(&self.password), folder).map_err(|error| {
            error!("the world is not opened to the network: {error}");
            CANNOT_OPEN
        })
    }
}

/// The password that `typed` is; nothing is none.
pub(super) fn password(typed: &str) -> Option<Password> {
    let typed = Some(typed).filter(|typed| !typed.is_empty())?;
    Limited::new(typed).map(Secret)
}

/// Whether `typed` is not too long for a password.
pub(super) fn fits_password(typed: &str) -> bool {
    typed.is_empty() || password(typed).is_some()
}

pub(super) struct PauseNetworkPlugin;

impl Plugin for PauseNetworkPlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        app.init_resource::<NetworkForm>()
            .add_systems(
                OnEnter(PauseScreen::Network),
                (start_form, show_screen).chain(),
            )
            .add_systems(OnExit(PauseScreen::Network), full_size)
            .add_systems(
                Update,
                (
                    fit_window(SCREEN_NEEDS),
                    show_screen,
                    navigate_with_keys,
                    show_form,
                    show_button_state::<NetworkForm>,
                )
                    .chain()
                    .run_if(in_state(PauseScreen::Network)),
            )
            .add_observer(on_network_action);
    }
}

fn start_form(
    mut form: ResMut<NetworkForm>,
    settings: Option<Res<Settings>>,
    mut typed: ResMut<Messages<KeyboardInput>>,
) {
    // The key that opened the screen types nothing into its field.
    typed.clear();
    let has_name = settings.is_some_and(|settings| settings.username.is_some());
    *form = NetworkForm {
        username: (!has_name).then(String::new),
        ..default()
    };
}

/// Lays the screen out, anew when the world opens or closes or its players change.
fn show_screen(
    mut commands: Commands,
    host: Option<Res<Host>>,
    mut form: ResMut<NetworkForm>,
    screens: Query<(Entity, &NetworkScreen)>,
) {
    let players = host.as_ref().map(|host| -> Players {
        let players = host.players();
        let named = players.map(|(name, player)| (name.as_str().to_owned(), player));
        named.collect()
    });
    if (screens.iter()).any(|(_, shown)| shown.0 == players) {
        return;
    }
    let before = screens.iter().next();
    let stays = before.is_some_and(|(_, shown)| shown.0.is_some() == players.is_some());
    let controls = form.controls(players.as_ref());
    if !stays || !controls.contains(&form.selected) {
        // A key pressed twice removes nobody and does not close the world again.
        let first = controls.first().filter(|_| players.is_none());
        form.selected = first.copied().unwrap_or_default();
    }
    for (screen, _) in &screens {
        commands.entity(screen).despawn();
    }
    let mut screen = commands.spawn((
        DespawnOnExit(PauseScreen::Network),
        world_screen(Paint::BehindSlots),
    ));
    screen.with_children(|screen| {
        screen
            .spawn(panel_over(Paint::BehindSlots, PANEL_WIDTH, auto()))
            .with_children(|panel| match (&players, &host) {
                (Some(players), Some(host)) => list_players(panel, players, where_it_is(host)),
                _ => ask_how_to_open(panel, &form),
            });
    });
    screen.insert(NetworkScreen(players));
}

fn hint(text: String) -> impl Bundle {
    (
        Text::new(text),
        painted_text(TextStyle::Hint, Paint::SecondaryText),
        Node {
            margin: UiRect::bottom(px(UNDER_PARTS)),
            ..default()
        },
    )
}

fn ask_how_to_open(panel: &mut ChildSpawnerCommands, form: &NetworkForm) {
    panel.spawn(panel_head(OPEN_TO_NETWORK_LABEL, Node::default()));
    panel.spawn(hint(OPEN_HINT.to_owned()));
    let mut field = |action, label, hint| {
        panel.spawn(label_line(label, Node::default()));
        panel.spawn((action, Button, text_field("", false, hint)));
        panel.spawn(Node {
            height: px(UNDER_PARTS),
            ..default()
        });
    };
    if form.username.is_some() {
        field(NetworkAction::Username, USERNAME_LABEL, "Others see it");
    }
    field(NetworkAction::Password, PASSWORD_LABEL, NO_PASSWORD);
    panel.spawn(Node::default()).with_child(problem_text());
    panel.spawn(panel_foot(
        foot_button(NetworkAction::Back, BACK_LABEL),
        primary_foot_button(NetworkAction::Open, OPEN_LABEL),
    ));
}

fn list_players(panel: &mut ChildSpawnerCommands, players: &Players, place: String) {
    panel.spawn(panel_head(PLAYERS_LABEL, Node::default()));
    panel.spawn(hint(place));
    for (name, player) in players {
        panel
            .spawn(Node {
                height: px(ROW_HEIGHT),
                margin: UiRect::bottom(px(SPACE_SMALL)),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    children![(
                        Text::new(name),
                        interface_text(TextStyle::Setting),
                        TextLayout::no_wrap(),
                    )],
                ));
                if let Some(player) = player {
                    row.spawn(foot_button(NetworkAction::Remove(*player), REMOVE_LABEL));
                }
            });
    }
    panel.spawn(Node {
        height: px(UNDER_PARTS - SPACE_SMALL),
        ..default()
    });
    panel.spawn(panel_foot(
        foot_button(NetworkAction::Back, BACK_LABEL),
        primary_foot_button(NetworkAction::Close, CLOSE_LABEL),
    ));
}

/// Where others find the world, for a network that does not tell them by itself.
fn where_it_is(host: &Host) -> String {
    let port = host.address().map_or(0, |address| address.port());
    place(host.has_password(), &own_addresses(), port)
}

/// What the player reads of a world that is open at `port` of these addresses.
fn place(has_password: bool, own: &[Ipv4Addr], port: u16) -> String {
    let own = own.iter().take(MOST_ADDRESSES);
    let own = own.map(|own| ServerAddress::from(SocketAddr::from((*own, port))).to_string());
    let own: Vec<_> = own.collect();
    let password = if has_password { "with a" } else { "without a" };
    if own.is_empty() {
        return format!("Open {password} password, but this computer is on no network.");
    }
    format!("Open {password} password. Address: {}", own.join(" or "))
}

/// Up, down and Tab move the selection, and so do left and right between the buttons.
/// While a field is selected the keys type into it, and Enter presses **Open**. The back
/// key returns to the in-game menu.
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut typing: Typing,
    mut form: ResMut<NetworkForm>,
    screens: Query<&NetworkScreen>,
    buttons: Query<(Entity, &NetworkAction)>,
    mut next: ResMut<NextState<PauseScreen>>,
) {
    let fits: fn(&str) -> bool = match form.selected {
        NetworkAction::Username => Username::can_start,
        _ => fits_password,
    };
    for stroke in typing.read() {
        if let Some(field) = form.field() {
            type_key(field, &stroke, fits);
        }
    }
    if controls.just_pressed(Action::Cancel) {
        next.set(PauseScreen::Menu);
        return;
    }
    let types = form.field().is_some();
    let step = selection_step(&controls, !types);
    if step != 0
        && let Some(screen) = screens.iter().next()
    {
        form.selected = stepped(&form.controls(screen.0.as_ref()), form.selected, step);
    }
    if !types {
        press_selected_on_confirm(&mut commands, &controls, &buttons, &form.selected);
    } else if controls.just_pressed_on_keyboard_or_mouse(Action::ConfirmWithoutSpace) {
        press_selected(&mut commands, &buttons, &NetworkAction::Open);
    }
}

/// The fields show what was typed, and the screen why the world was not opened.
fn show_form(
    form: Res<NetworkForm>,
    mut fields: Query<(&NetworkAction, &mut TextField)>,
    mut problems: Query<&mut Text, With<ProblemText>>,
) {
    for (action, mut field) in &mut fields {
        let typed = match action {
            NetworkAction::Username => form.username.clone().unwrap_or_default(),
            _ => form.password.clone(),
        };
        field.set_if_neq(TextField {
            typed,
            focused: form.selected == *action,
            digits_only: false,
        });
    }
    show_problem(form.problem, &mut problems);
}

fn on_network_action(
    activate: On<Activate>,
    mut commands: Commands,
    actions: Query<&NetworkAction>,
    mut form: ResMut<NetworkForm>,
    mut next: Option<ResMut<NextState<PauseScreen>>>,
    mut settings: Option<ResMut<Settings>>,
    folder: Option<Res<DataFolder>>,
) {
    let Ok(&action) = actions.get(activate.entity) else {
        return;
    };
    form.selected = action;
    match action {
        NetworkAction::Username | NetworkAction::Password => {}
        NetworkAction::Open => {
            let Some(settings) = &mut settings else {
                return;
            };
            match form.host(settings, folder.as_deref()) {
                Ok(host) => {
                    commands.insert_resource(host);
                    // Only the host keeps the password (`PROTOCOL.md`, Joining).
                    *form = default();
                }
                Err(problem) => form.problem = Some(problem),
            }
        }
        NetworkAction::Remove(player) => {
            commands.queue(move |world: &mut World| remove_player(world, player));
        }
        NetworkAction::Close => commands.remove_resource::<Host>(),
        NetworkAction::Back => {
            if let Some(next) = &mut next {
                next.set(PauseScreen::Menu);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    use crate::app_state::{AppState, PauseState, SharedWorld};
    use crate::menu::pause_menu::{PauseAction, PauseMenuPlugin};
    use crate::menu::text_field::Keystroke;
    use crate::multiplayer::MultiplayerPlugin;
    use crate::multiplayer::host::MOST_PLAYERS;
    use crate::rules::RulesPlugins;
    use crate::save::{ChunkStore, SavePlugin};

    /// A player in a world of their own, with the in-game menu open.
    fn app_with_the_menu_open() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Settings>()
            .add_plugins(RulesPlugins::<ChunkStore>::default())
            .add_plugins((SavePlugin, MultiplayerPlugin, PauseMenuPlugin));
        app.update();
        app.insert_resource(NextState::Pending(AppState::InGame));
        app.update();
        app.insert_resource(NextState::Pending(PauseState::Paused));
        app.update();
        app
    }

    fn press<A: Component + PartialEq>(app: &mut App, wanted: A) {
        let mut buttons = app.world_mut().query::<(Entity, &A)>();
        let mut found = buttons.iter(app.world());
        let button = found.find(|(_, action)| **action == wanted);
        let Some((entity, _)) = button else {
            unreachable!("the button is shown");
        };
        app.world_mut().trigger(Activate { entity });
        (0..2).for_each(|_| app.update());
    }

    fn type_in(app: &mut App, text: &str) {
        app.world_mut()
            .write_message(Keystroke::Add(text.to_owned()));
        app.update();
    }

    fn shows(app: &mut App, wanted: &str) -> bool {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).any(|text| text.0 == wanted)
    }

    // Issue #1239; specification/MENUS.md, The in-game menu with other players;
    // specification/MULTIPLAYER.md, Username and Opening a world: a username is asked for
    // when it is needed, and the host can close the world again.
    #[test]
    fn a_player_opens_their_world_with_a_password_and_closes_it_again() {
        let mut app = app_with_the_menu_open();
        assert!(shows(&mut app, OPEN_TO_NETWORK_LABEL));
        press(&mut app, PauseAction::Network);
        type_in(&mut app, "A");
        press(&mut app, NetworkAction::Open);
        assert!(shows(&mut app, USERNAME_FORM), "one letter is too short");
        assert!(!app.world().contains_resource::<Host>());

        type_in(&mut app, "nna");
        press(&mut app, NetworkAction::Password);
        type_in(&mut app, "sesame");
        press(&mut app, NetworkAction::Open);
        let selected = app.world().resource::<NetworkForm>().selected;
        assert_eq!(selected, NetworkAction::Back, "Enter twice closes nothing");
        let host = app.world().get_resource::<Host>();
        assert!(host.is_some_and(Host::has_password));
        assert!(shows(&mut app, "Anna"), "the host is in the list");
        let username = app.world().resource::<Settings>().username.clone();
        assert_eq!(username, Username::new("Anna"));
        press(&mut app, NetworkAction::Back);
        assert!(
            shows(&mut app, PLAYERS_LABEL),
            "the menu names the list now"
        );

        press(&mut app, PauseAction::Network);
        press(&mut app, NetworkAction::Close);
        assert!(!app.world().contains_resource::<Host>());
        assert!(!app.world().contains_resource::<SharedWorld>());
        assert!(!shows(&mut app, USERNAME_LABEL), "the player has one now");
        let state = app.world().resource::<State<AppState>>();
        assert_eq!(*state.get(), AppState::InGame, "the host plays on");
    }

    // PROTOCOL.md, Joining: a host's game keeps the password for as long as the world is
    // open.
    #[test]
    fn the_password_is_gone_once_the_world_is_closed() {
        let mut app = app_with_the_menu_open();
        app.world_mut().resource_mut::<Settings>().username = Username::new("Anna");
        press(&mut app, PauseAction::Network);
        type_in(&mut app, "sesame");
        press(&mut app, NetworkAction::Open);
        assert!(app.world().contains_resource::<Host>());
        press(&mut app, NetworkAction::Close);
        assert!(!app.world().contains_resource::<Host>());
        assert_eq!(app.world().resource::<NetworkForm>().password, "");
    }

    // specification/INTERFACE.md, The look: no panel is ever cut off.
    #[test]
    fn as_many_players_as_there_can_be_fit_the_screen() {
        let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-players"));
        let mut app = crate::menu::laid_out_menu(1.0, SCREEN_NEEDS, folder);
        let players = (0..MOST_PLAYERS).map(|at| {
            let player = (at > 0).then(|| Entity::from_bits(at as u64));
            ("W".repeat(64), player)
        });
        let players = players.collect();
        let own = [Ipv4Addr::new(192, 168, 200, 200); 12];
        let place = place(false, &own, 65_535);
        let mut commands = app.world_mut().commands();
        let mut screen = commands.spawn(world_screen(Paint::BehindSlots));
        screen.with_children(|screen| {
            screen
                .spawn((
                    PlayersPanel,
                    panel_over(Paint::BehindSlots, PANEL_WIDTH, auto()),
                ))
                .with_children(|panel| list_players(panel, &players, place));
        });
        (0..4).for_each(|_| app.update());
        let laid_out = crate::menu::place_of::<PlayersPanel>(&mut app, |_| true);
        let height = laid_out.map_or(f32::MAX, |(_, height)| height);
        assert!(height <= PANEL_HEIGHT, "{height}");
    }

    #[derive(Component)]
    struct PlayersPanel;
}

//! The Multiplayer screen (`specification/MENUS.md`, Multiplayer), a submenu that
//! **Multiplayer** opens from the main menu's column: the open worlds of the local
//! network and the servers the player has joined, each with what it says of its world, a
//! field for the address of another one, and the player's username.
//!
//! Before the player joins they see what the world is, and give its password if it has
//! one. A dialog then says how far joining has got, and why it ended if it did
//! (`specification/MULTIPLAYER.md`, Joining). A visit that ends later leads back here too.

mod look;

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::{
    ecs::message::Messages,
    input::{keyboard::KeyboardInput, mouse::MouseWheel},
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::Activate,
};

use super::buttons::ControlState;
use super::fit::{fit_window, full_size};
use super::main_menu::MenuScreen;
use super::navigation::{
    pointer_moved, press_selected, press_selected_on_confirm, selection_step, side_step,
};
use super::pause_network::{USERNAME_FORM, fits_password, password};
use super::submenu::submenu_screen;
use super::text_field::{Keystroke, Typing, add_typing, type_key};
use super::world_list::shown;
use crate::app_state::AppState;
use crate::controls::{Action, Controls};
use crate::multiplayer::address::ServerAddress;
use crate::multiplayer::certificate::KnownServers;
use crate::multiplayer::discovery::{Found, Nearby};
use crate::multiplayer::query::Query as Question;
use crate::multiplayer::visit::{Visit, VisitEnd};
use crate::player::username::Username;
use crate::protocol::{Password, ServerInfo};
use crate::settings::{Settings, store_settings};
use crate::storage::DataFolder;
use crate::world::simulation::DistanceSettings;

/// What the player reads when they typed something that is no address.
const NO_ADDRESS: &str = "An address looks like 192.168.1.20 or play.example.org:28473.";
/// The most characters of an address.
const LONGEST_ADDRESS: usize = 300;
/// How long after its answer a server is asked again. It may count each time a game of
/// another version asks as a failure (`PROTOCOL.md`, Limits), so it is not often.
const ASK_AGAIN: Duration = Duration::from_secs(10);

/// What a control of the screen is for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServerAction {
    /// The fields: the keys type into the selected one.
    Username,
    Address,
    /// Joins the server with this number in the list.
    Choose(u32),
    /// Forgets it.
    Forget(u32),
    /// Joins the server at the typed address.
    Join,
    #[default]
    Back,
    /// The field and the two buttons of the dialog.
    Password,
    Cancel,
    Confirm,
}

impl ServerAction {
    fn is_of_dialog(self) -> bool {
        matches!(self, Self::Password | Self::Cancel | Self::Confirm)
    }

    fn is_field(self) -> bool {
        matches!(self, Self::Username | Self::Address | Self::Password)
    }
}

/// What a server says of its world.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    world: String,
    host: String,
    players: u16,
    most: u16,
    password: bool,
}

impl From<ServerInfo> for Seen {
    fn from(info: ServerInfo) -> Self {
        Self {
            world: shown(info.world_name.as_str(), 64),
            host: shown(info.server_name.as_str(), 64),
            players: info.players,
            most: info.most_players,
            password: info.password_needed,
        }
    }
}

/// A server of the list.
struct Listed {
    number: u32,
    address: ServerAddress,
    /// The name its world had when it was last heard of.
    name: String,
    /// Whether the player has joined it before.
    joined: bool,
    /// Whether it is found on the local network.
    near: bool,
    /// What it answered last, or why it cannot be joined.
    answer: Option<Result<Seen, VisitEnd>>,
    question: Option<Question>,
    /// How long ago it answered.
    waited: Duration,
}

impl Listed {
    /// Whether the player sees it: what is only found first has to answer itself
    /// (`PROTOCOL.md`, Discovery on the local network).
    fn is_shown(&self) -> bool {
        let silent = matches!(self.answer, None | Some(Err(VisitEnd::Unreachable)));
        self.joined || (self.near && !silent)
    }
}

/// What lies over the list.
enum Dialog {
    /// What the server is, and its password if it needs one.
    Ask {
        address: ServerAddress,
        name: String,
        seen: Option<Seen>,
        question: Option<Box<Question>>,
        password: String,
        /// The player agreed to a server that is not the one they knew.
        anyway: bool,
    },
    /// The game joins.
    Joining {
        address: ServerAddress,
        name: String,
    },
    /// The server at this address is not the one it was.
    Another(ServerAddress),
    /// Why the player is not in the world.
    Ended(VisitEnd),
}

/// Whether a field may hold a text.
type Fits = fn(&str) -> bool;

/// The Multiplayer screen.
#[derive(Resource, Default)]
struct Servers {
    selected: ServerAction,
    username: String,
    address: String,
    problem: Option<&'static str>,
    list: Vec<Listed>,
    /// How many were ever in the list.
    count: u32,
    dialog: Option<Dialog>,
    /// What was selected before it.
    opener: ServerAction,
    /// The list is to show the selected row: the keys moved the selection.
    reveal: bool,
}

impl Servers {
    /// Puts a server into the list, which the player has `joined` or which is near.
    fn add(&mut self, address: ServerAddress, name: String, joined: bool) {
        self.count += 1;
        self.list.push(Listed {
            number: self.count,
            address,
            name,
            joined,
            near: !joined,
            answer: None,
            question: None,
            waited: ASK_AGAIN,
        });
    }

    /// Brings the list in line with the worlds found on the local network, which come
    /// first. However many entries name an address, it is one server, which is asked once.
    fn meet<'a>(&mut self, found: impl Iterator<Item = &'a Found>) {
        let found = found.map(|it| (ServerAddress::from(it.address), &it.name));
        let mut found: BTreeMap<_, _> = found.collect();
        for listed in &mut self.list {
            let is_near = found.remove(&listed.address).is_some();
            if is_near && !listed.near {
                // It has just been opened.
                listed.waited = ASK_AGAIN;
            }
            listed.near = is_near;
        }
        self.list.retain(|listed| listed.near || listed.joined);
        for (address, name) in found {
            self.add(address, shown(name, 64), false);
        }
        self.list
            .sort_by_key(|listed| (!listed.near, listed.number));
    }

    /// The servers the player sees.
    fn shown(&self) -> impl Iterator<Item = &Listed> {
        self.list.iter().filter(|listed| listed.is_shown())
    }

    fn listed(&self, number: u32) -> Option<&Listed> {
        self.list.iter().find(|listed| listed.number == number)
    }

    /// The controls that can be selected, row by row: those of the dialog while there is
    /// one.
    fn rows(&self) -> Vec<Vec<ServerAction>> {
        use ServerAction::*;
        if let Some(dialog) = &self.dialog {
            let (field, confirm) = match dialog {
                Dialog::Ask { seen, .. } => {
                    (seen.as_ref().is_some_and(|it| it.password), seen.is_some())
                }
                Dialog::Another(_) => (false, true),
                Dialog::Joining { .. } | Dialog::Ended(_) => (false, false),
            };
            let buttons = [Cancel].into_iter().chain(confirm.then_some(Confirm));
            let field = field.then(|| vec![Password]);
            return field.into_iter().chain([buttons.collect()]).collect();
        }
        let servers = self.shown().map(|it| {
            let forget = it.joined.then_some(Forget(it.number));
            [Choose(it.number)].into_iter().chain(forget).collect()
        });
        [vec![Username]]
            .into_iter()
            .chain(servers)
            .chain([vec![Address], vec![Back, Join]])
            .collect()
    }

    /// Moves the selection `down` rows down and `right` controls to the right, wrapping
    /// round.
    fn move_selection(&mut self, down: isize, right: isize) {
        let rows = self.rows();
        let wrapped = |at: usize, step: isize, of: usize| {
            (at as isize + step).rem_euclid(of.max(1) as isize) as usize
        };
        let here = rows.iter().enumerate().find_map(|(row, actions)| {
            let column = actions.iter().position(|it| *it == self.selected)?;
            Some((row, column))
        });
        let (row, column) = here.unwrap_or_default();
        let row = wrapped(row, down, rows.len());
        let Some(actions) = rows.get(row) else { return };
        let column = if down == 0 {
            wrapped(column, right, actions.len())
        } else {
            0
        };
        self.selected = actions.get(column).copied().unwrap_or_default();
        self.reveal = true;
    }

    /// The text the keys type into, and what it may be.
    fn field(&mut self) -> Option<(&mut String, Fits)> {
        match (self.selected, &mut self.dialog) {
            (ServerAction::Username, None) => Some((&mut self.username, Username::can_start)),
            (ServerAction::Address, None) => {
                Some((&mut self.address, |typed| typed.len() <= LONGEST_ADDRESS))
            }
            (ServerAction::Password, Some(Dialog::Ask { password, .. })) => {
                Some((password, fits_password))
            }
            _ => None,
        }
    }

    fn type_key(&mut self, stroke: &Keystroke) {
        if let Some((typed, fits)) = self.field() {
            type_key(typed, stroke, fits);
            self.problem = None;
        }
    }

    /// Its field is selected, or else its last button, but not the one that takes a risk.
    fn open_dialog(&mut self, dialog: Dialog) {
        if !self.selected.is_of_dialog() {
            self.opener = self.selected;
        }
        let risks = matches!(dialog, Dialog::Another(_));
        self.dialog = Some(dialog);
        let rows = self.rows();
        let first = rows.first().and_then(|row| row.last()).filter(|_| !risks);
        self.selected = first.copied().unwrap_or(ServerAction::Cancel);
    }

    /// The player wants to join the server at `address`. What it is they have `seen` in
    /// the list, or see in the dialog. It may be another one than before if they join
    /// `anyway`.
    fn ask_to_join(
        &mut self,
        world: &mut World,
        address: ServerAddress,
        name: String,
        seen: Option<Seen>,
        anyway: bool,
    ) {
        if username(world).is_none() {
            self.problem = Some(USERNAME_FORM);
            self.selected = ServerAction::Username;
            return;
        }
        if seen.as_ref().is_some_and(|seen| !seen.password) {
            return self.join(world, address, name, None);
        }
        // Without the folder it knows no server, so it takes any.
        let known = folder(world).filter(|_| !anyway);
        let question = seen
            .is_none()
            .then(|| Question::to(&address, known.as_deref()).map(Box::new));
        match question.transpose() {
            Ok(question) => self.open_dialog(Dialog::Ask {
                address,
                name,
                seen,
                question,
                password: String::new(),
                anyway,
            }),
            Err(error) => self.fail(&error),
        }
    }

    fn join(
        &mut self,
        world: &mut World,
        address: ServerAddress,
        name: String,
        password: Option<Password>,
    ) {
        let Some(username) = username(world) else {
            return;
        };
        let view = world.get_resource::<DistanceSettings>().copied();
        let view = view.unwrap_or_default().view.chunks() as u16;
        match Visit::to(&address, username, view, folder(world).as_deref()) {
            Ok(visit) => {
                world.insert_resource(visit.with_password(password));
                self.open_dialog(Dialog::Joining { address, name });
            }
            Err(error) => self.fail(&error),
        }
    }

    /// The network of this computer cannot be used.
    fn fail(&mut self, error: &io::Error) {
        error!("no server can be asked: {error}");
        self.open_dialog(Dialog::Ended(VisitEnd::Unreachable));
    }

    /// Does what the control of `action` is for.
    fn act(&mut self, world: &mut World, action: ServerAction) {
        self.problem = None;
        self.selected = action;
        match action {
            ServerAction::Username | ServerAction::Address | ServerAction::Password => {}
            ServerAction::Choose(number) => {
                let Some(listed) = self.listed(number) else {
                    return;
                };
                let (address, name) = (listed.address.clone(), listed.name.clone());
                let seen = listed.answer.clone().and_then(Result::ok);
                self.ask_to_join(world, address, name, seen, false);
            }
            ServerAction::Forget(number) => {
                if let Some(listed) = self.listed(number) {
                    let mut known = KnownServers::kept_in(folder(world).as_deref());
                    known.forget(&listed.address.to_string());
                }
                self.move_selection(1, 0);
                for listed in self.list.iter_mut().filter(|it| it.number == number) {
                    listed.joined = false;
                }
            }
            ServerAction::Join => match ServerAddress::parse(&self.address) {
                Some(address) => {
                    let name = address.to_string();
                    self.ask_to_join(world, address, name, None, false);
                }
                None => {
                    self.problem = Some(NO_ADDRESS);
                    self.selected = ServerAction::Address;
                }
            },
            ServerAction::Back => go_back(world),
            ServerAction::Cancel => {
                // Without a visit there is nothing to leave.
                world.remove_resource::<Visit>();
                self.dialog = None;
                self.selected = self.opener;
            }
            ServerAction::Confirm => match self.dialog.take() {
                Some(Dialog::Ask {
                    address,
                    name,
                    password: typed,
                    anyway,
                    ..
                }) => {
                    if anyway {
                        let mut known = KnownServers::kept_in(folder(world).as_deref());
                        known.forget(&address.to_string());
                    }
                    self.join(world, address, name, password(&typed));
                }
                Some(Dialog::Another(address)) => {
                    let name = address.to_string();
                    self.ask_to_join(world, address, name, None, true);
                }
                other => self.dialog = other,
            },
        }
    }

    /// The visit is over. The player reads why.
    fn hear_end(&mut self, end: VisitEnd) {
        let dialog = match (self.dialog.take(), end) {
            (Some(Dialog::Joining { address, .. }), VisitEnd::OtherServer) => {
                Dialog::Another(address)
            }
            (_, end) => Dialog::Ended(end),
        };
        self.open_dialog(dialog);
    }

    /// Asks the servers of the list, now and then, and hears what they answer.
    fn ask_all(&mut self, passed: Duration, folder: Option<&Path>) {
        for listed in &mut self.list {
            listed.waited += passed;
            if let Some(answer) = listed.question.as_mut().and_then(Question::answer) {
                let answer = answer.map(Seen::from);
                if let Ok(seen) = &answer {
                    listed.name.clone_from(&seen.world);
                }
                listed.answer = Some(answer);
                listed.question = None;
                listed.waited = Duration::ZERO;
            } else if listed.question.is_none() && listed.waited >= ASK_AGAIN {
                listed.waited = Duration::ZERO;
                listed.question = Question::to(&listed.address, folder).ok();
            }
        }
        let Some(Dialog::Ask {
            address,
            question,
            anyway,
            ..
        }) = &mut self.dialog
        else {
            return;
        };
        let (address, anyway) = (address.clone(), *anyway);
        match question.as_mut().and_then(|question| question.answer()) {
            None => {}
            Some(Ok(info)) => {
                let seen = Seen::from(info);
                self.open_dialog(Dialog::Ask {
                    address,
                    name: seen.world.clone(),
                    seen: Some(seen),
                    question: None,
                    password: String::new(),
                    anyway,
                });
            }
            Some(Err(VisitEnd::OtherServer)) => self.open_dialog(Dialog::Another(address)),
            Some(Err(end)) => self.open_dialog(Dialog::Ended(end)),
        }
    }
}

fn username(world: &World) -> Option<Username> {
    world.get_resource::<Settings>()?.username.clone()
}

fn folder(world: &World) -> Option<PathBuf> {
    let folder = world.get_resource::<DataFolder>()?.folder()?;
    Some(folder.to_owned())
}

fn go_back(world: &mut World) {
    if let Some(mut next) = world.get_resource_mut::<NextState<MenuScreen>>() {
        next.set(MenuScreen::Column);
    }
}

pub struct ServersPlugin;

impl Plugin for ServersPlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        app.init_resource::<Servers>()
            .add_message::<MouseWheel>()
            .add_message::<VisitEnd>()
            .add_systems(OnEnter(MenuScreen::Column), show_end)
            .add_systems(OnEnter(MenuScreen::Multiplayer), open_screen)
            .add_systems(OnExit(MenuScreen::Multiplayer), (close_screen, full_size))
            .add_systems(
                Update,
                (
                    (hear_end, show_end).chain().run_if(on_message::<VisitEnd>),
                    (
                        fit_window(look::SCREEN_NEEDS),
                        ask_all,
                        select_hovered.run_if(pointer_moved),
                        navigate_with_keys,
                        look::show_list,
                        look::show_dialog,
                        look::show_texts,
                        show_button_state,
                        look::scroll_list,
                    )
                        .chain()
                        .run_if(in_state(MenuScreen::Multiplayer)),
                )
                    .chain(),
            )
            .add_observer(on_server_action);
    }
}

fn open_screen(
    mut commands: Commands,
    mut servers: ResMut<Servers>,
    settings: Option<Res<Settings>>,
    folder: Option<Res<DataFolder>>,
    mut typed: ResMut<Messages<KeyboardInput>>,
    nearby: Option<ResMut<Nearby>>,
) {
    if let Some(mut nearby) = nearby {
        nearby.start();
    }
    // The key that opened the screen types nothing into its fields.
    typed.clear();
    let username = settings.and_then(|settings| settings.username.clone());
    let Servers { dialog, count, .. } = std::mem::take(&mut *servers);
    *servers = Servers {
        username: username.map_or_else(String::new, |it| it.as_str().to_owned()),
        count,
        ..default()
    };
    let known = KnownServers::kept_in(folder.as_ref().and_then(|folder| folder.folder()));
    for (address, name) in known.joined() {
        if let Some(address) = ServerAddress::parse(address) {
            servers.add(address, shown(name, 64), true);
        }
    }
    servers.selected = match servers.list.first() {
        _ if servers.username.is_empty() => ServerAction::Username,
        Some(first) => ServerAction::Choose(first.number),
        None => ServerAction::Address,
    };
    if let Some(dialog) = dialog {
        servers.open_dialog(dialog);
    }
    commands
        .spawn((
            DespawnOnExit(MenuScreen::Multiplayer),
            look::ServersScreen,
            submenu_screen(),
        ))
        .with_children(look::lay_out);
}

/// Whoever leaves the screen but for the world does not join any more.
fn close_screen(
    mut commands: Commands,
    mut servers: ResMut<Servers>,
    state: Res<State<AppState>>,
    nearby: Option<ResMut<Nearby>>,
) {
    if let Some(mut nearby) = nearby {
        nearby.stop();
    }
    *servers = Servers {
        count: servers.count,
        ..default()
    };
    if *state.get() == AppState::MainMenu {
        commands.remove_resource::<Visit>();
    }
}

fn hear_end(mut servers: ResMut<Servers>, mut ended: MessageReader<VisitEnd>) {
    for end in ended.read() {
        servers.hear_end(end.clone());
    }
}

/// Why the player is not in a world any more is read on this screen.
fn show_end(servers: Res<Servers>, next: Option<ResMut<NextState<MenuScreen>>>) {
    if let (Some(_), Some(mut next)) = (&servers.dialog, next) {
        next.set_if_different(MenuScreen::Multiplayer);
    }
}

fn ask_all(
    mut servers: ResMut<Servers>,
    time: Res<Time<Real>>,
    folder: Option<Res<DataFolder>>,
    nearby: Option<Res<Nearby>>,
) {
    if let Some(nearby) = nearby {
        servers.meet(nearby.worlds());
    }
    let folder = folder.as_ref().and_then(|folder| folder.folder());
    servers.ask_all(time.delta(), folder);
    // The row of a world that was closed is gone.
    if !servers.rows().concat().contains(&servers.selected) {
        servers.selected = default();
    }
}

/// Pointing at a control selects it, but takes no keys away from a field.
fn select_hovered(
    changed: Query<(), (With<ServerAction>, Changed<Hovered>)>,
    controls: Query<(&ServerAction, &Hovered)>,
    mut servers: ResMut<Servers>,
) {
    if changed.is_empty() || servers.selected.is_field() {
        return;
    }
    let selectable = servers.rows().concat();
    let hovered = controls.iter().filter(|(action, hovered)| {
        hovered.get() && !action.is_field() && selectable.contains(action)
    });
    // The button in a row lies on the row, which is one too.
    let hovered = hovered.min_by_key(|(action, _)| matches!(action, ServerAction::Choose(_)));
    if let Some((action, _)) = hovered {
        servers.selected = *action;
    }
}

/// Up, down and Tab move the selection from row to row, left and right within a row.
/// While a field is selected the keys type into it, and Enter joins. The back key closes
/// the dialog, or goes back to the main menu.
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut typing: Typing,
    mut servers: ResMut<Servers>,
    settings: Option<ResMut<Settings>>,
    folder: Option<Res<DataFolder>>,
    buttons: Query<(Entity, &ServerAction)>,
) {
    let before = servers.username.clone();
    for stroke in typing.read() {
        servers.type_key(&stroke);
    }
    if servers.username != before
        && let Some(mut settings) = settings
    {
        settings.username = Username::new(&servers.username);
        store_settings(folder.as_deref(), &settings);
    }
    if controls.just_pressed(Action::Cancel) {
        let back = match servers.dialog {
            Some(_) => ServerAction::Cancel,
            None => ServerAction::Back,
        };
        press_selected(&mut commands, &buttons, &back);
        return;
    }
    let types = servers.field().is_some();
    let down = selection_step(&controls, false);
    let right = if types { 0 } else { side_step(&controls) };
    if (down, right) != (0, 0) {
        servers.move_selection(down, right);
    }
    if !types {
        press_selected_on_confirm(&mut commands, &controls, &buttons, &servers.selected);
    } else if controls.just_pressed_on_keyboard_or_mouse(Action::ConfirmWithoutSpace) {
        let joins = match servers.selected {
            ServerAction::Password => ServerAction::Confirm,
            ServerAction::Address => ServerAction::Join,
            _ => return,
        };
        press_selected(&mut commands, &buttons, &joins);
    }
}

fn show_button_state(
    servers: Res<Servers>,
    mut buttons: Query<(&ServerAction, &Hovered, Has<Pressed>, &mut ControlState)>,
) {
    let selectable = servers.rows().concat();
    for (action, hovered, pressed, mut state) in &mut buttons {
        let open = selectable.contains(action);
        state.set_if_neq(ControlState {
            focused: open && servers.selected == *action,
            hovered: open && hovered.get(),
            pressed: open && pressed,
            current: matches!((action, servers.selected),
                (ServerAction::Choose(row), ServerAction::Forget(it)) if *row == it),
        });
    }
}

fn on_server_action(
    activate: On<Activate>,
    mut commands: Commands,
    actions: Query<&ServerAction>,
    servers: Res<Servers>,
) {
    let Ok(&action) = actions.get(activate.entity) else {
        return;
    };
    // Nothing behind the dialog can be pressed.
    if servers.rows().concat().contains(&action) {
        commands.queue(move |world: &mut World| {
            world.resource_scope(|world, mut servers: Mut<Servers>| servers.act(world, action));
        });
    }
}

#[cfg(test)]
mod tests;

//! How the Multiplayer screen looks.

use bevy::{
    input::mouse::MouseWheel, picking::hover::Hovered, prelude::*, text::LineBreak,
    ui_widgets::Button,
};

use super::super::buttons::{
    ButtonKind, ControlState, dialog_button, foot_button, primary_foot_button, round_button,
};
use super::super::fit::WINDOW_ROOM;
use super::super::main_menu::MULTIPLAYER_LABEL;
use super::super::new_world::label_line;
use super::super::pause_network::{PASSWORD_LABEL, USERNAME_LABEL};
use super::super::scrollbar::{SCROLLBAR_ROOM, rows_offset, scrollbar};
use super::super::submenu::{
    BACK_LABEL, ProblemText, panel_foot, panel_head, panel_over, problem_text, show_problem,
    sized_panel,
};
use super::super::text_field::{TextField, text_field};
use super::super::world_list::{CANCEL_LABEL, PictureLoader, row_node, shown};
use super::{Dialog, Listed, Seen, ServerAction, Servers};
use crate::controls::{Action, Controls, wheel_scroll};
use crate::mods::{Here, ServerPack};
use crate::multiplayer::visit::{Visit, VisitEnd};
use crate::protocol::State;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{CONTENT_WIDTH, Fill, Paint, SPACE_SMALL, TextStyle};

/// The labels, recorded in `FEATURE-NAMES.md`.
const ADDRESS_LABEL: &str = "Address of a server";
const ADDRESS_HINT: &str = "192.168.1.20";
const NO_USERNAME: &str = "None set. Other players see it";
const JOIN_LABEL: &str = "Join";
const JOIN_ANYWAY_LABEL: &str = "Join anyway";
pub(super) const NO_SERVERS: &str = "No open worlds are found on your network.";
const ON_YOUR_NETWORK: &str = "On your network";
const ASKING: &str = "Asking the server...";

// Placeholders: the game spec gives no sizes for this screen. It is as large as the
// world list, whose rows it has.
const PANEL_SIZE: Vec2 = Vec2::new(800.0, 600.0);
pub(super) const SCREEN_NEEDS: Vec2 = Vec2::new(
    PANEL_SIZE.x + 2.0 * WINDOW_ROOM,
    PANEL_SIZE.y + 2.0 * WINDOW_ROOM,
);
const ROW_STEP: f32 = 92.0;
const LIST_HEIGHT: f32 = 3.0 * ROW_STEP - SPACE_SMALL + UNDER_ROWS;
const UNDER_ROWS: f32 = 2.0;
const UNDER_PARTS: f32 = 16.0;
const DIALOG_WIDTH: f32 = 420.0;
const PACKS_WIDTH: f32 = 564.0;
const WORDS_HEIGHT: f32 = 300.0;

#[derive(Component)]
pub(super) struct ServersScreen;

/// The list, and what its rows say.
#[derive(Component)]
pub(super) struct ServerRows(Vec<Row>);

/// What a row of the list says.
#[derive(Debug, PartialEq)]
struct Row {
    number: u32,
    name: String,
    about: String,
    place: String,
    near: bool,
    /// Whether the player can remove it.
    joined: bool,
}

impl Row {
    fn of(listed: &Listed) -> Self {
        let about = match &listed.answer {
            None => ASKING.to_owned(),
            Some(Ok(seen)) => about(seen),
            Some(Err(end)) => end.words(),
        };
        Self {
            number: listed.number,
            name: listed.name.clone(),
            about,
            place: if listed.near {
                ON_YOUR_NETWORK.to_owned()
            } else {
                listed.address.to_string()
            },
            near: listed.near,
            joined: listed.joined,
        }
    }
}

/// What the player reads of a world before they join it.
fn about(seen: &Seen) -> String {
    let mut parts = vec![
        format!("World of {}", seen.host),
        format!("{} of {} players", seen.players, seen.most),
    ];
    if seen.password {
        parts.push("Needs a password".to_owned());
    }
    parts.join("   \u{b7}   ")
}

/// Puts the panel onto the screen.
pub(super) fn lay_out(screen: &mut ChildSpawnerCommands) {
    let field = |action, label, hint| {
        (
            Node {
                flex_direction: FlexDirection::Column,
                margin: UiRect::bottom(px(UNDER_PARTS)),
                flex_shrink: 0.0,
                ..default()
            },
            children![
                label_line(label, Node::default()),
                (action, Button, text_field("", false, hint)),
            ],
        )
    };
    let mut panel = screen.spawn(sized_panel(PANEL_SIZE));
    panel.with_children(|panel| {
        panel.spawn(panel_head(MULTIPLAYER_LABEL, problem_text()));
        panel.spawn(field(ServerAction::Username, USERNAME_LABEL, NO_USERNAME));
        panel
            .spawn(Node {
                height: px(LIST_HEIGHT),
                margin: UiRect::bottom(px(UNDER_PARTS)),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|area| {
                let rows = area
                    .spawn((
                        ServerRows(Vec::new()),
                        ScrollPosition::default(),
                        Node {
                            width: px(CONTENT_WIDTH - SCROLLBAR_ROOM),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(SPACE_SMALL),
                            padding: UiRect::bottom(px(UNDER_ROWS)),
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                        children![no_servers()],
                    ))
                    .id();
                area.spawn(scrollbar(rows, 0.0, 0.0));
            });
        panel.spawn(field(ServerAction::Address, ADDRESS_LABEL, ADDRESS_HINT));
        panel.spawn(panel_foot(
            foot_button(ServerAction::Back, BACK_LABEL),
            primary_foot_button(ServerAction::Join, JOIN_LABEL),
        ));
    });
}

fn no_servers() -> impl Bundle {
    (
        Text::new(NO_SERVERS),
        painted_text(TextStyle::Label, Paint::SecondaryText),
    )
}

/// Lays the rows out anew whenever what they say changes.
pub(super) fn show_list(
    mut commands: Commands,
    servers: Res<Servers>,
    mut lists: Query<(Entity, &mut ServerRows)>,
    mut pictures: PictureLoader,
) {
    let wanted: Vec<_> = servers.shown().map(Row::of).collect();
    for (list, mut rows) in &mut lists {
        if rows.0 == wanted {
            continue;
        }
        let mut list = commands.entity(list);
        list.despawn_related::<Children>();
        list.with_children(|list| {
            for row in &wanted {
                let mut spawned = list.spawn(server_row(row));
                if row.joined {
                    spawned.with_child(round_button(
                        ServerAction::Forget(row.number),
                        pictures.load().trash_can,
                        ButtonKind::DangerText,
                    ));
                }
            }
            if !wanted.iter().any(|row| row.near) {
                list.spawn(no_servers());
            }
        });
        rows.0 = servers.shown().map(Row::of).collect();
    }
}

/// The lines of a row, cut off where the room beside `their` buttons ends.
fn lines() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        row_gap: px(6),
        overflow: Overflow::clip(),
        ..default()
    }
}

fn line(text: &str) -> impl Bundle + use<> {
    (
        Text::new(text),
        painted_text(TextStyle::Hint, Paint::SecondaryText),
        TextLayout::no_wrap(),
    )
}

fn name(text: &str) -> impl Bundle + use<> {
    (
        Text::new(text),
        interface_text(TextStyle::WorldName),
        TextLayout::no_wrap(),
    )
}

fn server_row(row: &Row) -> impl Bundle + use<> {
    (
        ServerAction::Choose(row.number),
        Button,
        Hovered::default(),
        row_node(),
        ButtonKind::Row,
        ControlState::default(),
        children![(
            lines(),
            children![name(&row.name), line(&row.about), line(&row.place)],
        )],
    )
}

/// What the dialog says. It is laid out anew whenever that changes.
#[derive(Component, Debug, Default, PartialEq)]
pub(super) struct DialogLook {
    title: String,
    text: String,
    packs: Vec<ServerPack>,
    asks_password: bool,
    cancel: &'static str,
    confirm: Option<&'static str>,
}

impl DialogLook {
    fn of(dialog: &Dialog, visit: Option<&Visit>) -> Self {
        match dialog {
            Dialog::Ask { name, seen, .. } => {
                let asks_password = seen.as_ref().is_some_and(|seen| seen.password);
                let mut text = seen.as_ref().map_or_else(|| ASKING.to_owned(), about);
                if asks_password {
                    text += "\nDo not use a password you use elsewhere.";
                }
                Self {
                    title: name.clone(),
                    text,
                    asks_password,
                    cancel: CANCEL_LABEL,
                    confirm: seen.is_some().then_some(JOIN_LABEL),
                    ..default()
                }
            }
            Dialog::Joining { name, .. } => Self {
                title: name.clone(),
                text: match visit.map(Visit::state) {
                    Some(State::Packs) => "Joining. Loading the packs...",
                    Some(State::Joining) => "Joining. Waiting for the land around you...",
                    _ => "Joining. Asking to be let in...",
                }
                .to_owned(),
                cancel: CANCEL_LABEL,
                ..default()
            },
            Dialog::Another(address) => Self {
                title: address.to_string(),
                text: VisitEnd::OtherServer.words(),
                cancel: CANCEL_LABEL,
                confirm: Some(JOIN_ANYWAY_LABEL),
                ..default()
            },
            Dialog::Ended(VisitEnd::Packs(packs)) => Self {
                title: "Packs of the server".to_owned(),
                text: "You need all of them as the server has them. The game never downloads \
                       packs."
                    .to_owned(),
                packs: packs.clone(),
                cancel: BACK_LABEL,
                ..default()
            },
            Dialog::Ended(end) => Self {
                title: "You are not in the world".to_owned(),
                text: end.words(),
                cancel: BACK_LABEL,
                ..default()
            },
        }
    }
}

pub(super) fn show_dialog(
    mut commands: Commands,
    servers: Res<Servers>,
    visit: Option<Res<Visit>>,
    screens: Query<Entity, With<ServersScreen>>,
    dialogs: Query<(Entity, &DialogLook)>,
) {
    let dialog = servers.dialog.as_ref();
    let wanted = dialog.map(|dialog| DialogLook::of(dialog, visit.as_deref()));
    let shown = dialogs.iter().next();
    if shown.map(|(_, look)| look) == wanted.as_ref() {
        return;
    }
    if let Some((shown, _)) = shown {
        commands.entity(shown).despawn();
    }
    let (Some(look), Ok(screen)) = (wanted, screens.single()) else {
        return;
    };
    let mut dialog = commands.spawn((
        ChildOf(screen),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Fill(Paint::BehindDialog),
    ));
    dialog.with_children(|dialog| {
        let width = if look.packs.is_empty() {
            DIALOG_WIDTH
        } else {
            PACKS_WIDTH
        };
        dialog
            .spawn(panel_over(Paint::BehindDialog, width, auto()))
            .with_children(|panel| fill_dialog(panel, &look));
    });
    dialog.insert(look);
}

fn fill_dialog(panel: &mut ChildSpawnerCommands, look: &DialogLook) {
    let broken = || TextLayout::linebreak(LineBreak::WordOrCharacter);
    let under = || Node {
        margin: UiRect::bottom(px(UNDER_PARTS)),
        flex_shrink: 0.0,
        ..default()
    };
    panel.spawn((
        Text::new(shown(&look.title, 64)),
        interface_text(TextStyle::PanelTitle),
        broken(),
        under(),
    ));
    say(panel, look);
    if look.asks_password {
        let field = text_field("", true, PASSWORD_LABEL);
        panel
            .spawn(under())
            .with_child((ServerAction::Password, Button, field));
    }
    let plain = ButtonKind::Plain;
    let mut foot = panel.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        flex_shrink: 0.0,
        ..default()
    });
    foot.with_child(dialog_button(ServerAction::Cancel, look.cancel, plain));
    if let Some(confirm) = look.confirm {
        foot.with_child(dialog_button(ServerAction::Confirm, confirm, plain));
    }
}

/// What a dialog says, with the packs of a server. It scrolls, as a server's own words can
/// be long too.
#[derive(Component)]
pub(super) struct DialogWords;

fn say(panel: &mut ChildSpawnerCommands, look: &DialogLook) {
    panel
        .spawn(Node {
            max_height: px(WORDS_HEIGHT),
            margin: UiRect::bottom(px(UNDER_PARTS)),
            ..default()
        })
        .with_children(|area| {
            let words = area
                .spawn((
                    DialogWords,
                    ScrollPosition::default(),
                    Node {
                        width: percent(100),
                        padding: UiRect::right(px(SCROLLBAR_ROOM)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(UNDER_PARTS),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                ))
                .with_children(|words| {
                    words.spawn((
                        Text::new(&look.text),
                        painted_text(TextStyle::Label, Paint::SecondaryText),
                        TextLayout::linebreak(LineBreak::WordOrCharacter),
                        Node {
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    for pack in &look.packs {
                        words.spawn(pack_row(pack));
                    }
                })
                .id();
            area.spawn(scrollbar(words, 0.0, 0.0));
        });
}

fn pack_row(pack: &ServerPack) -> impl Bundle + use<> {
    let known = |text: &str, unknown: &str| match text {
        "" => unknown.to_owned(),
        text => shown(text, 256),
    };
    let mut about = vec![
        known(&pack.author, "Unknown author"),
        known(&pack.licence, "Unknown licence"),
    ];
    if pack.has_scripts {
        about.push("Holds scripts".to_owned());
    }
    let (here, paint) = match pack.here {
        Here::Same => ("Installed", Paint::SecondaryText),
        Here::Differs => ("Differs", Paint::Danger),
        Here::Missing => ("Missing", Paint::Danger),
    };
    // Until packs have a format, a version is a long number (`PROTOCOL.md`, Packs).
    let version = shown(&pack.version, 12);
    (
        Node {
            column_gap: px(UNDER_PARTS),
            flex_shrink: 0.0,
            ..default()
        },
        children![
            (
                lines(),
                children![
                    (
                        Text::new(format!("{} {version}", shown(&pack.name, 256))),
                        interface_text(TextStyle::WorldName),
                        TextLayout::linebreak(LineBreak::WordOrCharacter),
                    ),
                    (
                        Text::new(about.join("   \u{b7}   ")),
                        painted_text(TextStyle::Hint, Paint::SecondaryText),
                        TextLayout::linebreak(LineBreak::WordOrCharacter),
                    ),
                ],
            ),
            (
                Text::new(here),
                painted_text(TextStyle::Label, paint),
                TextLayout::no_wrap(),
            ),
        ],
    )
}

/// The fields show what was typed; of a password only how long it is.
pub(super) fn show_texts(
    servers: Res<Servers>,
    mut fields: Query<(&ServerAction, &mut TextField)>,
    mut problems: Query<&mut Text, With<ProblemText>>,
) {
    for (action, mut field) in &mut fields {
        let typed = match (action, &servers.dialog) {
            (ServerAction::Password, Some(Dialog::Ask { password, .. })) => {
                "\u{2022}".repeat(password.chars().count())
            }
            (ServerAction::Address, _) => servers.address.clone(),
            _ => servers.username.clone(),
        };
        field.set_if_neq(TextField {
            typed,
            focused: servers.selected == *action,
            digits_only: false,
        });
    }
    show_problem(servers.problem, &mut problems);
}

type Scrolls = Or<(With<DialogWords>, With<ServerRows>)>;

/// The mouse wheel scrolls what the dialog says or else the servers. The dialog, which has
/// one row of buttons where it says much, also scrolls with up and down; the servers follow
/// the selection.
pub(super) fn scroll_list(
    mut wheel: MessageReader<MouseWheel>,
    controls: Controls,
    mut servers: ResMut<Servers>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode, Has<DialogWords>), Scrolls>,
) {
    let turned = wheel_scroll(&mut wheel, ROW_STEP);
    let up = f32::from(controls.just_pressed(Action::MenuUp))
        - f32::from(controls.just_pressed(Action::MenuDown));
    let row = servers.shown().position(|listed| {
        let actions = [ServerAction::Choose, ServerAction::Forget].map(|it| it(listed.number));
        actions.contains(&servers.selected)
    });
    let row = row.filter(|_| servers.reveal).map(|row| {
        let top = row as f32 * ROW_STEP;
        (top, top + ROW_STEP - SPACE_SMALL)
    });
    for (mut scroll, node, of_dialog) in &mut areas {
        let view = node.size().y * node.inverse_scale_factor();
        // Before the first layout there is nothing to scroll.
        if view <= 0.0 || of_dialog != servers.dialog.is_some() {
            continue;
        }
        let content = node.content_size().y * node.inverse_scale_factor();
        let turned = if of_dialog {
            turned + up * ROW_STEP
        } else {
            turned
        };
        let wanted = rows_offset(scroll.y, turned, row.filter(|_| !of_dialog), content, view);
        if scroll.y != wanted {
            scroll.y = wanted;
        }
        servers.reveal = false;
    }
}

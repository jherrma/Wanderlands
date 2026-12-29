//! The message area (`specification/MENUS.md`, Messages; its look:
//! `specification/INTERFACE.md`, Message area): text messages from the game itself, such as a
//! script that was stopped, and what players write to each other, shown over the world.
//! While others can be in the world, the opened area has a field to write in: Enter sends what is
//! typed and closes the area, Escape closes it and sends nothing (`specification/CONTROLS.md`).
//!
//! A message stays readable for [`READABLE_SECONDS`] after it is first shown, on a small glass
//! sheet of its own, and then fades over [`FADE_SECONDS`]. The area keeps the last
//! [`KEPT_MESSAGES`](crate::messages::KEPT_MESSAGES) messages of the session. The Enter key (`specification/CONTROLS.md`) opens
//! it: one panel in the same place that lists them all with the time they arrived, which the
//! mouse wheel scrolls. Escape closes it (`crate::menu::pause_menu`). A message posted before a
//! world is open waits in the [`MessageLog`] and is first shown when a world opens; the main menu
//! shows none.
//!
//! A message never takes the player's input, and the area lies left of the hotbar and the status
//! bars, so it covers none of the controls the player needs. While a screen such as the inventory
//! is open, the messages are hidden so they cover nothing on it.

use bevy::ecs::message::Messages;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::text::{LineBreak, LineHeight};
use bevy::window::PrimaryWindow;
use chrono::NaiveTime;

use crate::app_state::{AppState, InGameOverlay, OpensOverlay, SharedWorld, menu_closed};
use crate::controls::{Action, Controls, wheel_scroll};
use crate::glass::{GLASS_EDGE, Glass, GlassKind, glass_panel, glass_sheet};
use crate::menu::fit::{WINDOW_ROOM, fit_window, full_size};
use crate::menu::scrollbar::{SCROLLBAR_ROOM, scrollbar};
use crate::menu::submenu::FIRST_ROW;
use crate::menu::text_field::{
    Keystroke, TextField, Typing, add_typing, field_node, text_field, type_key,
};
use crate::messages::{Message, MessageLog, Said};
use crate::protocol::ChatText;
use crate::text::font::{interface_text, painted_text, text_font};
use crate::theme::{Edge, Ink, PANEL_PADDING, Paint, TextStyle};

use super::HudPart;
use super::hotbar::{HOTBAR_TOP, HOTBAR_WIDTH};
use super::status_bar::BARS_TOP;

/// How long a message stays fully readable after it is first shown, in seconds.
pub const READABLE_SECONDS: f64 = 8.0;
/// How long a message then takes to fade away, in seconds.
pub const FADE_SECONDS: f64 = 1.0;
/// Where the area lies and how large it is, closed and opened (`game-mechanics/INTERFACE.md`,
/// Interface: HUD): its distance from the left and the bottom edge of the window, its width, the
/// gap between two messages and the height of the opened area.
const LEFT: f32 = 20.0;
const BOTTOM: f32 = 24.0;
const WIDTH: f32 = 336.0;
const MESSAGE_GAP: f32 = 6.0;
const OPEN_HEIGHT: f32 = 470.0;

/// The space around the text of a message, the glass's edge included, and the height of its
/// lines, as the approved mockup draws them; no spec gives them.
const MESSAGE_PADDING: Vec2 = Vec2::new(12.0, 7.0);
const LINE_HEIGHT: f32 = 16.0;
/// The room the times take at the left of the opened area, and the space between the hairline
/// and the messages above and below it, as the mockup draws them.
const TIME_WIDTH: f32 = 42.0;
const BESIDE_HAIRLINE: f32 = 4.0;
const HAIRLINE: f32 = 1.0;

/// The largest share of the window's height the messages of the closed area take, in percent.
/// Placeholder: no spec gives it. Older ones are cut off above it.
const MOST_HEIGHT: f32 = 45.0;
/// The room around the closed area in which the shadows of its messages still show.
const SHADOW_ROOM: f32 = 28.0;

/// The window the area needs, in interface units, to end left of the hotbar, which is centred,
/// and to fit under the top edge while it is open.
const NEEDS: Vec2 = Vec2::new(
    HOTBAR_WIDTH + 2.0 * (LEFT + WIDTH + WINDOW_ROOM),
    OPEN_HEIGHT + BOTTOM + WINDOW_ROOM,
);

/// The title of the opened area (`specification/INTERFACE.md`, Message area).
const TITLE: &str = "Messages";
/// The hint of the empty field, recorded in `FEATURE-NAMES.md`.
const CHAT_HINT: &str = "Write to the others";
/// The room above the field. Placeholder: no spec gives the field.
const ABOVE_FIELD: f32 = 12.0;

/// How far one step of the mouse wheel scrolls the open area, in logical pixels.
const WHEEL_STEP: f32 = 24.0;

impl Message {
    /// How readable the message is at `now`: 1 for fully, 0 for faded away or not yet shown.
    pub fn opacity(&self, now: f64) -> f32 {
        self.shown_at.map_or(0.0, |shown| opacity(now - shown))
    }
}

/// How readable a message is `seconds` after it was first shown: fully for
/// [`READABLE_SECONDS`], then less and less over [`FADE_SECONDS`], then not at all.
pub fn opacity(seconds: f64) -> f32 {
    if !seconds.is_finite() || seconds < READABLE_SECONDS {
        return 1.0;
    }
    let fading = (seconds - READABLE_SECONDS) / FADE_SECONDS;
    (1.0 - fading).clamp(0.0, 1.0) as f32
}

/// What the area shows of `message`: what a player wrote has their name before it.
fn words(message: &Message) -> String {
    let from = message.from.as_ref();
    let from = from.map_or_else(String::new, |from| format!("{from}: "));
    from + &message.text
}

/// What players write looks different from what the game says
/// (`specification/MULTIPLAYER.md`, Playing together).
fn ink(message: &Message) -> Ink {
    Ink::new(match message.from {
        Some(_) => Paint::Focus,
        None => Paint::Text,
    })
}

/// The time a message arrived, on a 24-hour clock without seconds (`specification/INTERFACE.md`,
/// Message area).
fn clock(arrived: NaiveTime) -> String {
    arrived.format("%H:%M").to_string()
}

/// The closed message area in the world: a column of the messages still readable.
#[derive(Component, Debug)]
pub struct MessageArea;

/// The sheet of the message with this id in the closed area.
#[derive(Component, Debug)]
pub struct MessageLine(u64);

/// The opened message area.
#[derive(Component, Debug)]
pub struct MessagePanel;

/// The scrolling part of the opened area, and how far it could be scrolled when it was last
/// looked at, in interface units.
#[derive(Component, Debug, Default)]
struct MessageScroll {
    furthest: f32,
}

/// The list of the opened area, which holds a row for each kept message.
#[derive(Component, Debug)]
struct MessageList;

/// The row of the message with this id in the opened area.
#[derive(Component, Debug)]
struct MessageRow(u64);

/// The field the player writes to the others in.
#[derive(Component, Debug)]
struct ChatField;

/// The message log, the area in every world and the key that opens it.
pub struct MessagesPlugin;

impl Plugin for MessagesPlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        app.init_resource::<MessageLog>()
            // The input plugin adds it in the game; a test app may not have it.
            .add_message::<MouseWheel>()
            .add_message::<Said>()
            .add_systems(OnEnter(AppState::InGame), spawn_area)
            .add_systems(OnEnter(InGameOverlay::Messages), spawn_panel)
            .add_systems(OnExit(InGameOverlay::Messages), full_size)
            .add_systems(
                Update,
                (
                    open_area.in_set(OpensOverlay).run_if(menu_closed),
                    (
                        show_messages,
                        place_area,
                        (fit_window(NEEDS), write, list_messages, scroll_list)
                            .chain()
                            .run_if(in_state(InGameOverlay::Messages)),
                    )
                        .chain()
                        .after(OpensOverlay)
                        .run_if(in_state(AppState::InGame)),
                ),
            );
    }
}

/// Spawns the empty area with every world; it goes when the player leaves the world.
fn spawn_area(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        HudPart,
        MessageArea,
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left: px(LEFT),
            bottom: px(BOTTOM),
            width: px(WIDTH),
            max_height: percent(MOST_HEIGHT),
            flex_direction: FlexDirection::Column,
            // The newest message stays at the bottom when they do not all fit.
            justify_content: JustifyContent::FlexEnd,
            row_gap: px(MESSAGE_GAP),
            overflow: Overflow::clip(),
            overflow_clip_margin: OverflowClipMargin::border_box().with_margin(SHADOW_ROOM),
            ..default()
        },
    ));
}

/// Spawns the opened area, scrolled to its newest message; it goes when the area closes.
fn spawn_panel(
    mut commands: Commands,
    shared: Option<Res<SharedWorld>>,
    mut typed: ResMut<Messages<KeyboardInput>>,
) {
    // The key that opened the area types nothing into its field.
    typed.clear();
    commands
        .spawn((
            DespawnOnExit(InGameOverlay::Messages),
            MessagePanel,
            Pickable::IGNORE,
            glass_panel(
                Glass::new(GlassKind::Panel),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(LEFT),
                    bottom: px(BOTTOM),
                    width: px(WIDTH),
                    height: px(OPEN_HEIGHT),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
            ),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new(TITLE),
                interface_text(TextStyle::PanelTitle),
                Node {
                    height: px(FIRST_ROW - PANEL_PADDING - GLASS_EDGE),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            panel
                .spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    ..default()
                })
                .with_children(|place| {
                    let scroll = place
                        .spawn((
                            MessageScroll::default(),
                            // The layout holds it at the end, where the newest message is.
                            ScrollPosition(Vec2::new(0.0, f32::from(u16::MAX))),
                            Node {
                                width: percent(100),
                                flex_direction: FlexDirection::Column,
                                overflow: Overflow::scroll_y(),
                                ..default()
                            },
                            children![(
                                MessageList,
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    flex_shrink: 0.0,
                                    // A few messages stand at the bottom, as in the mockup.
                                    margin: UiRect::top(auto()),
                                    ..default()
                                },
                            )],
                        ))
                        .id();
                    place.spawn(scrollbar(scroll, -SCROLLBAR_ROOM, 0.0));
                });
            if shared.is_some() {
                panel
                    .spawn((ChatField, text_field("", true, CHAT_HINT)))
                    .insert(Node {
                        margin: UiRect::top(px(ABOVE_FIELD)),
                        flex_shrink: 0.0,
                        ..field_node()
                    });
            }
        });
}

/// The look of the text of a message.
fn message_text(text: String) -> impl Bundle {
    (
        Text::new(text),
        text_font(TextStyle::Message),
        LineHeight::Px(LINE_HEIGHT),
        // The name of a mod may be longer than a line.
        TextLayout::linebreak(LineBreak::WordOrCharacter),
        Pickable::IGNORE,
    )
}

/// The sheet of `message` in the closed area, with its text.
fn message_sheet(message: &Message) -> impl Bundle {
    (
        MessageLine(message.id),
        message_text(words(message)),
        ink(message),
        glass_sheet(Node {
            padding: UiRect::axes(
                px(MESSAGE_PADDING.x - GLASS_EDGE),
                px(MESSAGE_PADDING.y - GLASS_EDGE),
            ),
            flex_shrink: 0.0,
            ..default()
        }),
    )
}

/// The row of `message` in the opened area: the time it arrived and its text, under a hairline
/// unless it is the first row.
fn message_row(message: &Message) -> impl Bundle {
    (
        MessageRow(message.id),
        Edge(Paint::SlotEdge),
        Node {
            flex_shrink: 0.0,
            padding: UiRect::vertical(px(BESIDE_HAIRLINE)),
            border: UiRect::top(px(HAIRLINE)),
            ..default()
        },
        children![
            (
                Text::new(clock(message.arrived)),
                painted_text(TextStyle::MessageTime, Paint::SecondaryText),
                LineHeight::Px(LINE_HEIGHT),
                Node {
                    width: px(TIME_WIDTH),
                    flex_shrink: 0.0,
                    ..default()
                },
            ),
            (
                message_text(words(message)),
                ink(message),
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..default()
                },
            ),
        ],
    )
}

/// Enter, or the view button of a controller, opens the area during play while no other
/// screen is open. It does not close it: the in-game menu's Escape handler does
/// (`crate::menu::pause_menu`).
fn open_area(
    controls: Controls,
    overlay: Option<Res<State<InGameOverlay>>>,
    next: Option<ResMut<NextState<InGameOverlay>>>,
) {
    let (Some(overlay), Some(mut next)) = (overlay, next) else {
        return;
    };
    if controls.just_pressed(Action::OpenMessages) && *overlay.get() == InGameOverlay::None {
        next.set(InGameOverlay::Messages);
    }
}

/// The keys type into the field, if there is one. Enter, or **Done** of the on-screen
/// keyboard, sends what is there and closes the area.
fn write(
    mut typing: Typing,
    controls: Controls,
    mut fields: Query<&mut TextField, With<ChatField>>,
    mut said: MessageWriter<Said>,
    mut next: ResMut<NextState<InGameOverlay>>,
) {
    let Ok(mut field) = fields.single_mut() else {
        typing.clear();
        return;
    };
    let mut now = field.clone();
    let mut sends = controls.just_pressed_on_keyboard_or_mouse(Action::ConfirmWithoutSpace);
    for stroke in typing.read() {
        sends |= stroke == Keystroke::Done;
        type_key(&mut now.typed, &stroke, |typed| {
            typed.is_empty() || ChatText::new(typed).is_some()
        });
    }
    if sends {
        if !now.typed.trim().is_empty() {
            said.write(Said(now.typed));
        }
        next.set(InGameOverlay::None);
    } else {
        field.set_if_neq(now);
    }
}

/// Shows the messages still readable in the closed area, each on its sheet, fading as they go,
/// and none while a screen or the opened area is there. Messages not yet shown count as shown
/// from now on.
fn show_messages(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut log: ResMut<MessageLog>,
    overlay: Option<Res<State<InGameOverlay>>>,
    areas: Query<Entity, With<MessageArea>>,
    mut lines: Query<(Entity, &MessageLine, &mut Ink, &mut Glass)>,
) {
    let now = time.elapsed_secs_f64();
    if log.messages().any(|message| message.shown_at.is_none()) {
        log.show_new(now);
    }
    let covered = overlay.is_some_and(|overlay| *overlay.get() != InGameOverlay::None);
    let readable = |message: &&Message| !covered && message.opacity(now) > 0.0;
    let mut shown = Vec::new();
    for (entity, line, mut ink, mut sheet) in &mut lines {
        let message = log.messages().find(|message| message.id == line.0);
        let Some(message) = message.filter(readable) else {
            commands.entity(entity).despawn();
            continue;
        };
        shown.push(line.0);
        let strength = message.opacity(now);
        ink.set_if_neq(Ink { strength, ..*ink });
        sheet.set_if_neq(Glass { strength, ..*sheet });
    }
    let Ok(area) = areas.single() else {
        return;
    };
    for message in log.messages().filter(readable) {
        if !shown.contains(&message.id) {
            commands.entity(area).with_child(message_sheet(message));
        }
    }
}

/// Keeps the closed area off the hotbar and the status bars: beside them, or above them in a
/// window too narrow for that.
fn place_area(
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    mut areas: Query<&mut Node, With<MessageArea>>,
) {
    let scale = scale.map_or(1.0, |scale| scale.0);
    let narrow = windows
        .single()
        .is_ok_and(|window| window.width() < NEEDS.x * scale);
    let bottom = if narrow {
        px(HOTBAR_TOP + BARS_TOP + MESSAGE_GAP)
    } else {
        px(BOTTOM)
    };
    for mut area in &mut areas {
        if area.bottom != bottom {
            area.bottom = bottom;
        }
    }
}

/// Gives every kept message its row in the opened area, the oldest at the top.
fn list_messages(
    mut commands: Commands,
    log: Res<MessageLog>,
    lists: Query<Entity, With<MessageList>>,
    mut rows: Query<(Entity, &MessageRow, &mut Node)>,
) {
    let Ok(list) = lists.single() else {
        return;
    };
    let oldest = log.messages().next().map(|message| message.id);
    let mut listed = Vec::new();
    for (entity, row, mut node) in &mut rows {
        if !log.messages().any(|message| message.id == row.0) {
            commands.entity(entity).despawn();
            continue;
        }
        listed.push(row.0);
        // Hairlines are between messages only.
        if oldest == Some(row.0) && node.border.top != px(0) {
            node.border.top = px(0);
        }
    }
    for message in log.messages() {
        if !listed.contains(&message.id) {
            commands.entity(list).with_child(message_row(message));
        }
    }
}

/// The mouse wheel scrolls the opened area through its messages, and so does a controller, a
/// viewful at each step of the d-pad or the left stick. While the newest one is in
/// view, it stays in view as others arrive.
fn scroll_list(
    mut wheel: MessageReader<MouseWheel>,
    controls: Controls,
    mut lists: Query<(&mut ScrollPosition, &mut MessageScroll, &ComputedNode)>,
) {
    let turned = wheel_scroll(&mut wheel, WHEEL_STEP);
    let up = f32::from(controls.just_pressed_on_controller(Action::MenuUp))
        - f32::from(controls.just_pressed_on_controller(Action::MenuDown));
    for (mut scroll, mut list, node) in &mut lists {
        if node.size().y <= 0.0 {
            // Not laid out yet.
            continue;
        }
        let hidden = (node.content_size().y - node.size().y) * node.inverse_scale_factor();
        let furthest = hidden.max(0.0);
        let at_newest = scroll.y >= list.furthest;
        list.furthest = furthest;
        let from = if at_newest { furthest } else { scroll.y };
        // A line stays in view, to read on from.
        let viewful = (node.size().y * node.inverse_scale_factor() - WHEEL_STEP).max(WHEEL_STEP);
        let wanted = (from - turned - up * viewful).clamp(0.0, furthest);
        if scroll.y != wanted {
            scroll.y = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::mouse::MouseScrollUnit;

    #[test]
    fn a_message_is_readable_for_8_seconds_then_fades_away_over_1_second() {
        // specification/MENUS.md, Messages.
        assert_eq!(opacity(0.0), 1.0);
        assert_eq!(opacity(7.99), 1.0, "still readable just before 8 seconds");
        let halfway = opacity(8.5);
        assert!(0.0 < halfway && halfway < 1.0, "fading at 8.5 s: {halfway}");
        assert!(opacity(8.75) < halfway, "fading further");
        assert_eq!(opacity(9.0), 0.0, "gone after 9 seconds");
        assert_eq!(opacity(60.0), 0.0);
    }

    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    use crate::app_state::PauseState;

    /// One update of the test app: a tenth of a second of the game's running time.
    const UPDATE: Duration = Duration::from_millis(100);

    /// A test app on the main menu with the message area, whose time moves on by [`UPDATE`]
    /// each update.
    fn app_on_the_main_menu() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((MessagesPlugin, crate::theme::ThemePlugin));
        app.update();
        app
    }

    fn enter_the_world(app: &mut App) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
    }

    /// Updates the app for `seconds` of the game's running time.
    fn wait(app: &mut App, seconds: f32) {
        let updates = (seconds / UPDATE.as_secs_f32()).round() as usize;
        for _ in 0..updates {
            app.update();
        }
    }

    /// Whether the message `text` is on screen, in the closed or the opened area.
    fn shown(app: &mut App, text: &str) -> bool {
        let mut texts = app.world_mut().query::<(&Text, &TextColor)>();
        texts
            .iter(app.world())
            .any(|(shown, colour)| shown.0 == text && colour.0.alpha() > 0.0)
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

    #[test]
    fn the_view_button_opens_the_message_area() {
        // specification/CONTROLS.md, Default layout.
        use crate::controls::simulated;
        let mut app = app_on_the_main_menu();
        enter_the_world(&mut app);
        let pad = simulated::connect(&mut app);
        simulated::tap(&mut app, pad, GamepadButton::Select);
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::Messages);
    }

    #[test]
    fn a_message_from_before_a_world_opens_is_shown_when_it_opens_and_fades_away() {
        // specification/MENUS.md, Messages: the main menu shows no messages; a message from
        // before a world is open is shown as soon as one opens, readable for 8 seconds.
        let mut app = app_on_the_main_menu();
        app.world_mut()
            .resource_mut::<MessageLog>()
            .post("stopped while starting");
        wait(&mut app, 20.0);
        assert!(
            !shown(&mut app, "stopped while starting"),
            "not on the main menu"
        );
        enter_the_world(&mut app);
        assert!(
            shown(&mut app, "stopped while starting"),
            "shown in the world"
        );
        wait(&mut app, 7.5);
        assert!(
            shown(&mut app, "stopped while starting"),
            "readable for 8 seconds"
        );
        wait(&mut app, 2.0);
        assert!(
            !shown(&mut app, "stopped while starting"),
            "gone after 9 seconds"
        );
    }

    /// The overlay that is open in the world, if the player is in one.
    fn overlay(app: &App) -> Option<InGameOverlay> {
        app.world()
            .get_resource::<State<InGameOverlay>>()
            .map(|overlay| *overlay.get())
    }

    #[test]
    fn enter_opens_the_area_with_the_older_messages_and_does_not_close_it() {
        // specification/CONTROLS.md: Enter opens the message area, Escape closes it;
        // specification/MENUS.md, Messages: it shows the older messages.
        let mut app = app_on_the_main_menu();
        enter_the_world(&mut app);
        app.world_mut().resource_mut::<MessageLog>().post("older");
        wait(&mut app, 12.0);
        assert!(!shown(&mut app, "older"), "faded away");
        tap(&mut app, KeyCode::Enter);
        assert!(shown(&mut app, "older"), "the open area shows it again");
        tap(&mut app, KeyCode::Enter);
        assert!(shown(&mut app, "older"), "Enter leaves it open");
    }

    // specification/CONTROLS.md, Changing the keys: a letter can open the area too.
    #[test]
    fn the_key_that_opens_the_area_types_nothing() {
        use bevy::input::{ButtonState, keyboard::Key};
        let mut app = app_on_the_main_menu();
        app.insert_resource(SharedWorld::Hosted);
        enter_the_world(&mut app);
        // At a high frame rate a key can be read for some frames.
        let frame = Duration::from_millis(1);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
        let press = |app: &mut App| {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::KeyT,
                logical_key: Key::Character("t".into()),
                state: ButtonState::Pressed,
                text: Some("t".into()),
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        };
        let typed = |app: &mut App| {
            let mut fields = app.world_mut().query::<&TextField>();
            fields.single(app.world()).map(|it| it.typed.clone()).ok()
        };
        press(&mut app);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(typed(&mut app).as_deref(), Some(""));
        press(&mut app);
        app.update();
        assert_eq!(typed(&mut app).as_deref(), Some("t"), "the next one does");
    }

    // Issue #1239; specification/MULTIPLAYER.md, Playing together; specification/CONTROLS.md.
    #[test]
    fn a_player_writes_to_the_others_in_the_open_area() {
        let mut app = app_on_the_main_menu();
        app.insert_resource(SharedWorld::Hosted);
        enter_the_world(&mut app);
        let written = |app: &mut App| -> Vec<Said> {
            app.world_mut()
                .resource_mut::<Messages<Said>>()
                .drain()
                .collect()
        };
        for (text, sent) in [("Hello, Ben!", true), ("  ", false)] {
            tap(&mut app, KeyCode::Enter);
            assert_eq!(overlay(&app), Some(InGameOverlay::Messages));
            app.world_mut()
                .write_message(Keystroke::Add(text.to_owned()));
            app.update();
            assert_eq!(written(&mut app), [], "not before Enter");
            tap(&mut app, KeyCode::Enter);
            let expected = sent.then(|| Said(text.to_owned()));
            assert_eq!(written(&mut app), expected.into_iter().collect::<Vec<_>>());
            assert_eq!(overlay(&app), Some(InGameOverlay::None), "back to play");
        }
        // With a controller, on the on-screen keyboard.
        tap(&mut app, KeyCode::Enter);
        for stroke in [Keystroke::Add("Hi".to_owned()), Keystroke::Done] {
            app.world_mut().write_message(stroke);
        }
        app.update();
        assert_eq!(written(&mut app), [Said("Hi".to_owned())]);
    }

    #[test]
    fn what_a_player_wrote_looks_different_and_names_them() {
        // specification/MULTIPLAYER.md, Playing together.
        let mut app = app_on_the_main_menu();
        enter_the_world(&mut app);
        let mut log = app.world_mut().resource_mut::<MessageLog>();
        log.post("Same words");
        log.post_from("Anna", "Same words");
        app.update();
        let mut texts = app.world_mut().query::<(&Text, &Ink)>();
        let ink_of = |wanted: &str| {
            let mut texts = texts.iter(app.world());
            texts
                .find(|(text, _)| text.0 == wanted)
                .map(|(_, ink)| ink.paint)
        };
        let [of_game, of_anna] = ["Same words", "Anna: Same words"].map(ink_of);
        assert!(of_game.is_some() && of_anna.is_some() && of_game != of_anna);
    }

    #[test]
    fn the_opened_area_lists_the_oldest_message_at_the_top_with_its_time_at_its_left() {
        // specification/INTERFACE.md, Message area: a 24-hour clock without seconds.
        let mut app = app_on_the_main_menu();
        enter_the_world(&mut app);
        tap(&mut app, KeyCode::Enter);
        for (text, hour, minute) in [("first", 9, 5), ("second", 14, 30)] {
            let arrived = NaiveTime::from_hms_opt(hour, minute, 59).unwrap_or_default();
            app.world_mut()
                .resource_mut::<MessageLog>()
                .post_at(text, arrived);
            app.update();
        }
        let mut lists = app
            .world_mut()
            .query_filtered::<Entity, With<MessageList>>();
        let mut texts = app.world_mut().query::<&Text>();
        let mut children = app.world_mut().query::<&Children>();
        let world = app.world();
        let (texts, children) = (texts.query(world), children.query(world));
        let listed: Vec<&str> = lists
            .iter(world)
            .flat_map(|list| children.iter_descendants_depth_first(list))
            .filter_map(|node| texts.get(node).ok())
            .map(|text| text.0.as_str())
            .collect();
        assert_eq!(listed, ["09:05", "first", "14:30", "second"]);
    }

    /// The message area over the hotbar in a world, laid out by the engine in a window of `size`
    /// logical pixels, holding more messages than either area can show.
    fn laid_out_world(size: Vec2) -> App {
        use crate::storage::DataFolder;
        let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-worlds"));
        let mut app = crate::menu::laid_out_menu(1.0, size, folder);
        app.add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((MessagesPlugin, crate::hud::hotbar::HotbarPlugin));
        for number in 0..60 {
            app.world_mut()
                .resource_mut::<MessageLog>()
                .post(format!("message {number}"));
        }
        enter_the_world(&mut app);
        app.update();
        app
    }

    fn open_the_area(app: &mut App) {
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Messages);
        // The lists are laid out at the end of an update and scrolled in the next one.
        for _ in 0..4 {
            app.update();
        }
    }

    #[test]
    fn the_area_covers_neither_the_hotbar_nor_the_edge_of_the_window() {
        // specification/MENUS.md, Messages: a message never covers the controls the player
        // needs; specification/INTERFACE.md, The look: every panel fits inside the window, down
        // to the smallest.
        use crate::hud::hotbar::HotbarPanel;
        use crate::menu::{inside, place_of};
        // A node that is not there lies nowhere, so in no window.
        let place = |found: Option<(Rect, f32)>| found.map_or(Rect::EMPTY, |(place, _)| place);
        for size in [Vec2::new(1280.0, 720.0), crate::app::SMALLEST_WINDOW] {
            let mut app = laid_out_world(size);
            let window = Rect::from_corners(Vec2::ZERO, size);
            let newest = place(place_of::<MessageLine>(&mut app, |line| line.0 == 59));
            let hotbar = place(place_of::<HotbarPanel>(&mut app, |_| true));
            assert!(inside(hotbar, window), "the hotbar at {hotbar:?} in {size}");
            assert!(inside(newest, window), "{newest:?} in {size}");
            assert!(
                newest.intersect(hotbar).is_empty(),
                "{newest:?} covers the hotbar at {hotbar:?}"
            );
            open_the_area(&mut app);
            let opened = place(place_of::<MessagePanel>(&mut app, |_| true));
            let hotbar = place(place_of::<HotbarPanel>(&mut app, |_| true));
            assert!(inside(hotbar, window), "the hotbar at {hotbar:?} in {size}");
            assert!(inside(opened, window), "{opened:?} in {size}");
            assert!(
                opened.max.x <= hotbar.min.x,
                "{opened:?} ends left of the hotbar at {hotbar:?}"
            );
        }
    }

    #[test]
    fn the_mouse_wheel_and_the_d_pad_scroll_the_opened_area() {
        // Issue #885: older messages can still be scrolled.
        use crate::menu::{inside, place_of};
        let mut app = laid_out_world(Vec2::new(1280.0, 720.0));
        open_the_area(&mut app);
        let in_view = |app: &mut App, number: u64| {
            let row = place_of::<MessageRow>(app, |row| row.0 == number);
            let view = place_of::<MessageScroll>(app, |_| true);
            row.zip(view)
                .is_some_and(|((row, _), (view, _))| inside(row, view))
        };
        assert!(in_view(&mut app, 59), "it opens on the newest message");
        assert!(!in_view(&mut app, 0), "the oldest does not fit");
        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: 1000.0,
            window: Entity::PLACEHOLDER,
            phase: bevy::input::touch::TouchPhase::Moved,
        });
        app.update();
        app.update();
        assert!(in_view(&mut app, 0), "turned up, it shows the oldest");
        assert!(!in_view(&mut app, 59));

        // specification/CONTROLS.md, Controller: a controller can do everything
        // the mouse can.
        use crate::controls::simulated::{connect, tap as press};
        let pad = connect(&mut app);
        press(&mut app, pad, GamepadButton::DPadDown);
        assert!(!in_view(&mut app, 0), "the d-pad scrolls down");
        press(&mut app, pad, GamepadButton::DPadUp);
        app.update();
        assert!(in_view(&mut app, 0), "and up again");
    }

    #[test]
    fn t_does_not_open_the_area() {
        // Issue #870; specification/CONTROLS.md gives the area the Enter key alone.
        let mut app = app_on_the_main_menu();
        enter_the_world(&mut app);
        tap(&mut app, KeyCode::KeyT);
        assert_eq!(overlay(&app), Some(InGameOverlay::None));
    }

    #[test]
    fn enter_opens_no_area_while_another_screen_is_open() {
        // specification/CONTROLS.md: Enter opens the area "during play, while no screen is
        // open"; on a menu screen it keeps its menu meaning.
        for screen in [
            InGameOverlay::Inventory,
            InGameOverlay::Workbench,
            InGameOverlay::Furnace,
            InGameOverlay::Chest,
            InGameOverlay::Death,
        ] {
            let mut app = app_on_the_main_menu();
            enter_the_world(&mut app);
            app.world_mut()
                .resource_mut::<NextState<InGameOverlay>>()
                .set(screen);
            app.update();
            tap(&mut app, KeyCode::Enter);
            assert_eq!(overlay(&app), Some(screen), "the open screen stays");
        }
    }

    #[test]
    fn enter_opens_no_area_behind_the_pause_menu() {
        // specification/CONTROLS.md: on a menu screen Enter does not open the message area.
        let mut app = app_on_the_main_menu();
        enter_the_world(&mut app);
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(PauseState::Paused);
        app.update();
        tap(&mut app, KeyCode::Enter);
        assert_eq!(overlay(&app), Some(InGameOverlay::None));
    }
}

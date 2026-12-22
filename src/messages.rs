//! The message area (`specification/MENUS.md`, Messages): text messages from the game itself,
//! such as a script that was stopped, shown as lines in the world. Chat between players will use
//! the same area, so a message is only a line of text.
//!
//! A message stays readable for [`READABLE_SECONDS`] after it is first shown and then fades over
//! [`FADE_SECONDS`]. The area keeps the last [`KEPT_MESSAGES`] messages of the session; the
//! Enter key (`specification/CONTROLS.md`) opens it to read them, and the mouse wheel scrolls
//! through them while it is open. Escape closes it (`crate::menu::pause_menu`). A message posted before a world is open waits in the
//! [`MessageLog`] and is first shown when a world opens; the main menu shows none.
//!
//! A message never takes the player's input, and the area sits at the left of the screen,
//! above the bars over the hotbar, so it covers none of the controls the player needs. While a
//! screen such as the inventory is open, the messages are hidden so they cover nothing on it.

use std::collections::VecDeque;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::app_state::{AppState, InGameOverlay, OpensOverlay, playing};
use crate::glass::{GLASS_EDGE, Glass, GlassKind};
use crate::hud::{HudPart, hotbar::HOTBAR_TOP};
use crate::text::font::text_font;
use crate::theme::{Ink, Paint, SHEET_CORNER, TextStyle};

/// How long a message stays fully readable after it is first shown, in seconds.
pub const READABLE_SECONDS: f64 = 8.0;
/// How long a message then takes to fade away, in seconds.
pub const FADE_SECONDS: f64 = 1.0;
/// How many messages the area keeps; an older one is forgotten.
pub const KEPT_MESSAGES: usize = 100;
/// The Enter keys, either of which opens the message area (`specification/CONTROLS.md`).
pub const MESSAGES_KEYS: [KeyCode; 2] = [KeyCode::Enter, KeyCode::NumpadEnter];

/// The space between the area and the left edge of the window, in logical pixels.
/// Placeholder: no spec gives it.
const LEFT: f32 = 8.0;
/// How far the bottom of the area is above the top of the hotbar: above the bars and the air
/// bubbles over the hotbar. Placeholder.
const ABOVE_HOTBAR: f32 = 96.0;
/// The width of the area. Placeholder.
const WIDTH: f32 = 360.0;
/// The largest share of the window's height the area takes, in percent. Placeholder.
const MOST_HEIGHT: f32 = 45.0;
/// The padding around a line. Placeholder.
const LINE_PADDING: f32 = 6.0;
/// How far one step of the mouse wheel scrolls the open area, in logical pixels.
const WHEEL_STEP: f32 = 24.0;

/// One message: its text and, once it has been shown in a world, when, in seconds of the
/// game's running time.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    id: u64,
    pub text: String,
    shown_at: Option<f64>,
}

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

/// The messages of the session, oldest first, at most [`KEPT_MESSAGES`].
#[derive(Resource, Debug, Default)]
pub struct MessageLog {
    messages: VecDeque<Message>,
    next_id: u64,
}

impl MessageLog {
    /// Adds a message. It is shown in the world that is open, or in the next one that opens.
    pub fn post(&mut self, text: impl Into<String>) {
        self.messages.push_back(Message {
            id: self.next_id,
            text: text.into(),
            shown_at: None,
        });
        self.next_id = self.next_id.wrapping_add(1);
        while self.messages.len() > KEPT_MESSAGES {
            self.messages.pop_front();
        }
    }

    /// The kept messages, oldest first.
    pub fn messages(&self) -> impl Iterator<Item = &Message> {
        self.messages.iter()
    }

    /// Marks every message not yet shown as shown at `now`.
    fn show_new(&mut self, now: f64) {
        for message in &mut self.messages {
            message.shown_at.get_or_insert(now);
        }
    }
}

/// The message area in the world.
#[derive(Component, Debug)]
pub struct MessageArea;

/// The line of the message with this id.
#[derive(Component, Debug)]
pub struct MessageLine(u64);

/// How far the open area is scrolled up from its newest message, in logical pixels.
#[derive(Resource, Debug, Default)]
struct ScrolledUp(f32);

/// The message log, the area in every world and the key that opens it.
pub struct MessagesPlugin;

impl Plugin for MessagesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MessageLog>()
            .init_resource::<ScrolledUp>()
            // The input plugin adds it in the game; a test app may not have it.
            .add_message::<MouseWheel>()
            .add_systems(OnEnter(AppState::InGame), spawn_area)
            .add_systems(OnEnter(InGameOverlay::Messages), scroll_to_newest)
            .add_systems(
                Update,
                (
                    open_area.in_set(OpensOverlay).run_if(playing),
                    (show_messages, scroll_area)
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
        ScrollPosition::default(),
        Node {
            position_type: PositionType::Absolute,
            left: px(LEFT),
            bottom: px(HOTBAR_TOP + ABOVE_HOTBAR),
            width: px(WIDTH),
            max_width: percent(100),
            max_height: percent(MOST_HEIGHT),
            flex_direction: FlexDirection::Column,
            overflow: Overflow::scroll_y(),
            border_radius: BorderRadius::all(px(SHEET_CORNER)),
            ..default()
        },
        glass(0.0),
    ));
}

/// The glass behind the open area, or behind a line, of which `strength` is there.
fn glass(strength: f32) -> Glass {
    Glass {
        strength,
        ..Glass::new(GlassKind::Sheet)
    }
}

/// The text of a line, of which `strength` is there.
fn ink(strength: f32) -> Ink {
    Ink {
        strength,
        ..Ink::new(Paint::Text)
    }
}

/// Enter opens the area during play while no other screen is open. It does not close it: the
/// in-game menu's Escape handler does (`crate::menu::pause_menu`).
fn open_area(
    keys: Res<ButtonInput<KeyCode>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    next: Option<ResMut<NextState<InGameOverlay>>>,
) {
    let (Some(overlay), Some(mut next)) = (overlay, next) else {
        return;
    };
    if keys.any_just_pressed(MESSAGES_KEYS) && *overlay.get() == InGameOverlay::None {
        next.set(InGameOverlay::Messages);
    }
}

fn scroll_to_newest(mut scrolled: ResMut<ScrolledUp>) {
    scrolled.0 = 0.0;
}

/// What [`show_messages`] changes on a line.
type MessageLineParts = (
    Entity,
    &'static MessageLine,
    &'static mut Node,
    &'static mut Ink,
    &'static mut Glass,
);

/// Gives every kept message a line in the area and shows it: all of them while the area is
/// open, otherwise those still readable, fading as they go. Messages not yet shown count as
/// shown from now on.
fn show_messages(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut log: ResMut<MessageLog>,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut areas: Query<(Entity, &mut Glass), With<MessageArea>>,
    mut lines: Query<MessageLineParts, Without<MessageArea>>,
) {
    let now = time.elapsed_secs_f64();
    if log.messages().any(|message| message.shown_at.is_none()) {
        log.show_new(now);
    }
    let open = overlay
        .as_deref()
        .map(State::get)
        .is_some_and(|overlay| *overlay == InGameOverlay::Messages);
    let covered = overlay
        .as_deref()
        .map(State::get)
        .is_some_and(|overlay| !matches!(overlay, InGameOverlay::None | InGameOverlay::Messages));
    let Ok((area, mut area_glass)) = areas.single_mut() else {
        return;
    };
    area_glass.set_if_neq(glass(if open { 1.0 } else { 0.0 }));
    let mut seen = Vec::new();
    for (entity, line, mut node, mut text, mut sheet) in &mut lines {
        let Some(message) = log.messages().find(|message| message.id == line.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        seen.push(line.0);
        let shown = if open {
            1.0
        } else if covered {
            0.0
        } else {
            message.opacity(now)
        };
        let display = if shown > 0.0 {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        text.set_if_neq(ink(shown));
        // The open area is one glass behind all its lines.
        sheet.set_if_neq(glass(if open { 0.0 } else { shown }));
    }
    for message in log.messages().filter(|message| !seen.contains(&message.id)) {
        commands.entity(area).with_child((
            MessageLine(message.id),
            Pickable::IGNORE,
            Text::new(message.text.clone()),
            text_font(TextStyle::Message),
            ink(0.0),
            glass(0.0),
            Node {
                display: Display::None,
                padding: UiRect::axes(px(2.0 * LINE_PADDING), px(LINE_PADDING)),
                border: UiRect::all(px(GLASS_EDGE)),
                border_radius: BorderRadius::all(px(SHEET_CORNER)),
                flex_shrink: 0.0,
                ..default()
            },
        ));
    }
}

/// Keeps the area on its newest message, and while it is open lets the mouse wheel scroll it
/// up through the older ones.
fn scroll_area(
    mut wheel: MessageReader<MouseWheel>,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut scrolled: ResMut<ScrolledUp>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode, &Children), With<MessageArea>>,
    lines: Query<&ComputedNode, With<MessageLine>>,
) {
    let turned: f32 = wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y * WHEEL_STEP,
            MouseScrollUnit::Pixel => turn.y,
        })
        .filter(|turned| turned.is_finite())
        .sum();
    let open = overlay.is_some_and(|overlay| *overlay.get() == InGameOverlay::Messages);
    if !open {
        scrolled.0 = 0.0;
    }
    for (mut scroll, area, children) in &mut areas {
        let scale = area.inverse_scale_factor();
        let view = area.size().y * scale;
        let content: f32 = lines
            .iter_many(children)
            .flatten()
            .map(|line| line.size().y * scale)
            .sum();
        let furthest = (content - view).max(0.0);
        if open {
            scrolled.0 = (scrolled.0 + turned).clamp(0.0, furthest);
        }
        let wanted = furthest - scrolled.0;
        if wanted.is_finite() && scroll.y != wanted {
            scroll.y = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Whether the line of the message `text` is on screen.
    fn shown(app: &mut App, text: &str) -> bool {
        let mut lines = app
            .world_mut()
            .query_filtered::<(&Text, &Node, &TextColor), With<MessageLine>>();
        lines.iter(app.world()).any(|(line, node, colour)| {
            line.0 == text && node.display != Display::None && colour.0.alpha() > 0.0
        })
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

    #[test]
    fn the_log_keeps_the_last_100_messages() {
        let mut log = MessageLog::default();
        for number in 0..150 {
            log.post(format!("message {number}"));
        }
        let kept: Vec<&str> = log.messages().map(|m| m.text.as_str()).collect();
        assert_eq!(kept.len(), 100);
        assert_eq!(
            kept.first(),
            Some(&"message 50"),
            "the oldest are forgotten"
        );
        assert_eq!(kept.last(), Some(&"message 149"));
    }
}

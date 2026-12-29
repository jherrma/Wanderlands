//! The on-screen keyboard for typing with a controller
//! (`specification/CONTROLS.md`, On-screen keyboard;
//! `specification/INTERFACE.md`, On-screen keyboard).
//!
//! It types into whichever [`TextField`] has the focus, by sending the
//! [`Keystroke`]s the screen of the field reads beside those of a real
//! keyboard, so a new text field needs nothing of its own. The confirm button
//! or [`Action::ToggleKeyboard`] on a focused field shows it, and a field with
//! [`KeyboardAtOnce`] shows it as its dialog opens. While it is shown it has
//! the controller to itself ([`ControllerTaken`]).
//!
//! It slides up from the bottom edge of the window. The panel of the field
//! moves with it where it would come too close, or the whole [`PanelGroup`]
//! the panel stands in.

use bevy::ecs::system::SystemParam;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::time::Real;
use bevy::window::PrimaryWindow;

use super::buttons::{ButtonLabel, ControlState};
use super::text_field::{Keystroke, TextField, add_typing};
use crate::controls::{
    Action, ControllerTaken, Controls, InputInUse, ReadsControllers, note_held_over,
};
use crate::glass::{GLASS_EDGE, Glass, GlassKind};
use crate::text::font::painted_text;
use crate::theme::{BUTTON_CORNER, PANEL_CORNER, Paint, TextStyle, focus_ring};

/// The labels of the word keys (`FEATURE-NAMES.md`).
const SPACE_LABEL: &str = "Space";
const DELETE_LABEL: &str = "Delete";
const DONE_LABEL: &str = "Done";

/// The sizes of the keyboard, in logical pixels: it keeps its size where a
/// screen is drawn smaller to fit the window (`game-mechanics/INTERFACE.md`,
/// Interface: screens).
const KEYBOARD: Vec2 = Vec2::new(784.0, 216.0);
const PADDING: f32 = 16.0;
const KEY: Vec2 = Vec2::new(68.0, 40.0);
const KEY_GAP: f32 = 8.0;
const END_KEY_WIDTH: f32 = 106.0;
const SPACE_WIDTH: f32 = 372.0;
/// The room below the keyboard, and the least above a panel that moved up.
const WINDOW_EDGE: f32 = 10.0;
/// The least room between the keyboard and a panel that moved up.
const UNDER_PANEL: f32 = 12.0;

/// How long the keyboard takes to come and to go, in seconds
/// (`game-mechanics/INTERFACE.md`, Interface: motion).
const COMES_IN: f32 = 0.12;
const GOES_IN: f32 = 0.09;

/// It lies above everything else.
const KEYBOARD_LAYER: GlobalZIndex = GlobalZIndex(100);

/// The key highlighted when the keyboard opens, by row and place in the row: the
/// middle one of the letters, as the approved mockup shows it. The spec names
/// none.
const FIRST_KEY: (usize, usize) = (1, 4);

/// Shows the keyboard as soon as the field is there: it is the field of a
/// dialog for naming.
#[derive(Component, Debug)]
pub(crate) struct KeyboardAtOnce;

/// Panels side by side that move up together to make room for the keyboard.
#[derive(Component, Debug, Default)]
pub(crate) struct PanelGroup;

/// A set of keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Small,
    Capital,
    Digits,
}

impl Page {
    /// The characters of the first three rows.
    const fn characters(self) -> [&'static str; 3] {
        match self {
            Page::Small => ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
            Page::Capital => ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"],
            Page::Digits => ["1234567890", "-_'\"()&+!?", ":;/@#%*"],
        }
    }

    /// The pages that the keys at the left end of the third and the fourth row
    /// lead to.
    const fn others(self) -> [Page; 2] {
        match self {
            Page::Small => [Page::Capital, Page::Digits],
            Page::Capital => [Page::Small, Page::Digits],
            Page::Digits => [Page::Capital, Page::Small],
        }
    }

    /// The label of the keys that lead to the page.
    const fn label(self) -> &'static str {
        match self {
            Page::Small => "abc",
            Page::Capital => "ABC",
            Page::Digits => "123",
        }
    }
}

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyAction {
    Type(char),
    Delete,
    Open(Page),
    Done,
}

impl KeyAction {
    fn label(self) -> String {
        match self {
            KeyAction::Type(' ') => SPACE_LABEL.to_owned(),
            KeyAction::Type(character) => character.to_string(),
            KeyAction::Delete => DELETE_LABEL.to_owned(),
            KeyAction::Open(page) => page.label().to_owned(),
            KeyAction::Done => DONE_LABEL.to_owned(),
        }
    }

    fn text_style(self) -> TextStyle {
        match self {
            KeyAction::Type(character) if character != ' ' => TextStyle::KeyCharacter,
            _ => TextStyle::Button,
        }
    }
}

/// A key and where it lies across the keyboard, counted from the first key.
#[derive(Debug, Clone, Copy, PartialEq)]
struct KeyPlace {
    action: KeyAction,
    left: f32,
    width: f32,
}

impl KeyPlace {
    fn middle(self) -> f32 {
        self.left + self.width / 2.0
    }
}

/// The four rows of keys of `page`. Each row stands centred.
fn rows(page: Page) -> [Vec<KeyPlace>; 4] {
    let [first, second, third] = page.characters();
    let [upper, lower] = page.others();
    let characters = |row: &str| -> Vec<(KeyAction, f32)> {
        row.chars()
            .map(|character| (KeyAction::Type(character), KEY.x))
            .collect()
    };
    let between = |left: KeyAction, keys: Vec<(KeyAction, f32)>, right: KeyAction| {
        let mut row = vec![(left, END_KEY_WIDTH)];
        row.extend(keys);
        row.push((right, END_KEY_WIDTH));
        row
    };
    let last = vec![
        (KeyAction::Type(','), KEY.x),
        (KeyAction::Type(' '), SPACE_WIDTH),
        (KeyAction::Type('.'), KEY.x),
    ];
    [
        characters(first),
        characters(second),
        between(KeyAction::Open(upper), characters(third), KeyAction::Delete),
        between(KeyAction::Open(lower), last, KeyAction::Done),
    ]
    .map(|row| {
        let width = row.iter().map(|(_, width)| width + KEY_GAP).sum::<f32>() - KEY_GAP;
        let mut left = (KEYBOARD.x - 2.0 * PADDING - width) / 2.0;
        row.into_iter()
            .map(|(action, width)| {
                let place = KeyPlace {
                    action,
                    left,
                    width,
                };
                left += width + KEY_GAP;
                place
            })
            .collect()
    })
}

/// The on-screen keyboard.
#[derive(Resource, Debug, Default)]
pub(crate) struct OnScreenKeyboard {
    shown: bool,
    /// It was shown at some time in this frame, so the presses are its own.
    has_controller: bool,
    page: Page,
    /// The highlighted key: its row and its place in the row.
    key: (usize, usize),
    /// Where across the keyboard up and down look for the next key, so that the
    /// way back over a wide key leads to where it began.
    across: f32,
    /// How much of its way up it has made, from 0 below the window to 1.
    up: f32,
    /// What moves up with it, and how far, in logical pixels.
    moved: Option<(Entity, f32)>,
}

impl OnScreenKeyboard {
    /// Whether it takes the input of the controller: from the moment it starts
    /// to appear until it starts to go.
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// Shows it for a field that holds `typed` and may take only digits.
    pub fn show(&mut self, typed: &str, digits_only: bool) {
        self.shown = true;
        self.page = if digits_only {
            Page::Digits
        } else if typed.is_empty() {
            Page::Capital
        } else {
            Page::Small
        };
        self.key = FIRST_KEY;
        self.across = self.highlighted().map_or(0.0, KeyPlace::middle);
    }

    fn highlighted(&self) -> Option<KeyPlace> {
        rows(self.page)
            .get(self.key.0)
            .and_then(|row| row.get(self.key.1))
            .copied()
    }

    /// Moves the highlight `along` keys to the right, wrapping round.
    fn step_along(&mut self, along: isize) {
        let rows = rows(self.page);
        let Some(row) = rows.get(self.key.0) else {
            return;
        };
        let next = (self.key.1 as isize + along).rem_euclid(row.len().max(1) as isize) as usize;
        if let Some(key) = row.get(next) {
            self.key.1 = next;
            self.across = key.middle();
        }
    }

    /// Moves the highlight `down` rows down, wrapping round, to the key that
    /// lies straight ahead or nearest to it.
    fn step_down(&mut self, down: isize) {
        let rows = rows(self.page);
        let next = (self.key.0 as isize + down).rem_euclid(rows.len() as isize) as usize;
        let off = |key: &KeyPlace| {
            let middle = (key.middle() - self.across).abs();
            ((middle - key.width / 2.0).max(0.0), middle)
        };
        let nearest = rows.get(next).and_then(|row| {
            row.iter().enumerate().min_by(|(_, a), (_, b)| {
                off(a)
                    .partial_cmp(&off(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        if let Some((place, _)) = nearest {
            self.key = (next, place);
        }
    }

    /// Presses the highlighted key, and tells what it does to the text.
    fn press(&mut self) -> Option<Keystroke> {
        match self.highlighted()?.action {
            KeyAction::Type(character) => {
                if self.page == Page::Capital && character.is_alphabetic() {
                    self.page = Page::Small;
                }
                Some(Keystroke::Add(character.to_string()))
            }
            KeyAction::Delete => Some(Keystroke::Delete),
            // The keys that lead to a page have the same places on all.
            KeyAction::Open(page) => {
                self.page = page;
                None
            }
            KeyAction::Done => {
                self.shown = false;
                Some(Keystroke::Done)
            }
        }
    }
}

pub(super) struct OnScreenKeyboardPlugin;

impl Plugin for OnScreenKeyboardPlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        app.init_resource::<OnScreenKeyboard>()
            .init_resource::<InputInUse>()
            .init_resource::<ControllerTaken>()
            .add_systems(
                PreUpdate,
                // Before anything else asks what the controller does.
                (use_keyboard, take_controller)
                    .chain()
                    .in_set(ReadsControllers)
                    .after(note_held_over),
            )
            .add_systems(
                Update,
                (draw_keyboard, match_glass, make_room, slide)
                    .chain()
                    .run_if(|keyboard: Res<OnScreenKeyboard>| keyboard.shown || keyboard.up > 0.0),
            );
    }
}

/// Shows and hides the keyboard, and moves over its keys and presses them. A
/// press that shows or hides it does nothing else.
fn use_keyboard(
    controls: Controls,
    in_use: Res<InputInUse>,
    wheel: Option<Res<AccumulatedMouseScroll>>,
    fields: Query<&TextField>,
    asking: Query<(), Added<KeyboardAtOnce>>,
    mut keyboard: ResMut<OnScreenKeyboard>,
    mut typed: MessageWriter<Keystroke>,
) {
    let was_shown = keyboard.shown;
    let pressed = |action| controls.just_pressed_for_keyboard(action);
    // Read each time, so that a dialog from before is not taken for a new one.
    let asked = !asking.is_empty();
    let field = fields.iter().find(|field| field.focused);
    let turned = wheel.is_some_and(|wheel| wheel.delta != Vec2::ZERO);
    let with_controller = *in_use == InputInUse::Controller && !turned;
    match field.filter(|_| with_controller) {
        None if was_shown => keyboard.shown = false,
        None => {}
        Some(field) if !was_shown => {
            if asked || pressed(Action::Confirm) || pressed(Action::ToggleKeyboard) {
                keyboard.show(&field.typed, field.digits_only);
            }
        }
        Some(_) if pressed(Action::Cancel) || pressed(Action::ToggleKeyboard) => {
            keyboard.shown = false;
        }
        Some(_) => {
            let step = |on, back| isize::from(pressed(on)) - isize::from(pressed(back));
            let along = step(Action::MenuRight, Action::MenuLeft);
            let down = step(Action::MenuDown, Action::MenuUp);
            if along != 0 {
                keyboard.step_along(along);
            }
            if down != 0 {
                keyboard.step_down(down);
            }
            if pressed(Action::Confirm)
                && let Some(stroke) = keyboard.press()
            {
                typed.write(stroke);
            }
        }
    }
    let has_controller = was_shown || keyboard.shown;
    if keyboard.has_controller != has_controller {
        keyboard.has_controller = has_controller;
    }
}

/// Keeps the presses of the keyboard from the screen below.
fn take_controller(keyboard: Res<OnScreenKeyboard>, mut taken: ResMut<ControllerTaken>) {
    taken.set_if_neq(ControllerTaken(keyboard.has_controller));
}

/// The keyboard on screen, and the page its keys were made for.
#[derive(Component, Debug)]
struct KeyboardView(Page);

/// A key on screen, by its row and its place in the row.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct KeyView(usize, usize);

/// Draws the keyboard with the keys of its page and the highlighted one.
fn draw_keyboard(
    mut commands: Commands,
    keyboard: Res<OnScreenKeyboard>,
    mut views: Query<(Entity, &mut KeyboardView)>,
    mut keys: Query<(&KeyView, &mut ControlState, &mut ZIndex)>,
) {
    let view = views.single_mut();
    if let Ok((_, view)) = &view
        && view.0 == keyboard.page
    {
        for (key, mut state, mut layer) in &mut keys {
            let focused = keyboard.key == (key.0, key.1);
            state.set_if_neq(ControlState { focused, ..*state });
            layer.set_if_neq(key_layer(focused));
        }
        return;
    }
    let view = match view {
        Ok((entity, mut view)) => {
            view.0 = keyboard.page;
            commands.entity(entity).despawn_children();
            entity
        }
        Err(_) => commands
            .spawn((KeyboardView(keyboard.page), keyboard_panel()))
            .id(),
    };
    commands.entity(view).with_children(|panel| {
        for (row, keys) in rows(keyboard.page).into_iter().enumerate() {
            for (place, key) in keys.into_iter().enumerate() {
                panel.spawn((
                    KeyView(row, place),
                    key_view(row, key, keyboard.key == (row, place)),
                ));
            }
        }
    });
}

/// The highlighted key lies on top, with its glow.
fn key_layer(highlighted: bool) -> ZIndex {
    ZIndex(i32::from(highlighted))
}

fn keyboard_panel() -> impl Bundle {
    (
        Glass::new(GlassKind::Panel),
        KEYBOARD_LAYER,
        // The mouse hides it instead.
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            margin: UiRect::left(px(-KEYBOARD.x / 2.0)),
            width: px(KEYBOARD.x),
            height: px(KEYBOARD.y),
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(PANEL_CORNER)),
            ..default()
        },
    )
}

/// A key in the row `row`: a glass button, green while it is highlighted.
fn key_view(row: usize, key: KeyPlace, highlighted: bool) -> impl Bundle {
    // Counted from inside the edge of the panel.
    let start = PADDING - GLASS_EDGE;
    (
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left: px(start + key.left),
            top: px(start + row as f32 * (KEY.y + KEY_GAP)),
            width: px(key.width),
            height: px(KEY.y),
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(BUTTON_CORNER)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        ControlState {
            focused: highlighted,
            ..default()
        },
        key_layer(highlighted),
        focus_ring(Paint::Clear),
        children![(
            ButtonLabel,
            Pickable::IGNORE,
            Text::new(key.action.label()),
            painted_text(key.action.text_style(), Paint::Text),
            TextLayout::no_wrap(),
        )],
    )
}

/// What is read of a panel that may move up.
type PanelParts = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static mut UiTransform,
);

/// Where the field that is typed into stands.
#[derive(SystemParam)]
struct FieldPlace<'w, 's> {
    fields: Query<'w, 's, (Entity, &'static TextField)>,
    parents: Query<'w, 's, &'static ChildOf>,
    glasses: Query<'w, 's, &'static Glass, Without<KeyboardView>>,
    groups: Query<'w, 's, (), With<PanelGroup>>,
}

impl FieldPlace<'_, '_> {
    /// The glass of the panel of the focused field, and what moves up to make
    /// room: the panel, or the group it stands in.
    fn panel(&self) -> Option<(Glass, Entity)> {
        let (field, _) = self.fields.iter().find(|(_, field)| field.focused)?;
        let around = || self.parents.iter_ancestors(field);
        let (panel, glass) = around().find_map(|entity| {
            let glass = self.glasses.get(entity).ok()?;
            (glass.kind == GlassKind::Panel).then_some((entity, *glass))
        })?;
        let group = around().find(|&entity| self.groups.contains(entity));
        Some((glass, group.unwrap_or(panel)))
    }
}

/// What lies between the world and the panel of the field, such as a veil, lies
/// behind the keyboard too.
fn match_glass(field: FieldPlace, mut keyboards: Query<&mut Glass, With<KeyboardView>>) {
    let Some((panel, _)) = field.panel() else {
        return;
    };
    for mut glass in &mut keyboards {
        let wanted = glass.over(panel.behind);
        glass.set_if_neq(wanted);
    }
}

/// Works out how far the panel of the field moves up. Once the keyboard goes,
/// the panel it moved goes back the same way.
fn make_room(
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<Res<UiScale>>,
    field: FieldPlace,
    mut panels: Query<PanelParts>,
    mut keyboard: ResMut<OnScreenKeyboard>,
) {
    if !keyboard.shown {
        return;
    }
    let Some((_, moves)) = field.panel() else {
        return;
    };
    if let Some((before, _)) = keyboard.moved.filter(|(before, _)| *before != moves)
        && let Ok((_, _, mut place)) = panels.get_mut(before)
    {
        place.translation = Val2::ZERO;
    }
    let (Ok(window), Ok((node, at, place))) = (windows.single(), panels.get(moves)) else {
        keyboard.moved = None;
        return;
    };
    let ui_scale = ui_scale.map_or(1.0, |scale| scale.0);
    let already = match place.translation.y {
        Val::Px(down) => -down * ui_scale,
        _ => 0.0,
    };
    let height = at.transform_vector2(node.size()).y / window.scale_factor();
    let top = at.translation.y / window.scale_factor() - height / 2.0 + already;
    let room = window.height() - WINDOW_EDGE - KEYBOARD.y - UNDER_PANEL;
    let wanted = (room - height).max(WINDOW_EDGE);
    keyboard.moved = Some((moves, (top - wanted).max(0.0).round()));
}

/// Moves the keyboard and what makes room for it: up fast at first and settling
/// at the end, down speeding up towards the end. Turning round on the way goes
/// on from where it is.
fn slide(
    mut commands: Commands,
    time: Res<Time<Real>>,
    ui_scale: Option<Res<UiScale>>,
    mut keyboard: ResMut<OnScreenKeyboard>,
    mut views: Query<(Entity, &mut Node, &mut UiTransform), With<KeyboardView>>,
    mut panels: Query<&mut UiTransform, Without<KeyboardView>>,
) {
    let passed = time.delta_secs();
    // The way still to go falls with the cube of the time left, and grows with
    // that of the time passed.
    let to_go = (1.0 - keyboard.up).cbrt();
    let up = if keyboard.shown {
        1.0 - (to_go - passed / COMES_IN).max(0.0).powi(3)
    } else {
        1.0 - (to_go + passed / GOES_IN).min(1.0).powi(3)
    };
    // The rest of a sum of short times is no way still to go.
    let gone = !keyboard.shown && up <= 1e-4;
    let up = if gone { 0.0 } else { up };
    keyboard.up = up;
    let ui_scale = ui_scale.map_or(1.0, |scale| scale.0).max(f32::EPSILON);
    if let Some((panel, distance)) = keyboard.moved
        && let Ok(mut place) = panels.get_mut(panel)
    {
        let translation = Val2::px(0.0, -distance * up / ui_scale);
        if place.translation != translation {
            place.translation = translation;
        }
    }
    if gone {
        keyboard.moved = None;
    }
    for (view, mut node, mut place) in &mut views {
        if gone {
            commands.entity(view).despawn();
            continue;
        }
        // Drawn larger by what the screens are drawn smaller, about its middle.
        let bottom = px((WINDOW_EDGE + KEYBOARD.y / 2.0) / ui_scale - KEYBOARD.y / 2.0);
        if node.bottom != bottom {
            node.bottom = bottom;
        }
        place.set_if_neq(UiTransform {
            translation: Val2::px(0.0, (WINDOW_EDGE + KEYBOARD.y) * (1.0 - up) / ui_scale),
            scale: Vec2::splat(1.0 / ui_scale),
            ..default()
        });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app::SMALLEST_WINDOW;
    use crate::controls::simulated::{connect, set_key, tap};
    use crate::menu::main_menu::MenuScreen;
    use crate::menu::new_world::{NewWorldAction, NewWorldForm, NewWorldSelection};
    use crate::menu::world_list::{ListedWorld, RowMode, WorldList, WorldListAction};
    use crate::menu::{ControlsPlugin, inside, laid_out_menu, place_of};
    use crate::save::{MAX_WORLD_NAME_CHARS, game_version};
    use crate::storage::{DataFolder, WorldId};
    use crate::worldgen::WorldSeed;

    use GamepadButton as Pad;

    const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);

    /// `screen` of the main menu in a window of the size `window`, with a
    /// controller that is the input in use.
    fn menu(window: Vec2, screen: MenuScreen) -> (App, Entity) {
        let folder = DataFolder::Ready(std::env::temp_dir().join("wanderlands-no-worlds"));
        let mut app = laid_out_menu(1.0, window, folder);
        app.add_plugins(ControlsPlugin);
        let pad = connect(&mut app);
        app.insert_resource(NextState::Pending(screen));
        wait(&mut app, 0);
        tap(&mut app, pad, Pad::LeftTrigger);
        (app, pad)
    }

    /// Lets `milliseconds` pass at once, and the interface follow.
    fn wait(app: &mut App, milliseconds: u64) {
        let steps = |time| TimeUpdateStrategy::ManualDuration(Duration::from_millis(time));
        app.insert_resource(steps(milliseconds));
        app.update();
        app.insert_resource(steps(0));
        (0..2).for_each(|_| app.update());
    }

    /// The new world screen with an empty name, or the text `name` in it.
    fn new_world(window: Vec2, name: &str) -> (App, Entity) {
        let (mut app, pad) = menu(window, MenuScreen::NewWorld);
        app.world_mut().resource_mut::<NewWorldForm>().name = name.to_owned();
        app.update();
        (app, pad)
    }

    /// The world list, with the dialog that renames its one world opened by the
    /// controller.
    fn renaming(window: Vec2) -> (App, Entity) {
        let (mut app, pad) = menu(window, MenuScreen::WorldList);
        ask_for_a_name(&mut app);
        (app, pad)
    }

    /// Opens the dialog that renames a world.
    fn ask_for_a_name(app: &mut App) {
        let mut list = app.world_mut().resource_mut::<WorldList>();
        if let Some(id) = WorldId::parse("aaaaaaaa") {
            list.worlds = vec![ListedWorld {
                id,
                name: "Hill".to_owned(),
                seed: WorldSeed::chosen(1),
                version: game_version(),
                packs: default(),
                saved: None,
            }];
            list.mode = RowMode::Renaming {
                id,
                typed: "Hill".to_owned(),
            };
            list.selection = WorldListAction::NameField;
        }
        wait(app, 0);
    }

    fn is_shown(app: &App) -> bool {
        app.world().resource::<OnScreenKeyboard>().is_shown()
    }

    fn name(app: &App) -> String {
        app.world().resource::<NewWorldForm>().name.clone()
    }

    fn renamed(app: &App) -> Option<String> {
        match &app.world().resource::<WorldList>().mode {
            RowMode::Renaming { typed, .. } => Some(typed.clone()),
            _ => None,
        }
    }

    /// The label of the highlighted key as it is on screen.
    fn highlighted(app: &mut App) -> Option<String> {
        let mut keys = app
            .world_mut()
            .query_filtered::<(&ControlState, &Children), With<KeyView>>();
        let label = keys
            .iter(app.world())
            .find(|(state, _)| state.focused)
            .and_then(|(_, children)| children.first().copied())?;
        Some(app.world().get::<Text>(label)?.0.clone())
    }

    /// The labels on screen, row by row.
    fn labels(app: &mut App) -> Vec<String> {
        let mut keys = app.world_mut().query::<(&KeyView, &Children)>();
        let mut keys: Vec<_> = keys
            .iter(app.world())
            .map(|(key, children)| ((key.0, key.1), children.first().copied()))
            .collect();
        keys.sort();
        keys.into_iter()
            .filter_map(|(_, label)| Some(app.world().get::<Text>(label?)?.0.clone()))
            .collect()
    }

    /// Moves to the key `label` with the d-pad, as a player who looks for it
    /// row by row, and presses it.
    fn press(app: &mut App, pad: Entity, label: &str) {
        for step in 1..=44 {
            if highlighted(app).as_deref() == Some(label) {
                break;
            }
            // Once along a row, then the next one.
            let down = step % 11 == 0;
            tap(app, pad, if down { Pad::DPadDown } else { Pad::DPadRight });
        }
        assert_eq!(highlighted(app).as_deref(), Some(label), "it is reached");
        tap(app, pad, Pad::South);
    }

    fn keyboard_place(app: &mut App) -> Option<Rect> {
        place_of::<KeyboardView>(app, |_| true).map(|(place, _)| place)
    }

    #[test]
    fn a_name_is_typed_with_the_controller_alone() {
        // specification/CONTROLS.md, On-screen keyboard: the confirm button on
        // a selected field shows it; an empty field opens on the capital
        // letters, and after one of them the small ones are back; the text
        // appears as it is typed; Done closes the keyboard only.
        let (mut app, pad) = new_world(WINDOW, "");
        assert!(!is_shown(&app), "a screen with a field does not open it");
        tap(&mut app, pad, Pad::South);
        assert!(is_shown(&app));
        for key in [
            "O", "a", "k", "Delete", "k", "Space", "123", "7", "?", "abc", "b",
        ] {
            press(&mut app, pad, key);
        }
        assert_eq!(name(&app), "Oak 7?b");
        press(&mut app, pad, "Done");
        assert!(!is_shown(&app));
        assert_eq!(name(&app), "Oak 7?b", "the text stays");
        let screen = app.world().resource::<State<MenuScreen>>();
        assert_eq!(*screen.get(), MenuScreen::NewWorld, "the screen stays");
        // The d-pad moves the selection of the screen again.
        tap(&mut app, pad, Pad::DPadDown);
        let selected = app.world().resource::<NewWorldSelection>().0;
        assert_eq!(selected, NewWorldAction::Seed);
    }

    #[test]
    fn every_page_has_its_characters_and_the_fixed_keys_in_their_places() {
        // specification/CONTROLS.md, On-screen keyboard; FEATURE-NAMES.md for
        // the labels.
        let (mut app, pad) = new_world(WINDOW, "x");
        tap(&mut app, pad, Pad::South);
        let mut fixed = Vec::new();
        let punctuation = ".,-_'\"()&+!?:;/@#%*";
        for (open, characters) in [
            (None, "qwertyuiopasdfghjklzxcvbnm,.".to_owned()),
            (Some("ABC"), "QWERTYUIOPASDFGHJKLZXCVBNM,.".to_owned()),
            (Some("123"), format!("1234567890{punctuation}")),
        ] {
            if let Some(open) = open {
                press(&mut app, pad, open);
                wait(&mut app, 0);
            }
            let labels = labels(&mut app);
            let mut shown: Vec<char> = labels
                .iter()
                .filter(|label| label.chars().count() == 1)
                .flat_map(|label| label.chars())
                .collect();
            let mut wanted: Vec<char> = characters.chars().collect();
            shown.sort_unstable();
            wanted.sort_unstable();
            assert_eq!(shown, wanted, "the page {open:?}");
            fixed.push(["Space", ",", ".", "Delete", "Done"].map(|label| {
                assert!(labels.iter().any(|shown| shown == label), "{label}");
                let mut keys = app.world_mut().query::<(&Children, &UiGlobalTransform)>();
                keys.iter(app.world())
                    .find(|(children, _)| {
                        children.iter().any(|child| {
                            app.world()
                                .get::<Text>(child)
                                .is_some_and(|text| text.0 == label)
                        })
                    })
                    .map(|(_, at)| at.translation)
            }));
        }
        assert!(fixed.iter().all(|places| *places == fixed[0]), "{fixed:?}");
    }

    #[test]
    fn typed_text_follows_the_rules_of_the_field() {
        // specification/CONTROLS.md, On-screen keyboard: the same rules as
        // text typed on a keyboard. specification/WORLD.md: a seed is a number.
        let (mut app, pad) = new_world(WINDOW, &"n".repeat(MAX_WORLD_NAME_CHARS));
        tap(&mut app, pad, Pad::South);
        press(&mut app, pad, "e");
        assert_eq!(name(&app).chars().count(), MAX_WORLD_NAME_CHARS);
        tap(&mut app, pad, Pad::East);
        tap(&mut app, pad, Pad::DPadDown);
        tap(&mut app, pad, Pad::West);
        for key in ["ABC", "G", "123", "4", "/", "2"] {
            press(&mut app, pad, key);
        }
        assert_eq!(app.world().resource::<NewWorldForm>().seed, "42");
    }

    #[test]
    fn the_seed_opens_it_on_the_digits() {
        // specification/CONTROLS.md, On-screen keyboard: a field that takes
        // only digits opens it on them.
        let (mut app, pad) = new_world(WINDOW, "Hill");
        tap(&mut app, pad, Pad::DPadDown);
        for typed in ["", "4"] {
            app.world_mut().resource_mut::<NewWorldForm>().seed = typed.to_owned();
            app.update();
            tap(&mut app, pad, Pad::West);
            wait(&mut app, 200);
            let digit = labels(&mut app).iter().any(|label| label == "7");
            assert!(digit, "with {typed:?} in the field");
            tap(&mut app, pad, Pad::East);
            wait(&mut app, 200);
        }
    }

    #[test]
    fn the_rename_dialog_shows_it_at_once_and_cancel_closes_only_the_keyboard() {
        // specification/CONTROLS.md, On-screen keyboard.
        let (mut app, pad) = renaming(WINDOW);
        assert!(is_shown(&app), "at once");
        press(&mut app, pad, "s");
        assert_eq!(renamed(&app).as_deref(), Some("Hills"));
        tap(&mut app, pad, Pad::East);
        assert!(!is_shown(&app));
        assert_eq!(renamed(&app).as_deref(), Some("Hills"), "the text stays");
        for shown in [true, false] {
            tap(&mut app, pad, Pad::West);
            assert_eq!(is_shown(&app), shown, "the left face button");
        }
        tap(&mut app, pad, Pad::East);
        assert_eq!(renamed(&app), None, "the next press leaves the dialog");
    }

    #[test]
    fn a_real_key_hides_it_and_still_types() {
        // specification/CONTROLS.md, On-screen keyboard.
        let (mut app, _) = renaming(WINDOW);
        app.world_mut()
            .write_message(bevy::input::keyboard::KeyboardInput {
                key_code: KeyCode::KeyY,
                logical_key: bevy::input::keyboard::Key::Character("y".into()),
                state: bevy::input::ButtonState::Pressed,
                text: Some("y".into()),
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        app.update();
        assert!(!is_shown(&app));
        assert_eq!(renamed(&app).as_deref(), Some("Hilly"));
    }

    #[test]
    fn it_does_not_come_while_the_keyboard_is_in_use() {
        // specification/CONTROLS.md, On-screen keyboard: it appears while the
        // controller is the input in use.
        let (mut app, _) = menu(WINDOW, MenuScreen::WorldList);
        set_key(&mut app, KeyCode::ShiftLeft, true);
        app.update();
        ask_for_a_name(&mut app);
        assert!(renamed(&app).is_some(), "the dialog is open");
        assert!(!is_shown(&app));
    }

    #[test]
    fn it_slides_in_and_out_and_the_panel_moves_with_it() {
        // game-mechanics/INTERFACE.md, Interface: motion and Interface:
        // screens: 120 milliseconds up, 90 down; 10 above the bottom edge, and
        // the panel keeps 12 from it.
        let (mut app, pad) = new_world(WINDOW, "Hill");
        let field = |app: &mut App| {
            place_of::<NewWorldAction>(app, |action| *action == NewWorldAction::Name)
                .map_or(0.0, |(place, _)| place.min.y)
        };
        let start = field(&mut app);
        tap(&mut app, pad, Pad::South);
        wait(&mut app, 30);
        let part = keyboard_place(&mut app).map_or(0.0, |place| place.min.y);
        let part_field = field(&mut app);
        assert!(part < WINDOW.y && part > 494.0, "on its way: {part}");
        assert!((720.0 - part) / 226.0 > 0.25, "fast at the start");
        assert!(part_field < start, "the panel is on its way too");
        wait(&mut app, 90);
        let wanted = Rect::new(248.0, 494.0, 1032.0, 710.0);
        assert_eq!(keyboard_place(&mut app), Some(wanted));
        // The new world panel, 472 high, ends 12 above the keyboard.
        assert_eq!(start - field(&mut app), 124.0 - (494.0 - 12.0 - 472.0));
        tap(&mut app, pad, Pad::East);
        wait(&mut app, 30);
        let leaving = keyboard_place(&mut app).map_or(0.0, |place| place.min.y);
        assert!(
            leaving > 494.0 && leaving < 570.0,
            "slow at first: {leaving}"
        );
        wait(&mut app, 60);
        assert_eq!(keyboard_place(&mut app), None, "gone");
        assert_eq!(field(&mut app), start, "the panel is back");
    }

    #[test]
    fn in_the_smallest_window_it_keeps_its_size_and_the_field_stays_in_view() {
        // specification/INTERFACE.md, On-screen keyboard. The world list is
        // drawn smaller there.
        let (mut app, pad) = new_world(SMALLEST_WINDOW, "Hill");
        tap(&mut app, pad, Pad::South);
        for mut app in [app, renaming(SMALLEST_WINDOW).0] {
            wait(&mut app, 200);
            let keyboard = keyboard_place(&mut app).unwrap_or_default();
            // Sizes are rounded to whole pixels before they are drawn larger.
            assert!(
                (keyboard.size() - KEYBOARD).abs().max_element() < 1.5,
                "{keyboard:?}"
            );
            assert!((keyboard.max.y - 590.0).abs() < 1.0, "{keyboard:?}");
            let field = place_of::<TextField>(&mut app, |field| field.focused)
                .map(|(place, _)| place)
                .unwrap_or_default();
            let free = Rect::from_corners(Vec2::ZERO, Vec2::new(854.0, keyboard.min.y));
            assert!(!field.is_empty() && inside(field, free), "{field:?}");
        }
    }

    #[test]
    fn up_and_down_over_the_space_lead_back_to_the_same_letter() {
        // A choice of this keyboard; no spec says it.
        let mut keyboard = OnScreenKeyboard::default();
        keyboard.show("Hill", false);
        keyboard.step_along(-1);
        let start = keyboard.key;
        (0..3).for_each(|_| keyboard.step_down(1));
        (0..3).for_each(|_| keyboard.step_down(-1));
        assert_eq!(keyboard.key, start);
    }
}

//! The settings page (`specification/MENUS.md`, Settings), a submenu that
//! **Settings** opens from the main menu's column and from the in-game
//! menu. So far it offers one setting, vertical sync, on or off (issue
//! #497); the other settings come with issue #33.
//!
//! A change applies at once, without a restart, and is written to the
//! settings file straight away, so the next start reads it again.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Activate};

use super::main_menu::{MenuScreen, button_colour, menu_button};
use super::pause_menu::PauseScreen;
use super::submenu::{BACK_KEY, BACK_LABEL, submenu_screen};
use crate::settings::{Settings, store_settings};
use crate::storage::DataFolder;
use crate::text::font::interface_text;

/// The name of the settings page, and the label of the buttons that open
/// it.
pub const SETTINGS_LABEL: &str = "Settings";

/// The label of the vertical sync button for the setting's value.
pub fn vsync_label(vsync: bool) -> String {
    format!("Vertical sync: {}", if vsync { "On" } else { "Off" })
}

/// What a button of the settings page does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    /// Turns vertical sync on or off.
    Vsync,
    Back,
}

/// The buttons, in the order the selection moves through them.
const SETTINGS_BUTTONS: [SettingsAction; 2] = [SettingsAction::Vsync, SettingsAction::Back];

/// The selected button of the settings page: the one a confirm key presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsSelection(pub SettingsAction);

impl Default for SettingsSelection {
    fn default() -> Self {
        Self(SettingsAction::Vsync)
    }
}

impl SettingsSelection {
    /// The selection moved `step` buttons on, wrapping round.
    fn moved(self, step: isize) -> Self {
        let count = SETTINGS_BUTTONS.len() as isize;
        let here = SETTINGS_BUTTONS
            .iter()
            .position(|action| *action == self.0)
            .unwrap_or(0) as isize;
        let next = (here + step).rem_euclid(count.max(1)) as usize;
        Self(SETTINGS_BUTTONS.get(next).copied().unwrap_or(self.0))
    }
}

/// The root of the settings page.
#[derive(Component)]
pub struct SettingsPage;

/// The text of the vertical sync button, which shows the setting's value.
#[derive(Component)]
struct VsyncLabel;

pub struct SettingsPagePlugin;

impl Plugin for SettingsPagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<SettingsSelection>()
            .add_systems(
                OnEnter(MenuScreen::Settings),
                spawn_page(MenuScreen::Settings),
            )
            .add_systems(
                OnEnter(PauseScreen::Settings),
                spawn_page(PauseScreen::Settings),
            )
            .add_systems(
                Update,
                (
                    select_hovered,
                    navigate_with_keys,
                    show_button_state,
                    show_vsync,
                )
                    .chain()
                    .run_if(page_open),
            )
            .add_observer(on_settings_action);
    }
}

/// True while the settings page is open, from either menu.
fn page_open(menu: Option<Res<State<MenuScreen>>>, pause: Option<Res<State<PauseScreen>>>) -> bool {
    menu.is_some_and(|menu| *menu.get() == MenuScreen::Settings)
        || pause.is_some_and(|pause| *pause.get() == PauseScreen::Settings)
}

/// Spawns the page, removed again when `screen` is left.
fn spawn_page<S: States + Copy>(
    screen: S,
) -> impl Fn(Commands, ResMut<SettingsSelection>, Res<Settings>) {
    move |mut commands, mut selection, settings| {
        *selection = SettingsSelection::default();
        commands
            .spawn((
                SettingsPage,
                DespawnOnExit(screen),
                submenu_screen(),
                children![
                    (Text::new(SETTINGS_LABEL), interface_text(2.0)),
                    (
                        SettingsAction::Vsync,
                        menu_button_with_label(vsync_label(settings.vsync)),
                    ),
                    menu_button(SettingsAction::Back, BACK_LABEL),
                ],
            ))
            // Above the menu it was opened from, which is a submenu too.
            .insert(GlobalZIndex(20));
    }
}

/// A menu button whose label can change: its text carries [`VsyncLabel`].
fn menu_button_with_label(label: String) -> impl Bundle {
    (
        bevy::ui_widgets::Button,
        Hovered::default(),
        Node {
            width: px(360),
            height: px(48),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(button_colour(false, false, false)),
        children![(VsyncLabel, Text::new(label), interface_text(2.0))],
    )
}

/// Goes back one step, to the menu the page was opened from.
fn go_back(
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
    open_in_menu: bool,
) {
    if open_in_menu {
        if let Some(mut menu) = menu {
            menu.set(MenuScreen::Column);
        }
    } else if let Some(mut pause) = pause {
        pause.set(PauseScreen::Menu);
    }
}

/// Whether the page is open from the main menu (rather than the in-game
/// menu).
fn opened_from_main_menu(menu: Option<&State<MenuScreen>>) -> bool {
    menu.is_some_and(|menu| *menu.get() == MenuScreen::Settings)
}

/// Pointing at a button selects it, so the mouse and the keyboard always
/// agree on the selected button.
fn select_hovered(
    buttons: Query<(&SettingsAction, &Hovered), Changed<Hovered>>,
    mut selection: ResMut<SettingsSelection>,
) {
    for (action, hovered) in &buttons {
        if hovered.get() && selection.0 != *action {
            selection.0 = *action;
        }
    }
}

/// The arrow keys and Tab move the selection; Enter and Space press the
/// selected button; the back key goes back one step.
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<SettingsSelection>,
    buttons: Query<(Entity, &SettingsAction)>,
    menu_state: Option<Res<State<MenuScreen>>>,
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
) {
    if keys.just_pressed(BACK_KEY) {
        go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::ArrowRight])
        || (keys.just_pressed(KeyCode::Tab) && !shift)
    {
        *selection = selection.moved(1);
    }
    if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::ArrowLeft])
        || (keys.just_pressed(KeyCode::Tab) && shift)
    {
        *selection = selection.moved(-1);
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
        let selected = buttons
            .iter()
            .find(|(_, action)| **action == selection.0)
            .map(|(entity, _)| entity);
        if let Some(entity) = selected {
            commands.trigger(Activate { entity });
        }
    }
}

/// The selected button has the strongest colour; hovering and pressing a
/// button give visible feedback, as on the main menu.
fn show_button_state(
    selection: Res<SettingsSelection>,
    mut buttons: Query<(
        &SettingsAction,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
    )>,
) {
    for (action, hovered, pressed, mut colour) in &mut buttons {
        let wanted = button_colour(selection.0 == *action, hovered.get(), pressed);
        colour.set_if_neq(BackgroundColor(wanted));
    }
}

/// The vertical sync button shows the setting's value.
fn show_vsync(settings: Res<Settings>, mut labels: Query<&mut Text, With<VsyncLabel>>) {
    let wanted = vsync_label(settings.vsync);
    for mut text in &mut labels {
        if text.0 != wanted {
            text.0.clone_from(&wanted);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn on_settings_action(
    activate: On<Activate>,
    actions: Query<&SettingsAction>,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
    menu_state: Option<Res<State<MenuScreen>>>,
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    selection.0 = *action;
    match action {
        SettingsAction::Vsync => {
            settings.vsync = !settings.vsync;
            store_settings(data_folder.as_deref(), &settings);
        }
        SettingsAction::Back => {
            go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::app_state::AppState;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction, MenuSelection};
    use crate::menu::submenu::Submenu;

    /// A main menu app with the settings page opened by **Settings**, and
    /// `folder` as its data folder.
    fn app_with_the_page_open(folder: DataFolder) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .insert_resource(folder)
            .add_plugins((MainMenuPlugin, SettingsPagePlugin));
        app.update();
        activate(&mut app, MenuAction::Settings);
        app.update();
        app
    }

    fn no_folder() -> DataFolder {
        DataFolder::Unusable {
            folder: None,
            reason: "test".into(),
        }
    }

    /// Activates the first entity that has `C` and matches `wanted`, as a
    /// click does.
    fn activate<C: Component + PartialEq>(app: &mut App, wanted: C) {
        let mut buttons = app.world_mut().query::<(Entity, &C)>();
        let entity = buttons
            .iter(app.world())
            .find(|(_, c)| **c == wanted)
            .map(|(entity, _)| entity);
        assert!(entity.is_some(), "the button is shown");
        if let Some(entity) = entity {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
    }

    /// Presses a key for one update, as a player tapping it.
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

    fn screen(app: &App) -> Option<MenuScreen> {
        app.world()
            .get_resource::<State<MenuScreen>>()
            .map(|screen| *screen.get())
    }

    fn vsync(app: &App) -> bool {
        app.world().resource::<Settings>().vsync
    }

    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    fn pages(app: &mut App) -> usize {
        let mut pages = app
            .world_mut()
            .query_filtered::<(), (With<SettingsPage>, With<Submenu>)>();
        pages.iter(app.world()).count()
    }

    #[test]
    fn the_page_is_a_submenu_with_its_name_the_vsync_option_and_a_way_back() {
        let mut app = app_with_the_page_open(no_folder());
        assert_eq!(pages(&mut app), 1, "one settings page, a submenu");
        let shown = texts(&mut app);
        for wanted in [
            SETTINGS_LABEL.to_string(),
            vsync_label(Settings::default().vsync),
            BACK_LABEL.to_string(),
        ] {
            assert!(shown.contains(&wanted), "{wanted} in {shown:?}");
        }
    }

    #[test]
    fn the_vsync_button_turns_vsync_off_and_on() {
        let mut app = app_with_the_page_open(no_folder());
        let before = vsync(&app);
        activate(&mut app, SettingsAction::Vsync);
        assert_eq!(vsync(&app), !before);
        activate(&mut app, SettingsAction::Vsync);
        assert_eq!(vsync(&app), before);
    }

    #[test]
    fn the_vsync_button_shows_the_setting() {
        let mut app = app_with_the_page_open(no_folder());
        activate(&mut app, SettingsAction::Vsync);
        let now = vsync(&app);
        assert!(texts(&mut app).contains(&vsync_label(now)));
        assert!(!texts(&mut app).contains(&vsync_label(!now)));
    }

    #[test]
    fn the_on_and_off_labels_differ() {
        assert_ne!(vsync_label(true), vsync_label(false));
    }

    #[test]
    fn enter_on_the_opened_page_turns_vsync_over() {
        // The vertical sync button is selected when the page opens.
        let mut app = app_with_the_page_open(no_folder());
        let before = vsync(&app);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(vsync(&app), !before);
    }

    #[test]
    fn the_keyboard_alone_can_go_back() {
        let mut app = app_with_the_page_open(no_folder());
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
    }

    #[test]
    fn back_goes_back_to_the_main_menu_column() {
        let mut app = app_with_the_page_open(no_folder());
        activate(&mut app, SettingsAction::Back);
        app.update();
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(pages(&mut app), 0, "the page is gone");
    }

    #[test]
    fn the_back_key_goes_back_one_step_to_the_main_menu_column() {
        let mut app = app_with_the_page_open(no_folder());
        tap(&mut app, BACK_KEY);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::MainMenu
        );
    }

    #[test]
    fn going_back_returns_to_the_settings_button() {
        let mut app = app_with_the_page_open(no_folder());
        tap(&mut app, BACK_KEY);
        assert_eq!(
            app.world().resource::<MenuSelection>().action,
            MenuAction::Settings
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_change_is_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root =
            std::env::temp_dir().join(format!("wanderlands-settings-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        activate(&mut app, SettingsAction::Vsync);
        let now = vsync(&app);
        assert_eq!(load_settings(&settings_file(&root)).vsync, now);
        let _ = std::fs::remove_dir_all(root);
    }
}

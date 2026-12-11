//! The world list (`specification/MENUS.md`, The world list), a submenu of
//! the main menu that **Saved worlds** opens. So far it is only the submenu
//! itself (issue #31): its solid background, its name and the way back.
//! The saved worlds come with issue #71.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Activate};

use super::main_menu::{MenuScreen, SAVED_WORLDS_LABEL, button_colour, menu_button};
use super::submenu::{BACK_KEY, BACK_LABEL, submenu_screen};
use crate::text::font::interface_text;

/// What a button of the world list does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldListAction {
    Back,
}

pub struct WorldListPlugin;

impl Plugin for WorldListPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MenuScreen::WorldList), spawn_world_list)
            .add_systems(
                Update,
                (navigate_with_keys, show_button_state).run_if(in_state(MenuScreen::WorldList)),
            )
            .add_observer(on_world_list_action);
    }
}

fn spawn_world_list(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(MenuScreen::WorldList),
        submenu_screen(),
        children![
            (Text::new(SAVED_WORLDS_LABEL), interface_text(2.0)),
            menu_button(WorldListAction::Back, BACK_LABEL),
        ],
    ));
}

/// Goes back one step: to the main menu's column, with **Saved worlds**,
/// the button the list came from, still selected.
fn go_back(next: &mut NextState<MenuScreen>) {
    next.set(MenuScreen::Column);
}

/// The back key goes back one step; Enter and Space press the selected
/// button. So far **Back** is the only button, so it is always selected.
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(Entity, &WorldListAction)>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    if keys.just_pressed(BACK_KEY) {
        go_back(&mut next);
        return;
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
        let selected = buttons
            .iter()
            .find(|(_, action)| **action == WorldListAction::Back)
            .map(|(entity, _)| entity);
        if let Some(entity) = selected {
            commands.trigger(Activate { entity });
        }
    }
}

/// The selected button has the strongest colour; hovering and pressing a
/// button give visible feedback, as on the main menu.
fn show_button_state(
    mut buttons: Query<(
        &WorldListAction,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
    )>,
) {
    for (action, hovered, pressed, mut colour) in &mut buttons {
        let selected = *action == WorldListAction::Back;
        let wanted = button_colour(selected, hovered.get(), pressed);
        colour.set_if_neq(BackgroundColor(wanted));
    }
}

fn on_world_list_action(
    activate: On<Activate>,
    actions: Query<&WorldListAction>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match action {
        WorldListAction::Back => go_back(&mut next),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::ecs::message::Messages;
    use bevy::state::app::StatesPlugin;
    use bevy::ui_widgets::Activate;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::app_state::AppState;
    use crate::menu::main_menu::{
        MainMenuPlugin, MenuAction, MenuColumn, MenuScreen, MenuSelection, SAVED_WORLDS_LABEL,
    };
    use crate::menu::submenu::{BACK_KEY, BACK_LABEL, Submenu};

    /// How often the main menu was entered and left: the example world is
    /// made when it is entered and taken away when it is left.
    #[derive(Resource, Default)]
    struct MainMenuVisits {
        entered: u32,
        left: u32,
    }

    fn count_enter(mut visits: ResMut<MainMenuVisits>) {
        visits.entered += 1;
    }

    fn count_exit(mut visits: ResMut<MainMenuVisits>) {
        visits.left += 1;
    }

    fn menu_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<MainMenuVisits>()
            .init_state::<AppState>()
            .add_plugins((MainMenuPlugin, WorldListPlugin))
            .add_systems(OnEnter(AppState::MainMenu), count_enter)
            .add_systems(OnExit(AppState::MainMenu), count_exit);
        app.update();
        app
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

    /// The menu with the world list opened by **Saved worlds**.
    fn app_with_the_world_list_open() -> App {
        let mut app = menu_app();
        activate(&mut app, MenuAction::SavedWorlds);
        app.update();
        assert_eq!(
            screen(&app),
            Some(MenuScreen::WorldList),
            "Saved worlds opens the world list"
        );
        app
    }

    fn screen(app: &App) -> Option<MenuScreen> {
        app.world()
            .get_resource::<State<MenuScreen>>()
            .map(|screen| *screen.get())
    }

    fn submenus(app: &mut App) -> usize {
        let mut submenus = app.world_mut().query_filtered::<(), With<Submenu>>();
        submenus.iter(app.world()).count()
    }

    fn texts_in_submenus(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<(Entity, &Text)>();
        let found: Vec<(Entity, String)> = texts
            .iter(app.world())
            .map(|(entity, text)| (entity, text.0.clone()))
            .collect();
        found
            .into_iter()
            .filter(|(entity, _)| {
                let mut here = Some(*entity);
                while let Some(entity) = here {
                    if app.world().get::<Submenu>(entity).is_some() {
                        return true;
                    }
                    here = app.world().get::<ChildOf>(entity).map(ChildOf::parent);
                }
                false
            })
            .map(|(_, text)| text)
            .collect()
    }

    fn back_button(app: &mut App) -> Option<Entity> {
        let mut buttons = app.world_mut().query::<(Entity, &Text)>();
        let label = buttons
            .iter(app.world())
            .find(|(_, text)| text.0 == BACK_LABEL)
            .map(|(entity, _)| entity);
        label.and_then(|label| app.world().get::<ChildOf>(label).map(ChildOf::parent))
    }

    fn state(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    fn quits(app: &App) -> bool {
        !app.world().resource::<Messages<AppExit>>().is_empty()
    }

    #[test]
    fn saved_worlds_opens_the_world_list() {
        let mut app = app_with_the_world_list_open();
        assert_eq!(submenus(&mut app), 1, "one submenu is shown");
    }

    #[test]
    fn the_world_list_covers_the_whole_screen_with_a_solid_background() {
        // `specification/MENUS.md`, Submenus: nothing of the example world
        // shows through it.
        let mut app = app_with_the_world_list_open();
        let mut roots = app
            .world_mut()
            .query_filtered::<(&Node, &BackgroundColor, &GlobalZIndex), With<Submenu>>();
        let found: Vec<(Node, BackgroundColor, GlobalZIndex)> = roots
            .iter(app.world())
            .map(|(node, colour, z)| (node.clone(), *colour, *z))
            .collect();
        assert_eq!(found.len(), 1, "one submenu with a background");
        let (node, colour, z) = &found[0];
        assert_eq!(node.position_type, PositionType::Absolute);
        assert_eq!(
            (node.width, node.height),
            (percent(100), percent(100)),
            "it covers the whole screen"
        );
        assert_eq!(colour.0.alpha(), 1.0, "nothing shows through it");
        assert!(z.0 > 0, "it is drawn over the main menu's column");
    }

    #[test]
    fn the_world_list_shows_its_name_and_a_way_back() {
        let mut app = app_with_the_world_list_open();
        let shown = texts_in_submenus(&mut app);
        assert!(
            shown.iter().any(|text| text == SAVED_WORLDS_LABEL),
            "{shown:?}"
        );
        assert!(shown.iter().any(|text| text == BACK_LABEL), "{shown:?}");
    }

    #[test]
    fn back_goes_back_to_the_main_menu() {
        let mut app = app_with_the_world_list_open();
        let back = back_button(&mut app);
        assert!(back.is_some(), "the world list shows Back");
        if let Some(entity) = back {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
        app.update();
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(submenus(&mut app), 0, "the world list is gone");
    }

    #[test]
    fn the_back_key_goes_back_one_step_to_the_main_menu() {
        let mut app = app_with_the_world_list_open();
        tap(&mut app, BACK_KEY);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(submenus(&mut app), 0, "the world list is gone");
        assert_eq!(state(&app), AppState::MainMenu, "one step only");
        assert!(!quits(&app), "the game stays open");
    }

    #[test]
    fn enter_in_the_world_list_presses_back() {
        // So far Back is the world list's only button, so it is selected.
        let mut app = app_with_the_world_list_open();
        tap(&mut app, KeyCode::Enter);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
    }

    #[test]
    fn going_back_returns_to_the_button_the_submenu_came_from() {
        let mut app = app_with_the_world_list_open();
        tap(&mut app, BACK_KEY);
        assert_eq!(
            app.world().resource::<MenuSelection>().action,
            MenuAction::SavedWorlds
        );
    }

    #[test]
    fn the_column_waits_behind_the_world_list() {
        let mut app = app_with_the_world_list_open();
        let mut columns = app.world_mut().query_filtered::<Entity, With<MenuColumn>>();
        let before: Vec<Entity> = columns.iter(app.world()).collect();
        tap(&mut app, BACK_KEY);
        let after: Vec<Entity> = columns.iter(app.world()).collect();
        assert_eq!(before.len(), 1, "the column stays while the list is open");
        assert_eq!(before, after, "the same column, not a new one");
    }

    #[test]
    fn a_submenu_does_not_restart_the_example_world() {
        // `specification/MENUS.md`, Submenus: the example world keeps
        // running behind the menu until play starts. It is made when the
        // main menu is entered and taken away when it is left.
        let mut app = app_with_the_world_list_open();
        tap(&mut app, BACK_KEY);
        let visits = app.world().resource::<MainMenuVisits>();
        assert_eq!(
            (visits.entered, visits.left),
            (1, 0),
            "the main menu was entered once and never left"
        );
    }

    #[test]
    fn a_submenu_does_not_stop_the_example_world() {
        // The example world moves with time (`specification/MENUS.md`).
        let app = app_with_the_world_list_open();
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    }
}

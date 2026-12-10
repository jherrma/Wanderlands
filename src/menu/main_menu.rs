//! The main menu: the game's name, a **Load world** button and a **Quit** button.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, Button},
};

use crate::app_state::{AppState, WINDOW_TITLE};

use crate::text::font::interface_text;

/// The label of the button that opens the test world.
pub const LOAD_WORLD_LABEL: &str = "Load world";
/// The label of the button that closes the game.
pub const QUIT_LABEL: &str = "Quit";

const BUTTON_IDLE: Color = Color::srgb(0.18, 0.18, 0.2);
const BUTTON_HOVERED: Color = Color::srgb(0.28, 0.28, 0.32);
const BUTTON_PRESSED: Color = Color::srgb(0.3, 0.55, 0.3);

/// What a main menu button does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    LoadWorld,
    Quit,
}

pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::MainMenu), spawn_main_menu)
            .add_systems(
                Update,
                show_button_state.run_if(in_state(AppState::MainMenu)),
            )
            .add_observer(on_menu_action);
    }
}

fn spawn_main_menu(mut commands: Commands) {
    commands.spawn((Camera2d, DespawnOnExit(AppState::MainMenu)));
    commands.spawn((
        DespawnOnExit(AppState::MainMenu),
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect::left(px(64)),
            row_gap: px(16),
            ..default()
        },
        children![
            (Text::new(WINDOW_TITLE), interface_text(4.0)),
            menu_button(MenuAction::LoadWorld, LOAD_WORLD_LABEL),
            menu_button(MenuAction::Quit, QUIT_LABEL),
        ],
    ));
}

fn menu_button(action: MenuAction, label: &str) -> impl Bundle {
    (
        action,
        Button,
        Hovered::default(),
        Node {
            width: px(240),
            height: px(48),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        children![(Text::new(label), interface_text(2.0))],
    )
}

/// Hovering and pressing a button give visible feedback (`specification/MENUS.md`).
fn show_button_state(
    mut buttons: Query<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<MenuAction>>,
) {
    for (hovered, pressed, mut colour) in &mut buttons {
        colour.0 = match (pressed, hovered.get()) {
            (true, _) => BUTTON_PRESSED,
            (false, true) => BUTTON_HOVERED,
            (false, false) => BUTTON_IDLE,
        };
    }
}

fn on_menu_action(
    activate: On<Activate>,
    actions: Query<&MenuAction>,
    mut next_state: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    match action {
        MenuAction::LoadWorld => next_state.set(AppState::InGame),
        MenuAction::Quit => {
            exit.write(AppExit::Success);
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

    fn menu_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(MainMenuPlugin);
        app.update();
        app
    }

    fn button(app: &mut App, wanted: MenuAction) -> Option<Entity> {
        let mut buttons = app.world_mut().query::<(Entity, &MenuAction)>();
        buttons
            .iter(app.world())
            .find(|(_, action)| **action == wanted)
            .map(|(entity, _)| entity)
    }

    /// The font settings of every text on the main menu.
    fn menu_text_fonts(app: &mut App) -> Vec<TextFont> {
        let mut texts = app.world_mut().query_filtered::<&TextFont, With<Text>>();
        texts.iter(app.world()).cloned().collect()
    }

    #[test]
    fn every_main_menu_text_uses_the_interface_font() {
        // The interface font replaces the engine's built-in font (`fonts`),
        // so a text shows in it exactly when it names no font of its own.
        let mut app = menu_app();
        let fonts = menu_text_fonts(&mut app);
        assert!(!fonts.is_empty(), "the main menu has text");
        for font in fonts {
            assert_eq!(font.font, FontSource::default(), "{font:?}");
        }
    }

    #[test]
    fn every_main_menu_text_size_is_a_whole_multiple_of_the_pixel_grid() {
        // TOOLS.md, Fonts: the Ark Pixel Font is sharp at whole multiples of
        // its 12 pixel grid. The scale the interface is drawn at keeps those
        // sizes whole in physical pixels (`fonts`), and the pixel font is not
        // smoothed.
        let mut app = menu_app();
        let fonts = menu_text_fonts(&mut app);
        assert!(!fonts.is_empty(), "the main menu has text");
        for font in fonts {
            assert!(
                matches!(font.font_size, FontSize::Px(size) if size > 0.0 && size % 12.0 == 0.0),
                "{:?} is not a whole multiple of 12 px",
                font.font_size
            );
            assert_eq!(font.font_smoothing, FontSmoothing::None, "{font:?}");
        }
    }

    #[test]
    fn the_main_menu_offers_load_world_and_quit() {
        let mut app = menu_app();
        assert!(button(&mut app, MenuAction::LoadWorld).is_some());
        assert!(button(&mut app, MenuAction::Quit).is_some());
    }

    /// Activates the Load world button, as a click or Enter does.
    fn activate_load_world(app: &mut App) {
        let load_world = button(app, MenuAction::LoadWorld);
        assert!(
            load_world.is_some(),
            "the main menu has a Load world button"
        );
        if let Some(entity) = load_world {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
    }

    #[test]
    fn activating_load_world_opens_the_world() {
        let mut app = menu_app();
        activate_load_world(&mut app);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InGame
        );
    }

    #[test]
    fn leaving_the_main_menu_removes_its_buttons() {
        let mut app = menu_app();
        activate_load_world(&mut app);
        assert!(button(&mut app, MenuAction::LoadWorld).is_none());
    }
}

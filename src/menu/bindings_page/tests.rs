use bevy::time::TimeUpdateStrategy;

use super::*;
use crate::controls::simulated::{connect, set_key, set_mouse_button, tap as tap_button};
use crate::menu::main_menu::MenuAction;
use crate::menu::settings_page::{SettingsAction, SettingsSelection};
use crate::menu::{inside, place_of};
use crate::settings::bindings::{bindings_file, read_bindings};

/// The screen, opened from the main menu through the settings with a controller
/// connected. A frame takes a tenth of a second.
fn open_page(size: Vec2, folder: DataFolder) -> (App, Entity) {
    let mut app = crate::menu::laid_out_menu(1.0, size, folder);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    let pad = connect(&mut app);
    activate(&mut app, MenuAction::Settings);
    activate(&mut app, SettingsAction::KeysAndButtons);
    (0..3).for_each(|_| app.update());
    (app, pad)
}

fn page() -> (App, Entity) {
    let reason = "test".to_owned();
    let folder = DataFolder::Unusable {
        folder: None,
        reason,
    };
    open_page(Vec2::new(1280.0, 720.0), folder)
}

/// Presses the button that does `wanted`, as a click does.
fn activate<C: Component + PartialEq>(app: &mut App, wanted: C) {
    let mut buttons = app.world_mut().query::<(Entity, &C)>();
    let entity = (buttons.iter(app.world()))
        .find(|(_, own)| **own == wanted)
        .map(|(entity, _)| entity);
    assert!(entity.is_some(), "the button is shown");
    if let Some(entity) = entity {
        app.world_mut().trigger(Activate { entity });
    }
    (0..2).for_each(|_| app.update());
}

fn tap(app: &mut App, key: KeyCode) {
    set_key(app, key, true);
    app.update();
    set_key(app, key, false);
    app.update();
}

fn key(app: &App, action: Action) -> Option<Trigger> {
    app.world().resource::<Bindings>().trigger(action)
}

fn button(app: &App, action: Action) -> Option<GamepadButton> {
    app.world().resource::<Bindings>().button(action)
}

fn waits(app: &App) -> bool {
    app.world().resource::<Presses>().waiting.is_some()
}

fn shows(app: &mut App, wanted: &str) -> bool {
    let mut texts = app.world_mut().query::<&Text>();
    texts.iter(app.world()).any(|text| text.0 == wanted)
}

const JUMP_KEY: BindingsAction = BindingsAction::Change(Action::Jump, Device::KeyboardAndMouse);
const JUMP_BUTTON: BindingsAction = BindingsAction::Change(Action::Jump, Device::Controller);

#[test]
fn a_new_key_works_at_once_and_is_kept() {
    let root = std::env::temp_dir().join(format!("wanderlands-keys-page-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = DataFolder::open_folder(root.clone());
    let (mut app, _) = open_page(Vec2::new(1280.0, 720.0), folder);
    activate(&mut app, JUMP_KEY);
    assert!(shows(&mut app, PRESS_KEY));
    // Enter, which presses buttons in menus, only becomes the key here.
    tap(&mut app, KeyCode::Enter);
    assert!(!waits(&app) && !shows(&mut app, PRESS_KEY));
    let enter = Some(Trigger::Key(KeyCode::Enter));
    assert_eq!(key(&app, Action::Jump), enter);
    // Opening the message area had it.
    let space = Some(Trigger::Key(KeyCode::Space));
    assert_eq!(key(&app, Action::OpenMessages), space);
    // Flying follows jumping.
    assert!(shows(&mut app, "Enter twice") && !shows(&mut app, "Space twice"));
    let kept = read_bindings(&bindings_file(&root));
    assert_eq!(kept.ok().as_ref(), app.world().get_resource::<Bindings>());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_controller_alone_changes_its_buttons() {
    let (mut app, pad) = page();
    let selected = |app: &App| app.world().resource::<BindingsSelection>().selected;
    for _ in 0..40 {
        if selected(&app) == JUMP_KEY {
            break;
        }
        tap_button(&mut app, pad, GamepadButton::DPadDown);
    }
    tap_button(&mut app, pad, GamepadButton::DPadRight);
    assert_eq!(selected(&app), JUMP_BUTTON);
    tap_button(&mut app, pad, GamepadButton::South);
    assert!(shows(&mut app, PRESS_BUTTON));
    // The button that goes back in menus is only chosen here.
    tap_button(&mut app, pad, GamepadButton::East);
    assert_eq!(button(&app, Action::Jump), Some(GamepadButton::East));
    assert_eq!(button(&app, Action::Duck), Some(GamepadButton::South));
    assert!(page_is_open(&app));
    // A changed button of the menus works in this menu at once.
    activate(
        &mut app,
        BindingsAction::Change(Action::Cancel, Device::Controller),
    );
    tap_button(&mut app, pad, GamepadButton::RightThumb);
    tap_button(&mut app, pad, GamepadButton::East);
    assert!(page_is_open(&app), "the old button no longer goes back");
    tap_button(&mut app, pad, GamepadButton::RightThumb);
    assert!(!page_is_open(&app));
}

fn page_is_open(app: &App) -> bool {
    *app.world().resource::<State<MenuScreen>>().get() == MenuScreen::KeysAndButtons
}

#[test]
fn escape_five_seconds_and_the_other_device_leave_the_old_one() {
    let (mut app, pad) = page();
    let before = app.world().resource::<Bindings>().clone();
    activate(&mut app, JUMP_KEY);
    tap(&mut app, KeyCode::Escape);
    assert!(!waits(&app) && page_is_open(&app), "Escape only cancels");
    activate(&mut app, JUMP_KEY);
    tap_button(&mut app, pad, GamepadButton::North);
    assert!(!waits(&app), "a button while a key is waited for");
    activate(&mut app, JUMP_BUTTON);
    tap(&mut app, KeyCode::KeyJ);
    assert!(!waits(&app), "a key while a button is waited for");
    activate(&mut app, JUMP_BUTTON);
    (0..45).for_each(|_| app.update());
    assert!(waits(&app), "before the five seconds are over");
    (0..10).for_each(|_| app.update());
    assert!(!waits(&app), "after five seconds");
    assert_eq!(*app.world().resource::<Bindings>(), before);
}

#[test]
fn a_chosen_mouse_button_does_not_click_what_it_is_over() {
    let (mut app, _) = page();
    activate(&mut app, JUMP_KEY);
    set_mouse_button(&mut app, MouseButton::Left, true);
    app.update();
    let left = Some(Trigger::Mouse(MouseButton::Left));
    assert_eq!(key(&app, Action::Jump), left);
    // The pointer is over Back: letting go clicks it, before the button is seen
    // to be up.
    activate(&mut app, BindingsAction::Back);
    assert!(page_is_open(&app));
    set_mouse_button(&mut app, MouseButton::Left, false);
    app.update();
    activate(&mut app, BindingsAction::Back);
    assert!(!page_is_open(&app), "the next click counts");
}

#[test]
fn everything_goes_back_to_the_defaults_only_after_confirming() {
    let (mut app, _) = page();
    activate(&mut app, JUMP_KEY);
    tap(&mut app, KeyCode::KeyJ);
    let changed = app.world().resource::<Bindings>().clone();
    assert_ne!(changed, Bindings::default());
    activate(&mut app, BindingsAction::Reset);
    assert!(shows(&mut app, RESET_QUESTION));
    // Keep mine is selected at first.
    tap(&mut app, KeyCode::Enter);
    assert!(!shows(&mut app, RESET_QUESTION));
    assert_eq!(*app.world().resource::<Bindings>(), changed);
    activate(&mut app, BindingsAction::Reset);
    tap(&mut app, KeyCode::ArrowRight);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(*app.world().resource::<Bindings>(), Bindings::default());
}

#[test]
fn back_leads_to_the_input_section_with_change_selected() {
    let (mut app, _) = page();
    tap(&mut app, KeyCode::Escape);
    let screen = *app.world().resource::<State<MenuScreen>>().get();
    assert_eq!(screen, MenuScreen::Settings);
    let selected = app.world().resource::<SettingsSelection>().0;
    assert_eq!(selected, SettingsAction::KeysAndButtons);
    // Opened anew, the settings start at their top.
    tap(&mut app, KeyCode::Escape);
    activate(&mut app, MenuAction::Settings);
    let selected = app.world().resource::<SettingsSelection>().0;
    assert_eq!(selected, SettingsSelection::default().0);
}

#[test]
fn every_binding_that_can_be_changed_is_reached_with_the_keys_and_scrolled_to() {
    // specification/MENUS.md, Settings: also in the smallest window.
    let reason = "test".to_owned();
    let folder = DataFolder::Unusable {
        folder: None,
        reason,
    };
    let (mut app, _) = open_page(crate::app::SMALLEST_WINDOW, folder);
    let mut left: Vec<BindingsAction> = lines().into_iter().flatten().flatten().collect();
    for _ in 0..2 * left.len() {
        tap(&mut app, KeyCode::Tab);
        app.update();
        let selected = app.world().resource::<BindingsSelection>().selected;
        if matches!(selected, BindingsAction::Change(..)) {
            let area = place_of::<ListArea>(&mut app, |_| true);
            let row = place_of::<BindingsAction>(&mut app, |own| *own == selected);
            assert!(
                area.zip(row)
                    .is_some_and(|((area, _), (row, _))| inside(row, area)),
                "{selected:?} is in view"
            );
        }
        left.retain(|action| *action != selected);
    }
    assert_eq!(left, [], "never selected");
}

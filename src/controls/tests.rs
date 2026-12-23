//! What the player may change and how it is kept (`specification/CONTROLS.md`,
//! Changing the keys).

use super::bindings::*;
use super::*;

/// Up, down, left and right.
const D_PAD: [GamepadButton; 4] = [
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
    GamepadButton::DPadLeft,
    GamepadButton::DPadRight,
];

/// The actions that share a key or a button although both can happen at one of
/// the moments the test knows to be the same: all of play, and all with a slot
/// selected.
fn clashes(bindings: &Bindings) -> Vec<(Action, Action)> {
    use Action::*;
    let play: Vec<Action> = [
        Forward,
        Back,
        Left,
        Right,
        Jump,
        Duck,
        KeepFooting,
        Run,
        Break,
        Use,
        Inventory,
        Drop,
        PreviousSlot,
        NextSlot,
        PauseMenu,
        OpenMessages,
        DebugOverlay,
        FullScreen,
    ]
    .into_iter()
    .chain((0..9).map(Slot))
    .collect();
    let steps = [MenuUp, MenuDown, MenuLeft, MenuRight, Cancel];
    let menu = [&steps[..], &[Confirm, ToggleKeyboard]].concat();
    let slots = [
        &steps[..],
        &[TakeStack, TakeHalf, MoveStack, TakeMost, DropTaken],
    ]
    .concat();
    let mut found = Vec::new();
    for group in [play, menu, slots] {
        for (place, one) in group.iter().enumerate() {
            for other in group.iter().skip(place + 1) {
                let keys = bindings.trigger(*one);
                let button = bindings.button(*one);
                if keys.is_some() && keys == bindings.trigger(*other)
                    || button.is_some() && button == bindings.button(*other)
                {
                    found.push((*one, *other));
                }
            }
        }
    }
    found
}

#[test]
fn a_key_or_a_button_in_use_swaps_with_the_action_that_has_it() {
    let mut bindings = Bindings::default();
    bindings.give_trigger(Action::Drop, Trigger::Key(KeyCode::KeyE), None);
    let (q, e) = (Trigger::Key(KeyCode::KeyQ), Trigger::Key(KeyCode::KeyE));
    assert_eq!(bindings.trigger(Action::Drop), Some(e));
    assert_eq!(bindings.trigger(Action::Inventory), Some(q));
    // Jumping and confirming in a menu never happen at the same moment.
    bindings.give_button(Action::Jump, GamepadButton::LeftTrigger);
    let button = |action| bindings.button(action);
    assert_eq!(button(Action::PreviousSlot), Some(GamepadButton::South));
    assert_eq!(button(Action::Confirm), Some(GamepadButton::South));
    assert_eq!(button(Action::TakeStack), Some(GamepadButton::South));
}

#[test]
fn whatever_the_player_chooses_no_two_that_meet_share_one_and_menus_keep_the_d_pad() {
    use Action::{MenuDown, MenuLeft, MenuRight, MenuUp};
    let mut bindings = Bindings::default();
    assert_eq!(clashes(&bindings), [], "the defaults");
    let buttons = names::BUTTONS;
    let with_button = [
        Action::Jump,
        Action::Cancel,
        Action::Confirm,
        Action::ToggleKeyboard,
        Action::TakeStack,
        Action::TakeHalf,
        Action::DropTaken,
        Action::MoveStack,
        Action::PauseMenu,
        Action::OpenMessages,
        Action::MenuDown,
    ];
    // A fixed walk through many choices: each builds on the ones before it.
    let mut at = 1_usize;
    for _ in 0..2000 {
        at = (at * 1103 + 12347) % 65537;
        let action = with_button[at % with_button.len()];
        let (button, ..) = buttons[at / 7 % buttons.len()];
        // The d-pad stays with the selection of menus and screens with slots.
        let play = [Action::Jump, Action::PauseMenu, Action::OpenMessages].contains(&action);
        let gets = if action == MenuDown {
            button == GamepadButton::DPadDown
        } else {
            play || !D_PAD.contains(&button)
        };
        let before = bindings.clone();
        assert_eq!(bindings.give_button(action, button), gets);
        if gets {
            assert_eq!(bindings.button(action), Some(button));
        } else {
            assert_eq!(bindings, before, "{action:?} was given {button:?}");
        }
        let steps = [MenuUp, MenuDown, MenuLeft, MenuRight].map(|step| bindings.button(step));
        assert_eq!(steps, D_PAD.map(Some), "after {action:?} got {button:?}");
        assert_eq!(clashes(&bindings), [], "after {action:?} got {button:?}");
    }
}

#[test]
fn escape_and_what_is_fixed_stay_as_they_are() {
    let mut bindings = Bindings::default();
    let escape = Trigger::Key(KeyCode::Escape);
    bindings.give_trigger(Action::Jump, escape, None);
    bindings.give_trigger(Action::PauseMenu, Trigger::Key(KeyCode::KeyP), None);
    bindings.give_trigger(Action::Confirm, Trigger::Key(KeyCode::KeyP), None);
    bindings.give_button(Action::Forward, GamepadButton::DPadUp);
    assert_eq!(bindings, Bindings::default());
    let pause: Vec<KeyCode> = bindings.keys(Action::PauseMenu).collect();
    assert_eq!(pause, [KeyCode::Escape]);
}

/// A fresh, empty folder for one test.
fn scratch(name: &str) -> std::path::PathBuf {
    let name = format!("wanderlands-bindings-{}-{name}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    assert!(std::fs::create_dir_all(&folder).is_ok());
    folder
}

#[test]
fn changed_bindings_are_there_after_a_restart() {
    let root = scratch("restart");
    let folder = DataFolder::Ready(root.clone());
    let mut changed = Bindings::default();
    changed.give_trigger(Action::Jump, Trigger::Mouse(MouseButton::Middle), None);
    changed.give_trigger(Action::Slot(4), Trigger::WheelUp, None);
    // The key right of T on a German keyboard.
    changed.give_trigger(Action::Drop, Trigger::Key(KeyCode::KeyY), Some('z'));
    changed.give_button(Action::Cancel, GamepadButton::Start);
    store_bindings(Some(&folder), &changed);
    let mut app = App::new();
    app.insert_resource(folder).add_plugins(ControllerPlugin);
    let read = app.world().resource::<Bindings>();
    assert_eq!(*read, changed);
    let key = Trigger::Key(KeyCode::KeyY);
    assert_eq!(
        names::trigger_name(key, read).0,
        "Z",
        "as the keyboard prints"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn damaged_bindings_are_reported_and_give_the_defaults() {
    let root = scratch("damaged");
    let file = bindings_file(&root);
    let with = |keys: &str, buttons: &str| {
        format!(r#"{{"version":1,"keys":{{{keys}}},"buttons":{{{buttons}}}}}"#)
    };
    assert!(std::fs::write(&file, with("", "")).is_ok());
    assert!(read_bindings(&file).is_ok(), "the layout itself is right");
    for damaged in [
        String::new(),
        "{".to_owned(),
        "[1, 2]".to_owned(),
        "\u{0}\u{1}".to_owned(),
        with(r#""jump":"NoSuchKey""#, ""),
        with(r#""jump":7"#, ""),
        with(r#""no_such_action":"KeyJ""#, ""),
        with(r#""jump":"Escape""#, ""),
        with(r#""pause_menu":"KeyP""#, ""),
        with(r#""jump":"KeyW""#, ""),
        with("", r#""forward":"South""#),
        with("", r#""jump":"Other(4294967295)""#),
        with("", r#""confirm":"East""#),
        // The two swapped, as a file from before the d-pad was fixed may hold.
        with("", r#""cancel":"DPadUp","menu_up":"East""#),
    ] {
        assert!(std::fs::write(&file, &damaged).is_ok());
        assert!(read_bindings(&file).is_err(), "{damaged:?} is reported");
        let read = load_bindings(Some(&DataFolder::Ready(root.clone())));
        assert_eq!(read, Bindings::default(), "{damaged:?}");
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn bindings_from_before_the_full_screen_key_are_kept_even_with_its_key_in_use() {
    // specification/CONTROLS.md, Changing the keys: the changes are kept, and
    // no two actions of play share a key.
    let root = scratch("full-screen");
    let file = bindings_file(&root);
    let old = r#"{"version":1,"keys":{"jump":"F11"},"buttons":{}}"#;
    assert!(std::fs::write(&file, old).is_ok());
    let read = load_bindings(Some(&DataFolder::Ready(root.clone())));
    let f11 = Some(Trigger::Key(KeyCode::F11));
    assert_eq!(read.trigger(Action::Jump), f11, "the player's choice");
    let full_screen = read.trigger(Action::FullScreen);
    assert!(full_screen.is_some() && full_screen != f11);
    assert_eq!(clashes(&read), []);
    let _ = std::fs::remove_dir_all(root);
}

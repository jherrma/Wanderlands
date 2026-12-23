//! What triggers each action, and how the player changes it
//! (`specification/CONTROLS.md`, Changing the keys).
//!
//! An action has at most one key, mouse button or turn of the wheel and one
//! controller button that the player can change. No two actions that can happen
//! at the same moment share one: giving an action what another one has swaps
//! the two. The bindings are kept in a file of their own at the top level of
//! the data folder (`game-mechanics/SAVING.md`, Save locations). A damaged file
//! is reported in the log and gives the defaults, never a crash.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::names::{BUTTONS, KEYS};
use super::{Action, DIRECTIONS};
use crate::inventory::HOTBAR_KEYS;
use crate::storage::{DataFolder, write_replacing};

/// The name of the bindings file at the top level of the data folder.
pub const BINDINGS_FILE: &str = "key_bindings.json";

/// The version of the file's layout.
const BINDINGS_VERSION: u32 = 1;

/// Something of the keyboard or the mouse that triggers an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trigger {
    /// A key; one that the keyboard has twice stands for both ([`Trigger::key`]).
    Key(KeyCode),
    Mouse(MouseButton),
    WheelUp,
    WheelDown,
}

/// The keys a keyboard has twice, such as the left and the right Shift, which
/// do the same thing.
const TWINS: [(KeyCode, KeyCode); 5] = [
    (KeyCode::ShiftLeft, KeyCode::ShiftRight),
    (KeyCode::ControlLeft, KeyCode::ControlRight),
    (KeyCode::AltLeft, KeyCode::AltRight),
    (KeyCode::SuperLeft, KeyCode::SuperRight),
    (KeyCode::Enter, KeyCode::NumpadEnter),
];

impl Trigger {
    /// The trigger of `key`, the same for either of two twin keys.
    pub fn key(key: KeyCode) -> Self {
        let twin = TWINS.iter().find(|(_, other)| *other == key);
        Self::Key(twin.map_or(key, |(first, _)| *first))
    }

    /// The keys it stands for.
    pub fn keys(self) -> impl Iterator<Item = KeyCode> {
        let key = match self {
            Self::Key(key) => Some(key),
            _ => None,
        };
        let twin = TWINS.iter().find(|(first, _)| Some(*first) == key);
        key.into_iter().chain(twin.map(|(_, other)| *other))
    }

    /// Whether the player can give it to an action: it has a name to show, which
    /// Escape, which always cancels, has not.
    pub fn can_be_chosen(self) -> bool {
        match self {
            Self::Key(key) => KEYS.iter().any(|(named, _)| *named == key),
            Self::Mouse(button) => !matches!(button, MouseButton::Other(_)),
            Self::WheelUp | Self::WheelDown => true,
        }
    }

    /// How the file writes it.
    fn written(self) -> String {
        match self {
            Self::Key(key) => format!("{key:?}"),
            Self::Mouse(button) => format!("Mouse{button:?}"),
            Self::WheelUp => "WheelUp".to_owned(),
            Self::WheelDown => "WheelDown".to_owned(),
        }
    }

    /// The trigger the file writes as `text`, if the player could have chosen
    /// it.
    fn read(text: &str) -> Option<Self> {
        let mouse = [
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::Back,
            MouseButton::Forward,
        ];
        (KEYS.iter().map(|(key, _)| Self::key(*key)))
            .chain(mouse.map(Self::Mouse))
            .chain([Self::WheelUp, Self::WheelDown])
            .find(|trigger| trigger.can_be_chosen() && trigger.written() == text)
    }
}

/// The moments in which actions can happen, one bit each. Two actions with a
/// moment in common cannot share a key or a button.
pub type Moments = u8;
/// During play, with no screen open.
pub const PLAY: Moments = 1;
/// In a menu, a dialog or the on-screen keyboard.
pub const MENU: Moments = 1 << 1;
/// With a slot selected on a screen with slots.
pub const SLOTS: Moments = 1 << 2;
/// With a text field selected on a screen with slots.
pub const FIELD: Moments = 1 << 3;
/// While the message area is open.
pub const MESSAGES: Moments = 1 << 4;

/// The name of [`Action::FullScreen`] in the bindings file.
const FULL_SCREEN: &str = "full_screen";

/// The actions whose key or button the player can change, with their names in
/// the bindings file. The steps of the selection are in the file too, though
/// they stay on the d-pad ([`Action::can_have`]).
const CHANGEABLE: &[(Action, &str)] = &[
    (Action::Forward, "forward"),
    (Action::Back, "back"),
    (Action::Left, "left"),
    (Action::Right, "right"),
    (Action::Jump, "jump"),
    (Action::Duck, "duck"),
    (Action::KeepFooting, "keep_footing"),
    (Action::Run, "run"),
    (Action::Break, "break"),
    (Action::Use, "use"),
    (Action::Inventory, "inventory"),
    (Action::Drop, "drop"),
    (Action::PreviousSlot, "previous_slot"),
    (Action::NextSlot, "next_slot"),
    (Action::PauseMenu, "pause_menu"),
    (Action::OpenMessages, "open_messages"),
    (Action::DebugOverlay, "debug_overlay"),
    (Action::FullScreen, FULL_SCREEN),
    (Action::MenuUp, "menu_up"),
    (Action::MenuDown, "menu_down"),
    (Action::MenuLeft, "menu_left"),
    (Action::MenuRight, "menu_right"),
    (Action::Confirm, "confirm"),
    (Action::Cancel, "cancel"),
    (Action::ToggleKeyboard, "toggle_keyboard"),
    (Action::TakeStack, "take_stack"),
    (Action::TakeHalf, "take_half"),
    (Action::MoveStack, "move_stack"),
    (Action::TakeMost, "take_most"),
    (Action::DropTaken, "drop_taken"),
    (Action::Slot(0), "slot_1"),
    (Action::Slot(1), "slot_2"),
    (Action::Slot(2), "slot_3"),
    (Action::Slot(3), "slot_4"),
    (Action::Slot(4), "slot_5"),
    (Action::Slot(5), "slot_6"),
    (Action::Slot(6), "slot_7"),
    (Action::Slot(7), "slot_8"),
    (Action::Slot(8), "slot_9"),
];

impl Action {
    /// The key, mouse button or turn of the wheel a new player starts with
    /// (`specification/CONTROLS.md`, Default layout), if the player can change
    /// it.
    fn first_trigger(self) -> Option<Trigger> {
        Some(match self {
            Self::Forward => Trigger::Key(KeyCode::KeyW),
            Self::Back => Trigger::Key(KeyCode::KeyS),
            Self::Left => Trigger::Key(KeyCode::KeyA),
            Self::Right => Trigger::Key(KeyCode::KeyD),
            Self::Jump => Trigger::Key(KeyCode::Space),
            Self::Duck => Trigger::Key(KeyCode::ControlLeft),
            Self::KeepFooting => Trigger::Key(KeyCode::ShiftLeft),
            Self::Break => Trigger::Mouse(MouseButton::Left),
            Self::Use => Trigger::Mouse(MouseButton::Right),
            Self::Inventory => Trigger::Key(crate::inventory::INVENTORY_KEY),
            Self::Drop => Trigger::Key(crate::inventory::drops::DROP_KEY),
            Self::PreviousSlot => Trigger::WheelUp,
            Self::NextSlot => Trigger::WheelDown,
            Self::Slot(slot) => Trigger::Key(*HOTBAR_KEYS.get(usize::from(slot))?),
            Self::OpenMessages => Trigger::Key(crate::messages::MESSAGES_KEY),
            Self::DebugOverlay => Trigger::Key(crate::hud::debug_overlay::TOGGLE_KEY),
            Self::FullScreen => Trigger::Key(crate::settings::display::FULL_SCREEN_KEY),
            _ => return None,
        })
    }

    /// The controller button a new player starts with, if there is one. Moving
    /// and looking have none: they are on the two sticks.
    fn first_button(self) -> Option<GamepadButton> {
        use GamepadButton as Pad;
        Some(match self {
            Self::Jump | Self::Confirm | Self::TakeStack => Pad::South,
            Self::Duck | Self::Cancel => Pad::East,
            Self::KeepFooting | Self::MenuLeft => Pad::DPadLeft,
            Self::Run => Pad::LeftThumb,
            Self::Break => Pad::RightTrigger2,
            Self::Use => Pad::LeftTrigger2,
            Self::Inventory | Self::MoveStack => Pad::North,
            Self::Drop | Self::MenuDown => Pad::DPadDown,
            Self::PreviousSlot => Pad::LeftTrigger,
            Self::NextSlot => Pad::RightTrigger,
            Self::PauseMenu => Pad::Start,
            Self::OpenMessages | Self::DropTaken => Pad::Select,
            Self::MenuUp => Pad::DPadUp,
            Self::MenuRight => Pad::DPadRight,
            Self::ToggleKeyboard | Self::TakeHalf => Pad::West,
            Self::TakeMost => Pad::RightThumb,
            _ => return None,
        })
    }

    /// Whether the action may have `button`: the d-pad always moves the selection
    /// on a screen, so there no other action gets a direction of it, and the
    /// steps of the selection get nothing else.
    fn can_have(self, button: GamepadButton) -> bool {
        if self.moments() == PLAY {
            return true;
        }
        match (DIRECTIONS.iter()).find(|step| step.first_button() == Some(button)) {
            Some(step) => *step == self,
            None => !DIRECTIONS.contains(&self),
        }
    }

    /// The keys the player cannot change.
    fn fixed_keys(self) -> &'static [KeyCode] {
        use KeyCode as Key;
        match self {
            Self::WholeStack => &[Key::ControlLeft, Key::ControlRight],
            Self::PauseMenu => &[Key::Escape],
            Self::MenuUp => &[Key::ArrowUp],
            Self::MenuDown => &[Key::ArrowDown],
            Self::MenuLeft => &[Key::ArrowLeft],
            Self::MenuRight => &[Key::ArrowRight],
            Self::Confirm => &crate::menu::navigation::CONFIRM_KEYS,
            Self::ConfirmWithoutSpace => &[Key::Enter, Key::NumpadEnter],
            Self::Cancel => &[crate::menu::submenu::BACK_KEY],
            _ => &[],
        }
    }

    /// When the action can happen. The pause menu and the message area can be
    /// closed with the button that opens them too, but there the buttons of the
    /// open screen come first ([`Bindings::has_button`]), so those two are
    /// actions of play alone.
    fn moments(self) -> Moments {
        match self {
            Self::MenuUp | Self::MenuDown | Self::MenuLeft | Self::MenuRight | Self::Cancel => {
                MENU | SLOTS | FIELD | MESSAGES
            }
            Self::Confirm | Self::ConfirmWithoutSpace => MENU,
            Self::ToggleKeyboard => MENU | FIELD,
            // The first enters a text field; the other needs no slot.
            Self::TakeStack | Self::DropTaken => SLOTS | FIELD,
            Self::TakeHalf | Self::MoveStack | Self::TakeMost => SLOTS,
            _ => PLAY,
        }
    }

    /// Whether the two can happen at the same moment.
    fn meets(self, other: Self) -> bool {
        self.moments() & other.moments() != 0
    }
}

/// What triggers each action now.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Bindings {
    triggers: HashMap<Action, Trigger>,
    buttons: HashMap<Action, GamepadButton>,
    /// What the player's keyboard prints on the keys chosen, which can be other
    /// than their places tell: the key right of T is Y on one and Z on another.
    printed: BTreeMap<String, char>,
}

impl Default for Bindings {
    fn default() -> Self {
        let actions = || CHANGEABLE.iter().map(|(action, _)| *action);
        Self {
            triggers: actions()
                .filter_map(|action| Some((action, action.first_trigger()?)))
                .collect(),
            buttons: actions()
                .filter_map(|action| Some((action, action.first_button()?)))
                .collect(),
            printed: BTreeMap::new(),
        }
    }
}

/// The bindings of a new player, for an app without the resource.
pub(super) static DEFAULTS: LazyLock<Bindings> = LazyLock::new(Bindings::default);

impl Bindings {
    /// The key, mouse button or turn of the wheel of `action`, if the player
    /// can change it.
    pub fn trigger(&self, action: Action) -> Option<Trigger> {
        self.triggers.get(&action).copied()
    }

    /// The controller button of `action`.
    pub fn button(&self, action: Action) -> Option<GamepadButton> {
        let action = match action {
            Action::ConfirmWithoutSpace => Action::Confirm,
            action => action,
        };
        self.buttons.get(&action).copied()
    }

    /// The keys of `action`, fixed or chosen.
    pub fn keys(&self, action: Action) -> impl Iterator<Item = KeyCode> {
        let mut fixed = action.fixed_keys();
        // With Control itself the key that drops, every press would drop the
        // whole stack.
        if action == Action::WholeStack
            && self.trigger(Action::Drop) == Some(Trigger::key(KeyCode::ControlLeft))
        {
            fixed = &[];
        }
        let chosen = self.trigger(action).into_iter().flat_map(Trigger::keys);
        fixed.iter().copied().chain(chosen)
    }

    /// Whether an action of one of `moments` has `button`.
    pub fn has_button(&self, button: GamepadButton, moments: Moments) -> bool {
        self.buttons
            .iter()
            .any(|(action, held)| *held == button && action.moments() & moments != 0)
    }

    /// What the player's keyboard prints on `key`, if that is known.
    pub fn printed(&self, key: KeyCode) -> Option<char> {
        self.printed.get(&Trigger::Key(key).written()).copied()
    }

    /// Gives `action` the trigger `new`; `printed` is what the keyboard prints
    /// on it. An action that had it gets the old one. Does nothing for an action
    /// or a trigger that cannot be changed.
    pub fn give_trigger(&mut self, action: Action, new: Trigger, printed: Option<char>) {
        if !new.can_be_chosen() || !self.triggers.contains_key(&action) {
            return;
        }
        if let Some(printed) = printed {
            self.printed.insert(new.written(), printed);
        }
        swap(&mut self.triggers, action, new);
    }

    /// Gives `action` the controller button `new`, as
    /// [`Bindings::give_trigger`]. Returns whether it is a button that can be
    /// chosen for the action.
    pub fn give_button(&mut self, action: Action, new: GamepadButton) -> bool {
        let fits = BUTTONS.iter().any(|(button, ..)| *button == new) && action.can_have(new);
        if fits {
            swap(&mut self.buttons, action, new);
        }
        fits
    }

    /// Moves [`Action::FullScreen`] to another function key if its default is
    /// taken, as it may be in a file from before the action existed.
    fn free_full_screen(&mut self) {
        let taken = |key: &Trigger| {
            (self.triggers.iter())
                .any(|(action, held)| *action != Action::FullScreen && held == key)
        };
        let keys = [Action::FullScreen.first_trigger()].into_iter().flatten();
        // The function keys are last in the list.
        let others = KEYS.iter().rev().map(|(key, _)| Trigger::Key(*key));
        let free = keys.chain(others).find(|key| !taken(key));
        if let Some(free) = free {
            self.triggers.insert(Action::FullScreen, free);
        }
    }

    /// Whether no two actions that can happen at the same moment share a key or
    /// a button.
    fn is_clear(&self) -> bool {
        fn clear<T: Eq>(held: &HashMap<Action, T>) -> bool {
            held.iter().all(|(one, its)| {
                held.iter()
                    .all(|(other, others)| one == other || its != others || !one.meets(*other))
            })
        }
        clear(&self.triggers) && clear(&self.buttons)
    }
}

/// Gives `action` what it is to have, `new`, and what it had to those that had
/// `new` and can happen at the same moment. One of those may meet a third
/// action that had the same as `action` all along, as a button of a menu and of
/// play may; that one then changes too, and so on, so that no two that meet
/// ever share one.
fn swap<T: Copy + Eq + Hash>(held: &mut HashMap<Action, T>, action: Action, new: T) {
    let Some(&old) = held.get(&action) else {
        return;
    };
    if old == new {
        return;
    }
    let other = |of: T| if of == old { new } else { old };
    let mut changed = vec![(action, new)];
    let mut next = 0;
    while let Some(&(one, gets)) = changed.get(next) {
        next += 1;
        for (&meets, &has) in held.iter() {
            if has == gets && one.meets(meets) && !changed.iter().any(|(it, _)| *it == meets) {
                changed.push((meets, other(has)));
            }
        }
    }
    held.extend(changed);
}

/// The bindings as the file holds them: the names of actions, and those of what
/// triggers them.
#[derive(Serialize, Deserialize)]
struct Written {
    version: u32,
    keys: BTreeMap<String, String>,
    buttons: BTreeMap<String, String>,
    /// What the keyboard prints on keys.
    #[serde(default)]
    printed: BTreeMap<String, char>,
}

/// Why the bindings file could not be used.
#[derive(Debug)]
pub enum BindingsError {
    /// The file exists but cannot be read.
    Read(io::Error),
    /// The file is not laid out as a bindings file.
    Format(serde_json::Error),
    /// It holds something no player could have chosen.
    Damaged(String),
}

impl std::fmt::Display for BindingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(f, "the key bindings cannot be read: {error}"),
            Self::Format(error) => write!(f, "the key bindings are damaged: {error}"),
            Self::Damaged(what) => write!(f, "the key bindings are damaged: {what}"),
        }
    }
}

impl std::error::Error for BindingsError {}

impl Written {
    fn of(bindings: &Bindings) -> Self {
        let named = |action: &Action| {
            let (_, name) = CHANGEABLE.iter().find(|(own, _)| own == action)?;
            Some((*name).to_owned())
        };
        Self {
            version: BINDINGS_VERSION,
            keys: (bindings.triggers.iter())
                .filter_map(|(action, trigger)| Some((named(action)?, trigger.written())))
                .collect(),
            buttons: (bindings.buttons.iter())
                .filter_map(|(action, button)| Some((named(action)?, format!("{button:?}"))))
                .collect(),
            printed: bindings.printed.clone(),
        }
    }

    /// The bindings written. An action the file does not name has its default.
    fn bindings(self) -> Result<Bindings, BindingsError> {
        let mut bindings = Bindings::default();
        let button = |text: &str| {
            let all = BUTTONS.iter().map(|(button, ..)| *button);
            all.into_iter().find(|button| format!("{button:?}") == text)
        };
        take(&mut bindings.triggers, &self.keys, Trigger::read)?;
        take(&mut bindings.buttons, &self.buttons, button)?;
        if !self.keys.contains_key(FULL_SCREEN) {
            bindings.free_full_screen();
        }
        if let Some((action, button)) =
            (bindings.buttons.iter()).find(|(action, button)| !action.can_have(**button))
        {
            let what = format!("{action:?} cannot have {button:?}");
            return Err(BindingsError::Damaged(what));
        }
        let shown = |(key, letter): &(String, char)| {
            Trigger::read(key).is_some() && !letter.is_control() && !letter.is_whitespace()
        };
        bindings.printed = self.printed.into_iter().filter(shown).collect();
        if bindings.is_clear() {
            Ok(bindings)
        } else {
            let what = "two actions share a key or a button";
            Err(BindingsError::Damaged(what.to_owned()))
        }
    }
}

/// Puts what `written` gives each action into `held`, read with `read`.
fn take<T>(
    held: &mut HashMap<Action, T>,
    written: &BTreeMap<String, String>,
    read: impl Fn(&str) -> Option<T>,
) -> Result<(), BindingsError> {
    for (name, text) in written {
        let place = (CHANGEABLE.iter().find(|(_, own)| own == name))
            .and_then(|(action, _)| held.get_mut(action));
        let (Some(place), Some(value)) = (place, read(text)) else {
            return Err(BindingsError::Damaged(format!("{name:?} is {text:?}")));
        };
        *place = value;
    }
    Ok(())
}

/// The bindings file in the data folder `folder`.
pub fn bindings_file(folder: &Path) -> PathBuf {
    folder.join(BINDINGS_FILE)
}

/// Reads the bindings from `file`. A file that does not exist is a new player.
pub fn read_bindings(file: &Path) -> Result<Bindings, BindingsError> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Bindings::default()),
        Err(error) => return Err(BindingsError::Read(error)),
    };
    serde_json::from_slice::<Written>(&bytes)
        .map_err(BindingsError::Format)?
        .bindings()
}

/// The bindings in the data folder, or the defaults when there are none or they
/// cannot be used, which is reported in the log.
pub(super) fn load_bindings(folder: Option<&DataFolder>) -> Bindings {
    let Some(folder) = folder.and_then(DataFolder::folder) else {
        return Bindings::default();
    };
    read_bindings(&bindings_file(folder)).unwrap_or_else(|error| {
        warn!("{error}; every key and button starts at its default");
        Bindings::default()
    })
}

/// Writes `bindings` to the data folder, if there is one that can be written. A
/// failure is reported in the log; the bindings still apply for this run.
pub fn store_bindings(folder: Option<&DataFolder>, bindings: &Bindings) {
    let Some(folder) = folder.and_then(DataFolder::folder) else {
        return;
    };
    let file = bindings_file(folder);
    let stored = serde_json::to_vec_pretty(&Written::of(bindings))
        .map_err(io::Error::other)
        .and_then(|bytes| write_replacing(&file, |out| out.write_all(&bytes)));
    if let Err(error) = stored {
        warn!(
            "the key bindings are not saved to {}: {error}",
            file.display()
        );
    }
}

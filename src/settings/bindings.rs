//! The file of the key bindings, at the top level of the data folder
//! (`game-mechanics/SAVING.md`, Save locations). A damaged file is reported in
//! the log and gives the defaults, never a crash.

use std::io;
use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::controls::bindings::{Bindings, BindingsError};
use crate::storage::{DataFolder, write_replacing};

/// The name of the bindings file at the top level of the data folder.
pub const BINDINGS_FILE: &str = "key_bindings.json";

/// The bindings file in the data folder `folder`.
pub fn bindings_file(folder: &Path) -> PathBuf {
    folder.join(BINDINGS_FILE)
}

/// Bindings that are damaged, as the error of a file.
fn invalid(error: BindingsError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

/// Reads the bindings from `file`. A file that does not exist is a new player.
pub fn read_bindings(file: &Path) -> io::Result<Bindings> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Bindings::default()),
        Err(error) => {
            let what = format!("the key bindings cannot be read: {error}");
            return Err(io::Error::new(error.kind(), what));
        }
    };
    Bindings::from_json(&bytes).map_err(invalid)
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
    let stored = (bindings.to_json())
        .map_err(invalid)
        .and_then(|bytes| write_replacing(&file, |out| out.write_all(&bytes)));
    if let Err(error) = stored {
        warn!(
            "the key bindings are not saved to {}: {error}",
            file.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::Action;
    use crate::controls::bindings::Trigger;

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
        app.insert_resource(folder)
            .add_plugins(crate::settings::SettingsPlugin);
        let read = app.world().resource::<Bindings>();
        assert_eq!(*read, changed);
        let key = Trigger::Key(KeyCode::KeyY);
        assert_eq!(
            crate::controls::names::trigger_name(key, read).0,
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
}

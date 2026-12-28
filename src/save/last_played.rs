//! Which world the player played last, for **Continue** on the main menu
//! (`specification/MENUS.md`, The main menu).
//!
//! When play in a world with an id starts, the world's id and the time are
//! written to a small file at the top of the data folder. A world that is
//! never saved has no id and leaves no trace. When a world was last played is
//! that time or, if it is later, the time of the world's last save, because
//! leaving a world saves it.

use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bevy::log::warn;
use serde::{Deserialize, Serialize};

use super::load::open_saved_world;
use super::manage::last_saved;
use crate::storage::{DataFolder, WorldId, write_replacing};

/// The name of the file.
const LAST_PLAYED_FILE: &str = "last-played.json";

/// What the file holds.
#[derive(Debug, Serialize, Deserialize)]
struct Record {
    /// The world's id.
    world: String,
    /// When play in it started, in seconds since the start of 1970.
    started: u64,
}

/// The world the player played last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastPlayed {
    pub id: WorldId,
    pub name: String,
    pub played: Option<SystemTime>,
}

fn record_file(folder: &DataFolder) -> Option<PathBuf> {
    folder.folder().map(|folder| folder.join(LAST_PLAYED_FILE))
}

/// Notes that play in the world `id` started at `now`. A failure is reported
/// in the log; the game plays on.
pub fn note_played(folder: &DataFolder, id: WorldId, now: SystemTime) {
    let Some(file) = record_file(folder) else {
        return;
    };
    let record = Record {
        world: id.to_string(),
        started: now
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs()),
    };
    let written = serde_json::to_vec(&record)
        .map_err(io::Error::other)
        .and_then(|bytes| write_replacing(&file, |out| out.write_all(&bytes)));
    if let Err(error) = written {
        warn!("the last played world is not noted: {error}");
    }
}

/// The world and the time the file names. `None` when there is no file or it
/// is damaged, which is reported in the log.
fn read_record(folder: &DataFolder) -> Option<(WorldId, Option<SystemTime>)> {
    let bytes = match std::fs::read(record_file(folder)?) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            warn!("the last played world cannot be read: {error}");
            return None;
        }
    };
    let record = serde_json::from_slice::<Record>(&bytes)
        .ok()
        .and_then(|record| {
            let started = UNIX_EPOCH.checked_add(Duration::from_secs(record.started));
            Some((WorldId::parse(&record.world)?, started))
        });
    if record.is_none() {
        warn!("the note of the last played world is damaged");
    }
    record
}

/// The world with the newest save. It stands in for the last played world of
/// a player whose worlds are older than the note of it.
fn last_saved_world(folder: &DataFolder) -> Option<WorldId> {
    let ids = folder.saved_world_ids().ok()?;
    ids.into_iter().max_by_key(|id| last_saved(folder, *id))
}

/// The world the player played last, if there is one that can be opened. A
/// last played world that was deleted is not replaced by another one.
pub fn last_played(folder: &DataFolder) -> Option<LastPlayed> {
    let (id, started) = match read_record(folder) {
        Some(record) => record,
        None => (last_saved_world(folder)?, None),
    };
    if !folder.world_file(&id)?.exists() {
        return None;
    }
    match open_saved_world(folder, id) {
        Ok(world) => Some(LastPlayed {
            id,
            name: world.metadata().settings.name.clone(),
            played: started.max(last_saved(folder, id)),
        }),
        Err(error) => {
            warn!("the last played world {id} cannot be opened: {error}");
            None
        }
    }
}

/// Data folders with saved worlds, for tests.
#[cfg(test)]
pub(crate) mod scratch {
    use super::*;
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::file::write_world;
    use crate::save::metadata::WorldSettings;
    use crate::worldgen::WorldSeed;

    /// A data folder of the test `name`'s own, removed when the test ends.
    pub(crate) struct Scratch(DataFolder);

    impl Scratch {
        pub(crate) fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!(
                "wanderlands-last-played-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&folder);
            Self(DataFolder::open_folder(folder))
        }

        pub(crate) fn folder(&self) -> &DataFolder {
            &self.0
        }

        /// Saves a world named `name`, last saved `seconds` after the start
        /// of 1970.
        pub(crate) fn save(&self, id: &str, name: &str, seconds: u64) -> Option<WorldId> {
            let id = WorldId::parse(id)?;
            let settings = WorldSettings {
                name: name.to_owned(),
                seed: WorldSeed::chosen(7),
                time_of_day: 0,
                difficulty: Difficulty::Easy,
                game_mode: GameMode::Survival,
                player_chunk: bevy::math::IVec2::ZERO,
                player: None,
                inventory: None,
                vitals: None,
            };
            let mut bytes = Vec::new();
            write_world(
                &mut bytes,
                &settings,
                &[],
                &Default::default(),
                &Default::default(),
            )
            .ok()?;
            let file = self.0.world_file(&id)?;
            std::fs::write(&file, bytes).ok()?;
            let file = std::fs::File::options().write(true).open(file).ok()?;
            file.set_modified(at(seconds)).ok()?;
            Some(id)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            if let Some(folder) = self.0.folder() {
                let _ = std::fs::remove_dir_all(folder);
            }
        }
    }

    pub(crate) fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::scratch::{Scratch, at};
    use super::*;

    #[test]
    fn the_last_played_world_is_the_one_play_started_in_last() {
        // specification/MENUS.md, The main menu: the last played world, not
        // the last saved one.
        let folder = Scratch::new("last");
        let played = folder.save("aaaaaaaa", "Played", 100);
        assert!(folder.save("bbbbbbbb", "Saved later", 200).is_some());
        assert!(played.is_some(), "the worlds are saved");
        let Some(id) = played else { return };
        note_played(folder.folder(), id, at(300));
        let wanted = LastPlayed {
            id,
            name: "Played".to_owned(),
            played: Some(at(300)),
        };
        assert_eq!(last_played(folder.folder()), Some(wanted));
    }

    #[test]
    fn a_deleted_last_played_world_is_not_replaced_by_another() {
        // specification/MENUS.md, The main menu: when the last played world
        // was deleted, New world takes the place of Continue.
        let folder = Scratch::new("deleted");
        let played = folder.save("aaaaaaaa", "Played", 100);
        assert!(folder.save("bbbbbbbb", "Other", 200).is_some());
        assert!(played.is_some(), "the worlds are saved");
        let Some(id) = played else { return };
        note_played(folder.folder(), id, at(300));
        assert!(
            last_played(folder.folder()).is_some(),
            "it is there at first"
        );
        assert!(crate::save::delete_saved_world(folder.folder(), id).is_ok());
        assert_eq!(last_played(folder.folder()), None);
    }

    #[test]
    fn a_damaged_note_never_crashes_and_the_last_saved_world_stands_in() {
        let folder = Scratch::new("damaged");
        assert!(folder.save("aaaaaaaa", "Older", 100).is_some());
        let newer = folder.save("bbbbbbbb", "Newer", 200);
        assert!(newer.is_some(), "the worlds are saved");
        let notes: [&[u8]; 5] = [
            b"",
            b"\xff\x00{",
            br#"{"world":"bbbb"#,
            br#"{"world":"../../etc","started":1}"#,
            br#"{"world":"aaaaaaaa","started":-1}"#,
        ];
        for note in notes {
            let written = record_file(folder.folder()).map(|file| std::fs::write(file, note));
            assert!(matches!(written, Some(Ok(()))), "the note is written");
            assert_eq!(
                last_played(folder.folder()).map(|world| world.id),
                newer,
                "{note:?}"
            );
        }
        // A time no clock can show is a time not known.
        let note = br#"{"world":"aaaaaaaa","started":18446744073709551615}"#;
        let written = record_file(folder.folder()).map(|file| std::fs::write(file, note));
        assert!(matches!(written, Some(Ok(()))), "the note is written");
        assert!(last_played(folder.folder()).is_some_and(|world| world.name == "Older"));
    }
}

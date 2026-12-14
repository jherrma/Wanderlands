//! The data folder: where the game keeps the player's worlds, settings and
//! key bindings (`specification/WORLD.md`, Saves; `game-mechanics/SAVING.md`,
//! Save locations).
//!
//! At start the game works out the folder ([`location`]), makes it and
//! checks that it can be written. The result is the [`DataFolder`]
//! resource. A folder that cannot be used is never a crash: the game plays
//! on, cannot save, and the pause menu says so.
//!
//! What other areas use:
//! - [`DataFolder::folder`] and [`DataFolder::worlds_folder`]: where files go.
//! - [`DataFolder::new_world`]: the id and file of a world being made.
//! - [`DataFolder::world_file`]: the file of a world with a known id.
//! - [`write_replacing`]: writes a file so that a failed write leaves the
//!   last good copy untouched.
//!
//! The web build has no folder: its worlds are kept in the browser's
//! storage ([`DataFolder::BrowserStorage`]).

pub mod location;
pub mod world_id;
pub mod write;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use bevy::prelude::*;

pub use location::{Environment, Location, LocationError, data_location};
pub use world_id::{WorldId, WorldIdError};
pub use write::write_replacing;

/// The folder of saved worlds inside the data folder.
pub const WORLDS_FOLDER: &str = "worlds";
/// The extension of a saved world's file.
pub const WORLD_FILE_EXTENSION: &str = "wlworld";

/// Where the player's data is kept, and whether it can be written.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub enum DataFolder {
    /// A folder that exists and can be written.
    Ready(PathBuf),
    /// The browser's storage for the game's site (the web build).
    BrowserStorage,
    /// No folder can be used: the game plays on but cannot save.
    Unusable {
        /// The folder that was tried, if one was worked out.
        folder: Option<PathBuf>,
        /// What went wrong, for the log and the player.
        reason: String,
    },
}

impl DataFolder {
    /// Works out the data folder of `env`, makes it and checks that it can
    /// be written.
    pub fn open(env: &Environment) -> Self {
        match data_location(env) {
            Ok(Location::BrowserStorage) => Self::BrowserStorage,
            Ok(Location::Folder(folder)) => Self::open_folder(folder),
            Err(error) => Self::Unusable {
                folder: None,
                reason: error.to_string(),
            },
        }
    }

    /// Makes `folder` and its folder of worlds and checks that it can be
    /// written.
    pub fn open_folder(folder: PathBuf) -> Self {
        match write::prepare_folder(&folder, &[WORLDS_FOLDER]) {
            Ok(()) => Self::Ready(folder),
            Err(error) => Self::Unusable {
                reason: format!("{} cannot be written: {error}", folder.display()),
                folder: Some(folder),
            },
        }
    }

    /// The data folder, if there is one that can be written.
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::Ready(folder) => Some(folder),
            _ => None,
        }
    }

    /// Whether the player's data can be saved.
    pub fn can_save(&self) -> bool {
        !matches!(self, Self::Unusable { .. })
    }

    /// The folder of saved worlds, if there is a data folder that can be
    /// written.
    pub fn worlds_folder(&self) -> Option<PathBuf> {
        self.folder().map(|folder| folder.join(WORLDS_FOLDER))
    }

    /// The file of the world with `id`.
    pub fn world_file(&self, id: &WorldId) -> Option<PathBuf> {
        self.worlds_folder()
            .map(|worlds| world_file_in(&worlds, id))
    }

    /// The ids of the saved worlds: every world file in the folder of
    /// worlds whose name is an id. Empty when there is no folder of worlds
    /// or it holds none.
    pub fn saved_world_ids(&self) -> Result<Vec<WorldId>, StorageError> {
        match self.worlds_folder() {
            Some(worlds) => saved_world_ids(&worlds),
            None => Ok(Vec::new()),
        }
    }

    /// The id and the file of a world being made, with an id that no
    /// saved world has. Nothing is written yet.
    pub fn new_world(&self) -> Result<NewWorld, StorageError> {
        let worlds = self.worlds_folder().ok_or(StorageError::NoFolder)?;
        new_world_in(&worlds, world_id::system_random)
    }
}

/// The id and the file of a world being made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWorld {
    pub id: WorldId,
    pub file: PathBuf,
}

/// Why a world's file cannot be given.
#[derive(Debug)]
pub enum StorageError {
    /// There is no data folder that can be written.
    NoFolder,
    /// The folder of worlds cannot be read.
    Read(std::io::Error),
    /// No world id could be made.
    Id(WorldIdError),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder => write!(f, "the data folder cannot be written"),
            Self::Read(error) => write!(f, "the folder of worlds cannot be read: {error}"),
            Self::Id(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for StorageError {}

/// The file of the world with `id` in the folder of worlds `worlds`.
fn world_file_in(worlds: &Path, id: &WorldId) -> PathBuf {
    worlds.join(format!("{id}.{WORLD_FILE_EXTENSION}"))
}

/// The ids of the worlds saved in `worlds`: every world file whose name is
/// an id. A folder that does not exist yet holds no worlds.
fn saved_world_ids(worlds: &Path) -> Result<Vec<WorldId>, StorageError> {
    let entries = match fs::read_dir(worlds) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(StorageError::Read(error)),
    };
    let ids = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let extension = path.extension()?.to_str()?;
            if !extension.eq_ignore_ascii_case(WORLD_FILE_EXTENSION) {
                return None;
            }
            WorldId::parse(path.file_stem()?.to_str()?)
        })
        .collect();
    Ok(ids)
}

/// A new world in `worlds`, with an id no saved world there has. An id that
/// differs from a saved one only in case counts as taken, because the two
/// files would be one on a file system that ignores case.
fn new_world_in<R>(worlds: &Path, random: R) -> Result<NewWorld, StorageError>
where
    R: FnMut(&mut [u8]) -> Result<(), WorldIdError>,
{
    let saved = saved_world_ids(worlds)?;
    let id = WorldId::new_unused(random, |id| {
        saved.iter().any(|old| old.same_ignoring_case(id)) || world_file_in(worlds, id).exists()
    })
    .map_err(StorageError::Id)?;
    Ok(NewWorld {
        file: world_file_in(worlds, &id),
        id,
    })
}

/// Works out the data folder at start and keeps it as the [`DataFolder`]
/// resource. A test app can insert its own [`DataFolder`] first; then this
/// plugin leaves it alone.
pub struct StoragePlugin;

impl Plugin for StoragePlugin {
    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<DataFolder>() {
            return;
        }
        let folder = match Environment::current() {
            Ok(env) => DataFolder::open(&env),
            Err(error) => DataFolder::Unusable {
                folder: None,
                reason: error.to_string(),
            },
        };
        match &folder {
            DataFolder::Ready(path) => info!("data folder: {}", path.display()),
            DataFolder::BrowserStorage => info!("data is kept in the browser's storage"),
            DataFolder::Unusable { reason, .. } => {
                warn!("the world cannot be saved: {reason}")
            }
        }
        app.insert_resource(folder);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use location::{CommandLine, Platform};

    /// A fresh, empty folder for one test, under the system's temporary
    /// folder. The name keeps tests apart.
    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("wanderlands-storage-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        assert!(fs::create_dir_all(&folder).is_ok(), "scratch folder made");
        folder
    }

    fn env_with_override(folder: &Path) -> Environment {
        Environment {
            platform: Platform::current(),
            debug_build: false,
            command_line: CommandLine {
                data_dir: Some(folder.to_path_buf()),
                use_release_data: false,
            },
            data_dir_variable: None,
            xdg_data_home: None,
            home: None,
            local_app_data: None,
            executable_folder: None,
        }
    }

    #[test]
    fn opening_makes_the_data_folder_and_its_folder_of_worlds() {
        let root = scratch("opens");
        let data = root.join("data");
        let folder = DataFolder::open(&env_with_override(&data));
        assert_eq!(folder, DataFolder::Ready(data.clone()));
        assert!(data.join("worlds").is_dir());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_unusable_not_a_crash() {
        let root = scratch("unusable");
        let blocker = root.join("a-file");
        assert!(fs::write(&blocker, b"").is_ok());
        let folder = DataFolder::open(&env_with_override(&blocker.join("data")));
        assert!(!folder.can_save());
        assert_eq!(folder.worlds_folder(), None, "nothing is saved elsewhere");
        assert!(folder.new_world().is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_new_world_file_is_in_the_folder_of_worlds_and_named_after_its_id() {
        let root = scratch("new-world");
        let folder = DataFolder::open_folder(root.clone());
        let world = folder.new_world();
        assert!(world.is_ok(), "{world:?}");
        if let Ok(world) = world {
            let expected = root.join("worlds").join(format!("{}.wlworld", world.id));
            assert_eq!(world.file, expected);
            assert!(!world.file.exists(), "nothing is written yet");
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_new_world_never_takes_the_id_of_a_saved_world() {
        let root = scratch("taken");
        let worlds = root.join("worlds");
        assert!(fs::create_dir_all(&worlds).is_ok());
        // The random source would give this id first; a world has it.
        let first = new_world_in(&worlds, |buffer: &mut [u8]| {
            buffer.fill(7);
            Ok(())
        });
        assert!(first.is_ok(), "an id was made: {first:?}");
        let Ok(first) = first else {
            return;
        };
        assert!(fs::write(&first.file, b"a saved world").is_ok());
        // The source gives the taken id again first, then another.
        let mut calls = 0;
        let second = new_world_in(&worlds, |buffer: &mut [u8]| {
            calls += 1;
            buffer.fill(if calls == 1 { 7 } else { 11 });
            Ok(())
        });
        assert!(
            second.as_ref().is_ok_and(|second| second.id != first.id),
            "{second:?}"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn an_id_that_differs_only_in_case_from_a_saved_world_is_taken() {
        let root = scratch("case");
        let worlds = root.join("worlds");
        assert!(fs::create_dir_all(&worlds).is_ok());
        // 26 maps to "A" and 0 to "a": the source gives "AAAAAAAA" first.
        assert!(fs::write(worlds.join("aaaaaaaa.wlworld"), b"a saved world").is_ok());
        let mut calls = 0;
        let world = new_world_in(&worlds, |buffer: &mut [u8]| {
            calls += 1;
            buffer.fill(if calls == 1 { 26 } else { 1 });
            Ok(())
        });
        assert_eq!(
            world.map(|world| world.id.to_string()).ok(),
            Some("bbbbbbbb".to_string())
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_failed_save_leaves_the_last_good_save_untouched() {
        let root = scratch("failed-save");
        let folder = DataFolder::open_folder(root.clone());
        let world = folder.new_world();
        assert!(world.is_ok(), "a world file is given: {world:?}");
        let Ok(world) = world else {
            return;
        };
        assert!(write_replacing(&world.file, |out| out.write_all(b"good")).is_ok());
        let failed = write_replacing(&world.file, |_| Err(std::io::Error::other("full")));
        assert!(failed.is_err());
        assert_eq!(fs::read(&world.file).ok(), Some(b"good".to_vec()));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_plugin_keeps_a_data_folder_a_test_put_in_first() {
        let mut app = App::new();
        let chosen = DataFolder::Unusable {
            folder: None,
            reason: "test".into(),
        };
        app.insert_resource(chosen.clone())
            .add_plugins(StoragePlugin);
        assert_eq!(app.world().get_resource::<DataFolder>(), Some(&chosen));
    }
}

//! Managing the saved worlds from the world list (`specification/MENUS.md`,
//! The world list): when a world was last saved, renaming a world and
//! deleting it.
//!
//! When a world was last saved is the time its file was last written. A
//! rename writes the file too, but it is not a save of the world, so it
//! keeps the file's time as it was.
//!
//! A world's name is display text only. It is stored in the metadata entry
//! of the world's save and nowhere else; the save's file is named after the
//! world's id, which never changes (`game-mechanics/SAVING.md`, World ids).

use std::fmt;
use std::fs::File;
use std::io;
use std::time::SystemTime;

use crate::storage::{DataFolder, WorldId, write_replacing};

use super::file::{RenameError, rename_world};

/// The most characters a world's name may have. Placeholder: no spec sets a
/// limit; this fits a row of the world list at the size of its title.
pub const MAX_WORLD_NAME_CHARS: usize = 32;

/// Whether `typed` is not longer than a world's name may be.
pub fn fits_world_name(typed: &str) -> bool {
    typed.chars().count() <= MAX_WORLD_NAME_CHARS
}

/// Why a text cannot be a world's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldNameError {
    /// Nothing is left once the spaces around the name are taken away.
    Empty,
    /// The name has more than [`MAX_WORLD_NAME_CHARS`] characters.
    TooLong,
}

impl fmt::Display for WorldNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "The name cannot be empty."),
            Self::TooLong => write!(
                f,
                "The name can have at most {MAX_WORLD_NAME_CHARS} characters."
            ),
        }
    }
}

impl std::error::Error for WorldNameError {}

/// The name a world gets when the player types `typed`: the text without
/// the white space around it. Any character is allowed; only an empty name
/// and one that is too long are refused. The length is counted in
/// characters, so a name in any script may be as long as one in English.
pub fn checked_world_name(typed: &str) -> Result<String, WorldNameError> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(WorldNameError::Empty);
    }
    if !fits_world_name(name) {
        return Err(WorldNameError::TooLong);
    }
    Ok(name.to_owned())
}

/// Why a saved world was not renamed. Its save is as it was.
#[derive(Debug)]
pub enum RenameWorldError {
    /// The name cannot be a world's name.
    Name(WorldNameError),
    /// There is no data folder that can be written.
    NoFolder,
    /// The world's file cannot be read.
    Read(io::Error),
    /// The save cannot be given the name.
    Save(RenameError),
    /// The world's file cannot be written.
    Write(io::Error),
}

impl fmt::Display for RenameWorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(error) => error.fmt(f),
            Self::NoFolder => write!(f, "the data folder cannot be written"),
            Self::Read(error) => write!(f, "the world's file cannot be read: {error}"),
            Self::Save(error) => error.fmt(f),
            Self::Write(error) => write!(f, "the world's file cannot be written: {error}"),
        }
    }
}

impl std::error::Error for RenameWorldError {}

/// Gives the saved world `id` the name `typed`, checked by
/// [`checked_world_name`], and returns the name it now has. Only the name
/// in the save's metadata changes: the file keeps its name, the world its
/// id. The file is replaced only when the whole renamed save is written.
pub fn rename_saved_world(
    folder: &DataFolder,
    id: WorldId,
    typed: &str,
) -> Result<String, RenameWorldError> {
    let name = checked_world_name(typed).map_err(RenameWorldError::Name)?;
    let file = folder.world_file(&id).ok_or(RenameWorldError::NoFolder)?;
    let saved = std::fs::metadata(&file)
        .and_then(|data| data.modified())
        .ok();
    let bytes = std::fs::read(&file).map_err(RenameWorldError::Read)?;
    let renamed = rename_world(&bytes, &name).map_err(RenameWorldError::Save)?;
    write_replacing(&file, |out| out.write_all(&renamed)).map_err(RenameWorldError::Write)?;
    // A rename is not a save: the world keeps the time it was last saved.
    if let Some(saved) = saved
        && let Err(error) = File::options()
            .write(true)
            .open(&file)
            .and_then(|written| written.set_modified(saved))
    {
        bevy::log::warn!("the renamed world {id} keeps no time of its last save: {error}");
    }
    Ok(name)
}

/// When the saved world `id` was last saved: the time its file was last
/// written. `None` when the file or its time cannot be read.
pub fn last_saved(folder: &DataFolder, id: WorldId) -> Option<SystemTime> {
    let file = folder.world_file(&id)?;
    std::fs::metadata(file)
        .and_then(|data| data.modified())
        .ok()
}

/// Why a saved world was not deleted.
#[derive(Debug)]
pub enum DeleteWorldError {
    /// There is no data folder that can be written.
    NoFolder,
    /// The world's file cannot be removed.
    Remove(io::Error),
}

impl fmt::Display for DeleteWorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder => write!(f, "the data folder cannot be written"),
            Self::Remove(error) => write!(f, "the world's file cannot be removed: {error}"),
        }
    }
}

impl std::error::Error for DeleteWorldError {}

/// Deletes the save of the world `id`. A world whose file is already gone
/// counts as deleted. The caller asks the player to confirm first
/// (`specification/MENUS.md`, The world list).
pub fn delete_saved_world(folder: &DataFolder, id: WorldId) -> Result<(), DeleteWorldError> {
    let file = folder.world_file(&id).ok_or(DeleteWorldError::NoFolder)?;
    match std::fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(DeleteWorldError::Remove(error)),
    }
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn the_white_space_around_a_name_is_taken_away() {
        assert_eq!(
            checked_world_name("  Green Hills\t\n").as_deref(),
            Ok("Green Hills")
        );
    }

    #[test]
    fn an_empty_name_or_one_of_spaces_only_is_refused() {
        assert_eq!(checked_world_name(""), Err(WorldNameError::Empty));
        assert_eq!(checked_world_name(" \t "), Err(WorldNameError::Empty));
    }

    #[test]
    fn a_name_is_as_long_as_the_limit_at_most_counted_in_characters() {
        let longest = "ä".repeat(MAX_WORLD_NAME_CHARS);
        assert_eq!(checked_world_name(&longest).as_deref(), Ok(&*longest));
        let too_long = "ä".repeat(MAX_WORLD_NAME_CHARS + 1);
        assert_eq!(checked_world_name(&too_long), Err(WorldNameError::TooLong));
        // Spaces around the name do not count.
        let padded = format!("  {longest}  ");
        assert_eq!(checked_world_name(&padded).as_deref(), Ok(&*longest));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use bevy::math::IVec2;

    use super::*;
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::chunk::tests::sample_chunk;
    use crate::save::file::write_world;
    use crate::save::load::open_saved_world;
    use crate::save::metadata::WorldSettings;
    use crate::worldgen::WorldSeed;

    /// A data folder of the test's own, removed when the test ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch() -> (DataFolder, Scratch) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!(
            "wanderlands-manage-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        (DataFolder::open_folder(folder.clone()), Scratch(folder))
    }

    fn settings(name: &str) -> WorldSettings {
        WorldSettings {
            name: name.to_owned(),
            seed: WorldSeed::chosen(7),
            time_of_day: 1_000,
            difficulty: Difficulty::Easy,
            game_mode: GameMode::Creative,
            player_chunk: IVec2::new(1, -1),
            player: None,
            inventory: None,
            vitals: None,
        }
    }

    /// Writes a save named `name`, with two chunks, to the file of `id`.
    fn save_world(folder: &DataFolder, id: &str, name: &str) -> Option<WorldId> {
        let id = WorldId::parse(id)?;
        let chunks = [
            sample_chunk(IVec2::new(1, -1)),
            sample_chunk(IVec2::new(4, 2)),
        ];
        let mut bytes = Vec::new();
        write_world(
            &mut bytes,
            &settings(name),
            &chunks,
            &Default::default(),
            &Default::default(),
        )
        .ok()?;
        std::fs::write(folder.world_file(&id)?, bytes).ok()?;
        Some(id)
    }

    /// The files of the folder of worlds, by name, with their contents.
    fn world_files(folder: &DataFolder) -> BTreeMap<String, Vec<u8>> {
        let Some(worlds) = folder.worlds_folder() else {
            return BTreeMap::new();
        };
        std::fs::read_dir(worlds)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                Some((name, std::fs::read(entry.path()).ok()?))
            })
            .collect()
    }

    fn stored_name(folder: &DataFolder, id: WorldId) -> Option<String> {
        open_saved_world(folder, id)
            .ok()
            .map(|world| world.metadata().settings.name.clone())
    }

    #[test]
    fn renaming_changes_the_name_in_the_metadata_and_not_the_file_name() {
        let (folder, _guard) = scratch();
        let id = save_world(&folder, "aB3dE9xK", "aB3dE9xK");
        assert!(id.is_some(), "the save is written");
        let Some(id) = id else { return };
        let before: Vec<String> = world_files(&folder).into_keys().collect();
        let renamed = rename_saved_world(&folder, id, "Green Hills");
        assert_eq!(renamed.ok().as_deref(), Some("Green Hills"));
        let after: Vec<String> = world_files(&folder).into_keys().collect();
        assert_eq!(before, vec!["aB3dE9xK.wlworld".to_owned()]);
        assert_eq!(after, before, "the same file, under the same name");
        assert_eq!(folder.saved_world_ids().ok(), Some(vec![id]), "the same id");
        assert_eq!(stored_name(&folder, id).as_deref(), Some("Green Hills"));
    }

    #[test]
    fn renaming_changes_nothing_of_the_save_but_the_name() {
        let (folder, _guard) = scratch();
        let Some(id) = save_world(&folder, "aaaaaaaa", "Before") else {
            return;
        };
        assert!(rename_saved_world(&folder, id, "After").is_ok());
        let opened = open_saved_world(&folder, id);
        assert!(opened.is_ok(), "the renamed save opens");
        let Ok(opened) = opened else { return };
        assert!(opened.damage().is_empty(), "{:?}", opened.damage());
        assert_eq!(opened.metadata().settings, settings("After"));
        // The chunks are the stored bytes of before: a save of the same
        // world under the new name is the same file, byte for byte.
        let mut expected = Vec::new();
        let chunks = [
            sample_chunk(IVec2::new(1, -1)),
            sample_chunk(IVec2::new(4, 2)),
        ];
        assert!(
            write_world(
                &mut expected,
                &settings("After"),
                &chunks,
                &Default::default(),
                &Default::default()
            )
            .is_ok()
        );
        assert_eq!(
            world_files(&folder).get("aaaaaaaa.wlworld"),
            Some(&expected)
        );
    }

    #[test]
    fn renaming_keeps_the_time_the_world_was_last_saved() {
        // A rename is not a save: the world keeps its place in the world
        // list, which puts the most recently saved world first.
        let (folder, _guard) = scratch();
        let Some(id) = save_world(&folder, "aaaaaaaa", "Before") else {
            return;
        };
        let saved = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let file = folder.world_file(&id);
        assert!(
            file.is_some_and(|file| File::options()
                .write(true)
                .open(file)
                .and_then(|file| file.set_modified(saved))
                .is_ok()),
            "the save's time is set"
        );
        assert!(rename_saved_world(&folder, id, "After").is_ok());
        assert_eq!(last_saved(&folder, id), Some(saved));
    }

    #[test]
    fn a_name_with_special_characters_is_stored_as_typed() {
        let (folder, _guard) = scratch();
        let Some(id) = save_world(&folder, "aaaaaaaa", "Before") else {
            return;
        };
        let name = "Zoë's \"world\": ../#2 \\ 世界?";
        assert!(rename_saved_world(&folder, id, name).is_ok());
        assert_eq!(stored_name(&folder, id).as_deref(), Some(name));
        assert_eq!(
            world_files(&folder).into_keys().collect::<Vec<_>>(),
            vec!["aaaaaaaa.wlworld".to_owned()],
            "no file is named after the name"
        );
    }

    #[test]
    fn a_refused_name_leaves_the_save_untouched() {
        let (folder, _guard) = scratch();
        let Some(id) = save_world(&folder, "aaaaaaaa", "Before") else {
            return;
        };
        let before = world_files(&folder);
        let too_long = "x".repeat(MAX_WORLD_NAME_CHARS + 1);
        for name in ["", "   ", too_long.as_str()] {
            assert!(
                matches!(
                    rename_saved_world(&folder, id, name),
                    Err(RenameWorldError::Name(_))
                ),
                "{name:?} is refused"
            );
        }
        assert_eq!(world_files(&folder), before);
    }

    #[test]
    fn a_damaged_save_is_not_renamed_and_stays_as_it_was() {
        let (folder, _guard) = scratch();
        let id = WorldId::parse("bbbbbbbb");
        let file = id.and_then(|id| folder.world_file(&id));
        assert!(file.is_some_and(|file| std::fs::write(file, b"not a save").is_ok()));
        let Some(id) = id else { return };
        let before = world_files(&folder);
        assert!(rename_saved_world(&folder, id, "Name").is_err());
        assert_eq!(world_files(&folder), before);
    }

    #[test]
    fn a_save_cut_off_at_its_end_is_not_renamed() {
        let (folder, _guard) = scratch();
        let Some(id) = save_world(&folder, "aaaaaaaa", "Before") else {
            return;
        };
        let file = folder.world_file(&id);
        let bytes = file.as_ref().and_then(|file| std::fs::read(file).ok());
        let cut = bytes.map(|bytes| bytes[..bytes.len() - 1500].to_vec());
        assert!(
            file.zip(cut)
                .is_some_and(|(file, cut)| std::fs::write(file, cut).is_ok())
        );
        let before = world_files(&folder);
        assert!(matches!(
            rename_saved_world(&folder, id, "After"),
            Err(RenameWorldError::Save(RenameError::Damaged))
        ));
        assert_eq!(world_files(&folder), before, "left for a later repair");
    }

    #[test]
    fn deleting_removes_the_file_of_that_world_only() {
        let (folder, _guard) = scratch();
        let gone = save_world(&folder, "aaaaaaaa", "Gone");
        let kept = save_world(&folder, "bbbbbbbb", "Kept");
        let (Some(gone), Some(kept)) = (gone, kept) else {
            return;
        };
        assert!(delete_saved_world(&folder, gone).is_ok());
        assert_eq!(
            world_files(&folder).into_keys().collect::<Vec<_>>(),
            vec!["bbbbbbbb.wlworld".to_owned()]
        );
        assert_eq!(folder.saved_world_ids().ok(), Some(vec![kept]));
    }

    #[test]
    fn deleting_a_world_that_is_already_gone_is_not_an_error() {
        let (folder, _guard) = scratch();
        let id = WorldId::parse("aaaaaaaa");
        assert!(id.is_some_and(|id| delete_saved_world(&folder, id).is_ok()));
    }

    #[test]
    fn without_a_data_folder_nothing_is_renamed_or_deleted() {
        let folder = DataFolder::Unusable {
            folder: None,
            reason: "test".into(),
        };
        let Some(id) = WorldId::parse("aaaaaaaa") else {
            return;
        };
        assert!(matches!(
            rename_saved_world(&folder, id, "Name"),
            Err(RenameWorldError::NoFolder)
        ));
        assert!(matches!(
            delete_saved_world(&folder, id),
            Err(DeleteWorldError::NoFolder)
        ));
    }
}

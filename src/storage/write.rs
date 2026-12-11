//! Writing a file so that a failed write leaves the last good copy as it
//! was (`game-mechanics/SAVING.md`, When the data folder cannot be used).
//!
//! The new contents go to a temporary file beside the target. Only when
//! all of it is written and flushed to the disk does the temporary file
//! take the target's place, in one rename. A failure at any step before the
//! rename leaves the target untouched and removes the temporary file.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// The name of the probe file that checks whether a folder can be written.
const PROBE_FILE: &str = ".write-check";

/// Writes `path` through `write`, replacing the file only if every step
/// succeeds. Missing folders on the way are made.
pub fn write_replacing<F>(path: &Path, write: F) -> io::Result<()>
where
    F: FnOnce(&mut dyn Write) -> io::Result<()>,
{
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the file has no folder"))?;
    fs::create_dir_all(folder)?;
    let temporary = temporary_path(path)?;
    let result = write_temporary(&temporary, write).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        // The temporary file is only ours; if it cannot be removed either,
        // the first error is the one to report.
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// The temporary file beside `path`: the same folder, so the rename does
/// not cross file systems.
fn temporary_path(path: &Path) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the file has no name"))?;
    let mut temporary = name.to_os_string();
    temporary.push(".partial");
    Ok(path.with_file_name(temporary))
}

fn write_temporary<F>(temporary: &Path, write: F) -> io::Result<()>
where
    F: FnOnce(&mut dyn Write) -> io::Result<()>,
{
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(temporary)?;
    let mut writer = BufWriter::new(file);
    write(&mut writer)?;
    let file: File = writer.into_inner().map_err(|error| error.into_error())?;
    file.sync_all()
}

/// Makes `folder` and the folders in it that the game needs, and checks
/// that a file can be written there.
pub fn prepare_folder(folder: &Path, subfolders: &[&str]) -> io::Result<()> {
    for subfolder in subfolders {
        fs::create_dir_all(folder.join(subfolder))?;
    }
    fs::create_dir_all(folder)?;
    let probe = folder.join(PROBE_FILE);
    write_replacing(&probe, |out| out.write_all(b"ok"))?;
    fs::remove_file(probe)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// A fresh, empty folder for one test, under the system's temporary
    /// folder. The name keeps tests apart.
    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("wanderlands-write-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        assert!(fs::create_dir_all(&folder).is_ok(), "scratch folder made");
        folder
    }

    fn entries(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .map(|dir| {
                dir.flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn a_write_replaces_the_file() {
        let folder = scratch("replaces");
        let file = folder.join("world.wlworld");
        assert!(write_replacing(&file, |out| out.write_all(b"first")).is_ok());
        assert!(write_replacing(&file, |out| out.write_all(b"second")).is_ok());
        assert_eq!(fs::read(&file).ok(), Some(b"second".to_vec()));
        assert_eq!(
            entries(&folder),
            vec!["world.wlworld"],
            "no file is left over"
        );
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_failed_write_leaves_the_last_good_copy_untouched() {
        let folder = scratch("fails");
        let file = folder.join("world.wlworld");
        assert!(write_replacing(&file, |out| out.write_all(b"good save")).is_ok());
        let failed = write_replacing(&file, |out| {
            out.write_all(b"half of a new sa")?;
            Err(io::Error::other("the disk is full"))
        });
        assert!(failed.is_err(), "the failure is reported");
        assert_eq!(fs::read(&file).ok(), Some(b"good save".to_vec()));
        assert_eq!(
            entries(&folder),
            vec!["world.wlworld"],
            "no partial file is left"
        );
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error_not_a_crash() {
        let folder = scratch("blocked");
        // A file where the data folder should be: no folder can be made
        // inside it, whoever runs the test.
        let blocker = folder.join("not-a-folder");
        assert!(fs::write(&blocker, b"").is_ok());
        let data = blocker.join("data");
        assert!(prepare_folder(&data, &["worlds"]).is_err());
        assert!(write_replacing(&data.join("world.wlworld"), |out| out.write_all(b"x")).is_err());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_missing_folder_is_made_and_is_never_an_error() {
        let root = scratch("missing");
        let folder = root.join("data");
        assert!(prepare_folder(&folder, &["worlds"]).is_ok());
        assert!(folder.join("worlds").is_dir());
        assert_eq!(entries(&folder), vec!["worlds"], "the probe file is gone");
        let _ = fs::remove_dir_all(root);
    }
}

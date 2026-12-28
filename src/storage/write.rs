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
    replace(path, false, write)
}

/// [`write_replacing`] for a file that only the player's own account may read,
/// from its first byte on. Windows keeps the rights of the folder.
pub fn write_replacing_secret<F>(path: &Path, write: F) -> io::Result<()>
where
    F: FnOnce(&mut dyn Write) -> io::Result<()>,
{
    replace(path, true, write)
}

fn replace<F>(path: &Path, secret: bool, write: F) -> io::Result<()>
where
    F: FnOnce(&mut dyn Write) -> io::Result<()>,
{
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the file has no folder"))?;
    fs::create_dir_all(folder)?;
    let temporary = temporary_path(path)?;
    let result =
        write_temporary(&temporary, secret, write).and_then(|()| fs::rename(&temporary, path));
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

fn write_temporary<F>(temporary: &Path, secret: bool, write: F) -> io::Result<()>
where
    F: FnOnce(&mut dyn Write) -> io::Result<()>,
{
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    if secret {
        // One left from before keeps its rights, so it must not be used.
        let _ = fs::remove_file(temporary);
        options.create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    let file = options.open(temporary)?;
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

#[cfg(test)]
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
}

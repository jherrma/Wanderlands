//! World making never reads the clock (`specification/WORLD.md`, "Seeds and
//! generation": generation depends only on the seed and the game version;
//! AGENTS.md rule 27). The clock cannot be observed from a test, so this test
//! checks the source: no file of the world generation code names a clock of the standard
//! library or of the engine.

use std::fs;
use std::path::{Path, PathBuf};

/// Names of the clocks available to the game: the standard library's and the
/// engine's time sources.
const CLOCK_NAMES: [&str; 6] = [
    "SystemTime",
    "UNIX_EPOCH",
    "Instant",
    "Time<",
    "Res<Time",
    "chrono",
];

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_world_code_names_a_clock() {
    let world = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("worldgen");
    let mut files = Vec::new();
    rust_files(&world, &mut files);
    assert!(
        !files.is_empty(),
        "the world generation code is in {}",
        world.display()
    );

    for file in files {
        let source = fs::read_to_string(&file).unwrap_or_default();
        for clock in CLOCK_NAMES {
            assert!(
                !source.contains(clock),
                "{} names the clock {clock:?}; world making must not read the clock",
                file.display()
            );
        }
    }
}

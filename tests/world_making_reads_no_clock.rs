//! World making never reads the clock (`specification/WORLD.md`, "Seeds and
//! generation": generation depends only on the seed and the game version;
//! AGENTS.md rule 27). The clock cannot be observed from a test, so this test
//! checks the source: no file of the world generation code names a clock of the standard
//! library, of the engine, of the browser or of a date and time crate. The
//! checker is tested against known clock reads, so it cannot go quiet unseen.

use std::fs;
use std::path::{Path, PathBuf};

/// Identifiers that name a clock: the standard library's, the engine's
/// (`Time` in any form: `&Time`, `ResMut<Time>`, `Time::<Real>`,
/// `resource::<Time>()`), the browser's (`performance`) and the date and time
/// crates'.
const CLOCK_NAMES: [&str; 9] = [
    "SystemTime",
    "UNIX_EPOCH",
    "Instant",
    "Time",
    "chrono",
    "performance",
    "now_utc",
    "now_local",
    "OffsetDateTime",
];

/// Clocks that are only a path of two identifiers (`Date::now()` of the
/// browser's script engine, however the path is spaced or prefixed).
const CLOCK_PATHS: [(&str, &str); 1] = [("Date", "now")];

/// The ways `source` reads a clock: every whole identifier in `CLOCK_NAMES` and
/// every adjacent pair of identifiers in `CLOCK_PATHS`.
fn clock_reads(source: &str) -> Vec<String> {
    let words: Vec<&str> = source
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .collect();
    let mut reads: Vec<String> = words
        .iter()
        .filter(|word| CLOCK_NAMES.contains(word))
        .map(|word| (*word).to_string())
        .collect();
    for pair in words.windows(2) {
        if CLOCK_PATHS.contains(&(pair[0], pair[1])) {
            reads.push(format!("{}::{}", pair[0], pair[1]));
        }
    }
    reads
}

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
        let reads = clock_reads(&source);
        assert!(
            reads.is_empty(),
            "{} reads the clock through {reads:?}; world making must not read the clock",
            file.display()
        );
    }
}

#[test]
fn the_check_catches_known_ways_to_read_a_clock() {
    let known = [
        "fn place(time: &Time) -> f32 { time.elapsed_secs() }",
        "fn place(time: ResMut<Time>) {}",
        "let t = world.resource::<Time>();",
        "let t = Time::<Real>::default();",
        "fn place(time: Res<Time>) {}",
        "let t = std::time::SystemTime::now();",
        "let t = std::time::Instant::now();",
        "let t = SystemTime::UNIX_EPOCH;",
        "let t = js_sys::Date::now();",
        "let t = js_sys::Date :: now();",
        "let t = web_sys::window().unwrap().performance().unwrap().now();",
        "let t = time::OffsetDateTime::now_utc();",
        "let t = time::OffsetDateTime::now_local();",
        "let t = chrono::Utc::now();",
    ];
    for source in known {
        assert!(
            !clock_reads(source).is_empty(),
            "the check misses the clock read {source:?}"
        );
    }
}

#[test]
fn the_check_passes_code_that_reads_no_clock() {
    let clean = "fn stream(seed: u64, name: &str) -> u64 { seed ^ name.len() as u64 }
                 // a timeline of the new state, now and later
                 let timer_count = 3;";
    assert_eq!(clock_reads(clean), Vec::<String>::new());
}

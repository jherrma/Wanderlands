//! Loading mods at run time (issue 777, a spike): every `.lua` file in the `mods` folder of the
//! data folder is a definition script that adds items, blocks and crafting recipes to the base
//! game (`super::content`). Nothing of a mod is compiled into the game.
//!
//! For now this is the one place scripts load from besides the tests (`AGENTS.md` rule 49 defers
//! loading them from packs). A mod that fails is reported with its file's name and left out; the
//! game starts with the rest.

use std::fs;
use std::path::Path;

use bevy::log::{error, info};
use bevy::prelude::*;

use super::ScriptError;
use super::content::{self, Content, ScriptSource};
use crate::storage::DataFolder;

/// The folder of mods, inside the data folder.
pub const MODS_FOLDER: &str = "mods";

/// The most mod files that load; the rest are reported and left out.
pub const MAX_MOD_FILES: usize = 100;

/// The largest mod file that loads, in bytes.
pub const MAX_MOD_BYTES: u64 = 256 * 1024;

/// The base game's content with the mods in `folder` added, and what went wrong on the way.
/// A folder that does not exist has no mods. Files load in the order of their names.
pub fn load_mods(folder: &Path) -> (Content, Vec<ScriptError>) {
    let mut errors = Vec::new();
    let mut files: Vec<_> = match fs::read_dir(folder) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "lua"))
            .collect(),
        Err(_) => Vec::new(),
    };
    files.sort();
    if files.len() > MAX_MOD_FILES {
        errors.push(ScriptError::new(
            MODS_FOLDER,
            format!("more than {MAX_MOD_FILES} mod files; the rest are left out"),
        ));
        files.truncate(MAX_MOD_FILES);
    }
    let mut scripts: Vec<ScriptSource> = Vec::new();
    for path in files {
        let name = path.file_name().map_or_else(String::new, |name| {
            format!("{MODS_FOLDER}/{}", name.to_string_lossy())
        });
        let too_big = fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_MOD_BYTES);
        if too_big {
            errors.push(ScriptError::new(
                &name,
                format!("larger than {MAX_MOD_BYTES} bytes"),
            ));
            continue;
        }
        match fs::read_to_string(&path) {
            Ok(source) => scripts.push((name, source)),
            Err(problem) => errors.push(ScriptError::new(&name, problem)),
        }
    }
    let (content, more) = content::core().extended(&scripts);
    errors.extend(more);
    (content, errors)
}

/// Loads the mods when the game starts and makes the result the content the game runs with.
pub struct ScriptingPlugin;

impl Plugin for ScriptingPlugin {
    fn build(&self, app: &mut App) {
        let Some(folder) = app
            .world()
            .get_resource::<DataFolder>()
            .and_then(DataFolder::folder)
            .map(|folder| folder.join(MODS_FOLDER))
        else {
            return;
        };
        if !folder.is_dir() {
            return;
        }
        let (content, errors) = load_mods(&folder);
        for problem in &errors {
            error!("{problem}");
        }
        let added = content.recipes().len() - content::core().recipes().len();
        info!(
            "loaded the mods in {}: {added} recipes, {} items, {} blocks added",
            folder.display(),
            content.items().len() - content::core().items().len(),
            content.blocks().len() - content::core().blocks().len(),
        );
        content::install(content);
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]

    use std::path::PathBuf;

    use super::*;
    use crate::crafting::recipes::{Grid, Item, craft_in};

    /// A new, empty folder of its own for one test.
    fn folder(test: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("wanderlands-mods-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the folder can be made");
        folder
    }

    #[test]
    fn a_folder_without_mods_gives_the_base_game() {
        let missing = std::env::temp_dir().join("wanderlands-mods-there-is-no-such-folder");
        let (content, errors) = load_mods(&missing);
        assert!(errors.is_empty());
        assert_eq!(content.recipes().len(), content::core().recipes().len());
    }

    #[test]
    fn recipes_from_files_outside_the_game_load_at_run_time() {
        // issue 777: a recipe added outside the game's source, loaded while the program runs.
        let folder = folder("outside");
        fs::write(
            folder.join("sticky.lua"),
            r#"item { id = "sticky:item:glue" }
               recipe { pattern = { "S", "S" }, keys = { S = "wanderlands:item:string" },
                        output = "sticky:item:glue", count = 3 }"#,
        )
        .expect("the file can be written");
        fs::write(folder.join("notes.txt"), "not a script").expect("the file can be written");
        let (content, errors) = load_mods(&folder);
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(errors, vec![]);
        let mut grid = Grid::inventory();
        assert!(grid.put(0, 0, Some(Item::plain("wanderlands:item:string"))));
        assert!(grid.put(0, 1, Some(Item::plain("wanderlands:item:string"))));
        assert_eq!(
            craft_in(&content, &grid),
            Some((Item::plain("sticky:item:glue"), 3))
        );
        assert_eq!(
            craft_in(content::core(), &grid),
            None,
            "the base game does not make it: the mod does"
        );
    }

    #[test]
    fn the_example_mod_of_the_repository_loads_and_adds_its_recipes() {
        let (content, errors) =
            load_mods(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mods"));
        assert_eq!(errors, vec![]);
        assert!(content.block("ruby_mod:block:ruby_block").is_some());
        let mut grid = Grid::workbench();
        assert!(grid.put(1, 1, Some(Item::plain("wanderlands:item:cobblestone"))));
        assert!(grid.put(1, 2, Some(Item::plain("wanderlands:item:stick"))));
        assert_eq!(
            craft_in(&content, &grid),
            Some((Item::plain("ruby_mod:item:ruby"), 2))
        );
        let mut bone = Grid::inventory();
        assert!(bone.put(0, 0, Some(Item::plain("wanderlands:item:bone"))));
        assert_eq!(
            craft_in(&content, &bone),
            Some((Item::plain("wanderlands:item:bonemeal"), 2)),
            "the mod's recipe replaces the base game's, which it names"
        );
    }

    #[test]
    fn a_broken_file_is_named_and_the_other_files_still_load() {
        let folder = folder("broken");
        fs::write(folder.join("a_broken.lua"), "item {").expect("the file can be written");
        fs::write(
            folder.join("b_good.lua"),
            r#"item { id = "good:item:thing" }"#,
        )
        .expect("the file can be written");
        let (content, errors) = load_mods(&folder);
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].script, "mods/a_broken.lua",
            "the error names the file"
        );
        assert!(
            content
                .items()
                .iter()
                .any(|item| item.id == "good:item:thing")
        );
    }

    #[test]
    fn a_file_that_is_too_big_is_left_out_and_reported() {
        let folder = folder("big");
        let filler = " ".repeat(usize::try_from(MAX_MOD_BYTES).expect("fits") + 1);
        fs::write(folder.join("big.lua"), filler).expect("the file can be written");
        let (_, errors) = load_mods(&folder);
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].script, "mods/big.lua");
    }
}

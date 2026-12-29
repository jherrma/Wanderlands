//! Loading mods at run time (issue 777, a spike): every `.lua` file in the `mods` folder of the
//! data folder is a definition script that adds items, blocks and crafting recipes to the base
//! game (`crate::scripting::content`). Nothing of a mod is compiled into the game.
//!
//! What the mods add belongs to a world (`specification/PACKS.md`, Worlds): they are read when a
//! world opens, before anything of it is made or loaded, and when the player leaves it the base
//! game is all that is there. A new world uses every mod that is in the folder, and its save lists
//! them ([`WorldPacks`]); from then on it uses those and no others. In the world of a server the
//! player's game uses the mods the server names and no others, and only if each is in the folder as
//! the server has it (`PROTOCOL.md`, Packs and scripts). It never fetches one.
//!
//! For now this is the one place scripts load from besides the tests; loading them from packs is
//! deferred (`TOOLS.md`, Scripting). A mod that fails is reported with its file's name and left out; the
//! world opens with the rest. A mod is named by its file's name without `.lua`.
//!
//! The scripts are held to the script memory setting (`specification/MENUS.md`, Settings): the
//! plugin sets the game's [`ScriptMemory`] from the settings before the mods load, and again as
//! soon as the player changes the setting, for every script loaded afterwards. A script that is
//! stopped or left out, of a mod or of the base game, is told to the player in the message area
//! (`specification/MENUS.md`, Messages; [`stopped_message`]).

use std::fs;
use std::path::{Path, PathBuf};

use bevy::ecs::system::SystemParam;
use bevy::log::{error, info};
use bevy::prelude::*;

use crate::app_state::AppState;
use crate::messages::MessageLog;
use crate::protocol::{List, Pack, Text, digest_of};
use crate::save::{UsedPack, WorldPacks};
use crate::scripting::content::{self, Content, ScriptSource};
use crate::scripting::stopped::{MODS_FOLDER, mod_of, stopped_message};
use crate::scripting::{ScriptError, ScriptMemory, ScriptMemoryInUse, bytes};
use crate::settings::Settings;
use crate::storage::DataFolder;
use crate::world::streaming::WorldOpens;

/// The most mods of a world (`game-mechanics/PACKS.md`); the rest are reported and left out.
pub const MAX_MOD_FILES: usize = 64;

/// The largest mod file that loads, in bytes.
pub const MAX_MOD_BYTES: u64 = 256 * 1024;

/// The base game's content with the mods in `folder` added, and what went wrong on the way.
/// A folder that does not exist has no mods. Files load in the order of their names, within the
/// game's script memory.
pub fn load_mods(folder: &Path) -> (Content, Vec<ScriptError>) {
    load_mods_within(ScriptMemory::game(), folder)
}

/// Like [`load_mods`], within the script memory `memory`.
pub fn load_mods_within(memory: &ScriptMemory, folder: &Path) -> (Content, Vec<ScriptError>) {
    let (scripts, mut errors) = read_mods(folder, |_| true);
    let (content, more) = content::core().extended_within(memory, &scripts);
    errors.extend(more);
    (content, errors)
}

/// The scripts of the mods in `folder` that are `wanted` by name, in the order of their names, and
/// which files are left out.
fn read_mods(
    folder: &Path,
    wanted: impl Fn(&str) -> bool,
) -> (Vec<ScriptSource>, Vec<ScriptError>) {
    let mut errors = Vec::new();
    let mut files: Vec<_> = match fs::read_dir(folder) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "lua"))
            .filter(|path| mod_of(&script_name(path)).is_some_and(&wanted))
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
        let name = script_name(&path);
        // Names that are no proper text can read as the same.
        if scripts.iter().any(|(other, _)| *other == name) {
            errors.push(ScriptError::new(&name, "another mod has the same name"));
            continue;
        }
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
    (scripts, errors)
}

/// What the script in the file `path` is called.
fn script_name(path: &Path) -> String {
    let file = path.file_name().unwrap_or_default();
    format!("{MODS_FOLDER}/{}", file.to_string_lossy())
}

/// The mods of the open world, as its guests are told of them.
#[derive(Resource, Default)]
pub struct PacksInUse(pub List<Pack, MAX_MOD_FILES>);

/// How a world remembers the mod `script`: until packs have a format, it is its name and what is
/// in it (`PROTOCOL.md`, Packs and scripts).
fn used((name, source): &ScriptSource) -> UsedPack {
    let digest = digest_of(source.as_bytes());
    UsedPack {
        id: mod_of(name).unwrap_or(name).to_owned(),
        version: digest.iter().map(|byte| format!("{byte:02x}")).collect(),
    }
}

/// How a guest is told of the mod `script`.
fn pack_of(script: &ScriptSource) -> Pack {
    let UsedPack { id, version } = used(script);
    Pack {
        id: Text::new(&id).unwrap_or_default(),
        version: Text::new(&version).unwrap_or_default(),
        name: Text::new(&id).unwrap_or_default(),
        author: default(),
        licence: default(),
        has_scripts: true,
        digest: digest_of(script.1.as_bytes()),
    }
}

/// Those of `packs` that the player does not have as the world was saved with them.
pub fn lacking(folder: &DataFolder, packs: &WorldPacks) -> Vec<(UsedPack, Here)> {
    let folder = folder.folder().map(|folder| folder.join(MODS_FOLDER));
    let (scripts, unread) =
        folder.map_or_else(default, |folder| read_mods(&folder, |id| packs.lists(id)));
    let own: Vec<_> = scripts.iter().map(used).collect();
    let state = |pack: &UsedPack| {
        let same = own
            .iter()
            .find(|own| own.id == pack.id)
            .map(|own| own == pack);
        Here::of(&pack.id, same, &unread)
    };
    let states = packs.0.iter().map(|pack| (pack.clone(), state(pack)));
    states.filter(|(_, here)| *here != Here::Same).collect()
}

/// A pack of a server, as the player reads of it when they cannot join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerPack {
    pub name: String,
    pub version: String,
    pub author: String,
    pub licence: String,
    pub has_scripts: bool,
    pub here: Here,
}

/// Whether the player has a pack of a server or of a saved world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Here {
    Same,
    Differs,
    Missing,
}

impl Here {
    /// How the mod `id` is here: `same` says whether the one that was read is the same, `unread`
    /// which could not be read.
    fn of(id: &str, same: Option<bool>, unread: &[ScriptError]) -> Self {
        match same {
            Some(true) => Self::Same,
            Some(false) => Self::Differs,
            // It is here, but too large or not readable.
            None if unread.iter().any(|it| mod_of(&it.script) == Some(id)) => Self::Differs,
            None => Self::Missing,
        }
    }
}

impl ServerPack {
    fn new(pack: &Pack, here: Here) -> Self {
        let text = |text: &str| text.replace(char::is_control, " ");
        Self {
            name: text(pack.name.as_str()),
            version: text(pack.version.as_str()),
            author: text(pack.author.as_str()),
            licence: text(pack.licence.as_str()),
            has_scripts: pack.has_scripts,
            here,
        }
    }
}

/// The content of every set of mods a world was opened with since the game started. What a script
/// defines is kept for as long as the program runs, so a set that comes again must not be made
/// again, or every opening of a world would take more memory.
#[derive(Resource, Default)]
struct ContentSoFar(Vec<ContentOfMods>);

struct ContentOfMods {
    scripts: Vec<ScriptSource>,
    /// The script memory they were loaded within: with more, one that was stopped may load.
    memory: usize,
    content: &'static Content,
    errors: Vec<ScriptError>,
}

impl ContentSoFar {
    /// The base game's content with the mods `scripts` added, and which of them failed.
    fn with(&mut self, scripts: Vec<ScriptSource>, memory: &ScriptMemory) -> &ContentOfMods {
        let limit = memory.limit();
        let known = |of: &ContentOfMods| of.memory == limit && of.scripts == scripts;
        let at = self.0.iter().position(known).unwrap_or_else(|| {
            let (content, errors) = content::core().extended_within(memory, &scripts);
            self.0.push(ContentOfMods {
                scripts,
                memory: limit,
                content: Box::leak(Box::new(content)),
                errors,
            });
            self.0.len() - 1
        });
        &self.0[at]
    }
}

/// The mods on this computer and what takes them into the game.
#[derive(SystemParam)]
pub struct Mods<'w> {
    folder: Option<Res<'w, DataFolder>>,
    memory: Res<'w, ScriptMemoryInUse>,
    so_far: ResMut<'w, ContentSoFar>,
}

impl Mods<'_> {
    /// The folder of the mods, if there is one.
    fn folder(&self) -> Option<PathBuf> {
        let folder = self.folder.as_ref()?.folder()?.join(MODS_FOLDER);
        folder.is_dir().then_some(folder)
    }

    /// Gives the game the content of a server that uses `packs`, and which of them failed here. If
    /// the player does not have each as the server has it, nothing is loaded; the error then says
    /// of every pack whether they do.
    pub fn use_packs(&mut self, packs: &[Pack]) -> Result<Vec<ScriptError>, Vec<ServerPack>> {
        // What was compared is what runs: no file is read again.
        let named = |name: &str| packs.iter().any(|pack| pack.id.as_str() == name);
        let folder = self.folder();
        let (here, unread) = folder.map_or_else(default, |folder| read_mods(&folder, named));
        let here: Vec<_> = (here.into_iter())
            .map(|script| (pack_of(&script), script))
            .collect();
        let found = |pack: &Pack| here.iter().find(|(own, _)| own.id == pack.id);
        let state = |pack: &Pack| {
            let same =
                |(own, _): &(Pack, _)| (&own.version, own.digest) == (&pack.version, pack.digest);
            Here::of(pack.id.as_str(), found(pack).map(same), &unread)
        };
        if packs.iter().any(|pack| state(pack) != Here::Same) {
            let marked = packs.iter().map(|pack| ServerPack::new(pack, state(pack)));
            return Err(marked.collect());
        }
        let scripts = packs.iter().filter_map(found);
        let scripts = scripts.map(|(_, script)| script.clone()).collect();
        let of_mods = self.so_far.with(scripts, &self.memory.0);
        content::install(of_mods.content);
        Ok(of_mods.errors.clone())
    }
}

/// Gives the world that opens its content: the base game's with the mods it lists. A new world, and
/// one saved before worlds listed their mods, now lists all in the mods folder. The player is told
/// of each that is left out.
fn give_content(
    _: On<WorldOpens>,
    mut commands: Commands,
    listed: Option<Res<WorldPacks>>,
    mut mods: Mods,
    mut in_use: ResMut<PacksInUse>,
    mut log: ResMut<MessageLog>,
) {
    let Some(folder) = mods.folder() else {
        commands.init_resource::<WorldPacks>();
        content::install(content::core());
        return;
    };
    let listed = listed.as_deref();
    let (scripts, unread) = read_mods(&folder, |id| listed.is_none_or(|it| it.lists(id)));
    let mut now: Vec<_> = scripts.iter().map(used).collect();
    if let Some(listed) = listed {
        // One that is missing stays listed, for when it is back.
        let missing = |it: &&UsedPack| !now.iter().any(|own| own.id == it.id);
        let missing: Vec<_> = listed.0.iter().filter(missing).cloned().collect();
        now.extend(missing);
    }
    commands.insert_resource(WorldPacks(now));
    in_use.0 = List::new(scripts.iter().map(pack_of).collect()).unwrap_or_default();
    let of_mods = mods.so_far.with(scripts, &mods.memory.0);
    let (content, core) = (of_mods.content, content::core());
    content::install(content);
    info!(
        "the world opens with the mods in {}: {} recipes, {} items, {} blocks and {} creatures, \
         those of the base game being {}, {}, {} and {}",
        folder.display(),
        content.recipes().len(),
        content.items().len(),
        content.blocks().len(),
        content.creatures().len(),
        core.recipes().len(),
        core.items().len(),
        core.blocks().len(),
        core.creatures().len(),
    );
    for problem in unread.iter().chain(&of_mods.errors) {
        error!("{problem}");
        log.post(stopped_message(problem));
    }
}

/// Takes the content of the world the player left away. This is done once the world is gone: what
/// ends with it may still ask for its kinds.
fn take_content_away(mut in_use: ResMut<PacksInUse>) {
    *in_use = default();
    content::install(content::core());
}

/// Holds the scripts to the script memory the settings ask for.
fn apply_script_memory(settings: Res<Settings>, memory: Res<ScriptMemoryInUse>) {
    if settings.is_changed() {
        memory.0.set_limit(bytes(settings.script_memory_bytes()));
    }
}

/// Loads the mods of a world when it opens and takes what they added away when the player leaves
/// it. The scripts are held to the script memory of the settings, which the settings plugin, added
/// before this one, reads; a change to the setting applies at once.
pub struct ModsPlugin;

impl Plugin for ModsPlugin {
    fn build(&self, app: &mut App) {
        let memory = app
            .world_mut()
            .get_resource_or_init::<ScriptMemoryInUse>()
            .0
            .clone();
        if let Some(settings) = app.world().get_resource::<Settings>() {
            memory.set_limit(bytes(settings.script_memory_bytes()));
        }
        app.init_resource::<ContentSoFar>()
            .init_resource::<PacksInUse>()
            .add_observer(give_content)
            .add_systems(OnEnter(AppState::MainMenu), take_content_away)
            .add_systems(
                Last,
                apply_script_memory.run_if(resource_exists::<Settings>),
            );
        let mut log = app.world_mut().get_resource_or_init::<MessageLog>();
        for error in content::core_errors() {
            log.post(stopped_message(error));
        }
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]

    use super::*;
    use crate::crafting::recipes::{Grid, Item, craft_in};
    use crate::scripting::Stop;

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
    #[cfg(target_os = "linux")]
    fn two_files_that_read_as_the_same_name_do_not_both_count() {
        // specification/PACKS.md, Every pack: no two packs count under the same id.
        use std::os::unix::ffi::OsStrExt;
        let folder = folder("same-name");
        for (file, item) in [(b"a\xfe.lua", "one"), (b"a\xff.lua", "two")] {
            let source = format!(r#"item {{ id = "good:item:{item}" }}"#);
            fs::write(folder.join(std::ffi::OsStr::from_bytes(file)), source)
                .expect("the file can be written");
        }
        let (scripts, errors) = read_mods(&folder, |_| true);
        let _ = fs::remove_dir_all(&folder);
        assert_eq!((scripts.len(), errors.len()), (1, 1), "{errors:?}");
    }

    #[test]
    fn a_mod_that_uses_the_power_sign_is_left_out_with_its_name_the_line_and_what_to_use() {
        // Issue #1248.
        let folder = folder("power");
        fs::write(folder.join("a_power.lua"), "-- strong\nlocal a = 2 ^ 3")
            .expect("the file can be written");
        fs::write(
            folder.join("b_good.lua"),
            r#"item { id = "good:item:thing" }"#,
        )
        .expect("the file can be written");
        let (content, errors) = load_mods(&folder);
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].script, "mods/a_power.lua");
        for part in ["line 2", "^", "math.pow"] {
            assert!(errors[0].message.contains(part), "{part}: {}", errors[0]);
        }
        let mut items = content.items().iter();
        assert!(items.any(|item| item.id == "good:item:thing"));
    }

    #[test]
    fn a_mod_over_the_script_memory_is_stopped_and_named_and_the_other_mods_still_load() {
        // specification/MENUS.md, Settings and Messages: the message names the mod, says the
        // scripts ran out of script memory and that the setting can raise the limit, and the
        // rest of the game keeps running.
        let folder = folder("over-memory");
        fs::write(
            folder.join("a_hog.lua"),
            crate::scripting::tests::fixture("memory_hog"),
        )
        .expect("the file can be written");
        fs::write(
            folder.join("b_good.lua"),
            r#"item { id = "good:item:thing" }"#,
        )
        .expect("the file can be written");
        let (content, errors) = load_mods_within(&crate::scripting::tests::memory_of(16), &folder);
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].stop, Stop::OutOfMemory);
        let message = stopped_message(&errors[0]);
        for wanted in [
            "\"a_hog\"",
            "script memory",
            "setting",
            "rest of the game keeps running",
        ] {
            assert!(message.contains(wanted), "{wanted:?} in {message:?}");
        }
        assert!(
            content
                .items()
                .iter()
                .any(|item| item.id == "good:item:thing"),
            "the other mod still loads"
        );
    }

    #[test]
    fn a_change_of_the_script_memory_setting_applies_at_once_to_scripts_loaded_afterwards() {
        use crate::scripting::Script;
        use crate::scripting::tests::{keeping, memory_of};
        // specification/MENUS.md, Settings: a change applies at once.
        let memory = memory_of(1);
        let mut settings = Settings::default();
        settings.set_script_memory(32);
        let mut app = App::new();
        app.insert_resource(ScriptMemoryInUse(memory.clone()))
            .insert_resource(settings)
            .insert_resource(DataFolder::Unusable {
                folder: None,
                reason: "test".into(),
            })
            .add_plugins(ModsPlugin);
        app.update();
        let load = || Script::load_within(&memory, "forty", &keeping(40), |_| Ok(())).err();
        assert_eq!(
            load().map(|error| error.stop),
            Some(Stop::OutOfMemory),
            "40 MiB do not fit in 32"
        );
        app.world_mut()
            .resource_mut::<Settings>()
            .set_script_memory(64);
        app.update();
        assert_eq!(load(), None, "40 MiB fit in 64, without a restart");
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

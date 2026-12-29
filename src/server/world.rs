//! The world of a server: the saved one that its settings name, or a new one.

use bevy::prelude::*;

use super::settings::ServerSettings;
use crate::app_state::{AppState, SharedWorld};
use crate::difficulty::Difficulty;
use crate::mods::{Here, lacking};
use crate::save::{OpeningWorld, UsedPack, WorldPacks, open_saved_world};
use crate::storage::DataFolder;
use crate::world::new_world::NewWorldSettings;

/// The saved world in `folder` whose id or name is `wanted`, if there is one.
fn find(folder: &DataFolder, wanted: &str) -> Result<Option<OpeningWorld>, String> {
    let ids = folder
        .saved_world_ids()
        .map_err(|error| error.to_string())?;
    let open = |id| open_saved_world(folder, id).map_err(|error| format!("world {id}: {error}"));
    if let Some(id) = ids.iter().find(|id| id.to_string() == wanted) {
        return open(*id).map(Some);
    }
    let mut found = None;
    for id in ids {
        // One that cannot be read may be the wanted one: no new world takes its place.
        let world = open(id)?;
        if world.metadata().settings.name != wanted {
            continue;
        }
        if found.is_some() {
            let problem = "world: several saved worlds have this name. Use the id of one, which \
                           is the name of its file";
            return Err(problem.to_owned());
        }
        found = Some(world);
    }
    Ok(found)
}

/// The mods that the settings name, if all of them are there.
fn packs(folder: &DataFolder, names: &[String]) -> Result<WorldPacks, String> {
    let named = names.iter().map(|name| UsedPack {
        id: name.clone(),
        version: String::new(),
    });
    let packs = WorldPacks(named.collect());
    let missing = lacking(folder, &packs).into_iter();
    let missing = missing.filter(|(_, here)| *here == Here::Missing);
    let missing: Vec<_> = missing.map(|(pack, _)| format!("{:?}", pack.id)).collect();
    if missing.is_empty() {
        return Ok(packs);
    }
    let missing = missing.join(", ");
    Err(format!("packs: not in the mods folder: {missing}"))
}

/// Opens the world the `settings` name, or makes it. Says whether it is new.
pub(super) fn open(world: &mut World, settings: &ServerSettings) -> Result<bool, String> {
    let folder = world.resource::<DataFolder>().clone();
    if let DataFolder::Unusable { reason, .. } = folder {
        return Err(reason);
    }
    let packs = packs(&folder, &settings.packs)?;
    let saved = find(&folder, &settings.world)?;
    let is_new = saved.is_none();
    world.insert_resource(settings.distances);
    world.insert_resource(SharedWorld::Empty);
    let Some(mut saved) = saved else {
        world.insert_resource(packs);
        world.insert_resource(NewWorldSettings {
            name: Some(settings.world.clone()),
            seed: settings.seed,
            game_mode: settings.game_mode,
            difficulty: settings.difficulty.unwrap_or_default(),
        });
        world.insert_resource(NextState::Pending(AppState::InGame));
        return Ok(is_new);
    };
    if let Some(notice) = saved.notice() {
        let version = &notice.save_format;
        return Err(format!(
            "world: a newer game has saved it, in the format {version}"
        ));
    }
    if !saved.damage().is_empty() {
        warn!("parts of the world are damaged: {:?}", saved.damage());
    }
    for pack in saved.use_packs(packs) {
        warn!("the world was saved with the mod {pack:?}, which the setting packs does not name");
    }
    saved.enter(world);
    if let Some(difficulty) = settings.difficulty {
        world.insert_resource::<Difficulty>(difficulty);
    }
    Ok(is_new)
}

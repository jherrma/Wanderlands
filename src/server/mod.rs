//! The dedicated server (`specification/SERVER.md`): a world that others join and nobody
//! plays at this computer. It is the host of `crate::multiplayer` with settings from a file
//! in place of the menus and a console, and saves by itself.

pub mod console;
mod saving;
pub mod settings;
mod starting;
mod world;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::messages::MessageLog;
use crate::multiplayer::certificate::Certificate;
use crate::multiplayer::discovery::DiscoveryPlugin;
use crate::multiplayer::host::{self, Host};
use crate::multiplayer::sign_in::accounts::Accounts;
use crate::storage::DataFolder;
use console::{BansFile, Typed};
use saving::Saving;
use settings::{SETTINGS_FILE, ServerSettings};

/// The file of the banned names at the top of the data folder.
const BANS_FILE: &str = "banned_players.json";
/// The file of the accounts beside it.
const ACCOUNTS_FILE: &str = "accounts.json";

/// Set when the computer wants the server to stop.
#[derive(Resource, Clone, Default)]
struct Stop(Arc<AtomicBool>);

/// Makes `app`, which has the rules of the game and what saves and joins worlds, a server
/// with the settings in its data folder. The error is what its owner has to know.
pub fn start(app: &mut App) -> Result<(), String> {
    let folder = match app.world().resource::<DataFolder>() {
        DataFolder::Ready(folder) => folder.clone(),
        DataFolder::Unusable { reason, .. } => return Err(reason.clone()),
    };
    let mut settings = ServerSettings::read_from(&folder.join(SETTINGS_FILE))?;
    let bans = BansFile(folder.join(BANS_FILE));
    settings.entry.banned = bans.read()?;
    if let Some(sign_in) = &mut settings.entry.sign_in {
        sign_in.accounts = Accounts::kept_in(folder.join(ACCOUNTS_FILE))?;
    }
    let is_new = world::open(app.world_mut(), &settings)?;
    if settings.on_local_network {
        app.add_plugins(DiscoveryPlugin);
    }
    app.insert_resource(Saving::new(settings.save_interval, is_new))
        .insert_resource(settings)
        .insert_resource(bans)
        .init_resource::<Stop>()
        .add_systems(OnEnter(AppState::InGame), open_door)
        .add_systems(
            Update,
            (
                saving::save.run_if(resource_exists::<Host>),
                show_news,
                console::listen,
                stop,
            ),
        )
        .add_systems(
            Last,
            saving::save_at_the_end
                .before(host::end)
                .run_if(on_message::<AppExit>)
                .run_if(resource_exists::<Host>),
        );
    Ok(())
}

/// Obeys what is typed, and stops the server in order when the terminal or the system asks
/// its program to end.
pub fn listen(app: &mut App) {
    match Typed::listen() {
        Ok(typed) => _ = app.insert_resource(typed),
        Err(error) => warn!("the server takes no orders: {error}"),
    }
    let Some(Stop(stop)) = app.world().get_resource().cloned() else {
        return;
    };
    if let Err(error) = ctrlc::set_handler(move || stop.store(true, Ordering::Relaxed)) {
        warn!("the server cannot be asked to stop: {error}");
    }
}

fn stop(stop: Res<Stop>, mut exit: MessageWriter<AppExit>) {
    if stop.0.load(Ordering::Relaxed) {
        exit.write(AppExit::Success);
    }
}

/// Lets others in, once the world and what its mods add are there.
fn open_door(
    mut commands: Commands,
    mut settings: ResMut<ServerSettings>,
    folder: Res<DataFolder>,
    mut exit: MessageWriter<AppExit>,
) {
    let certificate = folder.folder().map(Certificate::kept_in);
    let certificate = certificate.unwrap_or_else(Certificate::new);
    let (name, port) = (settings.name.clone(), settings.port);
    let entry = std::mem::take(&mut settings.entry);
    let certificate =
        certificate.map_err(|error| format!("the certificate of the server: {error}"));
    let host = certificate.and_then(|own| {
        let host = Host::serve(name, port, entry, &own);
        host.map_err(|error| format!("port: {port} cannot be used: {error}"))
    });
    match host {
        Ok(host) => {
            info!("players can join at port {port}; \"help\" lists the orders");
            if host.entry.sign_in.is_some() {
                let way_back = host.way_back();
                info!("the redirect address to register with a sign-in service is {way_back}");
            }
            commands.insert_resource(host);
        }
        Err(error) => {
            error!("{error}");
            exit.write(AppExit::error());
        }
    }
}

/// The owner reads what the game says to everybody, such as who comes and goes. What
/// players write is not shown, as the output may be kept as a log.
fn show_news(log: Res<MessageLog>, mut next: Local<u64>) {
    let new = log.messages().filter(|message| message.id >= *next);
    let last = new
        .inspect(|message| {
            if message.from.is_none() {
                info!("{}", message.text);
            }
        })
        .last();
    *next = last.map_or(*next, |message| message.id + 1);
}

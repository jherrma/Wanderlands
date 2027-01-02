//! The console of a server: its owner types an order and Enter (`specification/SERVER.md`).

use std::collections::BTreeSet;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, sync_channel};

use bevy::prelude::*;

use super::saving::Saving;
use crate::messages::MessageLog;
use crate::multiplayer::host::{Host, send_away};
use crate::player::username::Username;
use crate::protocol::{ChatText, ErrorCode};
use crate::storage::write_replacing;

/// The longest order that is read, in bytes.
const LONGEST: u64 = 4096;

const HELP: &str = "\
players          who is there
say TEXT         sends everybody a message
remove NAME      sends a player away, who can join again
ban NAME         sends a player away and keeps the name out
unban NAME       lets the name in again
bans             the banned names
save             saves the world
stop             saves the world and stops the server";

/// The orders that were typed.
#[derive(Resource)]
pub(super) struct Typed(Mutex<Receiver<String>>);

impl Typed {
    /// Listens to what is typed for as long as the program runs. A server whose input is
    /// closed gets no orders.
    pub fn listen() -> io::Result<Self> {
        let (sends, orders) = sync_channel(16);
        std::thread::Builder::new()
            .name("console".to_owned())
            .spawn(move || {
                let mut input = io::stdin().lock();
                loop {
                    let mut line = Vec::new();
                    let read = input.by_ref().take(LONGEST).read_until(b'\n', &mut line);
                    let line = String::from_utf8_lossy(&line).into_owned();
                    if !read.is_ok_and(|read| read > 0) || sends.send(line).is_err() {
                        return;
                    }
                }
            })?;
        Ok(Self(Mutex::new(orders)))
    }
}

/// Obeys what was typed.
pub(super) fn listen(world: &mut World) {
    let typed = world.get_resource::<Typed>();
    let typed = typed.and_then(|typed| typed.0.lock().ok()?.try_recv().ok());
    if let Some(line) = typed {
        let told = obey(world, &line);
        // The world goes on, and is saved, also when nobody can read this any more.
        _ = writeln!(io::stdout(), "{told}");
    }
}

/// Does what `line` orders. Gives what the owner reads.
pub fn obey(world: &mut World, line: &str) -> String {
    let line = line.trim();
    let (order, of) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let done = match (order, of.trim()) {
        ("players", "") => Ok(players(world)),
        ("say", text) => say(world, text),
        ("remove", name) => remove(world, name),
        ("ban", name) => ban(world, name),
        ("unban", name) => unban(world, name),
        ("bans", "") => Ok(banned(world)),
        ("save", "") => {
            world.resource_mut::<Saving>().due = true;
            Ok("saving".to_owned())
        }
        ("stop", "") => {
            world.write_message(AppExit::Success);
            Ok("stopping".to_owned())
        }
        ("help", _) => Ok(HELP.to_owned()),
        _ => Err("there is no such order; \"help\" lists them".to_owned()),
    };
    done.unwrap_or_else(|problem| problem)
}

fn players(world: &World) -> String {
    let host = world.get_resource::<Host>();
    let names = host.iter().flat_map(|host| host.players());
    let names: Vec<_> = names.map(|(name, _)| name.as_str()).collect();
    format!("{} here: {}", names.len(), names.join(", "))
}

fn say(world: &mut World, text: &str) -> Result<String, String> {
    let text = ChatText::new(text).filter(|_| !text.is_empty());
    let text = text.ok_or("a message has 1 to 256 characters")?;
    let host = world.get_resource::<Host>();
    let name = host.map_or_else(String::new, |host| host.name().to_owned());
    let mut log = world.resource_mut::<MessageLog>();
    log.post_for_everyone(format!("{name}: {}", text.as_str()));
    Ok("sent".to_owned())
}

fn username(name: &str) -> Result<Username, String> {
    Username::new(name).ok_or_else(|| format!("{name:?} is no username"))
}

/// The player who has one of `names` and is there or on the way in.
fn find(world: &World, names: &[String]) -> Option<Entity> {
    let mut players = world.get_resource::<Host>()?.players();
    players.find(|(it, _)| names.contains(&it.key()))?.1
}

/// All names of the player called `name`: with sign-in they may have more than one.
fn names_with(world: &World, name: &Username) -> Vec<String> {
    let host = world.get_resource::<Host>();
    host.map_or_else(Vec::new, |host| host.entry.names_with(name))
}

fn remove(world: &mut World, name: &str) -> Result<String, String> {
    let name = username(name)?;
    let player = find(world, &[name.key()]).ok_or("nobody of that name is here")?;
    send_away(world, player, ErrorCode::Kicked);
    Ok(format!("{} is removed", name.as_str()))
}

fn ban(world: &mut World, name: &str) -> Result<String, String> {
    let name = username(name)?;
    change_bans(world, |bans| bans.insert(name.key()))?;
    if let Some(player) = find(world, &names_with(world, &name)) {
        send_away(world, player, ErrorCode::Banned);
    }
    let host = world.get_resource_mut::<Host>();
    if let Some(sign_in) = host.and_then(|host| host.into_inner().entry.sign_in.as_mut()) {
        let signed_out = sign_in.accounts.sign_out_everywhere(&name.key());
        signed_out.map_err(|error| format!("the accounts cannot be kept: {error}"))?;
    }
    Ok(format!("{} is banned", name.as_str()))
}

fn unban(world: &mut World, name: &str) -> Result<String, String> {
    let name = username(name)?;
    let names = names_with(world, &name);
    let unban = |bans: &mut BTreeSet<String>| {
        let before = bans.len();
        bans.retain(|it| !names.contains(it));
        bans.len() < before
    };
    if !change_bans(world, unban)? {
        return Err(format!("{} is not banned", name.as_str()));
    }
    Ok(format!("{} may join again", name.as_str()))
}

fn banned(world: &World) -> String {
    let bans = world.get_resource::<Host>().map(|host| &host.entry.banned);
    let names: Vec<_> = bans.into_iter().flatten().map(String::as_str).collect();
    format!("{} banned: {}", names.len(), names.join(", "))
}

/// The file of the banned names, by [`Username::key`].
#[derive(Resource)]
pub(super) struct BansFile(pub PathBuf);

impl BansFile {
    /// The names in it; none if there is no file. One that cannot be read is an error, or
    /// everybody who is banned could come.
    pub fn read(&self) -> Result<BTreeSet<String>, String> {
        let bytes = match std::fs::read(&self.0) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(default()),
            Err(error) => return Err(format!("{}: {error}", self.0.display())),
        };
        let names = serde_json::from_slice::<Vec<String>>(&bytes);
        let names = names.map_err(|error| format!("{}: {error}", self.0.display()))?;
        let keys = names.iter().map(|name| Ok(username(name)?.key()));
        let keys: Result<_, String> = keys.collect();
        keys.map_err(|problem| format!("{}: {problem}", self.0.display()))
    }
}

/// Changes the banned names and keeps them. Gives what `change` gives.
fn change_bans(
    world: &mut World,
    change: impl FnOnce(&mut BTreeSet<String>) -> bool,
) -> Result<bool, String> {
    let host = world
        .get_resource::<Host>()
        .ok_or("the server is not open yet")?;
    let mut bans = host.entry.banned.clone();
    let changed = change(&mut bans);
    let file = &world.resource::<BansFile>().0;
    let written = serde_json::to_vec_pretty(&bans).map_err(io::Error::from);
    written
        .and_then(|bytes| write_replacing(file, |out| out.write_all(&bytes)))
        .map_err(|error| format!("{}: {error}", file.display()))?;
    world.resource_mut::<Host>().entry.banned = bans;
    Ok(changed)
}

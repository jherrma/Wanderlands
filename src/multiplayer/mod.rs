//! Playing in one world over the network (`PROTOCOL.md`): the connection
//! between a guest's game and the game that holds the world, how a guest joins
//! and how they leave.

pub mod address;
mod asks;
pub mod certificate;
mod deeds;
pub mod discovery;
pub mod entry;
mod forms;
pub mod host;
mod items;
mod land;
pub mod link;
pub mod network;
mod others;
pub mod query;
pub mod sign_in;
mod slots;
mod sounds;
pub mod visit;
mod walk;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

/// Both sides of playing over the network; a game can be either.
pub struct MultiplayerPlugin;

impl Plugin for MultiplayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((host::HostPlugin, visit::VisitPlugin));
    }
}

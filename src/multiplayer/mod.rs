//! Playing in one world over the network (`PROTOCOL.md`): the connection
//! between a guest's game and the game that holds the world, how a guest joins
//! and how they leave.

pub mod certificate;
mod forms;
pub mod host;
mod land;
pub mod link;
pub mod network;
mod others;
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

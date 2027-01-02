//! Signing in to a server through the browser (`PROTOCOL.md`, Sign-in).

pub mod service;

#[cfg(test)]
pub(super) mod mock;

use crate::protocol::hex_of;

/// Where the browser of a player whose game listens at `port` comes back to from a
/// sign-in for the server `server`. Each server has an address of its own, and the service
/// returns the browser only to the one the sign-in was begun with: so no server can pass
/// on the sign-in of another one.
pub(super) fn way_back(port: u16, server: &[u8; 16]) -> String {
    format!("http://127.0.0.1:{port}{}", path_of(server))
}

/// The path of [`way_back`].
pub(super) fn path_of(server: &[u8; 16]) -> String {
    format!("/{}", hex_of(server))
}

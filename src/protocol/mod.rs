//! The messages between a game and a server (`PROTOCOL.md`): what each holds,
//! how it is written as bytes, and how the bytes are read back and checked.
//! Nothing here sends anything or knows what a message does to the game.
//!
//! Whatever arrives may be damaged or hostile. A message is read only as what
//! the state of the connection allows, its length is checked before its bytes
//! are waited for, and every text, list and number is held to a limit by its
//! type ([`parts`]), so a message that was read is within all of them.

mod client;
mod codes;
mod land;
mod parts;
mod server;
mod values;
mod wire;

#[cfg(test)]
pub(crate) mod sample;
#[cfg(test)]
mod tests;

pub use client::*;
pub use codes::{DenyCode, Details, ErrorCode, Refused};
pub use land::{FluidAt, Land, PackedLand};
pub use parts::*;
pub use server::*;
pub use values::*;
pub use wire::{
    BadMessage, CLIENT_LIMIT, Channel, MOTION_LIMIT, SERVER_LIMIT, State, TooLarge, Wire, frame,
    read_frame, read_motion, write_motion,
};

/// The protocol version (`PROTOCOL.md`, Versions): 0 until the first release
/// with multiplayer.
pub const PROTOCOL_VERSION: u32 = 0;

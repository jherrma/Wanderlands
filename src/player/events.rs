//! What happens to the player that others may want to know of, such as what
//! makes it heard or shown.

use bevy::prelude::*;

/// What happened to `player`, or what they did.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerDid {
    pub player: Entity,
    pub event: PlayerEvent,
}

/// Something that happens to a player, or that they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerEvent {
    /// One bite while they eat.
    Bite,
    /// A tool or sword wears out and breaks in their hand.
    ToolBreaks,
    /// They pick up an item, or several at once.
    Pickup,
    /// Their eyes go under the water's surface.
    EyesUnder,
    /// Their eyes come back out of the water.
    EyesOut,
}

impl PlayerEvent {
    /// Every event of the player.
    pub const ALL: [PlayerEvent; 5] = [
        PlayerEvent::Bite,
        PlayerEvent::ToolBreaks,
        PlayerEvent::Pickup,
        PlayerEvent::EyesUnder,
        PlayerEvent::EyesOut,
    ];
}

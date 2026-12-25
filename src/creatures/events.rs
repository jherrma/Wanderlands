//! What creatures do that others may want to know of, such as what makes them
//! heard.

use bevy::prelude::*;

/// Something a creature does, or that happens to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureEvent {
    /// It calls, as it does now and then.
    Call,
    /// It is hurt.
    Hurt,
    /// It dies.
    Death,
    /// It strikes up close; only of the kinds that do.
    Strike,
    /// The cackler laughs before its blast.
    Laugh,
    /// The archer shoots an arrow.
    Shoot,
    /// The murkling chitters while it hunts.
    Chitter,
}

impl CreatureEvent {
    /// Every event of a creature.
    pub const ALL: [CreatureEvent; 7] = [
        CreatureEvent::Call,
        CreatureEvent::Hurt,
        CreatureEvent::Death,
        CreatureEvent::Strike,
        CreatureEvent::Laugh,
        CreatureEvent::Shoot,
        CreatureEvent::Chitter,
    ];
}

/// A creature did something, or something happened to it.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CreatureDid {
    /// The full id of its kind.
    pub kind: &'static str,
    pub event: CreatureEvent,
    /// Where it is, in blocks.
    pub at: Vec3,
}

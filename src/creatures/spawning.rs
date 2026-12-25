//! The numbers by which creatures appear and vanish (`specification/MOBS.md`,
//! Where and when creatures appear, Where creatures vanish;
//! `game-mechanics/CREATURES.md`; `game-mechanics/BIRDS.md`), as the scripts
//! define them (`data/scripts/core/creatures.lua`). Distances are in blocks and
//! times in ticks. What they are used for is in [`super::appearing`],
//! [`super::vanishing`] and [`super::birds`].

use crate::scripting::content::active;

/// The numbers. Of those with four values each is for one difficulty, peaceful
/// first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawning {
    /// Creatures appear farther than this from every player.
    pub too_near: f32,
    /// Around a player means within this many blocks of them.
    pub around: f32,
    /// The brightest light level in which a hostile creature appears.
    pub dark_enough: u8,
    /// One chunk in this many gets a group when it is first made.
    pub chunks_for_a_group: u32,
    /// One in this many friendly creatures that appear in the wild is young.
    pub young_one_in: u32,
    /// The ticks after which a new group may appear near a player.
    pub new_group_every: u32,
    /// With this many friendly creatures around a player no new group appears.
    pub enough_friendly: u32,
    /// The most hostile creatures around a player.
    pub most_hostile: [u32; 4],
    /// The chance in each second that a hostile creature falls due for a
    /// player is one in this many; 0 for never.
    pub hostile_one_in: [u32; 4],
    /// A hostile creature with no player within this many blocks is left
    /// alone.
    pub alone_beyond: f32,
    /// The ticks after which one left alone may vanish.
    pub alone_for: u32,
    /// It then vanishes with a chance of one in this many at every tick.
    pub vanishes_one_in: u32,
    /// Hostile creatures within this many blocks of the place where a player
    /// returns after death vanish.
    pub none_near_return: f32,
    /// The longest a hostile creature in daylight waits before it fades.
    pub waits_in_daylight: u32,
    /// How long the fade takes.
    pub fades_for: u32,
    /// Birds appear this far from a player: no nearer and no farther.
    pub birds_appear: (u32, u32),
    /// With so many day birds that near a player no more appear.
    pub day_birds: u32,
    /// The chance that an owl appears for a player at a dusk is one in this
    /// many.
    pub owl_one_in: u32,
}

/// The numbers the game runs with; `None` where no script gives any, as when
/// the base game's failed: then no creature appears or vanishes.
pub fn spawning() -> Option<&'static Spawning> {
    active().spawning()
}

/// Those of the base game, for the tests.
#[cfg(test)]
#[expect(
    clippy::expect_used,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]
pub(super) fn of_the_base_game() -> &'static Spawning {
    crate::scripting::content::core()
        .spawning()
        .expect("the base game gives the numbers")
}

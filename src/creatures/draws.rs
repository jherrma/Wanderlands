//! The random draws of creatures: where they appear and wander, when they vanish and what
//! they drop.
//!
//! The same world seed need not give the same creatures
//! (`specification/MOBS.md`, Where and when creatures appear), so they have a
//! seed of their own, taken once when the player enters the world. Every
//! draw comes from a named stream of it (`AGENTS.md` rule 27).
//!
//! What a creature does by chance comes from a stream of its own in each tick
//! ([`CreatureDraws::of_its_own`]), so that no other creature changes it.

use bevy::prelude::*;

use super::Number;
use crate::worldgen::{SeedStream, WorldSeed};

/// A stream of draws.
#[derive(Debug, Clone)]
pub struct Draws(SeedStream);

impl Draws {
    /// The stream `name` of `seed`.
    pub fn named(seed: WorldSeed, name: &str) -> Self {
        Self(seed.stream(name))
    }

    /// The stream `name` of `seed` for the chunk `chunk`.
    pub fn at(seed: WorldSeed, name: &str, chunk: IVec2) -> Self {
        Self(seed.stream_at(name, chunk.x, chunk.y))
    }

    /// A whole number below `end`, each equally likely; 0 where `end` is 0.
    pub fn below(&mut self, end: u32) -> u32 {
        // The upper half of the product is below `end`, so it fits.
        ((u128::from(self.0.next_u64()) * u128::from(end)) >> 64) as u32
    }

    /// A whole number from `least` to `most`, each equally likely.
    pub fn between(&mut self, (least, most): (u32, u32)) -> u32 {
        least + self.below(most.saturating_sub(least).saturating_add(1))
    }

    /// True once in `n` draws on average.
    pub fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    /// A number from 0 up to 1 but not 1, each equally likely, in the steps of
    /// [`Draws::within`].
    pub fn share(&mut self) -> f64 {
        f64::from(self.below(1 << 16)) / f64::from(1 << 16)
    }

    /// A number from `least` to `most`, each equally likely.
    pub fn within(&mut self, (least, most): (f32, f32)) -> f32 {
        const STEPS: u32 = 1 << 16;
        least + (most - least) * (self.below(STEPS) as f32 / STEPS as f32)
    }

    /// One of `choices`, each equally likely; `None` where there is none.
    pub fn pick<T: Copy>(&mut self, choices: &[T]) -> Option<T> {
        let at = self.below(u32::try_from(choices.len()).unwrap_or(u32::MAX));
        choices.get(at as usize).copied()
    }

    /// A direction to face, in radians.
    pub fn yaw(&mut self) -> f32 {
        const STEPS: u32 = 1 << 16;
        self.below(STEPS) as f32 / STEPS as f32 * std::f32::consts::TAU
    }
}

/// The seed of the creatures of the world the player is in, and the streams
/// that go on from tick to tick, which are those of the world as a whole.
#[derive(Resource, Debug, Clone)]
pub struct CreatureDraws {
    pub seed: WorldSeed,
    /// The ticks creatures have lived in this stay.
    tick: u64,
    /// For friendly creatures and wolves that appear as time passes.
    pub(super) over_time: Draws,
    /// For hostile creatures that appear.
    pub(super) hostile: Draws,
    /// For the day birds that appear.
    pub(super) birds: Draws,
    /// For the owls that appear.
    pub(super) owls: Draws,
}

impl CreatureDraws {
    pub fn of(seed: WorldSeed) -> Self {
        Self {
            seed,
            tick: 0,
            over_time: Draws::named(seed, "creatures/over_time"),
            hostile: Draws::named(seed, "creatures/hostile"),
            birds: Draws::named(seed, "creatures/birds"),
            owls: Draws::named(seed, "creatures/owls"),
        }
    }

    /// The draws of the creature `number` in this tick for the purpose `name`.
    /// They follow from the seed, the number and the tick alone.
    pub(crate) fn of_its_own(&self, name: &str, number: Number) -> Draws {
        Draws(self.seed.stream_for(name, number.value(), self.tick))
    }
}

/// The next tick of the creatures begins: they draw anew.
pub(super) fn next_tick(draws: Option<ResMut<CreatureDraws>>) {
    if let Some(mut draws) = draws {
        draws.tick = draws.tick.wrapping_add(1);
    }
}

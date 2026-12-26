//! How each creature kind moves its body as it walks (`specification/MOBS.md`,
//! Kinds of creature: every kind has its own way of moving). A gait turns the
//! named parts of the kind's model back and forth, in step with the way the
//! creature has walked, so its feet keep pace with the ground at every speed.
//! A creature that stands still has every part at rest.
//!
//! The gaits are part of a creature's look, like its model: they change
//! nothing about where the creature is or what hits it. That of each kind is in
//! its definition (`data/scripts/core/creatures.lua`).

use bevy::math::ops;
use bevy::prelude::*;

use super::kinds::CreatureKind;
use super::strikes::lands_after;

/// The axis a part turns about at its joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// Forwards and backwards, as a leg swings or a head nods.
    Swing,
    /// From side to side about the upright axis, as a fish's tail.
    Sway,
    /// Leaning over to one side and the other.
    Roll,
}

/// How one part moves during a stride.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// The name of the part in the model.
    pub part: &'static str,
    pub turn: Turn,
    /// How far it turns to each side, in radians.
    pub by: f32,
    /// How often it goes back and forth during one stride.
    pub times: u8,
    /// Where in its own back and forth it is when a stride starts, from 0 to 1.
    pub start: f32,
}

/// The way a creature kind moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gait {
    /// How far a grown one gets with one stride, in blocks: every leg once
    /// forwards and once back.
    pub stride: f32,
    pub motions: &'static [Motion],
    /// The parts that swing as it strikes.
    pub blow: &'static [Blow],
    /// The parts that move as it draws its bow.
    pub draw: &'static [Pull],
}

/// How a part swings as its creature strikes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blow {
    pub part: &'static str,
    /// How far it is drawn back, in radians: up where the part lies ahead or
    /// hangs down.
    pub by: f32,
}

/// How a part moves as the bow is drawn, in radians, up and forwards from where
/// it hangs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    pub part: &'static str,
    /// How far it is turned once the bow is raised.
    pub raised: f32,
    /// How far it is turned just before the arrow leaves.
    pub drawn: f32,
    /// The ticks after which the arrow leaves.
    pub draws: u32,
}

/// How far a part that is drawn back by `by` radians for a strike is turned
/// `ticks` ticks after the strike began: it is drawn back slowly, comes down
/// just as the hit lands, a little beyond where it rests, and goes back.
pub fn blow_turned(by: f32, ticks: f32) -> Quat {
    let lands = lands_after().max(1) as f32;
    let share = if ticks < lands * 0.7 {
        ticks / (lands * 0.7)
    } else if ticks < lands {
        1.0 - 1.2 * (ticks - lands * 0.7) / (lands * 0.3)
    } else {
        -0.2 * (1.0 - (ticks - lands) / (lands * 0.7)).max(0.0)
    };
    if share == 0.0 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_x(by * share)
}

impl Pull {
    /// How far the part is turned `ticks` ticks after its creature began to
    /// draw: the bow is raised, the string is drawn back until the arrow leaves,
    /// and then the arms sink again.
    pub fn turned(&self, ticks: f32) -> Quat {
        let leaves = self.draws as f32;
        let raised = 0.3 * leaves;
        let angle = if ticks < raised {
            self.raised * ticks / raised
        } else if ticks < leaves {
            let share = (ticks - raised) / (leaves - raised);
            self.raised + (self.drawn - self.raised) * share
        } else {
            self.raised * (1.0 - (ticks - leaves) / raised).max(0.0)
        };
        if angle == 0.0 {
            return Quat::IDENTITY;
        }
        Quat::from_rotation_x(angle)
    }
}

/// How far the parts move at a walk of this many blocks in a tick, and further
/// at none: half a block a second.
const FULL_SWING_FROM: f32 = 0.025;

/// The share of the way to its new swing that a creature gets in one tick, so
/// that it does not freeze in mid-stride or start with a jerk.
const EASE: f32 = 0.25;

/// Below this swing a creature that stands is at rest: nobody sees less.
const AT_REST: f32 = 0.01;

/// Where in its stride a creature is.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Stride {
    gait: Option<Gait>,
    /// How far one stride takes it, in blocks: less for a young one.
    length: f32,
    /// Where in the stride it was before the last tick, and is now; from 0 to 1,
    /// and up to one stride below 0 before the tick.
    at: (f32, f32),
    /// How much of its full movement its parts make, before the last tick and
    /// now: 0 standing, 1 walking.
    swing: (f32, f32),
}

impl Stride {
    /// A creature of `kind`, `young` or grown, that stands still.
    pub fn of(kind: &CreatureKind, young: bool) -> Self {
        let gait = kind.gait;
        let size = kind.form(young).height / kind.grown.height;
        Self {
            gait,
            length: gait.map_or(1.0, |gait| gait.stride) * size,
            at: (0.0, 0.0),
            swing: (0.0, 0.0),
        }
    }

    /// How the parts of its model move.
    pub fn motions(&self) -> &'static [Motion] {
        self.gait.map_or(&[], |gait| gait.motions)
    }

    /// The parts of its model that swing as it strikes.
    pub fn blow(&self) -> &'static [Blow] {
        self.gait.map_or(&[], |gait| gait.blow)
    }

    /// The parts of its model that move as it draws its bow.
    pub fn draw(&self) -> &'static [Pull] {
        self.gait.map_or(&[], |gait| gait.draw)
    }

    /// One tick in which the creature walked or swam `walked` blocks.
    pub fn tick(&mut self, walked: f32) {
        let now = (self.at.1 + walked / self.length).fract();
        self.at = (now - walked / self.length, now);
        let wanted = (walked / FULL_SWING_FROM).min(1.0);
        let swing = self.swing.1 + (wanted - self.swing.1) * EASE;
        let swing = if wanted == 0.0 && swing < AT_REST {
            0.0
        } else {
            swing
        };
        self.swing = (self.swing.1, swing);
    }

    /// How far `motion` has turned its part, `fraction` of the way from the
    /// last tick to this one.
    pub fn turned(&self, motion: &Motion, fraction: f32) -> Quat {
        let swing = self.swing.0.lerp(self.swing.1, fraction);
        if swing == 0.0 {
            return Quat::IDENTITY;
        }
        let at = self.at.0.lerp(self.at.1, fraction);
        let round = (at * f32::from(motion.times) + motion.start) * std::f32::consts::TAU;
        let angle = ops::sin(round) * motion.by * swing;
        match motion.turn {
            Turn::Swing => Quat::from_rotation_x(angle),
            Turn::Sway => Quat::from_rotation_y(angle),
            Turn::Roll => Quat::from_rotation_z(angle),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::creatures::kinds;

    #[test]
    fn every_kind_moves_parts_that_its_model_has_and_no_two_kinds_move_alike() {
        // specification/MOBS.md, Kinds of creature: every kind has its own
        // way of moving.
        let lookup = AssetLookup::default();
        for (at, kind) in kinds::all().iter().enumerate() {
            let motions = Stride::of(kind, false).motions();
            assert!(!motions.is_empty(), "{} moves", kind.id);
            let parts: Vec<_> = lookup
                .model(kind.grown.model)
                .map(|model| model.parts.into_iter().filter_map(|part| part.name))
                .into_iter()
                .flatten()
                .collect();
            let blow = Stride::of(kind, false).blow();
            assert_eq!(blow.is_empty(), kind.strikes.is_none(), "{}", kind.id);
            let moving = motions.iter().map(|motion| motion.part);
            let pulls = Stride::of(kind, false).draw().iter().map(|pull| pull.part);
            let blows = blow.iter().map(|blow| blow.part);
            for moving in moving.chain(blows).chain(pulls) {
                assert!(
                    parts.iter().any(|part| part == moving),
                    "{} has no {moving}",
                    kind.id
                );
            }
            for other in &kinds::all()[..at] {
                assert_ne!(kind.gait, other.gait, "{} {}", kind.id, other.id);
            }
        }
    }

    #[test]
    fn a_walking_creature_moves_its_legs_and_one_that_stops_comes_to_rest() {
        let mut stride = Stride::of(&kinds::COW, false);
        let leg = &stride.motions()[0];
        let mut most: f32 = 0.0;
        for _ in 0..60 {
            stride.tick(0.05);
            most = most.max(stride.turned(leg, 1.0).to_axis_angle().1);
        }
        assert!(most > 0.1, "it turned by {most}");
        for _ in 0..60 {
            stride.tick(0.0);
        }
        assert_eq!(stride.turned(leg, 1.0), Quat::IDENTITY);
    }
}

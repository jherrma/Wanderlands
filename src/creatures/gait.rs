//! How each creature kind moves its body as it walks (`specification/MOBS.md`,
//! Kinds of creature: every kind has its own way of moving). A gait turns the
//! named parts of the kind's model back and forth, in step with the way the
//! creature has walked, so its feet keep pace with the ground at every speed.
//! A creature that stands still has every part at rest.
//!
//! The gaits are part of a creature's look, like its model: they change
//! nothing about where the creature is or what hits it.

use bevy::math::ops;
use bevy::prelude::*;

use super::kinds::{self, CreatureKind};
use super::shooting::DRAW_TICKS;
use super::strikes::LANDS_AFTER;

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
    by: f32,
    /// How often it goes back and forth during one stride.
    times: u8,
    /// Where in its own back and forth it is when a stride starts, from 0 to 1.
    start: f32,
}

/// The way a creature kind moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gait {
    /// How far a grown one gets with one stride, in blocks: every leg once
    /// forwards and once back.
    stride: f32,
    pub motions: &'static [Motion],
    /// The parts that swing as it strikes, each with how far it is drawn back,
    /// in radians: up where the part lies ahead or hangs down.
    pub blow: &'static [(&'static str, f32)],
    /// The parts that move as it draws its bow.
    pub draw: &'static [Pull],
}

/// How a part moves as the bow is drawn, in radians, up and forwards from where
/// it hangs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    pub part: &'static str,
    /// How far it is turned once the bow is raised.
    raised: f32,
    /// How far it is turned just before the arrow leaves.
    drawn: f32,
}

const fn pull(part: &'static str, raised: f32, drawn: f32) -> Pull {
    Pull {
        part,
        raised,
        drawn,
    }
}

const fn motion(part: &'static str, turn: Turn, by: f32, times: u8, start: f32) -> Motion {
    Motion {
        part,
        turn,
        by,
        times,
        start,
    }
}

const fn swing(part: &'static str, by: f32, start: f32) -> Motion {
    motion(part, Turn::Swing, by, 1, start)
}

/// Heavy and calm: one leg after the other, the head nodding slowly.
const COW: Gait = Gait {
    stride: 0.8,
    motions: &[
        swing("leg_back_left", 0.38, 0.0),
        swing("leg_front_left", 0.38, 0.25),
        swing("leg_back_right", 0.38, 0.5),
        swing("leg_front_right", 0.38, 0.75),
        motion("head", Turn::Swing, 0.06, 2, 0.0),
        motion("tail", Turn::Sway, 0.35, 1, 0.0),
    ],
    blow: &[],
    draw: &[],
};

/// Short quick steps, its whole body waddling, its snout going from side to
/// side.
const PIG: Gait = Gait {
    stride: 0.5,
    motions: &[
        swing("leg_front_left", 0.5, 0.0),
        swing("leg_back_right", 0.5, 0.0),
        swing("leg_front_right", 0.5, 0.5),
        swing("leg_back_left", 0.5, 0.5),
        motion("body", Turn::Roll, 0.06, 1, 0.0),
        motion("head", Turn::Sway, 0.12, 1, 0.25),
        motion("tail", Turn::Sway, 0.5, 2, 0.0),
    ],
    blow: &[],
    draw: &[],
};

/// Stiff legs in pairs, front and back, its head bobbing at each step.
const SHEEP: Gait = Gait {
    stride: 0.6,
    motions: &[
        swing("leg_front_left", 0.3, 0.0),
        swing("leg_front_right", 0.3, 0.1),
        swing("leg_back_left", 0.3, 0.5),
        swing("leg_back_right", 0.3, 0.6),
        motion("body", Turn::Swing, 0.04, 1, 0.25),
        motion("head", Turn::Swing, 0.12, 1, 0.75),
    ],
    blow: &[],
    draw: &[],
};

/// Two quick legs, the head jerking forwards at every step.
const CHICKEN: Gait = Gait {
    stride: 0.45,
    motions: &[
        swing("leg_left", 0.65, 0.0),
        swing("leg_right", 0.65, 0.5),
        motion("head", Turn::Swing, 0.35, 2, 0.0),
        motion("body", Turn::Roll, 0.08, 1, 0.0),
        motion("wing_left", Turn::Roll, 0.1, 2, 0.0),
        motion("wing_right", Turn::Roll, 0.1, 2, 0.5),
    ],
    blow: &[],
    draw: &[],
};

/// Long strides, the neck reaching forwards with each.
const HORSE: Gait = Gait {
    stride: 1.5,
    motions: &[
        swing("leg_front_left", 0.45, 0.0),
        swing("leg_back_right", 0.45, 0.1),
        swing("leg_front_right", 0.45, 0.5),
        swing("leg_back_left", 0.45, 0.6),
        motion("neck", Turn::Swing, 0.1, 2, 0.0),
        motion("tail", Turn::Swing, 0.12, 2, 0.25),
    ],
    blow: &[],
    draw: &[],
};

/// It swims by beating its tail; its head goes the other way.
const FISH: Gait = Gait {
    stride: 0.7,
    motions: &[
        motion("tail", Turn::Sway, 0.6, 1, 0.0),
        motion("body", Turn::Sway, 0.12, 1, 0.5),
        motion("fin_left", Turn::Roll, 0.3, 1, 0.25),
        motion("fin_right", Turn::Roll, 0.3, 1, 0.75),
    ],
    blow: &[],
    draw: &[],
};

/// A light trot with far-reaching legs and a swinging rump, the head held
/// still.
const WOLF: Gait = Gait {
    stride: 1.0,
    motions: &[
        swing("leg_front_left", 0.6, 0.0),
        swing("leg_back_right", 0.6, 0.0),
        swing("leg_front_right", 0.6, 0.5),
        swing("leg_back_left", 0.6, 0.5),
        motion("rump", Turn::Sway, 0.06, 1, 0.0),
        motion("tail", Turn::Sway, 0.25, 1, 0.5),
    ],
    blow: &[("head", 0.5), ("jaw", -0.7)],
    draw: &[],
};

/// It shuffles: the feet hardly leave the ground, the whole hunched body leans
/// from one to the other, and the hanging arms follow late.
const GLOOMER: Gait = Gait {
    stride: 0.6,
    motions: &[
        swing("leg_left", 0.27, 0.0),
        swing("leg_right", 0.27, 0.5),
        motion("body", Turn::Roll, 0.1, 1, 0.0),
        swing("arm_left", 0.2, 0.7),
        swing("arm_right", 0.2, 0.2),
        motion("head", Turn::Roll, 0.12, 1, 0.6),
    ],
    blow: &[("arm_left", 2.4), ("arm_right", 2.4), ("head", 0.3)],
    draw: &[],
};

/// It scurries low over the ground: its body winds from side to side and its
/// six legs row in two sets of three.
const MURKLING: Gait = Gait {
    stride: 0.7,
    motions: &[
        motion("leg_front_left", Turn::Sway, 0.5, 1, 0.0),
        motion("leg_middle_right", Turn::Sway, 0.5, 1, 0.5),
        motion("leg_back_left", Turn::Sway, 0.5, 1, 0.0),
        motion("leg_front_right", Turn::Sway, 0.5, 1, 0.0),
        motion("leg_middle_left", Turn::Sway, 0.5, 1, 0.5),
        motion("leg_back_right", Turn::Sway, 0.5, 1, 0.0),
        motion("body_middle", Turn::Sway, 0.12, 1, 0.25),
        motion("body_back", Turn::Sway, 0.16, 1, 0.5),
        motion("tail", Turn::Sway, 0.3, 1, 0.75),
    ],
    blow: &[("head", 0.6), ("jaw", -0.8)],
    draw: &[],
};

/// It walks upright and evenly, the arm with the bow held quiet.
const ARCHER: Gait = Gait {
    stride: 1.4,
    motions: &[
        swing("leg_left", 0.45, 0.0),
        swing("leg_right", 0.45, 0.5),
        swing("arm_right", 0.4, 0.0),
        swing("arm_left", 0.08, 0.5),
    ],
    blow: &[],
    draw: &[
        pull("arm_left", 0.85, 0.85),
        // The bow stays upright in the raised hand.
        pull("bow", -0.85, -0.85),
        pull("arm_right", 1.1, 0.6),
        pull("bow_string_upper", 0.0, -0.5),
        pull("bow_string_lower", 0.0, 0.5),
    ],
};

/// Wild: it throws its legs and arms about, and its head lolls.
const CACKLER: Gait = Gait {
    stride: 1.5,
    motions: &[
        swing("leg_left", 0.8, 0.0),
        swing("leg_right", 0.8, 0.5),
        swing("arm_left", 0.9, 0.5),
        swing("arm_right", 0.9, 0.0),
        motion("body", Turn::Roll, 0.08, 2, 0.0),
        motion("head", Turn::Roll, 0.25, 1, 0.3),
    ],
    blow: &[],
    draw: &[],
};

/// A bird beats its wings as it flies, both up and both down together. The sparrow
/// whirs.
const SPARROW: Gait = Gait {
    stride: 0.7,
    motions: &[
        motion("wing_left", Turn::Roll, 0.7, 1, 0.0),
        motion("wing_right", Turn::Roll, 0.7, 1, 0.5),
        motion("tail", Turn::Swing, 0.08, 1, 0.25),
    ],
    blow: &[],
    draw: &[],
};

/// Quick wide beats, its tail flicking.
const ROBIN: Gait = Gait {
    stride: 0.8,
    motions: &[
        motion("wing_left", Turn::Roll, 0.85, 1, 0.0),
        motion("wing_right", Turn::Roll, 0.85, 1, 0.5),
        motion("tail", Turn::Swing, 0.2, 1, 0.25),
    ],
    blow: &[],
    draw: &[],
};

/// Strong slow beats, the long tail riding with them.
const BLACKBIRD: Gait = Gait {
    stride: 1.2,
    motions: &[
        motion("wing_left", Turn::Roll, 0.8, 1, 0.0),
        motion("wing_right", Turn::Roll, 0.8, 1, 0.5),
        motion("tail", Turn::Swing, 0.15, 1, 0.25),
    ],
    blow: &[],
    draw: &[],
};

/// The quickest of all, with small beats.
const BLUE_TIT: Gait = Gait {
    stride: 0.55,
    motions: &[
        motion("wing_left", Turn::Roll, 0.6, 1, 0.0),
        motion("wing_right", Turn::Roll, 0.6, 1, 0.5),
        motion("tail", Turn::Swing, 0.1, 2, 0.25),
    ],
    blow: &[],
    draw: &[],
};

/// Slow deep beats of broad wings, the tail held still but for a little.
const OWL: Gait = Gait {
    stride: 2.0,
    motions: &[
        motion("wing_left", Turn::Roll, 0.6, 1, 0.0),
        motion("wing_right", Turn::Roll, 0.6, 1, 0.5),
        motion("tail", Turn::Swing, 0.05, 1, 0.25),
    ],
    blow: &[],
    draw: &[],
};

/// The way creatures of the kind with this full id move, `None` for a kind
/// that has none, which moves all of a piece.
fn gait(kind: &str) -> Option<&'static Gait> {
    [
        (kinds::COW.id, &COW),
        (kinds::PIG.id, &PIG),
        (kinds::SHEEP.id, &SHEEP),
        (kinds::CHICKEN.id, &CHICKEN),
        (kinds::HORSE.id, &HORSE),
        (kinds::FISH.id, &FISH),
        (kinds::WOLF.id, &WOLF),
        (kinds::GLOOMER.id, &GLOOMER),
        (kinds::MURKLING.id, &MURKLING),
        (kinds::ARCHER.id, &ARCHER),
        (kinds::CACKLER.id, &CACKLER),
        (kinds::SPARROW.id, &SPARROW),
        (kinds::ROBIN.id, &ROBIN),
        (kinds::BLACKBIRD.id, &BLACKBIRD),
        (kinds::BLUE_TIT.id, &BLUE_TIT),
        (kinds::OWL.id, &OWL),
    ]
    .into_iter()
    .find_map(|(id, gait)| (id == kind).then_some(gait))
}

/// How far a part that is drawn back by `by` radians for a strike is turned
/// `ticks` ticks after the strike began: it is drawn back slowly, comes down
/// just as the hit lands, a little beyond where it rests, and goes back.
pub fn blow_turned(by: f32, ticks: f32) -> Quat {
    const LANDS: f32 = LANDS_AFTER as f32;
    let share = if ticks < LANDS * 0.7 {
        ticks / (LANDS * 0.7)
    } else if ticks < LANDS {
        1.0 - 1.2 * (ticks - LANDS * 0.7) / (LANDS * 0.3)
    } else {
        -0.2 * (1.0 - (ticks - LANDS) / (LANDS * 0.7)).max(0.0)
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
        const LEAVES: f32 = DRAW_TICKS as f32;
        const RAISED: f32 = 0.3 * LEAVES;
        let angle = if ticks < RAISED {
            self.raised * ticks / RAISED
        } else if ticks < LEAVES {
            let share = (ticks - RAISED) / (LEAVES - RAISED);
            self.raised + (self.drawn - self.raised) * share
        } else {
            self.raised * (1.0 - (ticks - LEAVES) / RAISED).max(0.0)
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
    gait: Option<&'static Gait>,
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
        let gait = gait(kind.id);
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
    pub fn blow(&self) -> &'static [(&'static str, f32)] {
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
    use crate::creatures::kinds::KINDS;

    #[test]
    fn every_kind_moves_parts_that_its_model_has_and_no_two_kinds_move_alike() {
        // specification/MOBS.md, Kinds of creature: every kind has its own
        // way of moving.
        let lookup = AssetLookup::default();
        for (at, kind) in KINDS.iter().enumerate() {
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
            let blows = blow.iter().map(|(part, _)| *part);
            for moving in moving.chain(blows).chain(pulls) {
                assert!(
                    parts.iter().any(|part| part == moving),
                    "{} has no {moving}",
                    kind.id
                );
            }
            for other in &KINDS[..at] {
                assert_ne!(gait(kind.id), gait(other.id), "{} {}", kind.id, other.id);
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

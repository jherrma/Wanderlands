//! What a creature that stands does with its head: it grazes, roots about or
//! pecks, and looks about (`specification/MOBS.md`, The MVP creatures,
//! Wandering and fleeing). As its gait ([`super::gait`]), this is part of its
//! look alone; no spec gives numbers for it.

use std::f32::consts::TAU;

use bevy::math::ops;
use bevy::prelude::*;

use super::Asleep;
use super::birds::Bird;
use super::health::Dying;
use super::kinds::{self, CreatureKind};
use super::wandering::Wandering;

/// What a creature does with its head now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Doing {
    Nothing,
    /// It feeds on the ground, for so many ticks.
    Grazing(u32),
    /// It looks to one side and the other, and is this far through, from 0 to 1.
    LookingAbout(f32),
}

/// How a kind moves its head as it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Habit {
    kind: &'static str,
    /// The part of the model that turns.
    part: &'static str,
    /// How far down it turns to feed, in radians; 0 for one that does not.
    down: f32,
    /// The share of that by which it comes up between two bites, and the ticks
    /// from bite to bite.
    up: f32,
    bite: u32,
    /// How far it looks to each side, in radians.
    aside: f32,
}

const fn habit(
    kind: &'static str,
    part: &'static str,
    (down, up, bite): (f32, f32, u32),
    aside: f32,
) -> Habit {
    Habit {
        kind,
        part,
        down,
        up,
        bite,
        aside,
    }
}

const HABITS: [Habit; 11] = [
    habit(kinds::COW.id, "head", (0.9, 0.12, 24), 0.6),
    habit(kinds::PIG.id, "head", (0.4, 0.5, 12), 0.5),
    habit(kinds::SHEEP.id, "head", (1.0, 0.15, 16), 0.6),
    // It pecks: its head comes all the way up each time.
    habit(kinds::CHICKEN.id, "head", (1.3, 1.0, 14), 0.8),
    habit(kinds::HORSE.id, "neck", (1.1, 0.08, 26), 0.4),
    habit(kinds::FISH.id, "body", (0.0, 0.0, 1), 0.3),
    // The birds look about as they sit.
    habit(kinds::SPARROW.id, "head", (0.0, 0.0, 1), 1.0),
    habit(kinds::ROBIN.id, "head", (0.0, 0.0, 1), 0.8),
    habit(kinds::BLACKBIRD.id, "head", (0.0, 0.0, 1), 0.7),
    habit(kinds::BLUE_TIT.id, "head", (0.0, 0.0, 1), 1.1),
    // It turns its head almost to its back.
    habit(kinds::OWL.id, "head", (0.0, 0.0, 1), 2.6),
];

/// For how many ticks a creature that stands feeds, and then looks about: every
/// time it stands, it does some of both.
const FEEDS_TICKS: u32 = 32;
const LOOKS_TICKS: u32 = 40;

/// The share of the way to where it wants its head that a creature moves it in
/// one tick.
const EASE: f32 = 0.35;
/// Below this turn the head is at rest: nobody sees less.
const AT_REST: f32 = 0.005;

/// How a creature that stands holds its head.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Poise {
    habit: Option<&'static Habit>,
    /// The ticks it has stood in all; where it stopped it goes on.
    stood: u32,
    /// How far the head is turned up and to the left, before the last tick and
    /// now, in radians.
    turned: (Vec2, Vec2),
}

impl Poise {
    /// That of a creature of `kind` that holds its head still.
    pub fn of(kind: &CreatureKind) -> Self {
        Self {
            habit: HABITS.iter().find(|habit| habit.kind == kind.id),
            stood: 0,
            turned: (Vec2::ZERO, Vec2::ZERO),
        }
    }

    /// What it does in the next tick in which it stands.
    fn next(&mut self) -> Doing {
        let at = self.stood % (FEEDS_TICKS + LOOKS_TICKS);
        self.stood = self.stood.wrapping_add(1);
        match at.checked_sub(FEEDS_TICKS) {
            None => Doing::Grazing(at),
            Some(at) => Doing::LookingAbout(at as f32 / LOOKS_TICKS as f32),
        }
    }

    /// The part of its model that it turns.
    pub fn part(&self) -> Option<&'static str> {
        self.habit.map(|habit| habit.part)
    }

    /// One tick in which it does `doing`.
    pub fn tick(&mut self, doing: Doing) {
        let wanted = self.habit.map_or(Vec2::ZERO, |habit| match doing {
            Doing::Nothing => Vec2::ZERO,
            Doing::Grazing(ticks) => {
                let bite = (ticks % habit.bite) as f32 / habit.bite as f32;
                let up = habit.up * (1.0 - ops::cos(bite * TAU)) / 2.0;
                Vec2::new(-habit.down * (1.0 - up), 0.0)
            }
            Doing::LookingAbout(share) => Vec2::new(0.0, habit.aside * ops::sin(share * TAU)),
        });
        let mut now = self.turned.1 + (wanted - self.turned.1) * EASE;
        if wanted == Vec2::ZERO && now.length() < AT_REST {
            now = Vec2::ZERO;
        }
        self.turned = (self.turned.1, now);
    }

    /// How its part is turned, `fraction` of the way from the last tick to this
    /// one.
    pub fn turned(&self, fraction: f32) -> Quat {
        let turned = self.turned.0.lerp(self.turned.1, fraction);
        if turned == Vec2::ZERO {
            return Quat::IDENTITY;
        }
        Quat::from_rotation_y(turned.y) * Quat::from_rotation_x(turned.x)
    }
}

/// What holding a head reads and changes of a creature.
type Idling = (
    &'static mut Poise,
    Option<&'static Wandering>,
    Option<&'static Bird>,
    Has<Dying>,
);

/// One tick of the heads of creatures: those that stand about feed and look
/// around, those that walk, flee or die do not.
pub(super) fn hold_heads(mut creatures: Query<Idling, Without<Asleep>>) {
    for (mut poise, wandering, bird, dying) in &mut creatures {
        let sits = bird.is_some_and(Bird::sits);
        let stands = (matches!(wandering, Some(Wandering::Stands(_))) || sits) && !dying;
        let doing = if stands { poise.next() } else { Doing::Nothing };
        poise.tick(doing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::creatures::hunting::HurtByPlayer;
    use crate::creatures::kinds::{COW, FISH, KINDS, Nature};
    use crate::creatures::wandering::tests::{START, app_with, watch};

    #[test]
    fn every_friendly_kind_grazes_and_looks_about_with_a_part_its_models_have() {
        // specification/MOBS.md, The MVP creatures; a fish has no grass.
        let lookup = AssetLookup::default();
        for kind in KINDS.iter().filter(|kind| kind.nature == Nature::Friendly) {
            let part = Poise::of(kind).part();
            assert!(part.is_some(), "{}", kind.id);
            for form in [Some(kind.grown), kind.young].into_iter().flatten() {
                let model = lookup.model(form.model);
                let has = model
                    .is_some_and(|model| model.parts.iter().any(|it| it.name.as_deref() == part));
                assert!(has, "{} has no {part:?}", form.model);
            }
            // The way its face points: -Z when it is at rest.
            let after = |doing: fn(u32) -> Doing| {
                let mut poise = Poise::of(kind);
                for tick in 0..10 {
                    poise.tick(doing(tick));
                }
                poise.turned(1.0) * Vec3::NEG_Z
            };
            let fed = after(|_| Doing::Grazing(0));
            assert_eq!(fed.y < -0.3, *kind != FISH, "{}: {fed}", kind.id);
            let left = after(|_| Doing::LookingAbout(0.25));
            let right = after(|_| Doing::LookingAbout(0.75));
            assert!(left.x < -0.2 && right.x > 0.2, "{}", kind.id);
        }
    }

    #[test]
    fn a_cow_that_stands_grazes_and_looks_about_and_one_that_flees_does_neither() {
        // specification/MOBS.md, Wandering and fleeing.
        let (mut app, cow) = app_with(&COW, 5);
        let face = |app: &App| {
            let poise = app.world().get::<Poise>(cow);
            poise.map_or(Vec3::NAN, |poise| poise.turned(1.0) * Vec3::NEG_Z)
        };
        let (mut fed, mut left, mut right) = (0, 0, 0);
        for _ in 0..600 {
            app.update();
            let face = face(&app);
            fed += u32::from(face.y < -0.5);
            left += u32::from(face.x < -0.3);
            right += u32::from(face.x > 0.3);
        }
        assert!(fed > 50 && left > 20 && right > 20, "{fed} {left} {right}");
        app.world_mut().write_message(HurtByPlayer {
            creature: cow,
            from: START,
        });
        watch(&mut app, cow, 30);
        assert_eq!(face(&app), Vec3::NEG_Z, "it holds its head up");
    }
}

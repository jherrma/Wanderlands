//! Creatures as somebody sees them whose game does not run the rules of the world, as
//! that of a guest (`specification/MULTIPLAYER.md`, Playing together). The game whose
//! world it is tells of the [`Signs`] of a creature; the other one shows by them what
//! the creature does, with the components the rules would give it.

use bevy::prelude::*;

use super::birds::Bird;
use super::body::CreatureBody;
use super::gait::Stride;
use super::health::{Dying, Vitals};
use super::kinds::CreatureKind;
use super::minds::AtEase;
use super::shooting::Shooting;
use super::strikes::Striking;
use super::vanishing::Fading;
use super::{Asleep, Creature, creature};

/// What there is to see of a creature besides where it is.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Signs {
    pub hurt: bool,
    pub dying: bool,
    /// It fades away in daylight.
    pub fades: bool,
    /// A strike or a shot goes on. Between two of them this is false for a tick.
    pub attacks: bool,
    /// It is upright against a wall, or gets there.
    pub upright: bool,
    /// It is a bird in the air.
    pub flies: bool,
    /// It stands about, and may feed and look around.
    pub at_ease: bool,
}

/// What is asked of a creature to tell of it.
pub type Told = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    &'static Vitals,
    (Option<&'static Striking>, Option<&'static Shooting>),
    (Option<&'static Fading>, Option<&'static Bird>),
    (Has<Dying>, Has<AtEase>),
);

impl Signs {
    /// Those of a creature of `kind`.
    pub fn of(
        kind: &CreatureKind,
        told: <Told as bevy::ecs::query::QueryData>::Item<'_, '_>,
    ) -> Self {
        let (_, _, body, vitals, (striking, shooting), (fading, bird), (dying, at_ease)) = told;
        let strikes = striking.zip(kind.strikes);
        let shoots = shooting.zip(kind.shoots.as_ref());
        Self {
            hurt: vitals.is_hurt(),
            dying,
            fades: fading.is_some_and(|fading| fading.shows() < 1.0),
            attacks: strikes.is_some_and(|(striking, how)| striking.goes_on_after(how.every))
                || shoots.is_some_and(|(shooting, how)| shooting.goes_on_after(how.every)),
            upright: body.raised.1 > 0.0 && body.raised.1 >= body.raised.0,
            flies: kind.flies.is_some_and(|flier| flier.flying == body.form),
            at_ease: at_ease || bird.is_some_and(Bird::sits),
        }
    }

    /// Lets the creature `entity` of `kind`, which showed `before`, show these.
    pub fn show(
        self,
        entity: &mut EntityCommands,
        kind: &'static CreatureKind,
        young: bool,
        before: Self,
    ) {
        entity.insert(self);
        if self.dying && !before.dying {
            entity.insert(Dying::default());
        }
        if self.fades && !before.fades {
            entity.insert(Fading::begins());
        } else if !self.fades {
            entity.remove::<Fading>();
        }
        if !self.attacks {
            entity.remove::<(Striking, Shooting)>();
        } else if !before.attacks && kind.shoots.is_some() {
            entity.insert(Shooting::default());
        } else if !before.attacks {
            entity.insert(Striking::default());
        }
        if self.at_ease {
            entity.insert(AtEase);
        } else {
            entity.remove::<AtEase>();
        }
        let flying = kind.flies.filter(|_| self.flies).map(|flier| flier.flying);
        let form = flying.unwrap_or(kind.form(young));
        (entity.entry::<CreatureBody>()).and_modify(move |mut body| body.form = form);
        (entity.entry::<Vitals>()).and_modify(move |mut vitals| vitals.tell(self.hurt));
    }
}

/// A creature of `kind` as it comes into sight, before it shows any [`Signs`].
pub fn told(kind: &'static CreatureKind, young: bool, feet: Vec3, yaw: f32) -> impl Bundle {
    (creature(kind, young, feet, yaw), Signs::default())
}

type Shown = (
    &'static Signs,
    &'static mut CreatureBody,
    &'static mut Stride,
    Option<&'static mut Dying>,
    Option<&'static mut Fading>,
    Option<&'static mut Striking>,
    Option<&'static mut Shooting>,
);

/// One tick of what creatures show, after their bodies moved.
pub fn show_on(mut creatures: Query<Shown, Without<Asleep>>) {
    for (signs, mut body, mut stride, dying, fading, striking, shooting) in &mut creatures {
        body.raise(signs.upright);
        let moved = body.feet - body.before;
        let climbs = signs.upright || signs.flies;
        stride.tick(if climbs { moved } else { moved.with_y(0.0) }.length());
        if let Some(mut dying) = dying {
            dying.tick();
        }
        if let Some(mut fading) = fading {
            fading.fade();
        }
        if let Some(mut striking) = striking {
            striking.tick();
        }
        if let Some(mut shooting) = shooting {
            shooting.tick();
        }
    }
}

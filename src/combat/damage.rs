//! The damage rule (`specification/TOOLS-AND-WEAPONS.md`, The damage rule):
//! the player and every creature have health and are hurt in one way. Whom
//! damage hurts, whom it pushes and for how long it protects from more is said
//! by the script `data/scripts/core/hits.lua`, once for every case
//! ([`crate::scripting::hits`]); [`Health::hit`] carries it out. A
//! damage has a source and an amount and lowers the health of its target;
//! health never goes below zero, and a living thing with none left is dead.
//! In creative mode no source lowers the player's health; creatures are hurt
//! in both modes. A living thing that has just taken damage takes no more for
//! a short time; only poisoning hurts all the same, and
//! starts no such time. For a longer time after returning from death nothing
//! hurts the player, poisoning included ([`Health::safe_for`]). The push back
//! of a hit is in [`super::push_back`].
//!
//! How a creature shows a hurt and dies is in [`crate::creatures::health`].
//!
//! Not here yet: how the player shows a hurt.
//! Difficulty changes only hostile and starving damage: how an arrow follows
//! it is in [`crate::creatures::arrows`], how the cackler's blast does in
//! [`crate::creatures::blast`], and how starving does in
//! [`crate::player::hunger`].

use bevy::prelude::*;

use crate::app_state::playing;
use crate::modes::GameMode;
use crate::scripting::content::active;
use crate::scripting::hits::{HitCase, HitDoes};

/// The health of a living thing, the player or a creature, in points. A
/// point can be split: a hit may take half a point
/// (`game-mechanics/TOOLS-AND-WEAPONS.md`, Hitting creatures).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Health {
    pub points: f32,
    /// The ticks of short protection left after the last damage.
    protected: u32,
    /// The ticks left in which nothing hurts ([`Health::safe_for`]).
    safe: u32,
}

/// Where a damage comes from (`specification/TOOLS-AND-WEAPONS.md`, Sources
/// of damage). Only the sources the game has so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A creature striking, or an arrow.
    Hit,
    /// The cackler's blast, for the player and creatures.
    Blast,
    /// A falling block that landed on the player, and staying inside it
    /// (`specification/FALLING-BLOCKS.md`, The player and falling blocks).
    LandedBlock,
    /// A fall from a height (`specification/TOOLS-AND-WEAPONS.md`, Sources
    /// of damage).
    Fall,
    /// Starving, for the player only: the hunger bar is empty
    /// (`specification/TOOLS-AND-WEAPONS.md`, Sources of damage;
    /// `specification/FOOD-AND-HUNGER.md`, When hunger is low or empty).
    Starving,
    /// Running out of air under water (`specification/
    /// TOOLS-AND-WEAPONS.md`, Sources of damage; `specification/FLUIDS.md`,
    /// Air under water).
    Drowning,
    /// Poisoning from raw food, for the player only
    /// (`specification/TOOLS-AND-WEAPONS.md`, Sources of damage;
    /// `specification/FOOD-AND-HUNGER.md`, Food).
    Poisoning,
    /// Touching lava, for the player and creatures
    /// (`specification/TOOLS-AND-WEAPONS.md`, Sources of damage;
    /// `specification/FLUIDS.md`, Lava).
    Lava,
    /// Standing in fire, for the player and creatures
    /// (`specification/TOOLS-AND-WEAPONS.md`, Sources of damage;
    /// `specification/FIRE.md`, Fire, the player and creatures).
    Fire,
    /// Burning, for the player and creatures
    /// (`specification/TOOLS-AND-WEAPONS.md`, Sources of damage;
    /// `specification/FLUIDS.md`, Lava).
    Burning,
    /// A player in survival mode hitting a creature or another player.
    PlayerHit,
    /// The same by a player in creative mode.
    CreativePlayerHit,
}

impl Source {
    /// All of them, with their names in the scripts, in their order.
    pub const ALL: [(&'static str, Source); 12] = [
        ("hit", Source::Hit),
        ("blast", Source::Blast),
        ("landed_block", Source::LandedBlock),
        ("fall", Source::Fall),
        ("starving", Source::Starving),
        ("drowning", Source::Drowning),
        ("poisoning", Source::Poisoning),
        ("lava", Source::Lava),
        ("fire", Source::Fire),
        ("burning", Source::Burning),
        ("player_hit", Source::PlayerHit),
        ("creative_player_hit", Source::CreativePlayerHit),
    ];
}

/// One damage: where it comes from and how many points it takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Damage {
    pub source: Source,
    pub amount: f32,
}

/// Who takes a damage: the player, in the game mode they play in, or a
/// creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Player(GameMode),
    Creature,
}

impl Health {
    /// Health of `points`, not protected from damage.
    pub const fn of(points: f32) -> Self {
        Self {
            points,
            protected: 0,
            safe: 0,
        }
    }

    /// The same health, which nothing hurts for `ticks` ticks from now, as for
    /// a player who sleeps or has returned after death (`specification/PLAYER.md`,
    /// Sleeping, Death and return): damage this many ticks later counts again.
    pub const fn safe_for(self, ticks: u32) -> Self {
        Self {
            safe: ticks,
            ..self
        }
    }

    /// How many more ticks nothing hurts it; 0 outside such a time.
    pub const fn safe_ticks(&self) -> u32 {
        self.safe
    }

    /// Whether nothing hurts it now ([`Self::safe_for`]).
    pub const fn is_safe(&self) -> bool {
        self.safe > 0
    }

    /// Lets `damage` do to `target`, whose health this is, what the script of
    /// the damage rule says for its case: it lowers the health, never below
    /// zero, and protects it from further damage for a while. Returns what it
    /// did, and whether it pushes the target as well.
    pub fn hit(&mut self, target: Target, damage: Damage) -> HitDoes {
        let does = active().hits().does(HitCase {
            source: damage.source,
            target,
            protected: self.protected > 0,
            safe: self.is_safe(),
            nothing: damage.amount <= 0.0,
        });
        if does.hurts {
            self.points = (self.points - damage.amount.max(0.0)).max(0.0);
        }
        if does.protects > 0 {
            self.protected = does.protects;
        }
        does
    }

    /// [`Self::hit`] by something that pushes nobody. Returns whether the
    /// damage was taken.
    pub fn take(&mut self, target: Target, damage: Damage) -> bool {
        self.hit(target, damage).hurts
    }

    /// Whether no health is left: the living thing is dead.
    pub fn is_gone(&self) -> bool {
        self.points <= 0.0
    }
}

/// Lets the short protection after damage run out, and the time in which
/// nothing hurts, in the ticks of the world, which the in-game menu pauses.
pub struct DamagePlugin;

impl Plugin for DamagePlugin {
    fn build(&self, app: &mut App) {
        // Before the sources of damage of the same tick, so that damage
        // exactly at the end of the short protection counts, as does damage
        // exactly at the end of the time in which nothing hurts.
        app.add_systems(FixedPreUpdate, run_out_protection.run_if(playing));
    }
}

fn run_out_protection(mut living: Query<&mut Health>) {
    for mut health in &mut living {
        if health.protected > 0 {
            health.protected -= 1;
        }
        if health.safe > 0 {
            health.safe -= 1;
        }
    }
}

/// How long a hit protects a creature from the next, for tests that wait it out.
#[cfg(test)]
pub(crate) fn protection_ticks() -> u32 {
    let mut health = Health::of(2.0);
    let damage = Damage {
        source: Source::Hit,
        amount: 1.0,
    };
    health.hit(Target::Creature, damage).protects
}

#[cfg(test)]
mod tests {

    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    const SOURCES: [Source; 11] = [
        Source::Hit,
        Source::Blast,
        Source::LandedBlock,
        Source::Fall,
        Source::Starving,
        Source::Drowning,
        Source::Poisoning,
        Source::Lava,
        Source::Fire,
        Source::Burning,
        Source::PlayerHit,
    ];

    fn damage(amount: f32) -> Damage {
        Damage {
            source: Source::Hit,
            amount,
        }
    }

    #[test]
    fn a_damage_takes_its_amount_from_a_creature() {
        let mut health = Health::of(5.0);
        health.take(Target::Creature, damage(2.0));
        assert_eq!(health.points, 3.0);
        assert!(!health.is_gone());
    }

    #[test]
    fn health_does_not_go_below_zero() {
        let mut health = Health::of(1.0);
        health.take(Target::Creature, damage(4.0));
        assert_eq!(health.points, 0.0);
    }

    #[test]
    fn with_no_health_left_a_living_thing_is_dead() {
        // specification/TOOLS-AND-WEAPONS.md, Death: when health reaches
        // zero, the living thing dies.
        assert!(Health::of(0.0).is_gone());
    }

    #[test]
    fn in_survival_every_source_takes_its_amount_from_the_player() {
        for source in SOURCES {
            let mut health = Health::of(20.0);
            health.take(
                Target::Player(GameMode::Survival),
                Damage {
                    source,
                    amount: 3.0,
                },
            );
            assert_eq!(health.points, 17.0, "{source:?}");
        }
    }

    #[test]
    fn in_creative_no_source_lowers_the_players_health() {
        // specification/TOOLS-AND-WEAPONS.md, Creative mode: no source of
        // damage lowers the player's health there.
        for source in SOURCES {
            let mut health = Health::of(20.0);
            health.take(
                Target::Player(GameMode::Creative),
                Damage {
                    source,
                    amount: 40.0,
                },
            );
            assert_eq!(health.points, 20.0, "{source:?}");
        }
    }

    /// Hurts `target` by one point in each of `ticks` ticks. Returns the ticks in which it lost health.
    fn ticks_hurt(target: Target, ticks: u32) -> Vec<u32> {
        let mut world = World::new();
        let living = world.spawn(Health::of(20.0)).id();
        (0..ticks)
            .filter(|_| {
                let _ = world.run_system_once(run_out_protection);
                world
                    .get_mut::<Health>(living)
                    .is_some_and(|mut health| health.take(target, damage(1.0)))
            })
            .collect()
    }

    #[test]
    fn damage_in_every_tick_counts_only_every_ten_ticks() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Short protection and push
        // back: 10 ticks, for the player and for creatures.
        for target in [Target::Creature, Target::Player(GameMode::Survival)] {
            assert_eq!(ticks_hurt(target, 25), vec![0, 10, 20], "{target:?}");
        }
    }

    #[test]
    fn the_protection_holds_against_every_source_and_a_greater_damage() {
        // specification/TOOLS-AND-WEAPONS.md, Short protection: no further
        // damage, whatever its source or amount; only poisoning stands
        // outside it.
        for source in SOURCES.into_iter().filter(|&s| s != Source::Poisoning) {
            let mut health = Health::of(20.0);
            health.take(Target::Creature, damage(1.0));
            health.take(
                Target::Creature,
                Damage {
                    source,
                    amount: 9.0,
                },
            );
            assert_eq!(health.points, 19.0, "{source:?}");
        }
    }

    #[test]
    fn while_the_player_is_safe_no_source_hurts() {
        // specification/PLAYER.md, Death and return: for a short time after
        // returning nothing can hurt the player. Poisoning, which hurts
        // within the short protection, is no exception.
        for source in SOURCES {
            let mut health = Health::of(20.0).safe_for(1);
            let damage = Damage {
                source,
                amount: 9.0,
            };
            assert!(!health.take(Target::Player(GameMode::Survival), damage));
            assert_eq!(health.points, 20.0, "{source:?}");
        }
    }

    /// Takes one point from the player by poisoning.
    fn poison(health: &mut Health) {
        health.take(
            Target::Player(GameMode::Survival),
            Damage {
                source: Source::Poisoning,
                amount: 1.0,
            },
        );
    }

    #[test]
    fn poisoning_hurts_within_the_protection_and_leaves_it_running() {
        // specification/TOOLS-AND-WEAPONS.md, Short protection: the damage
        // of poisoning is taken even within the moment.
        let player = Target::Player(GameMode::Survival);
        let mut health = Health::of(20.0);
        health.take(player, damage(3.0));
        poison(&mut health);
        assert_eq!(health.points, 16.0, "poisoning is taken in full");
        health.take(player, damage(3.0));
        assert_eq!(health.points, 16.0, "the hit's protection still holds");
    }

    #[test]
    fn poisoning_starts_no_protection() {
        // specification/TOOLS-AND-WEAPONS.md, Short protection: poisoning
        // starts no moment of its own.
        let mut health = Health::of(20.0);
        poison(&mut health);
        health.take(Target::Player(GameMode::Survival), damage(3.0));
        assert_eq!(health.points, 16.0);
    }

    #[test]
    fn a_damage_of_nothing_gives_no_protection() {
        // The protection comes after taking damage, and this is none.
        let mut health = Health::of(20.0);
        health.take(Target::Creature, damage(0.0));
        health.take(Target::Creature, damage(1.0));
        assert_eq!(health.points, 19.0);
    }
}

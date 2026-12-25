//! A friendly creature that is attacked runs away from where that came from
//! for a while, then calms down and wanders again (`specification/MOBS.md`,
//! Wandering and fleeing; `game-mechanics/CREATURES.md`, Friendly creatures and
//! wolves, Moving). It never fights back. Difficulty and game mode play no
//! part. How it does is in the script `data/scripts/core/fleeing.lua`, which
//! [`super::minds`] asks; here is how it hears of an attack, and the tests of
//! the rules.

use bevy::prelude::*;

/// Something other than a player has hurt a creature with an attack.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct HurtBy {
    pub creature: Entity,
    /// The creature that did, if it is still there.
    pub by: Option<Entity>,
    /// Where the attack came from.
    pub from: Vec3,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::hunting::HurtByPlayer;
    use crate::creatures::kinds::{COW, CreatureKind, GLOOMER, WOLF, all};
    use crate::creatures::minds::AtEase;
    use crate::creatures::tests::Meadow;
    use crate::creatures::wandering::tests::{START, app_with, watch};
    use crate::creatures::ways::Goal;
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::OpenWorld;
    use crate::tick::TICKS_PER_SECOND;

    /// The friendly kinds with how fast they wander and flee
    /// (`game-mechanics/CREATURES.md`, Friendly creatures and wolves, Moving).
    fn friendly() -> impl Iterator<Item = (&'static CreatureKind, f32, f32)> {
        all().iter().copied().filter_map(|kind| {
            let (wanders, flees) = match kind.id.rsplit(':').next()? {
                "cow" | "sheep" | "chicken" => (1.0, 3.0),
                "pig" => (1.0, 3.5),
                "horse" => (1.2, 8.0),
                "fish" => (2.0, 4.0),
                _ => return None,
            };
            Some((kind, wanders, flees))
        })
    }

    /// How fast it moves across the ground between each two of `places`, in
    /// blocks per second.
    fn speeds(places: &[Vec3]) -> Vec<f32> {
        let steps = places.windows(2);
        steps
            .map(|two| two[0].xz().distance(two[1].xz()) * TICKS_PER_SECOND as f32)
            .collect()
    }

    fn fastest(places: &[Vec3]) -> f32 {
        speeds(places).into_iter().fold(0.0, f32::max)
    }

    fn hit_by_player(app: &mut App, creature: Entity, from: Vec3) {
        app.world_mut()
            .write_message(HurtByPlayer { creature, from });
    }

    #[test]
    fn a_hurt_friendly_creature_runs_away_for_four_seconds_and_then_wanders_again() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves, Moving.
        for (kind, wanders, flees) in friendly() {
            for (from, by_player) in [
                (Vec3::new(1.5, 0.0, 0.0), true),
                (Vec3::new(-0.7, 0.0, 1.2), false),
            ] {
                let (mut app, creature) = app_with(kind, 5);
                watch(&mut app, creature, 10);
                if by_player {
                    hit_by_player(&mut app, creature, START + from);
                } else {
                    // As a tamed wolf will tell it (issue #60).
                    let from = START + from;
                    app.world_mut().write_message(HurtBy {
                        creature,
                        by: None,
                        from,
                    });
                }
                let case = format!("{} hit from {from}", kind.id);
                let places = watch(&mut app, creature, 80);
                let fled = (places[80] - START).xz();
                assert!(fled.length() > flees * 4.0 * 0.85, "{case}: {fled}");
                let along = fled.normalize_or_zero().dot(-from.xz().normalize());
                assert!(along > 0.9, "{case}: it ran to {fled}");
                let fast = fastest(&places);
                assert!((fast - flees).abs() < 0.05, "{case}: at {fast}");
                let calm = watch(&mut app, creature, 600);
                assert!(fastest(&calm[2..35]) == 0.0, "{case}: it stands first");
                let slow = fastest(&calm[2..]);
                assert!((slow - wanders).abs() < 0.05, "{case}: at {slow}");
            }
        }
    }

    #[test]
    fn a_creature_with_a_wall_behind_it_flees_along_the_wall() {
        // specification/MOBS.md, How creatures move: around blocks, not
        // against them.
        let (mut app, cow) = app_with(&COW, 5);
        for (x, y) in (-31..=31).flat_map(|x| (65..68).map(move |y| (x, y))) {
            let mut meadow = app.world_mut().resource_mut::<Meadow>();
            meadow.put(IVec3::new(x, y, -2), STONE_ID);
        }
        watch(&mut app, cow, 5);
        let from = START + Vec3::Z * 1.5;
        hit_by_player(&mut app, cow, from);
        let places = watch(&mut app, cow, 80);
        let apart = places[80].distance(from);
        assert!(apart > 6.0, "{apart} blocks from what hurt it");
        let still = speeds(&places).into_iter().filter(|&speed| speed == 0.0);
        let still = still.count();
        assert!(still < 10, "it stood for {still} ticks");
    }

    #[test]
    fn a_penned_creature_that_is_hurt_stays_in_its_pen_and_calms_down() {
        let (mut app, cow) = app_with(&COW, 5);
        for (x, z) in (-2_i32..=2).flat_map(|x| (-2_i32..=2).map(move |z| (x, z))) {
            if x.abs().max(z.abs()) == 2 {
                let mut meadow = app.world_mut().resource_mut::<Meadow>();
                let fence = crate::blocks::kinds::fence::FENCE.id;
                meadow.put(IVec3::new(x, 65, z), fence);
            }
        }
        watch(&mut app, cow, 5);
        hit_by_player(&mut app, cow, START + Vec3::Z * 1.0);
        let mut places = watch(&mut app, cow, 80);
        let calm = |app: &App| app.world().get::<AtEase>(cow).is_some();
        assert!(!calm(&app), "it flees");
        places.extend(watch(&mut app, cow, 2));
        assert!(calm(&app), "it is calm");
        places.extend(watch(&mut app, cow, 120));
        let inside = |place: &Vec3| (*place - START).abs().max_element() < 1.5;
        assert!(places.iter().all(inside));
    }

    #[test]
    fn only_friendly_creatures_flee() {
        // specification/MOBS.md, Attacking: the others fight back.
        for kind in [&WOLF, &GLOOMER] {
            let (mut app, creature) = app_with(kind, 5);
            let from = START + Vec3::Z;
            app.world_mut().write_message(HurtBy {
                creature,
                by: None,
                from,
            });
            watch(&mut app, creature, 3);
            assert!(app.world().get::<Goal>(creature).is_none(), "{}", kind.id);
        }
    }

    #[test]
    fn friendly_creatures_behave_the_same_on_every_difficulty_and_in_both_modes() {
        // specification/MOBS.md, Kinds of creature, and issue #240.
        let ways: Vec<Vec<Vec3>> = [
            (Difficulty::Peaceful, GameMode::Survival),
            (Difficulty::Hard, GameMode::Survival),
            (Difficulty::Peaceful, GameMode::Creative),
        ]
        .into_iter()
        .map(|(difficulty, mode)| {
            let (mut app, cow) = app_with(&COW, 5);
            app.world_mut().resource_mut::<OpenWorld>().difficulty = difficulty;
            app.insert_resource(mode);
            let mut places = watch(&mut app, cow, 400);
            hit_by_player(&mut app, cow, START);
            places.extend(watch(&mut app, cow, 100));
            places
        })
        .collect();
        assert!(fastest(&ways[0]) > 2.9, "it wandered and fled");
        assert!(ways.iter().all(|way| *way == ways[0]));
    }
}

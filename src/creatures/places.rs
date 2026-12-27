//! What a place is like in which a creature may appear (`specification/MOBS.md`,
//! Where and when creatures appear; `game-mechanics/CREATURES.md`, Creatures: appearing and
//! vanishing). Which places suit is said by the script `data/scripts/core/appearing.lua`.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use super::body::{CreatureBody, CreatureBox, has_room, squares_in};
use super::draws::Draws;
use super::ground::CreatureWorld;
use super::kinds::Form;
use crate::blocks::family::{Family, family, is_see_through};
use crate::player::ground::Collision;

/// The middle of the bottom of the square `pos`.
fn on_the_floor_of(pos: IVec3) -> Vec3 {
    pos.as_vec3() + Vec3::new(0.5, 0.0, 0.5)
}

/// A body of the sizes `form` in the block `at`, on its floor or, if it `swims`, in its middle,
/// facing a random way in which nothing of it is in a block of `world` nor, unless it swims, in a
/// fluid or a fire, and all of it is in water if it swims. `None` where there is no room for it.
pub fn body_with_room(
    world: &impl CreatureWorld,
    form: Form,
    swims: bool,
    at: IVec3,
    draws: &mut Draws,
) -> Option<CreatureBody> {
    let middle = if swims {
        (1.0 - form.height) / 2.0
    } else {
        0.0
    };
    let feet = on_the_floor_of(at) + Vec3::Y * middle;
    let free = |area: CreatureBox| {
        has_room(area, |pos| world.collision(pos))
            && squares_in(area).all(|pos| {
                let here = world.block_id(pos).map(family);
                match here {
                    Some(Family::Water) => swims,
                    Some(Family::Lava | Family::Fire) => false,
                    _ => !swims,
                }
            })
    };
    let first = draws.yaw();
    if !free(CreatureBody::at(form, feet, first).creature_box()) {
        return None;
    }
    // The way it faces is random; beside a wall it stands along the wall.
    let along = draws.below(4);
    std::iter::once(first)
        .chain((0..4).map(|turn| ((along + turn) % 4) as f32 * FRAC_PI_2))
        .map(|yaw| CreatureBody::at(form, feet, yaw))
        .find(|body| free(body.hit_box().around()))
}

/// The level and the full id of the highest block of `column`, or of the highest below the level
/// `below`.
pub fn highest_block(
    world: &impl CreatureWorld,
    column: IVec2,
    below: Option<i32>,
) -> Option<(i32, &str)> {
    let highest = world.highest_in(column);
    let from = below.map_or(highest, |below| highest.min(below - 1));
    (world.lowest()..=from).rev().find_map(|y| {
        let id = world.block_id(IVec3::new(column.x, y, column.y))?;
        Some((y, id))
    })
}

/// How many blocks of water lie on each other from `from` down.
pub fn water_down(world: &impl CreatureWorld, from: IVec3) -> u32 {
    let water = (world.lowest()..=from.y)
        .rev()
        .take_while(|&y| world.is_water(from.with_y(y)));
    // No more than the world is high, so it fits.
    water.count() as u32
}

/// The level of the space above a random solid block of `column` that `carries` a creature, which
/// is told whether the block fills its whole square, top included, and whether it is see-through.
/// `None` where the column has none with a free space above.
pub fn random_floor(
    world: &impl CreatureWorld,
    column: IVec2,
    carries: impl Fn(bool, bool) -> bool,
    draws: &mut Draws,
) -> Option<i32> {
    let at = |y: i32| IVec3::new(column.x, y, column.y);
    let floors: Vec<i32> = (world.lowest()..=world.highest_in(column))
        .filter(|&y| world.collision(at(y + 1)) == Collision::Passable)
        .filter(|&y| {
            let block = world.collision(at(y));
            block != Collision::Passable
                && world
                    .block_id(at(y))
                    .is_some_and(|id| carries(block == Collision::FULL, is_see_through(id)))
        })
        .collect();
    draws.pick(&floors).map(|floor| floor + 1)
}

/// Whether there is nothing but air between the creature of `body` and the
/// sky (`specification/MOBS.md`, Where creatures vanish, Daylight).
pub fn is_in_the_open(world: &impl CreatureWorld, body: &CreatureBody) -> bool {
    let head = body.creature_box().max;
    let column = body.feet.floor().as_ivec3().xz();
    (head.y.ceil() as i32..=world.highest_in(column))
        .all(|y| world.block_id(IVec3::new(column.x, y, column.y)).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::breaking::{LAVA_ID, WATER_ID};
    use crate::blocks::kinds::{fence, glass, leaves};
    use crate::creatures::appearing::tests::place_by_the_script;
    use crate::creatures::kinds::CreatureKind;
    use crate::creatures::kinds::{COW, FISH, GLOOMER, MURKLING};
    use crate::creatures::tests::Meadow;
    use crate::light::place::PlaceLight;
    use crate::scripting::appearing::AppearingScript;
    use crate::worldgen::WorldSeed;
    use crate::worldgen::terrain::SAND_ID;

    const COLUMN: IVec2 = IVec2::new(3, 5);

    /// The places the script `data/scripts/core/appearing.lua` finds.
    fn on_the_land(world: &Meadow, kind: &CreatureKind) -> Option<CreatureBody> {
        place_by_the_script("place_on_land", world, kind, COLUMN, &mut draws())
    }

    fn in_the_sea(world: &Meadow, kind: &CreatureKind, draws: &mut Draws) -> Option<CreatureBody> {
        place_by_the_script("place_in_sea", world, kind, COLUMN, draws)
    }

    fn on_full_ground(world: &Meadow, kind: &CreatureKind) -> Option<CreatureBody> {
        place_by_the_script("place_on_full_ground", world, kind, COLUMN, &mut draws())
    }

    fn draws() -> Draws {
        Draws::named(WorldSeed::chosen(1), "test")
    }

    /// Whether a cow finds a place on the land of the column, and at which
    /// level.
    fn cow_level(world: &Meadow) -> Option<f32> {
        on_the_land(world, &COW).map(|body| body.feet.y)
    }

    fn above(y: i32) -> IVec3 {
        IVec3::new(COLUMN.x, y, COLUMN.y)
    }

    #[test]
    fn an_animal_appears_on_grass_or_sand_under_the_sky_or_leaves_only() {
        // specification/MOBS.md, Friendly and neutral creatures: on grass
        // block, grass or sand, in daylight places, never in caves or water.
        let mut world = Meadow::default();
        assert_eq!(cow_level(&world), Some(65.0), "on the grass block");
        world.put(above(80), leaves::ID);
        world.put(above(65), "wanderlands:block:grass");
        assert_eq!(cow_level(&world), Some(65.0), "in grass, under a tree");
        world.put(above(64), SAND_ID);
        assert_eq!(cow_level(&world), Some(65.0), "on sand");
        world.put(above(64), "wanderlands:block:stone");
        assert_eq!(cow_level(&world), None, "on bare stone");
        let mut roofed = Meadow::default();
        roofed.put(above(80), "wanderlands:block:stone");
        assert_eq!(cow_level(&roofed), None, "under a roof");
        let mut wet = Meadow::default();
        wet.put(above(65), WATER_ID);
        assert_eq!(cow_level(&wet), None, "in water");
    }

    #[test]
    fn a_creature_appears_only_where_nothing_of_it_is_in_a_block() {
        // Issue #182: never seen inside a solid block. A pit one block wide
        // has room for a gloomer to stand, but not for its arms.
        let mut world = Meadow::default();
        for (x, z) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, 1),
            (-1, 1),
            (1, -1),
        ] {
            for y in 65..68 {
                world.put(above(y) + IVec3::new(x, 0, z), "wanderlands:block:stone");
            }
        }
        assert_eq!(on_full_ground(&world, &GLOOMER), None);
        // Opened to the north and the south, a murkling lies along it.
        for y in 65..68 {
            world.take(above(y) + IVec3::Z);
            world.take(above(y) - IVec3::Z);
        }
        let place = on_full_ground(&world, &MURKLING);
        assert!(
            place.is_some_and(|body| has_room(body.hit_box().around(), |pos| {
                crate::player::ground::Ground::collision(&world, pos)
            }))
        );
    }

    #[test]
    fn a_hostile_creature_appears_on_solid_full_blocks_only() {
        // Issue #222: never on glass, leaves, stairs, a fence, a bed or in
        // water.
        let place = |id: &'static str, on_it: Option<&'static str>| {
            let mut world = Meadow::default();
            world.put(above(64), id);
            if let Some(id) = on_it {
                world.put(above(65), id);
            }
            on_full_ground(&world, &GLOOMER).is_some()
        };
        assert!(place("wanderlands:block:stone", None));
        for id in [
            glass::ID,
            leaves::ID,
            fence::FENCE_ID,
            fence::FENCE_GATE_ID,
            crate::blocks::kinds::bed::BED.id,
            crate::blocks::kinds::stairs::Stairs::STONE_ID,
            WATER_ID,
        ] {
            assert!(!place(id, None), "on {id}");
        }
        for fluid in [WATER_ID, LAVA_ID] {
            assert!(!place("wanderlands:block:stone", Some(fluid)), "in {fluid}");
        }
    }

    #[test]
    fn a_place_is_dark_enough_without_light_from_blocks_and_at_level_7_or_less() {
        // game-mechanics/CREATURES.md, Creatures: appearing and vanishing.
        let light = |sky_by_day, blocks| PlaceLight { sky_by_day, blocks };
        let mut script = AppearingScript::default();
        let mut is_dark_there =
            |light: PlaceLight, open_sky: u8| script.is_dark(light.level(open_sky), light.blocks);
        assert!(is_dark_there(light(7, 0), 15));
        assert!(!is_dark_there(light(8, 0), 15));
        assert!(
            !is_dark_there(light(0, 1), 15),
            "the faintest light of a torch"
        );
        assert!(
            is_dark_there(light(15, 0), crate::light::open_sky_level(18_000)),
            "night"
        );
    }

    #[test]
    fn a_fish_appears_with_all_of_it_in_the_water() {
        let mut world = Meadow::default();
        assert_eq!(in_the_sea(&world, &FISH, &mut draws()), None);
        for x in -1..=1 {
            for z in -1..=1 {
                for y in 60..=64 {
                    world.put(above(y) + IVec3::new(x, 0, z), WATER_ID);
                }
            }
        }
        let mut draws = draws();
        for _ in 0..20 {
            let fish = in_the_sea(&world, &FISH, &mut draws);
            assert!(fish.is_some_and(|fish| {
                squares_in(fish.hit_box().around()).all(|pos| world.block_id(pos) == Some(WATER_ID))
            }));
        }
    }
}

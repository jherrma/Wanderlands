//! Where a creature may appear (`specification/MOBS.md`, Where and when
//! creatures appear; `game-mechanics/CREATURES.md`, Creatures: appearing and
//! vanishing).

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use super::body::{CreatureBody, CreatureBox, has_room, squares_in};
use super::draws::Draws;
use super::ground::CreatureWorld;
use super::kinds::Form;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::family::{Family, family, is_see_through};
use crate::light::place::PlaceLight;
use crate::player::ground::Collision;
use crate::worldgen::terrain::SAND_ID;

/// The middle of the bottom of the square `pos`.
fn on_the_floor_of(pos: IVec3) -> Vec3 {
    pos.as_vec3() + Vec3::new(0.5, 0.0, 0.5)
}

/// A body of the sizes `form` at `feet`, facing a random way in which
/// nothing of it is in a block of `world` nor, unless it `swims`, in a fluid
/// or a fire, and all of it is in water if it swims. `None` where there is no
/// room for it.
fn body_with_room(
    world: &impl CreatureWorld,
    form: Form,
    swims: bool,
    feet: Vec3,
    draws: &mut Draws,
) -> Option<CreatureBody> {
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

/// A place on the surface of the land for a creature of the sizes `form` in
/// the column of `column`: on the grass block or sand that lies in the open,
/// with nothing but leaves and plants above it, where daylight falls. `None`
/// where the column has no such ground or no room.
pub fn on_the_land(
    world: &impl CreatureWorld,
    form: Form,
    column: IVec2,
    draws: &mut Draws,
) -> Option<CreatureBody> {
    let ground = (world.lowest()..=world.highest_in(column))
        .rev()
        .find(|&y| {
            let here = world.block_id(IVec3::new(column.x, y, column.y));
            here.is_some_and(|id| !matches!(family(id), Family::Leaves | Family::Plant(_)))
        })?;
    let ground = IVec3::new(column.x, ground, column.y);
    let id = world.block_id(ground)?;
    if id != GRASS_BLOCK_ID && id != SAND_ID {
        return None;
    }
    body_with_room(
        world,
        form,
        false,
        on_the_floor_of(ground + IVec3::Y),
        draws,
    )
}

/// A place in the sea for a creature of the sizes `form` in the column of
/// `column`, at any depth of the water that lies open to the sky there.
/// `None` where there is no water or no room.
pub fn in_the_sea(
    world: &impl CreatureWorld,
    form: Form,
    column: IVec2,
    draws: &mut Draws,
) -> Option<CreatureBody> {
    let at = |y: i32| IVec3::new(column.x, y, column.y);
    let top = (world.lowest()..=world.highest_in(column))
        .rev()
        .find(|&y| world.block_id(at(y)).is_some())?;
    let water: Vec<i32> = (world.lowest()..=top)
        .rev()
        .take_while(|&y| world.is_water(at(y)))
        .collect();
    let level = draws.pick(&water)?;
    let middle = (1.0 - form.height) / 2.0;
    let feet = on_the_floor_of(at(level)) + Vec3::Y * middle;
    body_with_room(world, form, true, feet, draws)
}

/// Whether the block at `pos` is solid and fills its whole square, top
/// included, and is neither glass nor leaves.
fn is_full_ground(world: &impl CreatureWorld, pos: IVec3) -> bool {
    world.collision(pos) == Collision::FULL
        && world.block_id(pos).is_some_and(|id| !is_see_through(id))
}

/// A place for a hostile creature of the sizes `form` somewhere in the
/// column of `column`, above or under the ground, on a solid full block.
/// `None` where the column has none with room. The light there is not looked
/// at.
pub fn on_full_ground(
    world: &impl CreatureWorld,
    form: Form,
    column: IVec2,
    draws: &mut Draws,
) -> Option<CreatureBody> {
    let at = |y: i32| IVec3::new(column.x, y, column.y);
    let floors: Vec<i32> = (world.lowest()..=world.highest_in(column))
        .filter(|&y| world.collision(at(y + 1)) == Collision::Passable)
        .filter(|&y| is_full_ground(world, at(y)))
        .collect();
    let floor = draws.pick(&floors)?;
    body_with_room(world, form, false, on_the_floor_of(at(floor + 1)), draws)
}

/// Whether a hostile creature may appear in a place lit by `light` while the
/// open sky has the level `open_sky`: no light from blocks reaches it, and it
/// is no brighter than `dark_enough`.
pub fn is_dark(light: PlaceLight, open_sky: u8, dark_enough: u8) -> bool {
    light.blocks == 0 && light.level(open_sky) <= dark_enough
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
    use crate::creatures::kinds::{COW, FISH, GLOOMER, MURKLING};
    use crate::creatures::spawning::of_the_base_game;
    use crate::creatures::tests::Meadow;
    use crate::worldgen::WorldSeed;

    const COLUMN: IVec2 = IVec2::new(3, 5);

    fn draws() -> Draws {
        Draws::named(WorldSeed::chosen(1), "test")
    }

    /// Whether a cow finds a place on the land of the column, and at which
    /// level.
    fn cow_level(world: &Meadow) -> Option<f32> {
        on_the_land(world, COW.grown, COLUMN, &mut draws()).map(|body| body.feet.y)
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
        let place = |form| on_full_ground(&world, form, COLUMN, &mut draws());
        assert_eq!(place(GLOOMER.grown), None);
        // Opened to the north and the south, a murkling lies along it.
        for y in 65..68 {
            world.take(above(y) + IVec3::Z);
            world.take(above(y) - IVec3::Z);
        }
        let place = on_full_ground(&world, MURKLING.grown, COLUMN, &mut draws());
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
            on_full_ground(&world, GLOOMER.grown, COLUMN, &mut draws()).is_some()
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
        let is_dark_there = |light: PlaceLight, open_sky: u8| {
            is_dark(light, open_sky, of_the_base_game().dark_enough)
        };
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
        assert_eq!(in_the_sea(&world, FISH.grown, COLUMN, &mut draws()), None);
        for x in -1..=1 {
            for z in -1..=1 {
                for y in 60..=64 {
                    world.put(above(y) + IVec3::new(x, 0, z), WATER_ID);
                }
            }
        }
        let mut draws = draws();
        for _ in 0..20 {
            let fish = in_the_sea(&world, FISH.grown, COLUMN, &mut draws);
            assert!(fish.is_some_and(|fish| {
                squares_in(fish.hit_box().around()).all(|pos| world.block_id(pos) == Some(WATER_ID))
            }));
        }
    }
}

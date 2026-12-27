use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use super::*;
use crate::app_state::{AppState, InGameOverlay, UsedBlock};
use crate::blocks::breaking::WATER_ID;
use crate::blocks::kinds::bed::{BED, Bed, Half};
use crate::blocks::kinds::bedrock::BEDROCK;
use crate::blocks::kinds::chest::{CHEST_ID, ChestPlaces};
use crate::blocks::kinds::furnace::FURNACE_ID;
use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::kinds::stone::{COBBLESTONE_ITEM_ID, STONE_ID};
use crate::blocks::kinds::torch;
use crate::blocks::state::{BlockStates, FACING};
use crate::combat::damage::DamagePlugin;
use crate::creatures::arrows::{Flight, arrow, move_arrows};
use crate::creatures::creature;
use crate::creatures::fleeing::HurtBy;
use crate::creatures::kinds::{COW, WOLF};
use crate::difficulty::Difficulty;
use crate::falling::FallingPlugin;
use crate::fluids::{FluidWorld, FluidsPlugin};
use crate::inventory::drops::ItemWorld;
use crate::items::stack::ItemStack;
use crate::player::health::{MAX_HEALTH, full_health};
use crate::player::screens::OpenScreen;
use crate::player::testing::OwnPlayer;
use crate::tick::{TICK, TICKS_PER_SECOND};
use crate::world::streaming::MadeWorld;
use crate::worldgen::WorldSeed;

/// The block in which the blasts of the tests go off, high in the air.
const CENTRE: IVec3 = IVec3::new(8, 200, 8);
const COAL: &str = "wanderlands:item:coal";
const SAND: &str = "wanderlands:block:sand";
/// What a blast on hard takes at its centre (`game-mechanics/CREATURES.md`,
/// Hostile creatures: damage), from a creature as from the player.
const FULL_DAMAGE: f32 = 18.0;

/// The middle of [`CENTRE`].
fn middle() -> Vec3 {
    CENTRE.as_vec3() + Vec3::splat(0.5)
}

/// The places up to `reach` blocks from [`CENTRE`] in each direction.
fn cube(reach: i32) -> impl Iterator<Item = IVec3> {
    let steps = move || -reach..=reach;
    steps().flat_map(move |x| {
        steps().flat_map(move |y| steps().map(move |z| CENTRE + IVec3::new(x, y, z)))
    })
}

/// A test app in play on hard, one tick for each update, in a world whose
/// blocks fall and whose fluids flow, with nothing near [`CENTRE`].
fn app() -> App {
    let mut world = MadeWorld::new(WorldSeed::chosen(1));
    for x in -1..=1 {
        for z in -1..=1 {
            world.make_chunk(IVec2::new(x, z));
        }
    }
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
        .init_state::<AppState>()
        .add_sub_state::<InGameOverlay>()
        .insert_resource(world)
        .init_resource::<BlockContents>()
        .insert_resource(Difficulty::Hard)
        .add_plugins((
            DamagePlugin,
            FallingPlugin::<MadeWorld>::default(),
            FluidsPlugin::<MadeWorld>::default(),
            BlastPlugin::<MadeWorld>::default(),
        ));
    app.update();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    app.update();
    app
}

/// [`app`] with a block of stone, 11 blocks wide, around [`CENTRE`].
fn app_in_stone() -> App {
    let mut app = app();
    for pos in cube(5) {
        put(&mut app, pos, STONE_ID);
    }
    app
}

fn put(app: &mut App, pos: IVec3, id: &str) {
    let mut world = app.world_mut().resource_mut::<MadeWorld>();
    assert_eq!(world.set_block(pos, id), Ok(()), "{id} at {pos}");
}

fn set_off(app: &mut App) {
    app.world_mut().write_message(Blast::of_a_cackler(middle()));
    app.update();
}

fn world(app: &App) -> &MadeWorld {
    app.world().resource::<MadeWorld>()
}

/// The places near the centre that hold no block.
fn empty(app: &App) -> Vec<IVec3> {
    cube(5)
        .filter(|&pos| world(app).block_id(pos).is_none())
        .collect()
}

/// How many of `item` lie in the place `pos`.
fn lying(app: &App, pos: IVec3, item: &str) -> u32 {
    let items = world(app).lying_items().iter();
    items
        .filter(|lying| lying.position.floor().as_ivec3() == pos && lying.stack.id == item)
        .map(|lying| lying.stack.count)
        .sum()
}

/// Puts a player whose nearest side is `distance` blocks east of the centre.
fn put_player(app: &mut App, distance: f32) -> Entity {
    let feet = middle() + Vec3::X * (distance + WIDTH / 2.0);
    app.world_mut()
        .spawn((Body::at(feet, 0.0), full_health()))
        .id()
}

/// The health points `player` lost and where they stand.
fn player(app: &App, player: Entity) -> (f32, Vec3) {
    let lost = (app.world().get::<Health>(player)).map_or(0.0, |health| MAX_HEALTH - health.points);
    let feet = (app.world().get::<Body>(player)).map_or(Vec3::ZERO, |body| body.feet);
    (lost, feet)
}

#[test]
fn a_blast_leaves_a_crater_with_items_but_for_its_middle() {
    // game-mechanics/CREATURES.md, The cackler's blast: blocks within 3 go,
    // those within 1, corners included, leave nothing.
    let mut app = app_in_stone();
    set_off(&mut app);
    let crater = empty(&app);
    for axis in [IVec3::X, IVec3::Y, IVec3::Z] {
        for way in [axis, -axis] {
            assert!(crater.contains(&(CENTRE + way * 3)), "3 blocks {way}");
            assert!(!crater.contains(&(CENTRE + way * 4)), "4 blocks {way}");
        }
    }
    for pos in cube(5) {
        let in_the_middle = cube(1).any(|near| near == pos);
        let left = u32::from(crater.contains(&pos) && !in_the_middle);
        // Stone gives cobblestone, to a pickaxe only.
        assert_eq!(lying(&app, pos, COBBLESTONE_ITEM_ID), left, "at {pos}");
    }
    assert!(
        cube(1).all(|pos| crater.contains(&pos)),
        "the middle is gone"
    );
}

#[test]
fn bedrock_and_obsidian_survive_a_blast_beside_them() {
    // specification/MOBS.md, The cackler's blast.
    let mut app = app_in_stone();
    let (bedrock, obsidian) = (CENTRE + IVec3::X, CENTRE - IVec3::X * 2);
    put(&mut app, bedrock, BEDROCK.id);
    put(&mut app, obsidian, OBSIDIAN_ID);
    set_off(&mut app);
    assert_eq!(world(&app).block_id(bedrock), Some(BEDROCK.id));
    assert_eq!(world(&app).block_id(obsidian), Some(OBSIDIAN_ID));
}

#[test]
fn the_same_blocks_go_on_every_difficulty_and_in_both_modes() {
    let craters: Vec<_> = Difficulty::ALL
        .into_iter()
        .flat_map(|level| [(level, GameMode::Survival), (level, GameMode::Creative)])
        .map(|(difficulty, mode)| {
            let mut app = app_in_stone();
            app.insert_resource(difficulty);
            app.play_in(mode);
            set_off(&mut app);
            empty(&app)
        })
        .collect();
    assert!(!craters[0].is_empty(), "there is a crater");
    assert!(craters.iter().all(|crater| *crater == craters[0]));
}

#[test]
fn what_a_destroyed_furnace_or_chest_held_lies_there() {
    // specification/MOBS.md, The cackler's blast; specification/BLOCKS.md,
    // Chest: it drops itself and every item in it.
    let mut app = app_in_stone();
    let (furnace, chest) = (CENTRE + IVec3::X * 2, CENTRE + IVec3::Z * 2);
    put(&mut app, furnace, FURNACE_ID);
    put(&mut app, chest, CHEST_ID);
    let mut contents = app.world_mut().resource_mut::<BlockContents>();
    if let Some(placed) = contents.furnace_mut(furnace) {
        placed.slots.fuel = Some(ItemStack::new(COAL, 5));
    }
    contents.change_chest(ChestPlaces::single(chest), |slots| {
        slots[3] = Some(ItemStack::new(COAL, 7));
    });
    set_off(&mut app);
    assert_eq!(lying(&app, furnace, COAL), 5);
    assert_eq!(lying(&app, furnace, "wanderlands:item:furnace"), 1);
    assert_eq!(lying(&app, chest, COAL), 7);
    assert_eq!(lying(&app, chest, "wanderlands:item:chest"), 1);
    let contents = app.world().resource::<BlockContents>();
    assert!(contents.furnace(furnace).is_none() && contents.chest(chest).is_none());
}

#[test]
fn the_screen_of_a_destroyed_furnace_closes() {
    // An open screen does not pause the world, and what is put into a furnace
    // that is gone would be lost.
    for (place, after) in [
        (CENTRE + IVec3::X * 2, InGameOverlay::None),
        (CENTRE + IVec3::X * 5, InGameOverlay::Furnace),
    ] {
        let mut app = app();
        put(&mut app, place, FURNACE_ID);
        crate::player::screens::add_screens(&mut app);
        app.give((OpenScreen::default(), UsedBlock(place)));
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Furnace);
        app.update();
        set_off(&mut app);
        app.update();
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), after, "furnace at {place}");
    }
}

#[test]
fn a_torch_on_a_destroyed_block_breaks_and_gives_its_drop() {
    // specification/BLOCKS.md, Torch: none is left hanging in the air.
    let mut app = app();
    let ground = CENTRE + IVec3::Y * 3;
    let above = ground + IVec3::Y;
    put(&mut app, ground, STONE_ID);
    put(&mut app, above, torch::ID);
    assert_eq!(
        crate::blocks::place::resting_on(world(&app), ground),
        [above],
        "it is set on it"
    );
    set_off(&mut app);
    assert_eq!(world(&app).block_id(above), None);
    assert_eq!(lying(&app, above, "wanderlands:item:torch"), 1);
}

#[test]
fn a_bed_partly_in_a_blast_goes_whole_and_gives_one_bed_with_the_torch_on_it() {
    // specification/BLOCKS.md, Bed: it is one block of two squares, and Torch;
    // game-mechanics/CREATURES.md, The cackler's blast: what is within 1 leaves
    // nothing. Its near square lies in that middle, or at the crater's edge.
    let facing = Facing::East;
    let bed = |half| (BED.id, Bed { facing, half }.states());
    for from in [1, 3] {
        let mut app = app();
        let [near, far, torch] = [0, 1, 2].map(|x| CENTRE + IVec3::X * (from + x));
        let east = BlockStates::new().with(FACING, "east").unwrap_or_default();
        let mut world = app.world_mut().resource_mut::<MadeWorld>();
        for (pos, (id, states)) in [
            (near, bed(Half::Near)),
            (far, bed(Half::Far)),
            (torch, (torch::ID, east)),
        ] {
            assert_eq!(world.set_block_with_states(pos, id, &states), Ok(()));
        }
        set_off(&mut app);
        for pos in [near, far, torch] {
            assert_eq!(
                self::world(&app).block_id(pos),
                None,
                "{pos}, bed from {from}"
            );
        }
        for item in ["wanderlands:item:bed", "wanderlands:item:torch"] {
            let lies = cube(6).map(|pos| lying(&app, pos, item)).sum::<u32>();
            assert_eq!(lies, 1, "{item}, bed from {from}");
        }
    }
}

#[test]
fn a_blast_hurts_and_pushes_the_player_less_with_distance() {
    // game-mechanics/CREATURES.md, Hostile creatures: damage, and The
    // cackler's blast: 8, 14 and 18 points and 3 blocks at the centre, evenly
    // down to none at 6 blocks. In creative mode it does not hurt.
    let (survival, creative) = (GameMode::Survival, GameMode::Creative);
    for (difficulty, mode, full) in [
        (Difficulty::Easy, survival, 8.0),
        (Difficulty::Medium, survival, 14.0),
        (Difficulty::Hard, survival, 18.0),
        (Difficulty::Hard, creative, 0.0),
    ] {
        for (distance, share) in [(1.5, 0.75), (3.0, 0.5), (6.5, 0.0)] {
            let mut app = app();
            app.insert_resource(difficulty);
            app.play_in(mode);
            let hit = put_player(&mut app, distance);
            let before = player(&app, hit).1;
            set_off(&mut app);
            let (lost, feet) = player(&app, hit);
            let case = format!("{difficulty:?} {mode:?} {distance} blocks away");
            assert!((lost - full * share).abs() < 1e-3, "{case}: lost {lost}");
            let pushed = feet - before;
            assert!(
                pushed.distance(Vec3::X * 3.0 * share) < 1e-3,
                "{case}: pushed by {pushed}"
            );
        }
    }
}

#[test]
fn a_blast_does_not_push_a_player_who_just_returned() {
    // specification/PLAYER.md, Death and return.
    let mut app = app();
    let hit = put_player(&mut app, 1.5);
    app.world_mut()
        .entity_mut(hit)
        .insert(full_health().safe_for(100));
    let before = player(&app, hit).1;
    set_off(&mut app);
    assert_eq!(player(&app, hit), (0.0, before));
}

#[test]
fn a_push_stops_at_a_block_that_survives() {
    // specification/TOOLS-AND-WEAPONS.md, Being hit: never through a block.
    let mut app = app();
    let wall = CENTRE + IVec3::X * 3;
    for y in -1..=2 {
        put(&mut app, wall + IVec3::Y * y, OBSIDIAN_ID);
    }
    let hit = put_player(&mut app, 1.0);
    set_off(&mut app);
    let (lost, feet) = player(&app, hit);
    assert!(lost > 0.0, "hurt");
    let side = feet.x + WIDTH / 2.0;
    assert!((side - wall.x as f32).abs() < 1e-3, "at the wall: {side}");
}

#[test]
fn a_blast_hurts_creatures_as_much_as_the_player_and_pushes_them() {
    // More health than the blast takes, to see how much that is.
    let health = 100.0;
    let mut app = app();
    let creatures = [(&COW, 2.0), (&WOLF, 4.0), (&COW, 9.0)].map(|(kind, distance)| {
        let feet = middle() + Vec3::Z * distance;
        let mut spawned = app.world_mut().spawn(creature(kind, false, feet, 0.0));
        (spawned.insert(Health::of(health)).id(), feet)
    });
    set_off(&mut app);
    let [near, further, far] = creatures.map(|(entity, feet)| {
        let left = app.world().get::<Health>(entity).map(|h| h.points);
        let now = app.world().get::<CreatureBody>(entity).map(|b| b.feet);
        (
            health - left.unwrap_or(health),
            now.unwrap_or(feet).z - feet.z,
        )
    });
    assert!(near.0 > further.0 && further.0 > 0.0, "hurt");
    assert!(near.0 < FULL_DAMAGE, "less than at the centre");
    assert!(
        near.0 > FULL_DAMAGE / 2.0,
        "1.55 of 6 blocks away: {near:?}"
    );
    assert!(near.1 > further.1 && further.1 > 0.0, "pushed");
    assert_eq!(far, (0.0, 0.0), "beyond 6 blocks");
}

#[test]
fn only_the_creatures_a_blast_hurts_get_to_know_where_it_was() {
    // specification/MOBS.md, Wandering and fleeing: a friendly creature runs
    // away from whatever hurt it.
    let mut app = app();
    let [near, _] = [2.0, 9.0].map(|distance| {
        let feet = middle() + Vec3::Z * distance;
        app.world_mut().spawn(creature(&COW, false, feet, 0.0)).id()
    });
    set_off(&mut app);
    let hurts = app.world().resource::<Messages<HurtBy>>();
    let told: Vec<HurtBy> = hurts.get_cursor().read(hurts).copied().collect();
    let from = middle();
    assert_eq!(
        told,
        [HurtBy {
            by: None,
            creature: near,
            from
        }]
    );
}

#[test]
fn items_and_landed_arrows_near_the_blast_are_gone() {
    // specification/MOBS.md, The cackler's blast.
    let mut app = app();
    app.add_systems(FixedUpdate, move_arrows::<MadeWorld>.before(live));
    let (near, far) = (CENTRE + IVec3::X, CENTRE + IVec3::X * 7);
    let ground = CENTRE - IVec3::Y * 2;
    put(&mut app, ground, STONE_ID);
    let mut made = app.world_mut().resource_mut::<MadeWorld>();
    for pos in [near, far] {
        made.drop_stack(pos, ItemStack::new(COAL, 1));
    }
    let straight = Flight {
        speed: 1.0,
        drop: 0.0,
    };
    let shot = arrow(middle(), Vec3::NEG_Y, straight);
    app.world_mut().spawn_batch(shot);
    for _ in 0..5 {
        app.update();
    }
    let mut arrows = app.world_mut().query::<&Arrow>();
    let landed = arrows.iter(app.world()).filter(|a| a.has_landed()).count();
    assert_eq!(landed, 1, "the arrow sticks in the ground");
    set_off(&mut app);
    assert_eq!(arrows.iter(app.world()).count(), 0, "the arrow is gone");
    assert_eq!(lying(&app, near, COAL), 0);
    assert_eq!(lying(&app, far, COAL), 1);
}

#[test]
fn a_blast_under_water_does_the_same_and_the_water_flows_in() {
    // specification/MOBS.md, The cackler's blast; specification/FLUIDS.md,
    // How water spreads.
    let mut dry = app_in_stone();
    let mut wet = app_in_stone();
    // The centre and the way up from it are flooded.
    let shaft: Vec<IVec3> = (0..=5).map(|y| CENTRE + IVec3::Y * y).collect();
    for &pos in &shaft {
        put(&mut dry, pos, "wanderlands:block:air");
        let mut world = wet.world_mut().resource_mut::<MadeWorld>();
        assert!(world.replace(pos, Some(WATER_ID), Some(0)));
    }
    let [(dry_hit, dry_crater), (wet_hit, wet_crater)] = [&mut dry, &mut wet].map(|app| {
        let hit = put_player(app, 1.0);
        set_off(app);
        let crater: Vec<IVec3> = cube(5)
            .filter(|&pos| world(app).block_id(pos) != Some(STONE_ID))
            .collect();
        (player(app, hit), crater)
    });
    assert_eq!(wet_crater, dry_crater);
    assert_eq!(wet_hit, dry_hit);
    assert!(wet_hit.0 > 0.0, "hurt");
    for _ in 0..60 {
        wet.update();
    }
    let bottom = CENTRE - IVec3::Y * 3;
    assert_eq!(world(&wet).block_id(bottom), Some(WATER_ID));
}

#[test]
fn sand_over_the_crater_falls_into_it() {
    // specification/FALLING-BLOCKS.md, Rules.
    let mut app = app_in_stone();
    let sand = CENTRE + IVec3::Y * 4;
    put(&mut app, sand, SAND);
    set_off(&mut app);
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(world(&app).block_id(sand), None);
    assert_eq!(world(&app).block_id(CENTRE - IVec3::Y * 3), Some(SAND));
}

#[test]
fn a_blast_whose_script_fails_does_nothing() {
    // AGENTS.md rules 28 and 35.
    let mut app = app_in_stone();
    app.insert_non_send(BlastScript::test("function takes() error('oh no') end"));
    let hit = put_player(&mut app, 1.5);
    let before = player(&app, hit);
    set_off(&mut app);
    set_off(&mut app);
    assert_eq!(empty(&app), []);
    assert_eq!(player(&app, hit), before);
}

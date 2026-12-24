//! Buckets in use: an empty bucket is filled from the still water or still
//! lava the player points at, and a filled one is poured out beside the
//! pointed block (`specification/FLUIDS.md`, Buckets; `specification/ITEMS.md`,
//! Containers). The use itself, with the mouse or a controller, comes from
//! [`super::placing`]; the reach that stops at still fluid is in
//! [`super::pointing`]. A fluid taken or poured is a changed block like any
//! other, so the fluids around it flow and dry up, and it is saved.
//!
//! In creative mode the bucket in hand stays as it is, filled, poured out or
//! used on lava (`specification/GAME-MODES.md`, Creative). The filled bucket
//! goes into the inventory.

use bevy::math::IVec3;

use super::ground::BlockEditor;
use super::movement::Body;
use super::placing::place_beside;
use crate::fluids::is_fluid;
use crate::inventory::Inventory;
use crate::items::buckets::Bucket;
use crate::items::stack::ItemStack;
use crate::modes::GameMode;

/// Whether the item in hand is an empty bucket, which points at still fluid.
pub(super) fn holds_empty_bucket(inventory: &Inventory) -> bool {
    inventory
        .item_in_hand()
        .and_then(|held| Bucket::from_id(&held.id))
        .is_some_and(|bucket| bucket.fluid().is_none())
}

/// Uses the `bucket` in hand while the player with `body` points at the block
/// at `pointed`: fills an empty one, pours out a filled one.
pub(super) fn use_bucket<G: BlockEditor>(
    world: &mut G,
    inventory: &mut Inventory,
    body: &Body,
    pointed: IVec3,
    bucket: Bucket,
    mode: GameMode,
) {
    let turned = match bucket.fluid() {
        None => fill(world, inventory, pointed, bucket, mode),
        Some(fluid) => pour(world, body, pointed, fluid)
            .then(|| bucket.emptied())
            .filter(|_| mode != GameMode::Creative),
    };
    let Some(turned) = turned else {
        return;
    };
    let turned = ItemStack::new(turned.id(), 1);
    let rest = if mode == GameMode::Creative {
        (inventory.add(&turned) == 0).then_some(turned)
    } else {
        inventory.turn_selected_into(turned)
    };
    if let Some(rest) = rest {
        world.drop_item(body.feet.floor().as_ivec3(), rest);
    }
}

/// Takes the still fluid at `pointed` away and returns the bucket that holds
/// it; `None` when there is none to take. A wood bucket used on lava is
/// consumed, but for creative mode, and the lava stays (`specification/ITEMS.md`,
/// Containers).
fn fill<G: BlockEditor>(
    world: &mut G,
    inventory: &mut Inventory,
    pointed: IVec3,
    bucket: Bucket,
    mode: GameMode,
) -> Option<Bucket> {
    if !world.is_still_fluid(pointed) {
        return None;
    }
    let Some(filled) = bucket.filled_with(world.block_id(pointed)?) else {
        if mode != GameMode::Creative {
            inventory.take_selected(false);
        }
        return None;
    };
    world.remove_block(pointed).then_some(filled)
}

/// Puts `fluid`, still, beside the block at `pointed`, on the side the player
/// looks at, if that place holds air or a flowing fluid. Unlike a placed block
/// it never takes the place of a replaceable block. Returns whether it was put
/// there. A fluid stops nobody, so it may be poured where the player stands.
fn pour<G: BlockEditor>(world: &mut G, body: &Body, pointed: IVec3, fluid: &str) -> bool {
    let Some(target) = place_beside(body, pointed).filter(|&target| world.holds(target)) else {
        return false;
    };
    if let Some(here) = world.block_id(target) {
        if !is_fluid(here) || world.is_still_fluid(target) {
            return false;
        }
        world.remove_block(target);
    }
    world.put_block(target, fluid)
}

#[cfg(test)]
mod tests {
    use bevy::input::InputPlugin;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;

    use super::*;
    use crate::app_state::{AppState, InGameOverlay};
    use crate::blocks::breaking::{LAVA_ID, WATER_ID};
    use crate::controls::simulated::{connect, set_button, set_mouse_button};
    use crate::fluids::{FluidWorld, FluidsPlugin};
    use crate::items::buckets::{
        IRON_BUCKET_ID, IRON_LAVA_BUCKET_ID, IRON_WATER_BUCKET_ID, WOOD_BUCKET_ID,
        WOOD_WATER_BUCKET_ID,
    };
    use crate::player::ground::Ground;
    use crate::player::pointing::{Pointed, PointedAt};
    use crate::player::{BlockEditingPlugin, GroundPlugin, PlayerPlugin};
    use crate::world::flat::ShownWorld;

    const DIRT: &str = "wanderlands:item:dirt";
    const POPPY: &str = "wanderlands:block:poppy";
    /// A place in the ground, two blocks from the player, for a pool of one
    /// block.
    const POOL: IVec3 = IVec3::new(34, 64, 32);
    /// The place a fluid poured out on the ground at `POOL` goes.
    const ON_GROUND: IVec3 = IVec3::new(34, 65, 32);

    /// The player in the flat world, looking at the top of `POOL`, with
    /// `held` in hand and a controller connected, after `prepare` set up the
    /// world. Each update is one tick.
    fn app(held: ItemStack, prepare: impl FnOnce(&mut ShownWorld)) -> (App, Entity) {
        let mut world = ShownWorld::default();
        prepare(&mut world);
        // The world as it was made: its fluids are at rest.
        let _ = world.take_fluid_changes();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, InputPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .init_state::<AppState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(world)
            .add_plugins((
                PlayerPlugin,
                GroundPlugin::<ShownWorld>::default(),
                BlockEditingPlugin::<ShownWorld>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let mut hotbar: [Option<ItemStack>; crate::inventory::HOTBAR_SLOTS] = Default::default();
        hotbar[0] = Some(held);
        app.insert_resource(Inventory::from_slots(hotbar, Default::default(), 0));
        let pad = connect(&mut app);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        look_at(&mut app, POOL.as_vec3() + Vec3::new(0.5, 1.0, 0.5));
        (app, pad)
    }

    /// Turns the player's eyes to `point` and lets pointing follow.
    fn look_at(app: &mut App, point: Vec3) {
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            let to = point - body.feet - Vec3::Y * body.eye_height();
            body.yaw = (-to.x).atan2(-to.z);
            body.pitch = to.y.atan2(to.x.hypot(to.z));
        }
        app.update();
    }

    fn one(id: &str) -> ItemStack {
        ItemStack::new(id, 1)
    }

    /// Puts `id` at `pos` with the fluid level `level`.
    fn put(world: &mut ShownWorld, pos: IVec3, id: &str, level: Option<u8>) {
        assert!(world.replace(pos, Some(id), level), "{id} at {pos}");
    }

    /// Presses the right mouse button, holds it for `ticks` updates and lets
    /// go of it.
    fn right_click(app: &mut App, ticks: u32) {
        set_mouse_button(app, MouseButton::Right, true);
        for _ in 0..ticks {
            app.update();
        }
        set_mouse_button(app, MouseButton::Right, false);
        app.update();
    }

    fn world(app: &App) -> &ShownWorld {
        app.world().resource::<ShownWorld>()
    }

    fn in_hand(app: &App) -> Option<ItemStack> {
        app.world().resource::<Inventory>().item_in_hand().cloned()
    }

    #[test]
    fn an_empty_bucket_takes_the_still_fluid_it_points_at() {
        // specification/FLUIDS.md, Buckets; specification/CONTROLS.md: the
        // right mouse button and the left trigger alike. Water the world was
        // made with has no level.
        for (empty, fluid, level, filled) in [
            (WOOD_BUCKET_ID, WATER_ID, None, WOOD_WATER_BUCKET_ID),
            (IRON_BUCKET_ID, WATER_ID, Some(0), IRON_WATER_BUCKET_ID),
            (IRON_BUCKET_ID, LAVA_ID, None, IRON_LAVA_BUCKET_ID),
        ] {
            for trigger in [false, true] {
                let (mut app, pad) = app(one(empty), |world| put(world, POOL, fluid, level));
                if trigger {
                    set_button(&mut app, pad, GamepadButton::LeftTrigger2, true);
                    app.update();
                } else {
                    right_click(&mut app, 1);
                }
                assert_eq!(in_hand(&app), Some(one(filled)), "trigger: {trigger}");
                assert_eq!(world(&app).block_id(POOL), None, "{fluid} is used up");
            }
        }
    }

    #[test]
    fn a_button_held_on_does_not_pour_the_water_back() {
        // specification/ITEMS.md, Containers: the bucket is emptied by using
        // the button again.
        let (mut app, _) = app(one(IRON_BUCKET_ID), |world| {
            put(world, POOL, WATER_ID, None);
        });
        // Held past one repeat (4 ticks), not two.
        right_click(&mut app, 6);
        assert_eq!(in_hand(&app), Some(one(IRON_WATER_BUCKET_ID)));
        right_click(&mut app, 1);
        assert_eq!(in_hand(&app), Some(one(IRON_BUCKET_ID)), "a new press");
    }

    #[test]
    fn only_an_empty_bucket_points_at_still_water_and_none_at_flowing_water() {
        // specification/FLUIDS.md, Buckets; The player and water: the reach
        // passes through water to the block behind.
        for (held, level, at_water) in [
            (WOOD_BUCKET_ID, None, true),
            (WOOD_BUCKET_ID, Some(3), false),
            (IRON_WATER_BUCKET_ID, None, false),
            (DIRT, None, false),
        ] {
            let (app, _) = app(one(held), |world| put(world, POOL, WATER_ID, level));
            let pointed = app.world().resource::<PointedAt>().0;
            assert!(matches!(pointed, Pointed::Block(_)), "{held}: {pointed:?}");
            assert_eq!(
                pointed == Pointed::Block(POOL),
                at_water,
                "{held}, water of level {level:?}"
            );
        }
    }

    #[test]
    fn flowing_fluid_fills_no_bucket() {
        // specification/FLUIDS.md, Buckets.
        for fluid in [WATER_ID, LAVA_ID] {
            let (mut app, _) = app(one(IRON_BUCKET_ID), |world| {
                put(world, POOL, fluid, Some(2));
            });
            right_click(&mut app, 1);
            assert_eq!(in_hand(&app), Some(one(IRON_BUCKET_ID)), "{fluid}");
            assert_eq!(world(&app).block_id(POOL), Some(fluid));
        }
    }

    #[test]
    fn a_wood_bucket_used_on_still_lava_is_consumed() {
        // specification/ITEMS.md, Containers.
        let (mut app, _) = app(ItemStack::new(WOOD_BUCKET_ID, 2), |world| {
            put(world, POOL, LAVA_ID, None);
        });
        right_click(&mut app, 1);
        assert_eq!(in_hand(&app), Some(one(WOOD_BUCKET_ID)), "one of two");
        assert_eq!(world(&app).block_id(POOL), Some(LAVA_ID), "no lava taken");
    }

    #[test]
    fn the_filled_bucket_of_a_stack_goes_to_the_inventory_or_to_the_ground() {
        // specification/FLUIDS.md, Buckets.
        for full in [false, true] {
            let (mut app, _) = app(ItemStack::new(WOOD_BUCKET_ID, 3), |world| {
                put(world, POOL, WATER_ID, None);
            });
            if full {
                let mut inventory = app.world_mut().resource_mut::<Inventory>();
                while inventory.add(&ItemStack::new(DIRT, 64)) > 0 {}
            }
            right_click(&mut app, 1);
            assert_eq!(in_hand(&app), Some(ItemStack::new(WOOD_BUCKET_ID, 2)));
            let kept = app
                .world()
                .resource::<Inventory>()
                .hotbar()
                .contains(&Some(one(WOOD_WATER_BUCKET_ID)));
            assert_eq!(kept, !full, "full: {full}");
            let at_player = (IVec3::new(32, 65, 32), WOOD_WATER_BUCKET_ID.to_owned(), 1);
            let dropped = if full { vec![at_player] } else { Vec::new() };
            assert_eq!(world(&app).items(), dropped, "full: {full}");
        }
    }

    #[test]
    fn a_filled_bucket_pours_a_still_fluid_beside_the_pointed_block() {
        // specification/FLUIDS.md, Buckets: also into flowing fluid.
        for (filled, fluid, empty) in [
            (WOOD_WATER_BUCKET_ID, WATER_ID, WOOD_BUCKET_ID),
            (IRON_WATER_BUCKET_ID, WATER_ID, IRON_BUCKET_ID),
            (IRON_LAVA_BUCKET_ID, LAVA_ID, IRON_BUCKET_ID),
        ] {
            for flowing in [false, true] {
                let (mut app, _) = app(one(filled), |world| {
                    if flowing {
                        put(world, ON_GROUND, WATER_ID, Some(3));
                    }
                });
                right_click(&mut app, 1);
                assert_eq!(world(&app).block_id(ON_GROUND), Some(fluid));
                assert!(world(&app).is_still_fluid(ON_GROUND), "{fluid} is still");
                assert_eq!(in_hand(&app), Some(one(empty)), "flowing: {flowing}");
            }
        }
    }

    #[test]
    fn in_creative_mode_a_bucket_poured_out_stays_full() {
        // specification/GAME-MODES.md, Creative; specification/FLUIDS.md,
        // Buckets.
        for (filled, fluid) in [
            (WOOD_WATER_BUCKET_ID, WATER_ID),
            (IRON_LAVA_BUCKET_ID, LAVA_ID),
        ] {
            let (mut app, _) = app(one(filled), |_| {});
            app.insert_resource(GameMode::Creative);
            right_click(&mut app, 1);
            assert_eq!(world(&app).block_id(ON_GROUND), Some(fluid));
            assert_eq!(in_hand(&app), Some(one(filled)));
        }
    }

    #[test]
    fn in_creative_mode_a_filled_bucket_goes_to_the_inventory_and_the_hand_stays() {
        // specification/GAME-MODES.md, Creative; specification/FLUIDS.md,
        // Buckets: the fluid is taken, and the filled bucket is dropped at the
        // player when there is no room.
        for (count, fluid, filled) in [
            (1, WATER_ID, IRON_WATER_BUCKET_ID),
            (3, LAVA_ID, IRON_LAVA_BUCKET_ID),
        ] {
            for full in [false, true] {
                let held = ItemStack::new(IRON_BUCKET_ID, count);
                let (mut app, _) = app(held.clone(), |world| put(world, POOL, fluid, None));
                app.insert_resource(GameMode::Creative);
                if full {
                    let mut inventory = app.world_mut().resource_mut::<Inventory>();
                    while inventory.add(&ItemStack::new(DIRT, 64)) > 0 {}
                }
                right_click(&mut app, 1);
                assert_eq!(in_hand(&app), Some(held), "{fluid}, full: {full}");
                assert_eq!(world(&app).block_id(POOL), None, "{fluid} is taken");
                let hotbar = app.world().resource::<Inventory>().hotbar();
                assert_eq!(hotbar.contains(&Some(one(filled))), !full, "full: {full}");
                let at_player = (IVec3::new(32, 65, 32), filled.to_owned(), 1);
                let dropped = if full { vec![at_player] } else { Vec::new() };
                assert_eq!(world(&app).items(), dropped, "{fluid}, full: {full}");
            }
        }
    }

    #[test]
    fn in_creative_mode_a_wood_bucket_used_on_still_lava_stays() {
        // specification/GAME-MODES.md, Creative; specification/FLUIDS.md,
        // Buckets.
        let (mut app, _) = app(one(WOOD_BUCKET_ID), |world| {
            put(world, POOL, LAVA_ID, None);
        });
        app.insert_resource(GameMode::Creative);
        right_click(&mut app, 1);
        assert_eq!(in_hand(&app), Some(one(WOOD_BUCKET_ID)));
        assert_eq!(world(&app).block_id(POOL), Some(LAVA_ID), "no lava taken");
    }

    #[test]
    fn a_bucket_stays_full_where_the_place_is_not_empty() {
        // specification/ITEMS.md, Containers: placing a fluid replaces no
        // block. The player looks through the still water at the ground, and
        // at the ground beside a flower.
        let (mut app, _) = app(one(IRON_LAVA_BUCKET_ID), |world| {
            put(world, ON_GROUND, WATER_ID, None);
        });
        right_click(&mut app, 1);
        assert_eq!(world(&app).block_id(ON_GROUND), Some(WATER_ID));
        assert_eq!(in_hand(&app), Some(one(IRON_LAVA_BUCKET_ID)));

        let mut flowery = ShownWorld::default();
        put(&mut flowery, ON_GROUND, POPPY, None);
        let mut bodies = app.world_mut().query::<&Body>();
        let body = bodies.iter(app.world()).next().copied();
        assert!(body.is_some_and(|body| !pour(&mut flowery, &body, POOL, WATER_ID)));
        assert_eq!(flowery.block_id(ON_GROUND), Some(POPPY));
    }

    #[test]
    fn poured_water_spreads_and_dries_up_when_it_is_taken_again() {
        // specification/FLUIDS.md, Buckets; How water spreads.
        let (mut app, _) = app(one(IRON_WATER_BUCKET_ID), |_| {});
        app.add_plugins(FluidsPlugin::<ShownWorld>::default());
        right_click(&mut app, 1);
        let beside = ON_GROUND + IVec3::Z;
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(world(&app).block_id(beside), Some(WATER_ID), "it spread");
        // The flowing water pushed the player.
        look_at(&mut app, ON_GROUND.as_vec3() + Vec3::splat(0.5));
        right_click(&mut app, 1);
        assert_eq!(in_hand(&app), Some(one(IRON_WATER_BUCKET_ID)));
        for _ in 0..200 {
            app.update();
        }
        let wet = (25..45)
            .flat_map(|x| (22..43).map(move |z| IVec3::new(x, 65, z)))
            .filter(|&pos| world(&app).block_id(pos).is_some())
            .count();
        assert_eq!(wet, 0, "nothing feeds it any more");
    }
}

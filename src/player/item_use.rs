//! Using the item in hand on a block: tilling, planting, piling up snow, bonemeal and buckets.
//! What each does is the rule of `data/scripts/core/using.lua` ([`UseScript`]), which is asked in
//! [`wish_of`]; [`change`] does to the world what it wishes. The use itself, with the mouse or a
//! controller, comes from [`super::placing`], which also takes the item, wears the tool and places
//! the block in hand where the script has no wish.

use bevy::math::IVec3;

use super::bonemeal::grow_sapling;
use super::ground::{BlockEditor, Collision};
use super::movement::Body;
use super::placing::place_beside;
use crate::blocks::breaking::is_placeable;
use crate::blocks::place::can_stand_on;
use crate::ids::block_of_item;
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::items::tools::Tool;
use crate::modes::GameMode;
use crate::scripting::ScriptError;
use crate::scripting::content::active;
use crate::scripting::using::{Change, Found, Spot, UseScript, UseWish, Used};

/// One player's use of the item in hand on a block.
#[derive(Debug, Clone, Copy)]
pub(super) struct ItemUse<'a> {
    pub body: &'a Body,
    pub mode: GameMode,
    pub held: &'a ItemStack,
    /// The place of the block it is used on.
    pub on: IVec3,
    /// The light level under the open sky now.
    pub open_sky: u8,
    /// The random bits of this use.
    pub roll: u64,
}

/// Whether the item in hand points at still water and lava, as an empty bucket does
/// (`specification/FLUIDS.md`, Buckets).
pub(super) fn points_at_fluid(inventory: &Inventory) -> bool {
    inventory
        .item_in_hand()
        .and_then(|held| active().item(&held.id))
        .is_some_and(|item| item.takes_fluid)
}

/// What the script wishes to happen at `item_use`: `Some(None)` where the item does nothing
/// special there, `None` once the script failed, whose error is given once. The player has the
/// item in hand then, so no torch there gives light.
pub(super) fn wish_of<G: BlockEditor>(
    world: &G,
    script: &mut UseScript,
    item_use: ItemUse,
) -> Result<Option<Option<UseWish>>, ScriptError> {
    let ItemUse { held, on, .. } = item_use;
    let above = on + IVec3::Y;
    let found = |pos| Found {
        id: world.block_id(pos),
        still: world.is_still_fluid(pos),
        states: world.block_states(pos),
    };
    let places = block_of_item(&held.id).filter(|id| is_placeable(id));
    script.use_item(&Used {
        item: &held.id,
        tool: Tool::from_id(&held.id).map(|tool| tool.class),
        places: places.as_deref(),
        creative: item_use.mode == GameMode::Creative,
        block: found(on),
        above: found(above),
        beside: place_beside(item_use.body, on)
            .filter(|&pos| world.holds(pos))
            .map(found),
        light_above: &|| world.light(above).level(item_use.open_sky),
        carries: &|id| is_ground_for(world, id, on),
        roll: item_use.roll,
    })
}

/// Whether the block `id` can stand on the block at `pos` ([`can_stand_on`]).
pub(super) fn is_ground_for<G: BlockEditor>(world: &G, id: &str, pos: IVec3) -> bool {
    let solid = world.collision(pos) != Collision::Passable;
    can_stand_on(id, world.block_id(pos), solid)
}

/// Does `change` to the world at `item_use`. Returns whether it was done.
pub(super) fn change<G: BlockEditor>(world: &mut G, item_use: ItemUse, change: &Change) -> bool {
    let on = item_use.on;
    match change {
        Change::Nothing => true,
        Change::Put {
            at, block, states, ..
        } => {
            let Some(pos) = place_of_spot(item_use, *at) else {
                return false;
            };
            if world.block_id(pos).is_some() && !world.remove_block(pos) {
                return false;
            }
            world.put_block_with_states(pos, block, states)
        }
        Change::Set(states) => world.set_block_states(on, states),
        Change::Take => world.remove_block(on),
        Change::Grow => grow_sapling(world, on, item_use.roll),
    }
}

/// The place `at` of `item_use`; `None` where there is none.
pub(super) fn place_of_spot(item_use: ItemUse, at: Spot) -> Option<IVec3> {
    match at {
        Spot::Here => Some(item_use.on),
        Spot::Above => Some(item_use.on + IVec3::Y),
        Spot::Beside => place_beside(item_use.body, item_use.on),
    }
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
    use crate::messages::MessageLog;
    use crate::player::ground::Ground;
    use crate::player::pointing::{Pointed, PointedAt};
    use crate::player::testing::own;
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
                crate::player::local::OwnInputPlugin,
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
            let pointed = own::<PointedAt>(&app).0;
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
        let wish = body.and_then(|body| {
            let item_use = ItemUse {
                body: &body,
                mode: GameMode::Survival,
                held: &one(IRON_LAVA_BUCKET_ID),
                on: POOL,
                open_sky: 15,
                roll: 0,
            };
            let mut script = UseScript::default();
            wish_of(&flowery, &mut script, item_use).ok().flatten()?
        });
        let nothing = wish.map(|wish| (wish.change, wish.turns_into));
        assert_eq!(nothing, Some((Change::Nothing, None)), "beside a flower");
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

    #[test]
    fn a_script_that_fails_is_told_once_and_blocks_are_still_placed() {
        // AGENTS.md rules 28 and 35: the rest of the game keeps running.
        let (mut app, _) = app(ItemStack::new(DIRT, 3), |_| {});
        app.init_resource::<MessageLog>()
            .insert_non_send(UseScript::of(
                "function use_block() end function use_item() error('oh no') end",
            ));
        let told = |app: &App| {
            let log = app.world().resource::<MessageLog>();
            log.messages()
                .filter(|message| message.text.contains("oh no"))
                .count()
        };
        right_click(&mut app, 1);
        assert_eq!(
            world(&app).block_id(ON_GROUND),
            Some("wanderlands:block:dirt")
        );
        assert_eq!(told(&app), 1, "the player reads it");
        right_click(&mut app, 1);
        assert_eq!(told(&app), 1, "and only once");
    }
}

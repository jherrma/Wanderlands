//! The lighter in use: on a block it starts a fire in the empty place beside
//! it, on the side the player looks at (`specification/FIRE.md`, How fire
//! starts). Where a fire starts is the rule of `data/scripts/core/fire.lua`,
//! asked in [`can_be_lit`]. The use itself, with the mouse or a controller,
//! comes from [`super::placing`], which also wears the lighter by one use for
//! each fire. Fire stops nobody, so it may start where the player stands.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::ground::BlockEditor;
use super::movement::Body;
use super::placing::place_beside;
use crate::fire::{FIRE_ID, age_states, can_be_lit};
use crate::messages::MessageLog;
use crate::scripting::fire::FireScript;
use crate::scripting::stopped::stopped_message;

/// What the lighter needs to start a fire.
#[derive(SystemParam)]
pub struct Lighter<'w> {
    script: Option<NonSendMut<'w, FireScript>>,
    pub(super) messages: Option<ResMut<'w, MessageLog>>,
}

impl Lighter<'_> {
    /// Uses the lighter while the player with `body` points at the block at
    /// `pointed`. Returns whether a fire started.
    pub(super) fn light<G: BlockEditor>(
        &mut self,
        world: &mut G,
        body: &Body,
        pointed: IVec3,
    ) -> bool {
        let Some(script) = self.script.as_deref_mut() else {
            return false;
        };
        let Some(place) = place_beside(body, pointed) else {
            return false;
        };
        match can_be_lit(world, script, pointed, place) {
            Ok(lit) => lit && world.put_block_with_states(place, FIRE_ID, &age_states(0)),
            Err(error) => {
                error!("{error}");
                if let Some(messages) = &mut self.messages {
                    messages.post_for_everyone(stopped_message(&error));
                }
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::InputPlugin;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;

    use super::*;
    use crate::app_state::{AppState, InGameOverlay};
    use crate::blocks::breaking::WATER_ID;
    use crate::controls::simulated::set_mouse_button;
    use crate::crafting::recipes::LIGHTER_ID;
    use crate::inventory::Inventory;
    use crate::items::stack::ItemStack;
    use crate::items::tools::uses_of;
    use crate::modes::GameMode;
    use crate::player::testing::OwnPlayer;
    use crate::player::{BlockEditingPlugin, GroundPlugin, PlayerPlugin};
    use crate::scripting::each_world::ScriptsOfEachWorld;
    use crate::world::flat::ShownWorld;

    const STONE: &str = "wanderlands:block:stone";
    /// A block of the ground, two blocks from the player, and the place on it.
    const GROUND: IVec3 = IVec3::new(34, 64, 32);
    const ON_GROUND: IVec3 = IVec3::new(34, 65, 32);

    /// The player in the flat world with a new lighter in hand, after `blocks`
    /// were set.
    fn app(blocks: &[(IVec3, &str)]) -> App {
        let mut world = ShownWorld::default();
        for &(pos, id) in blocks {
            assert!(world.replace(pos, Some(id), None), "{id} at {pos}");
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, InputPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .init_state::<AppState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(world)
            .init_script::<FireScript>()
            .add_plugins((
                PlayerPlugin,
                crate::player::local::OwnInputPlugin,
                GroundPlugin::<ShownWorld>::default(),
                BlockEditingPlugin::<ShownWorld>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let mut hotbar: [Option<ItemStack>; crate::inventory::HOTBAR_SLOTS] = Default::default();
        hotbar[0] = Some(ItemStack::new(LIGHTER_ID, 1));
        app.insert_resource(crate::player::EnterCarrying(Inventory::from_slots(
            hotbar,
            Default::default(),
            0,
        )));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// Uses the lighter on the block at `block`, aiming at the middle of its
    /// side towards `side`, with the button held for `ticks` ticks.
    fn use_on(app: &mut App, block: IVec3, side: IVec3, ticks: u32) {
        let point = block.as_vec3() + Vec3::splat(0.5) + side.as_vec3() * 0.5;
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            let to = point - body.feet - Vec3::Y * body.eye_height();
            body.yaw = (-to.x).atan2(-to.z);
            body.pitch = to.y.atan2(to.x.hypot(to.z));
        }
        app.update();
        set_mouse_button(app, MouseButton::Right, true);
        for _ in 0..ticks {
            app.update();
        }
        set_mouse_button(app, MouseButton::Right, false);
        app.update();
    }

    fn at(app: &App, pos: IVec3) -> Option<&str> {
        app.world().resource::<ShownWorld>().block_id(pos)
    }

    /// How many uses the lighter in hand has left.
    fn uses_left(app: &App) -> Option<u32> {
        let held = app.own::<Inventory>().item_in_hand()?;
        Some(uses_of(&held.id)? - held.wear)
    }

    #[test]
    fn the_lighter_starts_a_fire_on_a_solid_block_and_wears_by_one_use() {
        // specification/FIRE.md, How fire starts: on top of a solid block, a
        // glass block too; game-mechanics/TOOLS-AND-WEAPONS.md: 64 uses, one
        // for each fire. A button held on starts no second fire.
        for ground in [STONE, "wanderlands:block:glass"] {
            let mut app = app(&[(GROUND, ground)]);
            use_on(&mut app, GROUND, IVec3::Y, 20);
            assert_eq!(at(&app, ON_GROUND), Some(FIRE_ID), "on {ground}");
            assert_eq!(uses_left(&app), Some(63), "on {ground}");
        }
    }

    #[test]
    fn the_lighter_starts_a_fire_on_the_side_of_a_flammable_block_alone() {
        // specification/FIRE.md, How fire starts. Nothing is beneath the place.
        let block = ON_GROUND + IVec3::Y;
        let side = block - IVec3::X;
        for (id, lit) in [("wanderlands:block:planks", true), (STONE, false)] {
            let mut app = app(&[(block, id)]);
            use_on(&mut app, block, -IVec3::X, 1);
            assert_eq!(at(&app, side) == Some(FIRE_ID), lit, "beside {id}");
            assert_eq!(uses_left(&app), Some(if lit { 63 } else { 64 }), "{id}");
        }
    }

    #[test]
    fn the_lighter_starts_no_fire_in_water() {
        // specification/FIRE.md, How fire starts: in the empty place there.
        let mut app = app(&[(GROUND, STONE), (ON_GROUND, WATER_ID)]);
        use_on(&mut app, GROUND, IVec3::Y, 1);
        assert_eq!(at(&app, ON_GROUND), Some(WATER_ID));
        assert_eq!(uses_left(&app), Some(64), "nothing lit, nothing worn");
    }

    #[test]
    fn in_creative_the_lighter_starts_a_fire_and_does_not_wear() {
        // specification/GAME-MODES.md, Creative.
        let mut app = app(&[(GROUND, STONE)]);
        app.play_in(GameMode::Creative);
        use_on(&mut app, GROUND, IVec3::Y, 1);
        assert_eq!(at(&app, ON_GROUND), Some(FIRE_ID));
        assert_eq!(uses_left(&app), Some(64));
    }
}

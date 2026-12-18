//! The placed furnaces in the running world (issue #173): each furnace
//! within the simulation distance of a player works one tick at every game
//! tick, whether its screen is open or not, and a broken furnace drops the
//! items it holds (`specification/BLOCKS.md`, Holds items;
//! `specification/RECIPES.md`, The furnace; `game-mechanics/WORLD.md`,
//! Simulation distance). The pause menu pauses them with the rest of the
//! world.
//!
//! The furnaces themselves are kept with the chunks they stand in
//! ([`ChunkStore`]), so they are saved with the world. A furnace whose chunk
//! is not made is too far away to work.

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::playing;
use crate::blocks::kinds::furnace::FURNACE_ID;
use crate::player::breaking::{BlockBroken, break_pointed};
use crate::player::ground::BlockEditor;
use crate::player::movement::Body;
use crate::save::load::ChunkStore;
use crate::world::simulation::DistanceSettings;

/// Works the furnaces of the world `W` and empties those broken in it.
pub struct FurnaceWorkPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for FurnaceWorkPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: BlockEditor> Plugin for FurnaceWorkPlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_message::<BlockBroken>().add_systems(
            FixedUpdate,
            (
                work_furnaces.run_if(playing),
                drop_broken_furnaces::<W>.after(break_pointed::<W>),
            ),
        );
    }
}

/// One tick of every furnace within the simulation distance of a player.
fn work_furnaces(
    store: Option<ResMut<ChunkStore>>,
    distances: Option<Res<DistanceSettings>>,
    players: Query<&Body>,
) {
    let Some(mut store) = store else {
        return;
    };
    let reach = distances.map(|d| d.simulation).unwrap_or_default();
    let players: Vec<IVec3> = players
        .iter()
        .map(|body| body.feet.floor().as_ivec3())
        .collect();
    for (place, furnace) in store.furnaces_mut() {
        if players.iter().any(|&player| reach.reaches(player, place)) {
            furnace.tick();
        }
    }
}

/// Drops the items of every furnace broken since the last tick where it
/// stood, and forgets the furnace. The furnace item itself is the block's
/// own drop, left by the breaking.
fn drop_broken_furnaces<W: BlockEditor>(
    mut broken: MessageReader<BlockBroken>,
    store: Option<ResMut<ChunkStore>>,
    world: Option<ResMut<W>>,
) {
    let (Some(mut store), Some(mut world)) = (store, world) else {
        broken.clear();
        return;
    };
    for broken in broken.read().filter(|broken| broken.id == FURNACE_ID) {
        let Some(furnace) = store.take_furnace(broken.pos) else {
            continue;
        };
        for stack in furnace.slots.stacks() {
            world.drop_item(broken.pos, stack.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::access::BlockAccess;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use crate::app_state::AppState;
    use crate::blocks::kinds::furnace::{FurnaceSlots, SMELT_TICKS};
    use crate::crafting::recipes::{COAL_ID, IRON_INGOT_ID};
    use crate::items::stack::ItemStack;
    use crate::player::ground::Ground;
    use crate::world::block_world::CHUNK_WIDTH;
    use crate::world::simulation::ChunkDistance;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const RAW_IRON: &str = "wanderlands:raw_iron";

    /// A world that keeps only the items left lying in it.
    #[derive(Resource, Default)]
    struct Field {
        dropped: Vec<(IVec3, ItemStack)>,
    }

    impl Ground for Field {
        fn is_solid(&self, _pos: IVec3) -> bool {
            false
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::ZERO
        }
    }

    impl BlockAccess for Field {
        fn block_id(&self, _pos: IVec3) -> Option<&str> {
            None
        }

        fn holds(&self, _pos: IVec3) -> bool {
            true
        }

        fn remove_block(&mut self, _pos: IVec3) -> bool {
            false
        }

        fn put_block(&mut self, _pos: IVec3, _id: &str) -> bool {
            false
        }

        fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
            self.dropped.push((pos, stack));
        }
    }

    impl BlockEditor for Field {}

    /// An app in a world with a player at `player`, a simulation distance of
    /// 9 chunks, and an empty store; each update runs one tick.
    fn app_with_player_at(player: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .insert_resource(Time::<Fixed>::from_hz(crate::tick::TICKS_PER_SECOND))
            .init_state::<AppState>()
            .init_resource::<Field>()
            .init_resource::<ChunkStore>()
            .insert_resource(DistanceSettings {
                simulation: ChunkDistance::of_chunks(9),
                view: ChunkDistance::of_chunks(9),
            })
            .add_plugins(FurnaceWorkPlugin::<Field>::default());
        app.world_mut().spawn(Body::at(player, 0.0));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// Puts a furnace holding `slots`, and nothing burning, at `place`.
    fn furnace_at(app: &mut App, place: IVec3, slots: FurnaceSlots) {
        let mut store = app.world_mut().resource_mut::<ChunkStore>();
        if let Some(furnace) = store.furnace_mut(place) {
            furnace.slots = slots;
        }
    }

    fn iron_with_coal() -> FurnaceSlots {
        FurnaceSlots {
            input: Some(ItemStack::new(RAW_IRON, 1)),
            fuel: Some(ItemStack::new(COAL_ID, 1)),
            output: None,
        }
    }

    fn output_at(app: &App, place: IVec3) -> Option<ItemStack> {
        let store = app.world().resource::<ChunkStore>();
        store.furnace(place).and_then(|f| f.slots.output.clone())
    }

    fn run_ticks(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    #[test]
    fn a_furnace_within_the_simulation_distance_works_with_its_screen_closed() {
        // specification/BLOCKS.md, Holds items, and game-mechanics/WORLD.md,
        // Simulation distance: 9 chunks reach one chunk to each side.
        let place = IVec3::new(CHUNK_WIDTH + 3, 64, -CHUNK_WIDTH + 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        furnace_at(&mut app, place, iron_with_coal());
        run_ticks(&mut app, SMELT_TICKS - 1);
        assert_eq!(output_at(&app, place), None, "not done before 200 ticks");
        run_ticks(&mut app, 1);
        assert_eq!(
            output_at(&app, place),
            Some(ItemStack::new(IRON_INGOT_ID, 1))
        );
    }

    #[test]
    fn a_furnace_beyond_the_simulation_distance_does_not_work() {
        // game-mechanics/WORLD.md, Simulation distance: two chunks away is
        // beyond 9 chunks.
        let place = IVec3::new(2 * CHUNK_WIDTH + 3, 64, 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        furnace_at(&mut app, place, iron_with_coal());
        run_ticks(&mut app, SMELT_TICKS);
        assert_eq!(output_at(&app, place), None);
        let store = app.world().resource::<ChunkStore>();
        assert_eq!(
            store.furnace(place).map(|f| f.burning()),
            Some(false),
            "not even its fuel was started"
        );
    }

    #[test]
    fn a_larger_view_distance_lets_a_farther_furnace_work() {
        // game-mechanics/WORLD.md, Simulation distance: the simulation
        // distance follows the view distance. Two chunks away lies beyond
        // 9 chunks but within 25.
        let place = IVec3::new(2 * CHUNK_WIDTH + 3, 64, 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        let mut settings = crate::settings::Settings::default();
        settings.set_view_distance(25);
        app.insert_resource(DistanceSettings::of(&settings));
        furnace_at(&mut app, place, iron_with_coal());
        run_ticks(&mut app, SMELT_TICKS);
        assert_eq!(
            output_at(&app, place),
            Some(ItemStack::new(IRON_INGOT_ID, 1))
        );
    }

    #[test]
    fn a_broken_furnace_drops_the_items_it_holds() {
        // specification/RECIPES.md, The furnace: when the furnace is broken,
        // the items in it are dropped.
        let place = IVec3::new(3, 64, 3);
        let full = FurnaceSlots {
            output: Some(ItemStack::new(IRON_INGOT_ID, 5)),
            ..iron_with_coal()
        };
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        furnace_at(&mut app, place, full.clone());
        app.world_mut().write_message(BlockBroken {
            pos: place,
            id: FURNACE_ID.to_owned(),
            drops: vec![ItemStack::new(FURNACE_ID, 1)],
        });
        app.update();
        let field = app.world().resource::<Field>();
        let expected: Vec<(IVec3, ItemStack)> =
            full.stacks().map(|stack| (place, stack.clone())).collect();
        assert_eq!(field.dropped, expected);
        let store = app.world().resource::<ChunkStore>();
        assert_eq!(store.furnace(place), None, "the broken furnace is gone");
    }

    #[test]
    fn another_broken_block_leaves_a_furnace_there_alone() {
        let place = IVec3::new(3, 64, 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        furnace_at(&mut app, place, iron_with_coal());
        app.world_mut().write_message(BlockBroken {
            pos: place,
            id: "wanderlands:dirt".to_owned(),
            drops: Vec::new(),
        });
        app.update();
        assert!(app.world().resource::<Field>().dropped.is_empty());
        let store = app.world().resource::<ChunkStore>();
        assert!(
            store.furnace(place).is_some(),
            "no spec states this: only a broken furnace drops what it holds"
        );
    }
}

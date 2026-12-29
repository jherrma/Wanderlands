//! The placed furnaces in the running world (issue #173): each furnace
//! within the simulation distance of a player works one tick at every game
//! tick, whether its screen is open or not, and a broken furnace drops the
//! items it holds, as a broken chest does (`specification/BLOCKS.md`, Holds
//! items, Chest;
//! `specification/RECIPES.md`, The furnace; `game-mechanics/WORLD.md`,
//! Simulation distance). The pause menu pauses them with the rest of the
//! world.
//!
//! The furnaces and chests themselves are kept with the chunks they stand in
//! ([`BlockContents`]), so they are saved with the world. A furnace whose chunk
//! is not made is too far away to work.
//!
//! Whether a furnace burns is also its block's state `lit`
//! (`game-mechanics/BLOCKS.md`, Blocks: ids and states): after each tick of
//! a furnace, its block is lit while it burns and unlit otherwise, so it
//! looks lit and gives light only while it burns (`specification/BLOCKS.md`,
//! Furnace; `game-mechanics/LIGHT.md`, Light sources).

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::playing;
use crate::blocks::contents::BlockContents;
use crate::blocks::kinds::chest::CHEST_ID;
use crate::blocks::kinds::furnace::{self, FURNACE_ID};
use crate::blocks::open_screen::BlockScreens;
use crate::items::stack::ItemStack;
use crate::player::breaking::{BlockBroken, break_pointed};
use crate::player::ground::BlockEditor;
use crate::player::movement::Body;
use crate::world::simulation::DistanceSettings;

/// Works the furnaces of the world `W` and empties the furnaces and chests
/// broken in it.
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
                work_furnaces::<W>.run_if(playing),
                drop_what_broken_blocks_held::<W>.after(break_pointed::<W>),
            ),
        );
    }
}

/// One tick of every furnace within the simulation distance of a player,
/// and its block's lit state kept in step with whether it burns.
fn work_furnaces<W: BlockEditor>(
    contents: Option<ResMut<BlockContents>>,
    world: Option<ResMut<W>>,
    distances: Option<Res<DistanceSettings>>,
    players: Query<&Body>,
) {
    let Some(mut contents) = contents else {
        return;
    };
    let mut world = world;
    let reach = distances.map(|d| d.simulation).unwrap_or_default();
    let players: Vec<IVec3> = players
        .iter()
        .map(|body| body.feet.floor().as_ivec3())
        .collect();
    for (place, furnace) in contents.furnaces_mut() {
        if players.iter().any(|&player| reach.reaches(player, place)) {
            furnace.tick();
            if let Some(world) = world.as_mut() {
                show_burning(world, place, furnace.burning());
            }
        }
    }
}

/// Sets the lit state of the furnace block at `place` to `burning`, where
/// it differs, so the block changes only when the furnace starts or stops
/// burning, and only then the world counts as changed.
fn show_burning<W: BlockEditor>(world: &mut ResMut<W>, place: IVec3, burning: bool) {
    if world.block_id(place) != Some(FURNACE_ID) {
        return;
    }
    let states = world.block_states(place);
    if furnace::is_lit(&states) != burning {
        world.set_block_states(place, &furnace::with_lit(&states, burning));
    }
}

/// Drops the items of every furnace and chest broken since the last tick
/// where it stood, forgets what it held and closes its screen, which another
/// player may have open. The item of the block itself is the block's own drop,
/// left by the breaking.
fn drop_what_broken_blocks_held<W: BlockEditor>(
    mut broken: MessageReader<BlockBroken>,
    contents: Option<ResMut<BlockContents>>,
    world: Option<ResMut<W>>,
    mut screens: BlockScreens,
) {
    let (Some(mut contents), Some(mut world)) = (contents, world) else {
        broken.clear();
        return;
    };
    for broken in broken.read() {
        screens.close_if_gone(&[broken.pos]);
        drop_what_it_held(&mut *world, &mut contents, broken.pos, &broken.id);
    }
}

/// Drops the items the block `id` that stood at `pos` held, if it was a
/// furnace or a chest, and forgets them.
pub(crate) fn drop_what_it_held<W: BlockEditor>(
    world: &mut W,
    contents: &mut BlockContents,
    pos: IVec3,
    id: &str,
) {
    let held: Vec<ItemStack> = match id {
        FURNACE_ID => contents
            .take_furnace(pos)
            .map(|furnace| furnace.slots.stacks().cloned().collect()),
        CHEST_ID => contents
            .take_chest(pos)
            .map(|chest| chest.stacks().cloned().collect()),
        _ => None,
    }
    .unwrap_or_default();
    for stack in held {
        world.drop_item(pos, stack);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::modes::GameMode;
    use crate::player::testing::OwnPlayer;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use crate::app_state::AppState;
    use crate::blocks::kinds::furnace::{FurnaceSlots, SMELT_TICKS};
    use crate::blocks::state::BlockStates;
    use crate::crafting::recipes::STICK_ID;
    use crate::crafting::recipes::{COAL_ID, IRON_INGOT_ID};
    use crate::items::stack::ItemStack;
    use crate::player::ground::Ground;
    use crate::world::block_world::CHUNK_WIDTH;
    use crate::world::simulation::ChunkDistance;

    const RAW_IRON: &str = "wanderlands:item:raw_iron";

    /// A world that keeps only the items left lying in it, and at most one
    /// furnace block with its states.
    #[derive(Resource, Default)]
    struct Field {
        dropped: Vec<(IVec3, ItemStack)>,
        furnace: Option<(IVec3, BlockStates)>,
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
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.furnace
                .as_ref()
                .filter(|(at, _)| *at == pos)
                .map(|_| FURNACE_ID)
        }

        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.furnace
                .as_ref()
                .filter(|(at, _)| *at == pos)
                .map(|(_, states)| states.clone())
                .unwrap_or_default()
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

    impl BlockEditor for Field {
        fn set_block_states(&mut self, pos: IVec3, states: &BlockStates) -> bool {
            match self.furnace.as_mut() {
                Some((at, kept)) if *at == pos => {
                    *kept = states.clone();
                    true
                }
                _ => false,
            }
        }
    }

    /// An app in a world with a player at `player`, a simulation distance of
    /// 9 chunks, and nothing in its blocks; each update runs one tick.
    fn app_with_player_at(player: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .insert_resource(Time::<Fixed>::from_hz(crate::tick::TICKS_PER_SECOND))
            .init_state::<AppState>()
            .init_resource::<Field>()
            .init_resource::<BlockContents>()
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

    #[test]
    fn a_furnace_that_does_not_start_or_stop_burning_leaves_the_world_unchanged() {
        // What is worked out from the world, as the light in the debug
        // overlay, is worked out again whenever the world counts as changed.
        let place = IVec3::new(4, 0, 4);
        let mut app = app_with_player_at(Vec3::ZERO);
        app.world_mut().resource_mut::<Field>().furnace = Some((place, BlockStates::new()));
        furnace_at(&mut app, place, FurnaceSlots::default());
        let changed = |app: &App| {
            let world = app.world().get_resource_ref::<Field>();
            world.map(|world| world.last_changed())
        };
        app.update();
        let before = changed(&app);
        app.update();
        app.update();
        assert!(before.is_some());
        assert_eq!(changed(&app), before);
    }

    /// Puts a furnace holding `slots`, and nothing burning, at `place`.
    fn furnace_at(app: &mut App, place: IVec3, slots: FurnaceSlots) {
        let mut contents = app.world_mut().resource_mut::<BlockContents>();
        if let Some(furnace) = contents.furnace_mut(place) {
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
        let contents = app.world().resource::<BlockContents>();
        contents.furnace(place).and_then(|f| f.slots.output.clone())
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
    fn a_furnace_in_a_creative_world_uses_up_its_fuel_and_its_input() {
        // specification/GAME-MODES.md, Creative; specification/RECIPES.md, The
        // furnace: Creative mode.
        let place = IVec3::new(3, 64, 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        app.play_in(GameMode::Creative);
        furnace_at(&mut app, place, iron_with_coal());
        run_ticks(&mut app, SMELT_TICKS);
        let contents = app.world().resource::<BlockContents>();
        let made = FurnaceSlots {
            output: Some(ItemStack::new(IRON_INGOT_ID, 1)),
            ..FurnaceSlots::default()
        };
        assert_eq!(contents.furnace(place).map(|f| f.slots.clone()), Some(made));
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
        let contents = app.world().resource::<BlockContents>();
        assert_eq!(
            contents.furnace(place).map(|f| f.burning()),
            Some(false),
            "not even its fuel was started"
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
            drops: vec![ItemStack::of_block(FURNACE_ID, 1)],
        });
        app.update();
        let field = app.world().resource::<Field>();
        let expected: Vec<(IVec3, ItemStack)> =
            full.stacks().map(|stack| (place, stack.clone())).collect();
        assert_eq!(field.dropped, expected);
        let contents = app.world().resource::<BlockContents>();
        assert_eq!(contents.furnace(place), None, "the broken furnace is gone");
    }

    #[test]
    fn a_broken_chest_drops_the_items_it_holds() {
        // specification/BLOCKS.md, Chest: it drops itself, which the breaking
        // does, and every item in it.
        let place = IVec3::new(3, 64, 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        let stacks = [ItemStack::new(COAL_ID, 5), ItemStack::new(RAW_IRON, 64)];
        let mut contents = app.world_mut().resource_mut::<BlockContents>();
        if let Some(chest) = contents.chest_mut(place) {
            chest.slots[0] = Some(stacks[0].clone());
            chest.slots[26] = Some(stacks[1].clone());
        }
        // The other half of a large chest keeps its items.
        let other = place + IVec3::X;
        if let Some(chest) = contents.chest_mut(other) {
            chest.slots[0] = Some(stacks[0].clone());
        }
        app.world_mut().write_message(BlockBroken {
            pos: place,
            id: CHEST_ID.to_owned(),
            drops: vec![ItemStack::of_block(CHEST_ID, 1)],
        });
        app.update();
        let field = app.world().resource::<Field>();
        assert_eq!(field.dropped, stacks.map(|stack| (place, stack)));
        let contents = app.world().resource::<BlockContents>();
        assert_eq!(contents.chest(place), None, "what it held is gone");
        let kept = contents.chest(other).map(|chest| chest.stacks().count());
        assert_eq!(kept, Some(1), "the chest beside it keeps its items");
    }

    #[test]
    fn another_broken_block_leaves_a_furnace_there_alone() {
        let place = IVec3::new(3, 64, 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        furnace_at(&mut app, place, iron_with_coal());
        app.world_mut().write_message(BlockBroken {
            pos: place,
            id: "wanderlands:block:dirt".to_owned(),
            drops: Vec::new(),
        });
        app.update();
        assert!(app.world().resource::<Field>().dropped.is_empty());
        let contents = app.world().resource::<BlockContents>();
        assert!(
            contents.furnace(place).is_some(),
            "no spec states this: only a broken furnace drops what it holds"
        );
    }

    #[test]
    fn a_furnace_block_is_lit_and_gives_light_only_while_it_burns() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states: lit is yes while
        // the furnace burns and no otherwise; game-mechanics/LIGHT.md, Light
        // sources: a burning furnace gives light 13, a cold one 0. A stick
        // burns 100 ticks (game-mechanics/FURNACE.md, Fuel).
        let place = IVec3::new(3, 64, 3);
        let mut app = app_with_player_at(Vec3::new(8.0, 64.0, 8.0));
        app.world_mut().resource_mut::<Field>().furnace =
            Some((place, furnace::placed_states(0.0)));
        furnace_at(
            &mut app,
            place,
            FurnaceSlots {
                fuel: Some(ItemStack::new(STICK_ID, 1)),
                ..iron_with_coal()
            },
        );
        let states = |app: &App| BlockAccess::block_states(app.world().resource::<Field>(), place);
        assert!(
            !furnace::is_lit(&states(&app)),
            "a placed furnace is not lit"
        );
        run_ticks(&mut app, 1);
        assert!(furnace::is_lit(&states(&app)), "lit once it burns");
        assert_eq!(crate::light::given(furnace::FURNACE_ID, &states(&app)), 13);
        run_ticks(&mut app, 100);
        let contents = app.world().resource::<BlockContents>();
        assert_eq!(contents.furnace(place).map(|f| f.burning()), Some(false));
        assert!(
            !furnace::is_lit(&states(&app)),
            "unlit once the stick is out"
        );
        assert_eq!(crate::light::given(furnace::FURNACE_ID, &states(&app)), 0);
        assert_eq!(
            furnace::facing(&states(&app)),
            furnace::facing(&furnace::placed_states(0.0)),
            "burning leaves its front where it was"
        );
    }
}

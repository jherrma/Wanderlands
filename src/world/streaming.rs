//! Making and unloading chunks around the players (`specification/WORLD.md`,
//! Scale; `game-mechanics/WORLD.md`, Chunks, Simulation distance).
//!
//! Which chunks are made: every chunk the world must hold for a player, the
//! chunks within the view distance, which are shown, and the chunks within
//! the simulation distance, which keep working. Both are squares of chunks
//! centred on the player's chunk, so the made area is the larger of the two
//! squares. Whether the world is made further out than that is an open
//! question (`specification/WORLD.md`, "How far from the player is the world
//! made?"). A made chunk that lies outside every player's area is unloaded.
//!
//! A chunk is made by world generation from the seed alone, one chunk at a
//! time, and only its own columns are written. So a chunk is the same
//! whichever chunks were made before it, and in whatever order.
//!
//! The made world is not drawn and the player does not stand in it yet: the
//! player still stands in the flat test world (`flat.rs`). Its blocks can be
//! changed and a chunk can be put back as a save held it. While saving runs
//! in the game, a changed chunk is kept when it is unloaded and put back when
//! it is made again (`crate::save::ChunkStore`); without it, unloading a
//! chunk forgets its changes.

use std::collections::HashSet;
use std::fmt;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::blocks::state::{BlockStates, NO_STATES};
use crate::player::movement::Body;
use crate::save::ChunkStore;
use crate::worldgen::{WorldSeed, generate};

use super::block_world::{BlockWorld, LOWEST_LEVEL, OutsideWorld};
use super::registry::{AIR, BlockRegistry, RegistryError};
use super::simulation::DistanceSettings;

/// The chunks made around the players of one world, and their blocks.
#[derive(Resource, Debug, Clone)]
pub struct MadeWorld {
    seed: WorldSeed,
    registry: BlockRegistry,
    blocks: BlockWorld,
    made: HashSet<IVec2>,
    /// The made chunks whose blocks were changed since they were made.
    changed: HashSet<IVec2>,
}

impl MadeWorld {
    /// A world of the given seed with no chunk made yet.
    pub fn new(seed: WorldSeed) -> Self {
        Self {
            seed,
            registry: BlockRegistry::new(),
            blocks: BlockWorld::new(),
            made: HashSet::new(),
            changed: HashSet::new(),
        }
    }

    /// The seed the chunks are made from.
    pub fn seed(&self) -> WorldSeed {
        self.seed
    }

    /// The chunks that are made now.
    pub fn made_chunks(&self) -> &HashSet<IVec2> {
        &self.made
    }

    /// Whether a made chunk's blocks were changed since it was made.
    pub fn is_changed(&self, chunk: IVec2) -> bool {
        self.changed.contains(&chunk)
    }

    /// The full id of the block at a place; `None` for air, for a place
    /// outside the world height and for a place in a chunk that is not made.
    pub fn block_id(&self, pos: IVec3) -> Option<&str> {
        if !self.made.contains(&BlockWorld::chunk_of(pos)) {
            return None;
        }
        let kind = self.blocks.get(pos).ok()?;
        (kind != AIR).then(|| self.registry.id(kind)).flatten()
    }

    /// Puts the block with full id `id` at a place of a made chunk. An id
    /// the world does not know yet is added, so a kind that is not present
    /// is kept (`specification/WORLD.md`, Saves).
    pub fn set_block(&mut self, pos: IVec3, id: &str) -> Result<(), SetBlockError> {
        self.set_block_with_states(pos, id, &NO_STATES)
    }

    /// The states of the block at a place: none for air, for a block that
    /// has none, outside the world height and in a chunk that is not made.
    pub fn block_states(&self, pos: IVec3) -> &BlockStates {
        if !self.made.contains(&BlockWorld::chunk_of(pos)) {
            return &NO_STATES;
        }
        self.blocks.states(pos).unwrap_or(&NO_STATES)
    }

    /// Puts the block with full id `id` and the states `states` at a place
    /// of a made chunk, as [`MadeWorld::set_block`] does.
    pub fn set_block_with_states(
        &mut self,
        pos: IVec3,
        id: &str,
        states: &BlockStates,
    ) -> Result<(), SetBlockError> {
        let chunk = BlockWorld::chunk_of(pos);
        if !self.made.contains(&chunk) {
            return Err(SetBlockError::NotMade(chunk));
        }
        put(&mut self.registry, &mut self.blocks, pos, id, states)?;
        self.changed.insert(chunk);
        Ok(())
    }

    /// Makes one chunk from the seed if it is not made yet.
    pub fn make_chunk(&mut self, chunk: IVec2) {
        if !self.made.contains(&chunk) {
            self.make(chunk);
        }
    }

    /// Makes every chunk of `wanted` that is not made yet and unloads every
    /// made chunk that is not in `wanted`. A chunk beyond the range of block
    /// coordinates is not part of the world and is never made.
    pub fn follow(&mut self, wanted: &HashSet<IVec2>) {
        let gone: Vec<IVec2> = self.made.difference(wanted).copied().collect();
        for chunk in gone {
            self.blocks.remove_chunk(chunk);
            self.made.remove(&chunk);
            self.changed.remove(&chunk);
        }
        let mut missing: Vec<IVec2> = wanted.difference(&self.made).copied().collect();
        // The order does not change any chunk; a fixed one keeps the work the
        // same from run to run.
        missing.sort_by_key(|chunk| (chunk.y, chunk.x));
        for chunk in missing {
            self.make(chunk);
        }
    }

    /// Makes one chunk from the seed. Only places inside the chunk are
    /// written, so no chunk changes another.
    fn make(&mut self, chunk: IVec2) {
        let Some(columns) = BlockWorld::chunk_columns(chunk) else {
            return;
        };
        let registry = &mut self.registry;
        let blocks = &mut self.blocks;
        generate(self.seed, &columns, LOWEST_LEVEL, |pos, id| {
            if BlockWorld::chunk_of(pos) != chunk {
                return;
            }
            // World generation names no states yet: each block it makes is
            // put in with none, the same way a placed or loaded block is.
            if let Err(error) = put(registry, blocks, pos, id, &NO_STATES) {
                warn!("chunk {chunk}: block {id} at {pos} is not made: {error}");
            }
        });
        self.made.insert(chunk);
    }
}

/// Puts the block `id` with the states `states` at a place: the one way a
/// block gets into the made world, whether world generation made it, a
/// player placed it or a save held it. An id not known yet is added.
fn put(
    registry: &mut BlockRegistry,
    blocks: &mut BlockWorld,
    pos: IVec3,
    id: &str,
    states: &BlockStates,
) -> Result<(), SetBlockError> {
    let kind = match registry.kind(id) {
        Some(kind) => kind,
        None => registry.register(id).map_err(SetBlockError::Kind)?,
    };
    blocks
        .set_with_states(pos, kind, states.clone())
        .map_err(SetBlockError::Outside)
}

/// Why a block could not be put into the made world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetBlockError {
    /// The chunk of the place is not made.
    NotMade(IVec2),
    /// The place is outside the world height.
    Outside(OutsideWorld),
    /// The block kind cannot be added.
    Kind(RegistryError),
}

impl fmt::Display for SetBlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetBlockError::NotMade(chunk) => write!(f, "chunk {chunk} is not made"),
            SetBlockError::Outside(error) => write!(f, "{error}"),
            SetBlockError::Kind(error) => write!(f, "{error}"),
        }
    }
}

/// The chunk that holds a player whose feet are at `feet`.
pub fn chunk_of_feet(feet: Vec3) -> IVec2 {
    // `as` turns a value beyond the range of i32 into its nearest end, so a
    // player far out stands in the last chunk, never in a wrong one.
    BlockWorld::chunk_of(IVec3::new(feet.x.floor() as i32, 0, feet.z.floor() as i32))
}

/// The chunks that are made for a player in chunk `centre`: the larger of
/// the squares of the view distance and of the simulation distance, centred
/// on `centre`. Chunks beyond the range of block coordinates are left out.
pub fn chunks_around(centre: IVec2, settings: DistanceSettings) -> Vec<IVec2> {
    let half = settings.view.side().max(settings.simulation.side()) / 2;
    (-half..=half)
        .flat_map(|dz| (-half..=half).map(move |dx| (dx, dz)))
        .filter_map(|(dx, dz)| {
            Some(IVec2::new(
                centre.x.checked_add(dx)?,
                centre.y.checked_add(dz)?,
            ))
        })
        .filter(|&chunk| BlockWorld::chunk_corner(chunk).is_some())
        .collect()
}

/// Makes and unloads the chunks of the made world around the players while
/// the player is in the world. The world area adds it.
pub struct ChunkStreamingPlugin;

impl Plugin for ChunkStreamingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DistanceSettings>()
            .add_systems(OnEnter(AppState::InGame), start_made_world)
            .add_systems(
                Update,
                follow_players
                    .run_if(in_state(AppState::InGame))
                    .run_if(resource_exists::<MadeWorld>),
            )
            .add_systems(OnExit(AppState::InGame), forget_made_world);
    }
}

/// Starts the made world when the player enters. A world that is already
/// there, with a seed chosen before, is kept; otherwise the world gets a
/// random seed (`specification/WORLD.md`, Seeds and generation).
fn start_made_world(mut commands: Commands, existing: Option<Res<MadeWorld>>) {
    if existing.is_some() {
        return;
    }
    match WorldSeed::random() {
        Ok(seed) => commands.insert_resource(MadeWorld::new(seed)),
        Err(error) => error!("no world is made: {error}"),
    }
}

/// The made world does not outlast the player's stay in it.
fn forget_made_world(mut commands: Commands) {
    commands.remove_resource::<MadeWorld>();
}

/// Makes the chunks around every player and unloads the chunks no player
/// needs any more. While saving runs, the chunk store keeps the changed
/// chunks that are unloaded and puts saved chunks back as they are made.
fn follow_players(
    players: Query<&Body>,
    settings: Res<DistanceSettings>,
    mut world: ResMut<MadeWorld>,
    store: Option<ResMut<ChunkStore>>,
) {
    let wanted: HashSet<IVec2> = players
        .iter()
        .flat_map(|body| chunks_around(chunk_of_feet(body.feet), *settings))
        .collect();
    if wanted != *world.made_chunks() {
        match store {
            Some(mut store) => store.follow(&mut world, &wanted),
            None => world.follow(&wanted),
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::world::block_world::{CHUNK_WIDTH, HIGHEST_LEVEL};
    use crate::world::simulation::ChunkDistance;

    /// The bedrock id (`game-mechanics/BLOCKS.md`, Ids).
    const BEDROCK_ID: &str = "wanderlands:bedrock";

    /// The four choices of each distance (`game-mechanics/WORLD.md`,
    /// Simulation distance).
    const CHOICES: [ChunkDistance; 4] = [
        ChunkDistance::Chunks9,
        ChunkDistance::Chunks25,
        ChunkDistance::Chunks49,
        ChunkDistance::Chunks81,
    ];

    fn seed() -> WorldSeed {
        WorldSeed::chosen(0x5eed)
    }

    fn around(centre: IVec2, settings: DistanceSettings) -> HashSet<IVec2> {
        chunks_around(centre, settings).into_iter().collect()
    }

    /// A world that followed a player through the given chunks, in order.
    fn walked(path: &[IVec2], settings: DistanceSettings) -> MadeWorld {
        let mut world = MadeWorld::new(seed());
        for &centre in path {
            world.follow(&around(centre, settings));
        }
        world
    }

    /// Every block of a chunk, by id, from level 0 to the highest level.
    fn chunk_blocks(world: &MadeWorld, chunk: IVec2) -> Vec<Option<String>> {
        let columns = BlockWorld::chunk_columns(chunk).unwrap_or_default();
        assert_eq!(columns.len(), 256, "chunk {chunk} has 16 by 16 columns");
        columns
            .iter()
            .flat_map(|c| (LOWEST_LEVEL..=HIGHEST_LEVEL).map(move |y| IVec3::new(c.x, y, c.y)))
            .map(|pos| world.block_id(pos).map(str::to_owned))
            .collect()
    }

    // Acceptance: chunks are made around the player, and each made chunk is
    // whole: every one of its 16 by 16 columns has the bedrock floor.
    #[test]
    fn the_chunks_around_the_player_are_made_with_every_column() {
        let centre = IVec2::new(3, -2);
        let world = walked(&[centre], DistanceSettings::default());
        assert_eq!(world.made_chunks().len(), 25, "25 chunks to start");
        for &chunk in world.made_chunks() {
            let apart = (chunk - centre).abs();
            assert!(apart.x <= 2 && apart.y <= 2, "{chunk} is around {centre}");
            for column in BlockWorld::chunk_columns(chunk).unwrap_or_default() {
                let floor = IVec3::new(column.x, LOWEST_LEVEL, column.y);
                assert_eq!(world.block_id(floor), Some(BEDROCK_ID), "floor at {floor}");
            }
        }
    }

    // Acceptance: the made area holds every chunk within the view distance
    // and every chunk within the simulation distance, for every choice of
    // each, and no chunk beyond both. Checked against `reaches`, the rule of
    // the simulation distance.
    #[test]
    fn the_made_area_covers_the_view_and_the_simulation_distance() {
        let centre = IVec2::new(-1, 4);
        let player = IVec3::new(centre.x * CHUNK_WIDTH + 5, 70, centre.y * CHUNK_WIDTH + 9);
        for view in CHOICES {
            for simulation in CHOICES {
                let settings = DistanceSettings { simulation, view };
                let made = around(centre, settings);
                for x in -6..=6 {
                    for z in -6..=6 {
                        let chunk = centre + IVec2::new(x, z);
                        let place = IVec3::new(chunk.x * CHUNK_WIDTH, 0, chunk.y * CHUNK_WIDTH);
                        let needed =
                            view.reaches(player, place) || simulation.reaches(player, place);
                        assert_eq!(
                            made.contains(&chunk),
                            needed,
                            "view {view:?}, simulation {simulation:?}, chunk {chunk}"
                        );
                    }
                }
            }
        }
    }

    // Acceptance: chunks the player left behind are unloaded, and the chunks
    // around the player's new place are made.
    #[test]
    fn chunks_left_behind_are_unloaded() {
        let settings = DistanceSettings::default();
        let start = IVec2::ZERO;
        let later = IVec2::new(3, 0);
        let world = walked(&[start, later], settings);
        assert_eq!(*world.made_chunks(), around(later, settings));
        let left = IVec2::new(-2, 0);
        assert!(
            !world.made_chunks().contains(&left),
            "{left} was left behind"
        );
        let floor = IVec3::new(left.x * CHUNK_WIDTH, LOWEST_LEVEL, 0);
        assert_eq!(
            world.block_id(floor),
            None,
            "an unloaded chunk holds nothing"
        );
    }

    // Acceptance: a chunk is identical however and in whatever order it was
    // made: alone, as part of a square, reached from far away step by step
    // in either direction, and made again after it was unloaded.
    #[test]
    fn a_chunk_is_the_same_however_and_in_whatever_order_it_was_made() {
        let target = IVec2::new(-7, 5);
        let settings = DistanceSettings::default();
        let mut alone = MadeWorld::new(seed());
        alone.follow(&HashSet::from([target]));
        let reference = chunk_blocks(&alone, target);
        assert!(
            reference.iter().any(Option::is_some),
            "the chunk holds blocks"
        );

        let from_east: Vec<IVec2> = (0..=8).rev().map(|dx| target + IVec2::new(dx, 0)).collect();
        let from_south: Vec<IVec2> = (0..=8).map(|dz| target + IVec2::new(0, 8 - dz)).collect();
        let worlds = [
            ("as part of a square", walked(&[target], settings)),
            ("walking in from the east", walked(&from_east, settings)),
            ("walking in from the south", walked(&from_south, settings)),
            (
                "made again after it was unloaded",
                walked(&[target, target + IVec2::new(20, 0), target], settings),
            ),
            (
                "with the widest distances",
                walked(
                    &[target],
                    DistanceSettings {
                        simulation: ChunkDistance::Chunks81,
                        view: ChunkDistance::Chunks81,
                    },
                ),
            ),
        ];
        for (how, world) in &worlds {
            assert!(chunk_blocks(world, target) == reference, "made {how}");
        }
    }

    // Acceptance: a chunk made on another thread is the same.
    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "starts threads, which the web version cannot start"
    )]
    fn a_chunk_made_on_another_thread_is_the_same() {
        let chunk = IVec2::new(2, 9);
        let make = || {
            let mut world = MadeWorld::new(seed());
            world.follow(&HashSet::from([chunk]));
            chunk_blocks(&world, chunk)
        };
        let here = make();
        let on_threads: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..3).map(|_| scope.spawn(make)).collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        assert_eq!(on_threads.len(), 3, "every thread finished");
        for there in on_threads {
            assert!(there == here, "the same chunk on every thread");
        }
    }

    // A player at the end of the coordinate range gets the chunks that exist
    // there, without a crash, and none beyond the range.
    #[test]
    fn a_player_at_the_end_of_the_coordinates_gets_only_chunks_that_exist() {
        let settings = DistanceSettings::default();
        for feet in [
            Vec3::new(f32::MAX, 70.0, f32::MAX),
            Vec3::new(f32::MIN, 70.0, f32::MIN),
            Vec3::new(f32::NAN, 70.0, 0.0),
        ] {
            let centre = chunk_of_feet(feet);
            let world = walked(&[centre], settings);
            assert!(
                !world.made_chunks().is_empty(),
                "feet {feet}: chunks are made"
            );
            for &chunk in world.made_chunks() {
                assert!(
                    BlockWorld::chunk_columns(chunk).is_some(),
                    "feet {feet}: chunk {chunk} lies inside the coordinates"
                );
            }
        }
    }

    /// An app with chunk streaming and one player at `feet`, entered into
    /// the world with a chosen seed.
    fn streaming_app(feet: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(ChunkStreamingPlugin)
            .insert_resource(MadeWorld::new(seed()));
        app.world_mut().spawn(Body::at(feet, 0.0));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn made(app: &App) -> HashSet<IVec2> {
        app.world()
            .get_resource::<MadeWorld>()
            .map(|world| world.made_chunks().clone())
            .unwrap_or_default()
    }

    // Acceptance: in the running game the chunks follow the player.
    #[test]
    fn in_the_game_the_chunks_follow_the_player() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        let settings = DistanceSettings::default();
        assert_eq!(
            made(&app),
            around(IVec2::ZERO, settings),
            "made on entering"
        );

        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet = Vec3::new(-40.0, 70.0, 100.0);
        }
        app.update();
        assert_eq!(
            made(&app),
            around(IVec2::new(-3, 6), settings),
            "made around the new place, the old ones unloaded"
        );
    }

    #[test]
    fn a_wider_view_distance_makes_more_chunks_in_the_game() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        app.world_mut().resource_mut::<DistanceSettings>().view = ChunkDistance::Chunks81;
        app.update();
        assert_eq!(made(&app).len(), 81);
    }

    #[test]
    fn leaving_the_world_forgets_its_chunks() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        assert!(!made(&app).is_empty());
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert!(app.world().get_resource::<MadeWorld>().is_none());
    }
}

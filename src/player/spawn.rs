//! The bed as the player's spawn point (`specification/PLAYER.md`, Spawn
//! point; issue #50). Using a placed bed sets the spawn point to it
//! (`super::placing`), and after death the player returns at the bed, unless
//! they choose the world's original spawn point on the death screen
//! (`super::death`, `super::return_place`). Once the bed is broken, by
//! whatever breaks it, the spawn point is the world's original one again, and
//! a new bed in the same place has to be used first. A bed with blocks in the
//! way stays the spawn point. A short message tells when a bed becomes the
//! spawn point, and at the first return after death that the bed is gone.
//!
//! Sleeping in the bed is in [`super::sleeping`].

use bevy::prelude::*;

use crate::blocks::kinds::bed::BED;
use crate::world::block_world::{HIGHEST_LEVEL, LOWEST_LEVEL};

use super::ground::BlockEditor;

/// The message when a bed becomes the player's spawn point. The words of both
/// messages are recorded in `FEATURE-NAMES.md`.
pub(super) const SPAWN_POINT_SET: &str = "Spawn point set";
/// The message when the player returns and the bed is gone.
pub(super) const BED_GONE: &str = "Your bed is gone";

/// The bed the player used last, which holds their spawn point.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BedSpawn {
    /// No bed does: the spawn point is the world's original one.
    #[default]
    None,
    /// The bed that has a square here.
    At(IVec3),
    /// The bed that did is gone, and the player has not returned since: the
    /// spawn point is the world's original one.
    Gone,
}

/// The farthest a saved bed can be from the world's middle, along x and z:
/// farther than any player can get, and far enough from the end of the block
/// coordinates that all the land around the bed can be made.
const FARTHEST: i32 = i32::MAX / 2;

impl BedSpawn {
    /// The bed square a save holds. One above or below the world, or farther
    /// out than [`FARTHEST`], is no bed (a damaged save) and is left out.
    /// `gone` tells that the bed is gone, when the save holds none.
    pub fn saved(bed: Option<IVec3>, gone: bool) -> Self {
        let reached = -FARTHEST..=FARTHEST;
        match bed {
            Some(bed)
                if (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&bed.y)
                    && reached.contains(&bed.x)
                    && reached.contains(&bed.z) =>
            {
                Self::At(bed)
            }
            None if gone => Self::Gone,
            _ => Self::None,
        }
    }

    /// The square of the bed, while it stands.
    pub fn bed(self) -> Option<IVec3> {
        match self {
            Self::At(bed) => Some(bed),
            Self::None | Self::Gone => None,
        }
    }
}

/// Forgets the spawn point of a player whose bed is broken. A bed in a chunk
/// that is not made is still there: nothing breaks it before the chunk is
/// made again.
pub(super) fn forget_broken_bed<G: BlockEditor>(world: Res<G>, mut players: Query<&mut BedSpawn>) {
    for mut spawn in &mut players {
        if let Some(bed) = spawn.bed()
            && world.holds(bed)
            && world.block_id(bed) != Some(BED.id)
        {
            *spawn = BedSpawn::Gone;
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;

    use super::*;
    use crate::app_state::{AppState, InGameOverlay, PauseState};
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::blocks::kinds::bed::{Bed, Half};
    use crate::blocks::kinds::crops::TILLED_DIRT_ID;
    use crate::blocks::kinds::plants::Plant;
    use crate::blocks::kinds::stairs::Facing;
    use crate::combat::damage::Health;
    use crate::falling::FallingPlugin;
    use crate::messages::MessageLog;
    use crate::player::death::ReturnTo;
    use crate::player::events::PlayerDid;
    use crate::player::health::MAX_HEALTH;
    use crate::player::movement::Body;
    use crate::player::testing::OwnPlayer;
    use crate::player::view::PreviousFeet;
    use crate::player::{BlockEditingPlugin, GroundPlugin, PlayerPlugin};
    use crate::world::block_world::BlockWorld;
    use crate::world::simulation::{ChunkDistance, DistanceSettings};
    use crate::world::streaming::{ChunkStreamingPlugin, KeepsNothing, MadeWorld, chunk_of_feet};
    use crate::worldgen::WorldSeed;

    const STONE: &str = "wanderlands:block:stone";
    const TORCH: &str = "wanderlands:block:torch";
    const HIGH_GRASS: &str = "wanderlands:block:high_grass";

    /// The middle of the top of the bed square `bed`: a bed fills the whole
    /// height of its square (specification/BLOCKS.md, Crafted blocks: Bed).
    fn on_top_of(bed: IVec3) -> Vec3 {
        bed.as_vec3() + Vec3::new(0.5, 1.0, 0.5)
    }

    /// The player in the made world with chunk streaming, standing at the
    /// world's original spawn point, and the near square of a bed two blocks
    /// beside them. Each update is one tick.
    fn app_with_a_bed() -> (App, IVec3) {
        let world = MadeWorld::new_world(WorldSeed::chosen(9));
        let bed = world.start_feet().floor().as_ivec3() + IVec3::X * 2;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(DistanceSettings {
                simulation: ChunkDistance::of_chunks(9),
                view: ChunkDistance::of_chunks(9),
            })
            .insert_resource(world)
            .init_resource::<MessageLog>()
            .add_plugins((
                PlayerPlugin,
                crate::player::local::OwnInputPlugin,
                GroundPlugin::<MadeWorld>::default(),
                BlockEditingPlugin::<MadeWorld>::default(),
                FallingPlugin::<MadeWorld>::default(),
                ChunkStreamingPlugin::<KeepsNothing>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        put_bed(&mut app, bed);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        (app, bed)
    }

    fn put(app: &mut App, pos: IVec3, id: &str) {
        let mut world = app.world_mut().resource_mut::<MadeWorld>();
        assert_eq!(world.set_block(pos, id), Ok(()), "{id} at {pos}");
    }

    /// Puts a bed with its near square at `pos`, on stone and with air over
    /// both squares, and takes away the plants around that hide it.
    fn put_bed(app: &mut App, pos: IVec3) {
        for (x, z) in (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x, z))) {
            let near = pos + IVec3::new(x, 0, z);
            let world = app.world().resource::<MadeWorld>();
            if world
                .block_id(near)
                .is_some_and(|id| Plant::from_id(id).is_some())
            {
                put(app, near, AIR_ID);
            }
        }
        let facing = Facing::East;
        for (square, half) in [(pos, Half::Near), (pos + facing.normal(), Half::Far)] {
            put(app, square - IVec3::Y, STONE);
            put(app, square + IVec3::Y, AIR_ID);
            put(app, square + IVec3::Y * 2, AIR_ID);
            let states = Bed { facing, half }.states();
            let mut world = app.world_mut().resource_mut::<MadeWorld>();
            assert_eq!(
                world.set_block_with_states(square, BED.id, &states),
                Ok(()),
                "a bed at {square}"
            );
        }
    }

    /// Puts stone ground under the ten squares around the bed with its near
    /// square at `bed`, and `block` two high in each of them.
    fn surround(app: &mut App, bed: IVec3, block: &str) {
        for (x, z) in (-1..=2).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            let square = bed + IVec3::new(x, 0, z);
            if z == 0 && (0..=1).contains(&x) {
                continue;
            }
            put(app, square - IVec3::Y, STONE);
            put(app, square, block);
            put(app, square + IVec3::Y, block);
        }
    }

    /// Fills `chunk` with stone around the level `level`.
    fn fill_with_stone(app: &mut App, chunk: IVec2, level: i32) {
        for column in BlockWorld::chunk_columns(chunk).unwrap_or_default() {
            for y in level - 10..level + 15 {
                put(app, IVec3::new(column.x, y, column.y), STONE);
            }
        }
    }

    /// Takes the whole bed with its near square at `pos` away.
    fn break_bed(app: &mut App, pos: IVec3) {
        put(app, pos, AIR_ID);
        put(app, pos + Facing::East.normal(), AIR_ID);
        app.update();
    }

    /// Looks at the bed in the square `bed` and clicks the right mouse
    /// button.
    fn use_bed(app: &mut App, bed: IVec3) {
        // The bed is half a block high (game-mechanics/BLOCKS.md, Blocks: shapes).
        let point = bed.as_vec3() + Vec3::new(0.5, 0.25, 0.5);
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            let to = point - body.feet - Vec3::Y * body.eye_height();
            body.yaw = (-to.x).atan2(-to.z);
            body.pitch = to.y.atan2(to.x.hypot(to.z));
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Right);
        mouse.clear();
        app.update();
    }

    /// Lets the player die, `away` from where they stand, and return at their
    /// spawn point.
    fn die_and_return(app: &mut App, away: Vec3) {
        die(app, away);
        return_to(app, ReturnTo::AtSpawnPoint);
    }

    /// Lets the player die, `away` from where they stand.
    fn die(app: &mut App, away: Vec3) {
        let mut players = app.world_mut().query::<(&mut Body, &mut Health)>();
        for (mut body, mut health) in players.iter_mut(app.world_mut()) {
            *body = Body::at(body.feet + away, 0.0);
            health.points = 0.0;
        }
        app.update();
        app.update();
    }

    /// Lets the dead player return to the world, `to` the place they chose.
    fn return_to(app: &mut App, to: ReturnTo) {
        app.ask_to_return(to);
        app.update();
    }

    fn player(app: &mut App) -> (Vec3, f32) {
        let mut players = app.world_mut().query::<(&Body, &Health)>();
        let found: Vec<_> = players
            .iter(app.world())
            .map(|(body, health)| (body.feet, health.points))
            .collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    fn original_spawn_point(app: &App) -> Vec3 {
        app.world().resource::<MadeWorld>().start_feet()
    }

    // specification/PLAYER.md, Spawn point: using a placed bed sets the spawn
    // point to that bed, and the player returns beside it, at its height.
    #[test]
    fn after_using_a_bed_the_player_returns_beside_it() {
        let (mut app, bed) = app_with_a_bed();
        surround(&mut app, bed, AIR_ID);
        use_bed(&mut app, bed);
        die_and_return(&mut app, Vec3::Z * 5.0);
        for _ in 0..5 {
            app.update();
        }
        let from_bed = player(&mut app).0 - bed.as_vec3();
        assert_eq!(from_bed.y, 0.0, "at the bed's height");
        let square = from_bed.floor().as_ivec3();
        assert!(
            (-1..=2).contains(&square.x) && (-1..=1).contains(&square.z),
            "{square} from the bed"
        );
    }

    // specification/PLAYER.md, Spawn point: when the bed has been broken, the
    // player returns at the world's original spawn point.
    #[test]
    fn once_the_bed_is_broken_the_player_returns_at_the_original_spawn_point() {
        let (mut app, bed) = app_with_a_bed();
        use_bed(&mut app, bed);
        break_bed(&mut app, bed);
        die_and_return(&mut app, Vec3::Z * 5.0);
        assert_eq!(player(&mut app).0, original_spawn_point(&app));
    }

    // The same rule: the bed that held the spawn point has been broken, and a
    // new one in its place has not been used.
    #[test]
    fn a_new_bed_in_the_place_of_the_broken_one_is_not_the_spawn_point() {
        let (mut app, bed) = app_with_a_bed();
        use_bed(&mut app, bed);
        break_bed(&mut app, bed);
        put_bed(&mut app, bed);
        die_and_return(&mut app, Vec3::Z * 5.0);
        assert_eq!(player(&mut app).0, original_spawn_point(&app));
    }

    #[test]
    fn the_script_decides_whether_a_player_returns_at_their_bed() {
        // AGENTS.md rule 62.
        use crate::scripting::returning::ReturningScript;
        let (mut app, bed) = app_with_a_bed();
        surround(&mut app, bed, AIR_ID);
        use_bed(&mut app, bed);
        app.world_mut().insert_non_send(ReturningScript::of(
            "function returns_at() return 'world_start' end
             function good_place() return 0, 0, 0, 0 end",
        ));
        die_and_return(&mut app, Vec3::Z * 5.0);
        assert_eq!(player(&mut app).0, original_spawn_point(&app));
    }

    /// The messages the player got so far, oldest first.
    fn told(app: &App) -> Vec<&str> {
        let log = app.world().resource::<MessageLog>();
        log.messages().map(|told| told.text.as_str()).collect()
    }

    // specification/PLAYER.md, Spawn point: when a bed becomes the spawn point,
    // a short message says so; using the bed that already is it, by either of
    // its squares, shows none. The words are those of FEATURE-NAMES.md.
    #[test]
    fn a_message_tells_when_a_bed_becomes_the_spawn_point() {
        let (mut app, bed) = app_with_a_bed();
        let other = bed + IVec3::Z * 2;
        put_bed(&mut app, other);
        assert_eq!(told(&app), Vec::<&str>::new());
        use_bed(&mut app, bed);
        assert_eq!(told(&app), ["Spawn point set"]);
        use_bed(&mut app, bed);
        use_bed(&mut app, bed + Facing::East.normal());
        assert_eq!(told(&app), ["Spawn point set"], "the same bed");
        use_bed(&mut app, other);
        assert_eq!(told(&app), ["Spawn point set"; 2], "another bed");
        use_bed(&mut app, bed);
        assert_eq!(told(&app), ["Spawn point set"; 3], "the first bed again");
    }

    // The same section: when the player returns after death and the bed that
    // held their spawn point is gone, a short message says so, once.
    #[test]
    fn a_message_tells_at_the_first_return_that_the_bed_is_gone() {
        let (mut app, bed) = app_with_a_bed();
        die_and_return(&mut app, Vec3::ZERO);
        assert_eq!(told(&app), Vec::<&str>::new(), "no bed was used");
        use_bed(&mut app, bed);
        die_and_return(&mut app, Vec3::ZERO);
        assert_eq!(told(&app), ["Spawn point set"], "the bed is there");
        break_bed(&mut app, bed);
        assert_eq!(told(&app), ["Spawn point set"], "not before they return");
        for _ in 0..2 {
            die_and_return(&mut app, Vec3::ZERO);
            assert_eq!(told(&app), ["Spawn point set", "Your bed is gone"]);
        }
    }

    // specification/PLAYER.md, Spawn point: a player who returns at the world's
    // original spawn point keeps the bed as their spawn point, and is told
    // nothing of a bed that is gone.
    #[test]
    fn a_player_can_return_to_the_start_and_keeps_the_bed() {
        let (mut app, bed) = app_with_a_bed();
        use_bed(&mut app, bed);
        die_and_return(&mut app, Vec3::ZERO);
        let at_bed = player(&mut app).0;
        die(&mut app, Vec3::ZERO);
        return_to(&mut app, ReturnTo::AtWorldStart);
        assert_eq!(player(&mut app).0, original_spawn_point(&app));
        assert_eq!(told(&app), ["Spawn point set"]);
        die_and_return(&mut app, Vec3::ZERO);
        assert_eq!(player(&mut app).0, at_bed);
    }

    // The same rule: the bed that holds the spawn point now is not gone.
    #[test]
    fn no_message_tells_of_a_bed_gone_before_another_was_used() {
        let (mut app, bed) = app_with_a_bed();
        let other = bed + IVec3::Z * 2;
        put_bed(&mut app, other);
        use_bed(&mut app, bed);
        break_bed(&mut app, bed);
        use_bed(&mut app, other);
        die_and_return(&mut app, Vec3::ZERO);
        assert_eq!(told(&app), ["Spawn point set"; 2]);
    }

    // specification/PLAYER.md, Spawn point: water, grass and torches leave the
    // original spawn point a good place.
    #[test]
    fn water_grass_or_a_torch_on_the_original_spawn_point_changes_nothing() {
        for block in [WATER_ID, HIGH_GRASS, TORCH] {
            let (mut app, _) = app_with_a_bed();
            let start = original_spawn_point(&app);
            put(&mut app, start.floor().as_ivec3(), block);
            die_and_return(&mut app, Vec3::Z * 5.0);
            assert_eq!(player(&mut app).0, start, "with {block}");
        }
    }

    // The same rule: when the original spawn point is built over, the player
    // returns at the nearest good place, unhurt.
    #[test]
    fn beside_the_original_spawn_point_that_is_built_over() {
        let (mut app, _) = app_with_a_bed();
        let start = original_spawn_point(&app);
        for up in 0..4 {
            put(&mut app, start.floor().as_ivec3() + IVec3::Y * up, STONE);
        }
        die_and_return(&mut app, Vec3::Z * 5.0);
        for _ in 0..25 {
            app.update();
        }
        let (feet, health) = player(&mut app);
        let away = feet.distance(start);
        assert!((1.0..2.0).contains(&away), "{away} from the spawn point");
        assert_eq!(health, MAX_HEALTH);
    }

    // The same rule: with nothing but stone in its chunk, the nearest good
    // place is in another one, where the player goes while the land is made.
    #[test]
    fn in_the_next_chunk_when_that_of_the_original_spawn_point_is_stone() {
        let (mut app, _) = app_with_a_bed();
        let start = original_spawn_point(&app);
        let chunk = chunk_of_feet(start);
        fill_with_stone(&mut app, chunk, start.y as i32);
        die_and_return(&mut app, Vec3::Z * 5.0);
        let (feet, health) = player(&mut app);
        assert_ne!(chunk_of_feet(feet), chunk, "on to where land is made");
        assert_eq!(health, 0.0, "still on the way");
        for _ in 0..20 {
            app.update();
        }
        let (feet, health) = player(&mut app);
        assert_ne!(chunk_of_feet(feet), chunk);
        let away = (chunk_of_feet(feet) - chunk).abs();
        assert!(away.max_element() <= 1, "{away} chunks away");
        assert_eq!(health, MAX_HEALTH, "arrived");
    }

    // specification/PLAYER.md, Spawn point: the player returns at the spawn
    // point. They do not walk or fall there, so nothing on the way is trodden
    // on or heard, also when the way leads over several chunks.
    #[test]
    fn nothing_is_trodden_on_or_heard_on_the_way_back_over_several_chunks() {
        let (mut app, _) = app_with_a_bed();
        let start = original_spawn_point(&app);
        fill_with_stone(&mut app, chunk_of_feet(start), start.y as i32);
        // The player dies under water and high up.
        let away = Vec3::new(0.0, 30.0, 5.0);
        for up in -1..=3 {
            let square = (start + away).floor().as_ivec3() + IVec3::Y * up;
            put(&mut app, square, WATER_ID);
        }
        die_and_return(&mut app, away);
        let (stop, health) = player(&mut app);
        assert_eq!(health, 0.0, "still on the way");
        // A field where the player is put on the way.
        let square = stop.floor().as_ivec3();
        put(&mut app, square - IVec3::Y, TILLED_DIRT_ID);
        put(&mut app, square, AIR_ID);
        put(&mut app, square + IVec3::Y, AIR_ID);
        // What was heard before the way is not asked about.
        app.world_mut()
            .resource_mut::<Messages<PlayerDid>>()
            .clear();

        let mut events = Vec::new();
        for _ in 0..20 {
            app.update();
            let mut heard = app.world_mut().resource_mut::<Messages<PlayerDid>>();
            events.extend(heard.drain());
        }
        assert_eq!(player(&mut app).1, MAX_HEALTH, "arrived");
        let field = app
            .world()
            .resource::<MadeWorld>()
            .block_id(square - IVec3::Y);
        assert_eq!(field, Some(TILLED_DIRT_ID), "trodden on");
        assert_eq!(events, [], "heard of the player");
    }

    /// The player back at their bed, with stone in every square around it
    /// and `block` two high over both its squares, and the bed square.
    fn returned_under(block: &str) -> (App, IVec3) {
        let (mut app, bed) = app_with_a_bed();
        use_bed(&mut app, bed);
        surround(&mut app, bed, STONE);
        for square in [bed, bed + Facing::East.normal()] {
            put(&mut app, square + IVec3::Y, block);
            put(&mut app, square + IVec3::Y * 2, block);
        }
        die_and_return(&mut app, Vec3::Z * 5.0);
        (app, bed)
    }

    // specification/PLAYER.md, Spawn point: with every square around the bed
    // and the space over it blocked, the player returns inside a block, on
    // the bed.
    #[test]
    fn a_player_returns_at_a_blocked_bed_inside_the_blocks() {
        let (mut app, bed) = returned_under(STONE);
        app.update();
        assert_eq!(player(&mut app).0, on_top_of(bed));
    }

    // specification/PLAYER.md, Spawn point: the player inside a block takes
    // damage as under a landed falling block, until they are out of it. The
    // damage starts when the time in which nothing can hurt the player is over,
    // 5 seconds (game-mechanics/PLAYER.md, Player: death and return);
    // game-mechanics/FALLING-BLOCKS.md, Landing damage: 1 HP every 10 ticks.
    #[test]
    fn the_player_in_a_blocked_bed_loses_health_until_they_are_out() {
        let (mut app, _) = returned_under(STONE);
        for _ in 0..99 {
            app.update();
        }
        assert_eq!(player(&mut app).1, MAX_HEALTH, "after 99 ticks");
        for _ in 0..11 {
            app.update();
        }
        assert_eq!(player(&mut app).1, MAX_HEALTH - 2.0, "after 110 ticks");
        let out = original_spawn_point(&app);
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            *body = Body::at(out, 0.0);
        }
        for _ in 0..25 {
            app.update();
        }
        assert_eq!(player(&mut app).1, MAX_HEALTH - 2.0, "out of the blocks");
    }

    // AGENTS.md rule 28: a damaged save can name a bed anywhere in the range
    // of block coordinates, its ends included; the player who dies plays on,
    // at the world's original spawn point, as no bed is there.
    #[test]
    fn a_saved_bed_at_the_end_of_the_coordinates_is_no_trouble() {
        for far in [i32::MIN, -FARTHEST, FARTHEST, i32::MAX] {
            let (mut app, _) = app_with_a_bed();
            let bed = BedSpawn::saved(Some(IVec3::new(far, 70, far)), false);
            let mut spawns = app.world_mut().query::<&mut BedSpawn>();
            for mut spawn in spawns.iter_mut(app.world_mut()) {
                *spawn = bed;
            }
            die_and_return(&mut app, Vec3::ZERO);
            for _ in 0..5 {
                app.update();
            }
            assert_eq!(
                player(&mut app),
                (original_spawn_point(&app), MAX_HEALTH),
                "with a bed at {far}"
            );
        }
    }

    // The same rule: only a block the player overlaps hurts. A torch leaves
    // the player room (specification/BLOCKS.md, Shape and collision).
    #[test]
    fn a_torch_over_the_bed_does_not_hurt_the_player_who_returns() {
        let (mut app, bed) = returned_under(TORCH);
        // Longer than the 100 ticks in which nothing hurts them.
        for _ in 0..125 {
            app.update();
        }
        assert_eq!(player(&mut app), (on_top_of(bed), MAX_HEALTH));
    }

    /// Where the player's feet are, and where the camera was a tick before.
    fn feet_and_camera(app: &mut App) -> Vec<(Vec3, Vec3)> {
        let mut players = app.world_mut().query::<(&Body, &PreviousFeet)>();
        players
            .iter(app.world())
            .map(|(body, previous)| (body.feet, previous.0))
            .collect()
    }

    // The camera jumps with the player: no frame on the way back is drawn
    // from somewhere between two places. The paused world holds the player
    // at the bed that is gone, on their way to the original spawn point.
    #[test]
    fn the_camera_jumps_with_the_player_who_returns() {
        let (mut app, bed) = app_with_a_bed();
        let gone = bed + IVec3::Z * 100;
        let mut players = app.world_mut().query::<(&mut BedSpawn, &mut Health)>();
        for (mut spawn, mut health) in players.iter_mut(app.world_mut()) {
            *spawn = BedSpawn::At(gone);
            health.points = 0.0;
        }
        app.update();
        app.update();
        let pause = |app: &mut App, to: PauseState| {
            app.world_mut()
                .resource_mut::<NextState<PauseState>>()
                .set(to);
        };
        pause(&mut app, PauseState::Paused);
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        app.update();
        let at = gone.as_vec3();
        assert_eq!(feet_and_camera(&mut app), [(at, at)], "at the bed");
        pause(&mut app, PauseState::Playing);
        app.update();
        let at = original_spawn_point(&app);
        assert_eq!(feet_and_camera(&mut app), [(at, at)], "at the start");
    }
}

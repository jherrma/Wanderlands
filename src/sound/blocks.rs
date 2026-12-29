//! When blocks make their material's sounds: the player's steps and
//! landings, the taps while a block is being broken, a block breaking, a
//! block being placed, and a door and a chest opening and closing
//! (`specification/SOUND.md`, Blocks and Steps; `game-mechanics/SOUND.md`,
//! Reach and timing).

use std::marker::PhantomData;

use bevy::prelude::*;

use super::play::{BlockEvent, BlockSound, UseSound, UseSoundAt};
use crate::app_state::{InGameOverlay, moves_on, playing};
use crate::blocks::access::BlockAccess;
use crate::blocks::kinds::chest::UsedChest;
use crate::blocks::material::{Material, material};
use crate::player::breaking::{BlockBroken, BreakProgress, break_pointed};
use crate::player::death::{Arrives, Returned, Returning};
use crate::player::ground::{BlockEditor, Collision, Ground};
use crate::player::movement::{Body, HEIGHT, WIDTH, rests_on_something, stands_on_something};
use crate::player::placing::{BlockPlaced, DoorUsed};
use crate::player::screens::{OpenScreen, ScreenTurned, ScreensTurn, add_screens};

/// How far the player walks on the ground between two steps, in blocks
/// (`game-mechanics/SOUND.md`, Reach and timing).
pub const STEP_DISTANCE: f32 = 1.6;

/// How far the player has to fall for landing to make a sound, in blocks
/// (`game-mechanics/SOUND.md`, Reach and timing).
pub const LANDING_FALL: f32 = 1.0;

/// Every how many ticks of breaking a dig tap plays
/// (`game-mechanics/SOUND.md`, Reach and timing).
pub const DIG_TAP_TICKS: u32 = 4;

/// Farther than this, in blocks, nobody walks in a tick: they were put there.
const LEAP: f32 = 4.0;

/// How far below the feet the block stood on is looked for, so that the
/// block whose top the feet rest on is found and not the one above it.
const UNDER_FEET: f32 = 0.01;

/// The blocks of the world `G` make sounds when the player walks on them,
/// lands on them, breaks them, places them, and opens and closes their doors
/// and chests. The start adds it for the world it shows.
pub struct BlockSoundsPlugin<G>(PhantomData<fn() -> G>);

impl<G> Default for BlockSoundsPlugin<G> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<G: BlockEditor> Plugin for BlockSoundsPlugin<G> {
    fn build(&self, app: &mut App) {
        add_screens(app);
        app.add_message::<BlockSound>()
            .add_message::<BlockBroken>()
            .add_message::<BlockPlaced>()
            .add_message::<DoorUsed>()
            .add_message::<UseSoundAt>()
            .add_systems(
                FixedUpdate,
                (
                    give_footing,
                    steps_and_landings::<G>.run_if(moves_on),
                    dig_taps::<G>.after(break_pointed::<G>).run_if(moves_on),
                ),
            )
            .add_message::<Returned>()
            .add_systems(Update, start_footing_anew.after(Arrives))
            .add_systems(Update, (breaks, placings, door_uses).run_if(playing))
            .add_systems(
                RunFixedMainLoop,
                chests_open_and_close
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                    .after(ScreensTurn),
            );
    }
}

/// What the player's feet did since the last tick: how far they walked on
/// the ground since the last step, where they were, and, while off the
/// ground, the highest they came.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Footing {
    walked: f32,
    last: Option<Vec3>,
    top: Option<f32>,
}

impl Footing {
    /// One tick, with the feet at `feet` and `on_ground` saying whether they
    /// stand on the ground, not flying. Returns the sound the feet make in
    /// this tick, if any: a landing after a fall of at least `LANDING_FALL`,
    /// otherwise a step for every `STEP_DISTANCE` walked on the ground.
    pub fn tick(&mut self, feet: Vec3, on_ground: bool, flying: bool) -> Option<BlockEvent> {
        let last = self.last.replace(feet);
        let went = last.map_or(0.0, |last| (feet - last).xz().length());
        if went > LEAP {
            self.walked = 0.0;
            self.top = None;
            return None;
        }
        if flying {
            // A fall counts from where flying ends.
            self.top = None;
            return None;
        }
        if !on_ground {
            self.top = Some(self.top.map_or(feet.y, |top| top.max(feet.y)));
            return None;
        }
        if let Some(top) = self.top.take()
            && top - feet.y >= LANDING_FALL
        {
            self.walked = 0.0;
            return Some(BlockEvent::Land);
        }
        self.walked += went;
        if self.walked >= STEP_DISTANCE {
            self.walked -= STEP_DISTANCE;
            return Some(BlockEvent::Step);
        }
        None
    }
}

/// Whether the feet at `feet` are where there may be a block to stand on: another game may
/// tell of somebody far outside of all land. The top of the world counts, and a fence there.
pub(super) fn over_land(world: &impl BlockAccess, feet: Vec3) -> bool {
    let under = (feet - Vec3::Y * UNDER_FEET).floor().as_ivec3();
    let lower = under.with_y(under.y.saturating_sub(1));
    world.holds(under) || world.holds(lower)
}

/// The material of the block the feet at `feet` stand on, if it makes a
/// sound: the block under the middle of the feet, or else under one of the
/// corners of the player's box, whose collision the feet rest on. A block
/// taller than one block, such as a fence, is found one block lower.
pub fn ground_material<G: BlockEditor>(world: &G, feet: Vec3) -> Option<Material> {
    material_under(world, feet, WIDTH)
}

/// [`ground_material`] for a body `width` blocks wide, a creature's.
pub(super) fn material_under<G: Ground + BlockAccess>(
    world: &G,
    feet: Vec3,
    width: f32,
) -> Option<Material> {
    let half = width / 2.0;
    let spots = [
        Vec2::ZERO,
        Vec2::new(-half, -half),
        Vec2::new(half, -half),
        Vec2::new(-half, half),
        Vec2::new(half, half),
    ];
    let level = (feet.y - UNDER_FEET).floor() as i32;
    spots.iter().find_map(|spot| {
        let x = (feet.x + spot.x).floor() as i32;
        let z = (feet.z + spot.y).floor() as i32;
        [level, level - 1].into_iter().find_map(|y| {
            let pos = IVec3::new(x, y, z);
            let only_this = |at: IVec3| {
                if at == pos {
                    world.collision(at)
                } else {
                    Collision::Passable
                }
            };
            if !rests_on_something(feet, width, HEIGHT, only_this) {
                return None;
            }
            world.block_id(pos).and_then(material)
        })
    })
}

/// Gives the player a footing to count steps with.
fn give_footing(mut commands: Commands, players: Query<Entity, (With<Body>, Without<Footing>)>) {
    for player in &players {
        commands.entity(player).insert(Footing::default());
    }
}

/// The way from where a player died to where they return is no walk: no steps
/// for it, and no landing.
fn start_footing_anew(mut returned: MessageReader<Returned>, mut players: Query<&mut Footing>) {
    for Returned(player) in returned.read() {
        if let Ok(mut footing) = players.get_mut(*player) {
            *footing = Footing::default();
        }
    }
}

/// One tick of the player's feet: a step or a landing makes the sound of
/// the block stood on, under the feet.
fn steps_and_landings<G: BlockEditor>(
    world: Res<G>,
    mut players: Query<(&Body, &mut Footing), Without<Returning>>,
    mut sounds: MessageWriter<BlockSound>,
) {
    for (body, mut footing) in &mut players {
        let on_ground = !body.flying
            && over_land(&*world, body.feet)
            && stands_on_something(body.feet, HEIGHT, |pos| world.collision(pos));
        let Some(event) = footing.tick(body.feet, on_ground, body.flying) else {
            continue;
        };
        if let Some(material) = ground_material(&*world, body.feet) {
            sounds.write(BlockSound {
                material,
                event,
                by: None,
                at: body.feet,
            });
        }
    }
}

/// While a player is breaking a block, a tap of its material every
/// `DIG_TAP_TICKS` ticks, the first on the tick breaking starts.
fn dig_taps<G: BlockEditor>(
    world: Res<G>,
    players: Query<(Entity, &BreakProgress, &OpenScreen)>,
    mut sounds: MessageWriter<BlockSound>,
) {
    // A break waits while its player has a screen open.
    let digging = (players.iter()).filter(|(.., open)| open.acts());
    let digging = digging.filter_map(|(player, progress, _)| Some((player, progress.digging()?)));
    for (player, (pos, tick)) in digging {
        if !tick.is_multiple_of(DIG_TAP_TICKS) {
            continue;
        }
        if let Some(material) = world.block_id(pos).and_then(material) {
            sounds.write(BlockSound {
                material,
                event: BlockEvent::Dig,
                by: Some(player),
                at: centre(pos),
            });
        }
    }
}

/// A block broken makes its material's break sound.
fn breaks(mut broken: MessageReader<BlockBroken>, mut sounds: MessageWriter<BlockSound>) {
    for block in broken.read() {
        if let Some(material) = material(&block.id) {
            sounds.write(BlockSound {
                material,
                event: BlockEvent::Break,
                by: None,
                at: centre(block.pos),
            });
        }
    }
}

/// A block placed makes its material's place sound.
fn placings(mut placed: MessageReader<BlockPlaced>, mut sounds: MessageWriter<BlockSound>) {
    for block in placed.read() {
        if let Some(material) = material(&block.id) {
            sounds.write(BlockSound {
                material,
                event: BlockEvent::Place,
                by: None,
                at: centre(block.pos),
            });
        }
    }
}

/// A door opened or closed makes the sound of a door opening or closing
/// (`game-mechanics/SOUND.md`, Loudness and length).
fn door_uses(mut used: MessageReader<DoorUsed>, mut sounds: MessageWriter<UseSoundAt>) {
    for door in used.read() {
        sounds.write(UseSoundAt {
            sound: if door.opened {
                UseSound::DoorOpens
            } else {
                UseSound::DoorCloses
            },
            by: None,
            at: centre(door.pos),
        });
    }
}

/// A chest is open as long as a player has its screen open, and makes a sound when
/// it opens and when it closes, in its middle: that of a large chest is between its
/// two halves (`specification/SOUND.md`, Which events make a sound, Blocks). Escape
/// closes it and pauses the game at once: then its sound would wait and come after
/// the pause, so there is none.
fn chests_open_and_close(
    mut turned: MessageReader<ScreenTurned>,
    players: Query<(&UsedChest, &OpenScreen)>,
    mut sounds: MessageWriter<UseSoundAt>,
) {
    for turned in turned.read() {
        let Ok((used, open)) = players.get(turned.player) else {
            continue;
        };
        let sound = if turned.to == InGameOverlay::Chest {
            UseSound::ChestOpens
        } else if turned.from == InGameOverlay::Chest && !open.in_menu() {
            UseSound::ChestCloses
        } else {
            continue;
        };
        let upper = centre(used.0.upper);
        let at = (used.0.lower).map_or(upper, |lower| upper.midpoint(centre(lower)));
        let by = Some(turned.player);
        sounds.write(UseSoundAt { sound, by, at });
    }
}

/// The middle of the block at `pos`.
fn centre(pos: IVec3) -> Vec3 {
    pos.as_vec3() + Vec3::splat(0.5)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::blocks::kinds::chest::ChestPlaces;
    use crate::items::stack::ItemStack;
    use crate::player::death::ReturnTo;
    use crate::player::testing::OwnPlayer;
    use crate::world::block_kinds::collision_of;
    use crate::world::block_world::HIGHEST_LEVEL;

    /// A few blocks in the air, with the collision the made world gives them.
    #[derive(Resource, Default)]
    struct Patch(HashMap<IVec3, &'static str>);

    impl Patch {
        fn with(mut self, pos: IVec3, id: &'static str) -> Self {
            self.0.insert(pos, id);
            self
        }
    }

    impl Ground for Patch {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.collision(pos) != Collision::Passable
        }

        fn collision(&self, pos: IVec3) -> Collision {
            self.0
                .get(&pos)
                .map_or(Collision::Passable, |id| collision_of(id))
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 1.0, 0.5)
        }
    }

    impl BlockAccess for Patch {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.0.get(&pos).copied()
        }

        fn holds(&self, pos: IVec3) -> bool {
            pos.y <= HIGHEST_LEVEL
        }

        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.0.remove(&pos).is_some()
        }

        fn put_block(&mut self, _pos: IVec3, _id: &str) -> bool {
            false
        }

        fn drop_item(&mut self, _pos: IVec3, _stack: ItemStack) {}
    }

    impl BlockEditor for Patch {}

    /// The sounds the feet make walking `ticks` ticks on the ground,
    /// `per_tick` blocks each tick.
    fn walk(footing: &mut Footing, ticks: u32, per_tick: f32) -> Vec<BlockEvent> {
        let start = footing.last.unwrap_or(Vec3::ZERO);
        (1..=ticks)
            .filter_map(|tick| {
                let feet = start + Vec3::new(per_tick * tick as f32, 0.0, 0.0);
                footing.tick(feet, true, false)
            })
            .collect()
    }

    #[test]
    fn a_step_plays_once_per_one_point_six_blocks_walked() {
        // game-mechanics/SOUND.md, Reach and timing: 16.5 blocks walked are
        // 10 steps of 1.6 blocks, and the walk to the next one has begun.
        let mut footing = Footing::default();
        footing.tick(Vec3::ZERO, true, false);
        let steps = walk(&mut footing, 165, 0.1);
        assert_eq!(steps.len(), 10, "{steps:?}");
        assert!(steps.iter().all(|event| *event == BlockEvent::Step));
    }

    #[test]
    fn being_put_far_away_is_no_walk() {
        // game-mechanics/SOUND.md, Reach and timing: a step for the distance walked.
        let mut footing = Footing::default();
        footing.tick(Vec3::ZERO, true, false);
        let there = Vec3::new(50.0, 0.0, 0.0);
        let sounds: Vec<_> = (0..20)
            .filter_map(|_| footing.tick(there, true, false))
            .collect();
        assert_eq!(sounds, vec![]);
    }

    #[test]
    fn standing_still_makes_no_step() {
        let mut footing = Footing::default();
        assert_eq!(walk(&mut footing, 100, 0.0), vec![]);
    }

    #[test]
    fn moving_off_the_ground_makes_no_step() {
        // game-mechanics/SOUND.md, Reach and timing: walked on the ground.
        let mut footing = Footing::default();
        let sounds: Vec<_> = (0..100)
            .filter_map(|tick| footing.tick(Vec3::new(tick as f32 * 0.2, 5.0, 0.0), false, false))
            .collect();
        assert_eq!(sounds, vec![]);
    }

    #[test]
    fn returning_from_the_site_of_death_makes_no_footsteps() {
        // game-mechanics/SOUND.md, Reach and timing: a step sounds for the
        // distance walked; returning to the spawn point is no walk.
        use crate::combat::damage::Health;
        use crate::player::{GroundPlugin, PlayerPlugin};
        use bevy::input::mouse::AccumulatedMouseMotion;
        use bevy::window::PrimaryWindow;
        // Enough ground for a player to return on (specification/PLAYER.md,
        // Spawn point).
        let ground = (-2..=2)
            .flat_map(|x| (-2..=2).map(move |z| IVec3::new(x, 0, z)))
            .fold(Patch::default(), |ground, pos| {
                ground.with(pos, "wanderlands:block:dirt")
            });
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(ground)
            .add_plugins((
                PlayerPlugin,
                crate::player::local::OwnInputPlugin,
                GroundPlugin::<Patch>::default(),
                BlockSoundsPlugin::<Patch>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.insert_resource(NextState::Pending(AppState::InGame));
        app.update();
        app.update();
        // Dies far away, higher up than the spawn point.
        let mut players = app.world_mut().query::<(&mut Body, &mut Health)>();
        for (mut body, mut health) in players.iter_mut(app.world_mut()) {
            body.feet = Vec3::new(60.5, 30.0, 0.5);
            health.points = 0.0;
        }
        app.update();
        app.update();
        app.world_mut()
            .resource_mut::<Messages<BlockSound>>()
            .clear();
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        let mut heard = Vec::new();
        for _ in 0..5 {
            app.update();
            let mut sounds = app.world_mut().resource_mut::<Messages<BlockSound>>();
            heard.extend(sounds.drain());
        }
        let mut bodies = app.world_mut().query::<&Body>();
        let feet: Vec<Vec3> = bodies.iter(app.world()).map(|body| body.feet).collect();
        assert_eq!(feet, [Vec3::new(0.5, 1.0, 0.5)], "back on the ground");
        assert_eq!(heard, []);
    }

    /// What is heard of a player who gets 3 blocks farther along the ground,
    /// with `on_the_way` as what else the player has.
    fn heard_along_the_ground(on_the_way: impl Bundle) -> Vec<BlockEvent> {
        heard_along_the_ground_at(0, on_the_way)
    }

    /// [`heard_along_the_ground`] whose blocks are at `level`.
    fn heard_along_the_ground_at(level: i32, on_the_way: impl Bundle) -> Vec<BlockEvent> {
        let ground = (0..4).fold(Patch::default(), |ground, x| {
            ground.with(IVec3::new(x, level, 0), "wanderlands:block:dirt")
        });
        let mut world = World::new();
        world.insert_resource(ground);
        world.init_resource::<Messages<BlockSound>>();
        let body = Body::at(Vec3::new(0.5, level as f32 + 1.0, 0.5), 0.0);
        let player = world.spawn((body, Footing::default(), on_the_way)).id();
        for _ in 0..4 {
            let _ = world.run_system_once(steps_and_landings::<Patch>);
            if let Some(mut body) = world.get_mut::<Body>(player) {
                body.feet.x += 1.0;
            }
        }
        let sounds = world.resource::<Messages<BlockSound>>();
        let sounds = sounds.iter_current_update_messages();
        sounds.map(|sound| sound.event).collect()
    }

    #[test]
    fn the_places_on_the_way_back_make_no_footsteps() {
        // The same rule: on the way to the spawn point the player is put from
        // one place to the next, which is no walk.
        assert_eq!(heard_along_the_ground(()), [BlockEvent::Step]);
        assert_eq!(heard_along_the_ground(Returning::ToBed(IVec3::ZERO)), []);
    }

    #[test]
    fn steps_on_the_highest_blocks_of_the_world_are_heard() {
        // specification/SOUND.md, Steps: on every block the player walks on.
        let steps = heard_along_the_ground_at(HIGHEST_LEVEL, ());
        assert_eq!(steps, [BlockEvent::Step]);
    }

    /// The sound of a fall from `height` blocks onto the ground at 0.
    fn fall(height: f32, flying: bool) -> Option<BlockEvent> {
        let mut footing = Footing::default();
        footing.tick(Vec3::new(0.0, 0.0, 0.0), true, false);
        // A jump up to `height`, then down again.
        let mut sounds = Vec::new();
        for tenth in (1..=10).chain((0..10).rev()) {
            let feet = Vec3::new(0.0, height * tenth as f32 / 10.0, 0.0);
            sounds.extend(footing.tick(feet, tenth == 0, flying && tenth > 0));
        }
        assert!(sounds.len() <= 1, "{sounds:?}");
        sounds.pop()
    }

    #[test]
    fn landing_after_a_fall_of_one_block_makes_a_sound() {
        // game-mechanics/SOUND.md, Reach and timing: at least 1 block.
        assert_eq!(fall(1.0, false), Some(BlockEvent::Land));
        assert_eq!(fall(5.0, false), Some(BlockEvent::Land));
    }

    #[test]
    fn landing_after_a_fall_of_less_than_one_block_makes_no_sound() {
        assert_eq!(fall(0.9, false), None);
    }

    #[test]
    fn coming_down_while_flying_is_no_fall() {
        assert_eq!(fall(5.0, true), None);
    }

    #[test]
    fn steps_sound_like_the_block_stood_on() {
        // game-mechanics/SOUND.md, Block materials.
        let world = Patch::default().with(IVec3::ZERO, "wanderlands:block:gravel");
        assert_eq!(
            ground_material(&world, Vec3::new(0.5, 1.0, 0.5)),
            Some(Material::Gravel)
        );
    }

    #[test]
    fn a_plant_at_the_feet_does_not_take_the_place_of_the_ground() {
        let world = Patch::default()
            .with(IVec3::ZERO, "wanderlands:block:grass_block")
            .with(IVec3::Y, "wanderlands:block:grass");
        assert_eq!(
            ground_material(&world, Vec3::new(0.5, 1.0, 0.5)),
            Some(Material::Grass)
        );
    }

    #[test]
    fn standing_on_the_edge_of_a_block_sounds_like_that_block() {
        // The middle of the feet is over air, one corner over stone.
        let world = Patch::default().with(IVec3::ZERO, "wanderlands:block:stone");
        assert_eq!(
            ground_material(&world, Vec3::new(1.2, 1.0, 0.5)),
            Some(Material::Stone)
        );
    }

    #[test]
    fn standing_on_a_fence_sounds_like_planks() {
        // A fence reaches 1.5 blocks high (game-mechanics/BLOCKS.md).
        let world = Patch::default().with(IVec3::ZERO, "wanderlands:block:fence");
        assert_eq!(
            ground_material(&world, Vec3::new(0.5, 1.5, 0.5)),
            Some(Material::Planks)
        );
    }

    /// The dig taps of `ticks` ticks of breaking a block that takes long to
    /// break.
    fn dig(ticks: u32) -> Vec<BlockSound> {
        let pos = IVec3::new(2, 0, 0);
        let mut world = World::new();
        world.insert_resource(Patch::default().with(pos, "wanderlands:block:planks"));
        world.init_resource::<Messages<BlockSound>>();
        let player = (world.spawn((BreakProgress::default(), OpenScreen::default()))).id();
        for _ in 0..ticks {
            if let Some(mut progress) = world.get_mut::<BreakProgress>(player) {
                progress.tick(true, Some(pos), |_| Some(Duration::from_secs(10)));
            }
            let _ = world.run_system_once(dig_taps::<Patch>);
        }
        let messages = world.resource::<Messages<BlockSound>>();
        messages.iter_current_update_messages().copied().collect()
    }

    #[test]
    fn a_dig_tap_plays_every_four_ticks_from_the_first() {
        // game-mechanics/SOUND.md, Reach and timing: ticks 0, 4 and 8 of 12.
        let taps = dig(12);
        assert_eq!(taps.len(), 3, "{taps:?}");
        assert!(taps.iter().all(|tap| tap.event == BlockEvent::Dig
            && tap.material == Material::Planks
            && tap.at == Vec3::new(2.5, 0.5, 0.5)));
    }

    fn sounds_of(broken: Option<BlockBroken>, placed: Option<BlockPlaced>) -> Vec<BlockSound> {
        let mut world = World::new();
        world.init_resource::<Messages<BlockSound>>();
        world.init_resource::<Messages<BlockBroken>>();
        world.init_resource::<Messages<BlockPlaced>>();
        if let Some(broken) = broken {
            world.write_message(broken);
        }
        if let Some(placed) = placed {
            world.write_message(placed);
        }
        let _ = world.run_system_once(breaks);
        let _ = world.run_system_once(placings);
        let messages = world.resource::<Messages<BlockSound>>();
        messages.iter_current_update_messages().copied().collect()
    }

    #[test]
    fn a_broken_block_sounds_like_its_material_where_it_was() {
        let sounds = sounds_of(
            Some(BlockBroken {
                pos: IVec3::new(0, 3, 0),
                id: "wanderlands:block:glass".into(),
                drops: vec![],
            }),
            None,
        );
        assert_eq!(
            sounds,
            vec![BlockSound {
                material: Material::Glass,
                event: BlockEvent::Break,
                by: None,
                at: Vec3::new(0.5, 3.5, 0.5),
            }]
        );
    }

    #[test]
    fn a_placed_block_sounds_like_its_material_where_it_is() {
        let sounds = sounds_of(
            None,
            Some(BlockPlaced {
                pos: IVec3::new(-1, 0, 4),
                id: "wanderlands:block:sand".into(),
            }),
        );
        assert_eq!(
            sounds,
            vec![BlockSound {
                material: Material::Sand,
                event: BlockEvent::Place,
                by: None,
                at: Vec3::new(-0.5, 0.5, 4.5),
            }]
        );
    }

    #[test]
    fn a_block_of_the_material_none_makes_no_sound() {
        // game-mechanics/SOUND.md, Block materials.
        let sounds = sounds_of(
            Some(BlockBroken {
                pos: IVec3::ZERO,
                id: "wanderlands:block:fire".into(),
                drops: vec![],
            }),
            Some(BlockPlaced {
                pos: IVec3::ZERO,
                id: "wanderlands:block:cloud".into(),
            }),
        );
        assert_eq!(sounds, vec![]);
    }

    #[test]
    fn a_door_sounds_when_it_opens_and_when_it_closes() {
        // game-mechanics/SOUND.md, Loudness and length: a wooden door opens
        // or closes, each with its own sound, where the door is.
        let mut world = World::new();
        world.init_resource::<Messages<DoorUsed>>();
        world.init_resource::<Messages<UseSoundAt>>();
        for opened in [true, false] {
            world.write_message(DoorUsed {
                pos: IVec3::new(2, 5, -1),
                opened,
            });
        }
        let _ = world.run_system_once(door_uses);
        let messages = world.resource::<Messages<UseSoundAt>>();
        let sounds: Vec<UseSoundAt> = messages.iter_current_update_messages().copied().collect();
        let at = Vec3::new(2.5, 5.5, -0.5);
        assert_eq!(
            sounds,
            vec![
                UseSoundAt {
                    sound: UseSound::DoorOpens,
                    by: None,
                    at,
                },
                UseSoundAt {
                    sound: UseSound::DoorCloses,
                    by: None,
                    at,
                },
            ]
        );
    }

    /// The sounds made when the player opens the chest at `places` and then
    /// closes it again, with Escape or without, each with the step after which
    /// it came.
    fn sounds_of_using(places: ChestPlaces, escape: bool) -> Vec<(&'static str, UseSoundAt)> {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<InGameOverlay>()
            .add_sub_state::<PauseState>()
            .add_plugins(BlockSoundsPlugin::<Patch>::default())
            // No time passes, so no game tick runs, however slow the computer
            // is: the ticks need more of the game than this app has.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .init_resource::<Patch>()
            .give((OpenScreen::default(), UsedChest(places)));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let mut heard = Vec::new();
        for (step, overlay) in [
            ("open", InGameOverlay::Chest),
            ("stays open", InGameOverlay::Chest),
            ("close", InGameOverlay::None),
        ] {
            if step != "stays open" {
                app.world_mut()
                    .resource_mut::<NextState<InGameOverlay>>()
                    .set(overlay);
            }
            if escape && step == "close" {
                app.world_mut()
                    .resource_mut::<NextState<PauseState>>()
                    .set(PauseState::Paused);
            }
            app.update();
            let mut messages = app.world_mut().resource_mut::<Messages<UseSoundAt>>();
            // Who opens it is not of interest here.
            let sounds = messages
                .drain()
                .map(|sound| UseSoundAt { by: None, ..sound });
            heard.extend(sounds.map(|sound| (step, sound)));
        }
        heard
    }

    #[test]
    fn a_chest_sounds_once_when_it_opens_and_once_when_it_closes() {
        // game-mechanics/SOUND.md, Loudness and length: a chest opens or
        // closes, each with its own sound; specification/SOUND.md, Blocks:
        // heard from the chest.
        let at = Vec3::new(2.5, 5.5, -0.5);
        assert_eq!(
            sounds_of_using(ChestPlaces::single(IVec3::new(2, 5, -1)), false),
            vec![
                ("open", use_sound(UseSound::ChestOpens, at)),
                ("close", use_sound(UseSound::ChestCloses, at)),
            ]
        );
    }

    #[test]
    fn a_large_chest_makes_one_sound_between_its_halves() {
        // specification/SOUND.md, Blocks: a large chest makes one sound, not
        // two.
        let places = ChestPlaces {
            upper: IVec3::new(2, 5, -1),
            lower: Some(IVec3::new(3, 5, -1)),
        };
        let at = Vec3::new(3.0, 5.5, -0.5);
        assert_eq!(
            sounds_of_using(places, false),
            vec![
                ("open", use_sound(UseSound::ChestOpens, at)),
                ("close", use_sound(UseSound::ChestCloses, at)),
            ]
        );
    }

    #[test]
    fn a_chest_closed_by_the_pause_makes_no_sound() {
        // specification/SOUND.md, Goals: while the game is paused, no new
        // sound starts in the world, so none waits for the end of the pause.
        let sounds = sounds_of_using(ChestPlaces::single(IVec3::ZERO), true);
        assert_eq!(
            sounds,
            vec![("open", use_sound(UseSound::ChestOpens, Vec3::splat(0.5)))]
        );
    }

    fn use_sound(sound: UseSound, at: Vec3) -> UseSoundAt {
        let by = None;
        UseSoundAt { sound, by, at }
    }
}

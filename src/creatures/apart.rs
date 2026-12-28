//! Creatures and the player do not walk through each other: where two bodies
//! meet, they push each other aside (`specification/MOBS.md`, How creatures
//! move). Two players do (`specification/MULTIPLAYER.md`, Playing together).
//!
//! After all of them moved in a tick, any two that reach into each other are
//! moved apart along the ground until they only touch, each by half of the
//! way. What a block stops moves less, and the other one more. Blocks stop a
//! push as they stop a walk, so nothing is pushed into a block or through a
//! fence.
//!
//! It works with the basic operations alone, in a fixed order, so the player's
//! place stays the same to the bit on every platform.

use bevy::prelude::*;

use super::birds::Bird;
use super::body::CreatureBody;
use super::ground::CreatureWorld;
use super::health::Living;
use super::{Creature, Number};
use crate::combat::damage::Health;
use crate::player::ground::Collision;
use crate::player::movement::{Body, CONTACT, RUN_PER_TICK, WIDTH, move_across};

/// The farthest one push moves a body, in blocks: as far as the player runs in
/// a tick. No rule of the game: two that run into each other are kept apart,
/// and two that are deep inside each other, as after a fall onto a creature,
/// slide apart instead of jumping.
const FARTHEST_PUSH: f32 = RUN_PER_TICK;

/// The room a body takes: its width, the same both ways across the ground,
/// and its height, from its feet up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Room {
    pub feet: Vec3,
    pub width: f32,
    pub height: f32,
}

impl Room {
    pub fn of_player(body: &Body) -> Self {
        Self {
            feet: body.feet,
            width: WIDTH,
            height: body.height(),
        }
    }

    pub fn of_creature(body: &CreatureBody) -> Self {
        Self {
            feet: body.feet,
            width: body.form.width,
            height: body.form.height,
        }
    }

    /// How far the two reach into each other along x, up and along z; not
    /// above 0 where they are apart.
    fn overlap(&self, other: &Room) -> Vec3 {
        let across = (self.width + other.width) / 2.0;
        let apart = (other.feet - self.feet).abs();
        let top = (self.feet.y + self.height).min(other.feet.y + other.height);
        Vec3::new(
            across - apart.x,
            top - self.feet.y.max(other.feet.y),
            across - apart.z,
        )
    }

    /// Whether the two touch or reach into each other.
    pub fn touches(&self, other: &Room) -> bool {
        self.overlap(other).min_element() > -0.01
    }

    /// The way across the ground that `other` has to go so that the two only
    /// touch, straight away from here; `None` where they do not reach into
    /// each other.
    fn way_out(&self, other: &Room) -> Option<Vec2> {
        let overlap = self.overlap(other);
        if overlap.min_element() <= CONTACT {
            return None;
        }
        // Two in the very same place part along x.
        let away = (other.feet - self.feet).xz().try_normalize();
        let away = away.unwrap_or(Vec2::X);
        let along = |overlap: f32, away: f32| {
            if away == 0.0 {
                f32::INFINITY
            } else {
                overlap / away.abs()
            }
        };
        Some(away * along(overlap.x, away.x).min(along(overlap.z, away.y)))
    }

    /// Moves it by `by`, no farther than [`FARTHEST_PUSH`] and only as far as
    /// `collision` lets it.
    fn push(&mut self, by: Vec2, collision: impl Fn(IVec3) -> Collision) {
        let by = by.clamp_length_max(FARTHEST_PUSH);
        self.feet = move_across(self.feet, self.width, self.height, by, collision);
    }
}

/// Moves `a` and `b` apart if they reach into each other.
fn part(a: &mut Room, b: &mut Room, collision: impl Fn(IVec3) -> Collision) {
    let Some(way) = a.way_out(b) else { return };
    a.push(-way / 2.0, &collision);
    if let Some(way) = a.way_out(b) {
        b.push(way, &collision);
    }
    // What a block kept `b` from, `a` makes up for.
    if let Some(way) = a.way_out(b) {
        a.push(-way, &collision);
    }
}

/// The creatures that push and are pushed.
type Pushes = (Living, With<Creature>, Without<Bird>);

/// One tick of keeping the bodies of the players and of the creatures apart.
/// The dead push nobody, and nor do birds, which are small and give way.
pub(super) fn keep_apart<W: CreatureWorld>(
    world: Res<W>,
    mut players: Query<(Entity, &mut Body, Option<&Health>)>,
    mut creatures: Query<(Entity, &Number, &mut CreatureBody), Pushes>,
) {
    let mut rooms: Vec<(Entity, Room)> = players
        .iter()
        .filter(|(_, _, health)| !health.is_some_and(Health::is_gone))
        .map(|(entity, body, _)| (entity, Room::of_player(body)))
        .chain(
            creatures
                .iter()
                .sort::<&Number>()
                .map(|(entity, _, body)| (entity, Room::of_creature(body))),
        )
        .collect();
    // In the order of x, only the next few can reach each one. Those at the same
    // x stay in the order of their numbers.
    rooms.sort_by(|(_, a), (_, b)| a.feet.x.total_cmp(&b.feet.x));
    let widest = rooms.iter().map(|(_, room)| room.width).fold(0.0, f32::max);
    let before: Vec<Vec3> = rooms.iter().map(|(_, room)| room.feet).collect();
    for first in 0..rooms.len() {
        let (done, rest) = rooms.split_at_mut(first + 1);
        let Some((one, a)) = done.last_mut() else {
            continue;
        };
        let is_player = players.contains(*one);
        let far = before[first].x + widest;
        for ((other, b), before) in rest.iter_mut().zip(&before[first + 1..]) {
            if before.x > far {
                break;
            }
            if is_player && players.contains(*other) {
                continue;
            }
            part(a, b, |pos| world.collision(pos));
        }
    }
    for ((entity, room), before) in rooms.iter().zip(before) {
        if room.feet == before {
            continue;
        }
        if let Ok((_, mut body, _)) = players.get_mut(*entity) {
            body.feet = room.feet;
        } else if let Ok((_, _, mut body)) = creatures.get_mut(*entity) {
            body.feet = room.feet;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::fence::{FENCE, FENCE_GATE_ID};
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::creature;
    use crate::creatures::draws::CreatureDraws;
    use crate::creatures::kinds::{CHICKEN, COW, CreatureKind, GLOOMER, PIG};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, app_with, put};
    use crate::creatures::ways::Goal;
    use crate::difficulty::Difficulty;
    use crate::player::testing::OwnPlayer;
    use crate::player::{GroundPlugin, PlayerPlugin};
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::window::PrimaryWindow;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    fn wait(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    fn place(app: &mut App, pos: IVec3, id: &'static str) {
        app.world_mut().resource_mut::<Meadow>().put(pos, id);
    }

    fn rooms(app: &mut App) -> Vec<Room> {
        let mut creatures = app.world_mut().query::<&CreatureBody>();
        let mut rooms: Vec<Room> = creatures.iter(app.world()).map(Room::of_creature).collect();
        let mut players = app.world_mut().query::<&Body>();
        rooms.extend(players.iter(app.world()).map(Room::of_player));
        rooms
    }

    /// The most that any two bodies reach into each other.
    fn deepest(app: &mut App) -> f32 {
        let rooms = rooms(app);
        let pairs = rooms
            .iter()
            .enumerate()
            .flat_map(|(at, a)| rooms[..at].iter().map(move |b| a.overlap(b).min_element()));
        pairs.fold(0.0, f32::max)
    }

    /// Whether a body is in a block.
    fn is_in_a_block(app: &mut App) -> bool {
        let rooms = rooms(app);
        let meadow = app.world().resource::<Meadow>();
        rooms.iter().any(|room| {
            let half = Vec3::new(room.width / 2.0, 0.0, room.width / 2.0) - CONTACT;
            let area = crate::creatures::body::CreatureBox {
                min: room.feet - half.with_y(-CONTACT),
                max: room.feet + half.with_y(room.height - CONTACT),
            };
            !crate::creatures::body::has_room(area, |pos| {
                crate::player::ground::Ground::collision(meadow, pos)
            })
        })
    }

    /// A test app in the meadow with a player at [`START`] who looks along -Z
    /// and holds the key to walk that way.
    fn app_with_a_walking_player() -> App {
        let mut app = app_with(Meadow::default(), Difficulty::Easy, |app| {
            app.init_resource::<AccumulatedMouseMotion>()
                .init_resource::<ButtonInput<MouseButton>>()
                .init_resource::<ButtonInput<KeyCode>>()
                .add_plugins((
                    PlayerPlugin,
                    crate::player::local::OwnInputPlugin,
                    GroundPlugin::<Meadow>::default(),
                ));
            app.world_mut().spawn((Window::default(), PrimaryWindow));
        });
        // No creature appears by itself.
        app.world_mut().remove_resource::<CreatureDraws>();
        let mut creatures = app.world_mut().query_filtered::<Entity, With<Creature>>();
        let appeared: Vec<Entity> = creatures.iter(app.world()).collect();
        for creature in appeared {
            app.world_mut().despawn(creature);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app
    }

    fn player(app: &mut App) -> Vec3 {
        let mut players = app.world_mut().query::<&Body>();
        let feet = players.iter(app.world()).next().map(|body| body.feet);
        feet.unwrap_or(Vec3::NAN)
    }

    #[test]
    fn a_creature_decides_by_where_the_player_is_after_moving() {
        // Issue #1253. A gloomer goes for where the player is now.
        let mut app = app_with_a_walking_player();
        let hunter = put(&mut app, &GLOOMER, START + Vec3::Z * 6.0);
        let mut before = player(&mut app);
        let mut seen = 0;
        for _ in 0..40 {
            app.update();
            let now = player(&mut app);
            let goal = app.world().get::<crate::creatures::ways::Goal>(hunter);
            if let Some(goal) = goal
                && now != before
            {
                assert_eq!(goal.place, now);
                seen += 1;
            }
            before = now;
        }
        assert!(seen > 10, "it saw the player walk for {seen} ticks");
    }

    fn feet(app: &App, creature: Entity) -> Vec3 {
        let body = app.world().get::<CreatureBody>(creature);
        body.map_or(Vec3::NAN, |body| body.feet)
    }

    #[test]
    fn a_player_who_walks_into_a_creature_pushes_it_and_does_not_pass_through() {
        // Straight on, and a little to the side: then the two slide past each
        // other.
        for (aside, passes) in [(0.0, false), (0.4, true)] {
            let mut app = app_with_a_walking_player();
            let at = START + Vec3::new(aside, 0.0, -2.0);
            let cow = put(&mut app, &COW, at);
            for _ in 0..80 {
                app.update();
                let deepest = deepest(&mut app);
                assert!(deepest < 0.01, "{deepest} into each other");
            }
            let (player, cow) = (player(&mut app), feet(&app, cow));
            assert!(player.z < at.z, "the player goes on: {player}");
            assert!(cow.distance(at) > 0.1, "the cow was pushed: {cow}");
            assert_eq!(player.z < cow.z, passes, "{player} {cow}");
            if passes {
                assert!(cow.x > at.x && player.x < START.x, "both went aside");
            }
        }
    }

    #[test]
    fn players_pass_through_each_other() {
        // specification/MULTIPLAYER.md, Playing together.
        let mut app = app_with_a_walking_player();
        let in_the_way = START - Vec3::Z;
        let other = app.world_mut().spawn(Body::at(in_the_way, 0.0)).id();
        wait(&mut app, 20);
        let stands = app.world().get::<Body>(other).map(|body| body.feet);
        assert_eq!(stands, Some(in_the_way));
        assert!(app.own::<Body>().feet.z < in_the_way.z - 1.0, "walks on");
    }

    #[test]
    fn a_creature_with_a_wall_behind_it_stops_the_player() {
        let mut app = app_with_a_walking_player();
        for (x, y) in (-3..=3).flat_map(|x| (65..=67).map(move |y| (x, y))) {
            place(&mut app, IVec3::new(x, y, -4), STONE_ID);
        }
        let cow = put(&mut app, &COW, START + Vec3::NEG_Z * 2.0);
        for _ in 0..80 {
            app.update();
            assert!(!is_in_a_block(&mut app));
        }
        assert!(deepest(&mut app) < 0.01);
        assert!(player(&mut app).z > feet(&app, cow).z, "still before it");
    }

    #[test]
    fn two_creatures_that_meet_do_not_stand_inside_each_other() {
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Easy);
        // Each makes for the place of the other, at the speed of a hunt.
        let across = START + Vec3::X * 6.0;
        for (from, to) in [(START, across), (across, START)] {
            let gloomer = put(&mut app, &GLOOMER, from);
            app.world_mut().entity_mut(gloomer).insert(Goal {
                place: to,
                speed: 5.5,
                within: 0.0,
            });
        }
        for _ in 0..100 {
            app.update();
            let deepest = deepest(&mut app);
            assert!(deepest < 0.01, "{deepest} into each other");
        }
    }

    #[test]
    fn creatures_that_appear_close_together_move_apart() {
        let mut app = app_in_the_meadow();
        let kinds: [&CreatureKind; 4] = [&COW, &PIG, &CHICKEN, &COW];
        for (i, kind) in kinds.into_iter().enumerate() {
            // The first two in the very same place.
            let aside = Vec3::new(0.1, 0.0, -0.2) * i.saturating_sub(1) as f32;
            put(&mut app, kind, START + aside);
        }
        wait(&mut app, 40);
        assert!(deepest(&mut app) < 0.01, "{:?}", rooms(&mut app));
    }

    #[test]
    fn a_crowd_in_a_pen_stays_in_it_and_out_of_the_blocks() {
        // Two by two blocks, less room than the pigs need, with a closed gate.
        let mut app = app_in_the_meadow();
        for (x, z) in (-1..=2).flat_map(|x| (-1..=2).map(move |z| (x, z))) {
            if x == -1 || x == 2 || z == -1 || z == 2 {
                let id = if (x, z) == (2, 0) {
                    FENCE_GATE_ID
                } else {
                    FENCE.id
                };
                place(&mut app, IVec3::new(x, 65, z), id);
            }
        }
        for i in 0..8 {
            let at = Vec3::new(0.5 + (i % 2) as f32, 65.0, 0.5 + (i / 2 % 2) as f32);
            put(&mut app, &PIG, at);
        }
        for _ in 0..200 {
            app.update();
            assert!(!is_in_a_block(&mut app));
            for room in rooms(&mut app) {
                let (low, high) = (room.feet.min_element(), room.feet.x.max(room.feet.z));
                assert!(low > 0.0 && high < 2.0 && room.feet.y == 65.0, "{room:?}");
            }
        }
    }

    #[test]
    fn bodies_above_one_another_and_the_dead_push_nobody() {
        let mut app = app_in_the_meadow();
        for x in -1..=1 {
            place(&mut app, IVec3::new(x, 67, 0), STONE_ID);
        }
        let above = put(&mut app, &COW, START + Vec3::Y * 3.0);
        let below = put(&mut app, &COW, START);
        let dead = creature(&COW, false, START, 0.0);
        app.world_mut()
            .spawn(dead)
            .insert(crate::creatures::health::Dying::default());
        wait(&mut app, 10);
        assert_eq!(feet(&app, above), START + Vec3::Y * 3.0);
        assert_eq!(feet(&app, below), START, "the dead cow is no hindrance");
    }

    #[test]
    fn a_creature_that_has_reached_the_player_it_hunts_does_not_push_them_on() {
        // It comes from the side and across, where two square bodies touch at
        // their corners.
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Easy);
        app.world_mut().spawn(Body::at(START, 0.0));
        put(&mut app, &GLOOMER, START + Vec3::new(5.0, 0.0, 5.0));
        wait(&mut app, 150);
        let moved = player(&mut app).distance(START);
        // At most its share of the one step with which the gloomer arrived, at
        // 5.5 blocks per second.
        assert!(
            moved <= 5.5 / 20.0 / 2.0,
            "the player was pushed {moved} blocks"
        );
    }

    #[test]
    fn a_creature_stops_pressing_when_another_is_in_its_way_for_good() {
        // A corridor one block wide with a cow at its end.
        let mut app = app_in_the_meadow();
        for x in -1..=6 {
            for z in [-1, 1] {
                place(&mut app, IVec3::new(x, 65, z), FENCE.id);
            }
        }
        for x in [-2, 6] {
            place(&mut app, IVec3::new(x, 65, 0), FENCE.id);
        }
        put(&mut app, &COW, START + Vec3::X * 5.0);
        let pig = put(&mut app, &PIG, START);
        app.world_mut().entity_mut(pig).insert(Goal {
            place: START + Vec3::X * 5.0,
            speed: 2.0,
            within: 0.0,
        });
        wait(&mut app, 120);
        let mut pressing = 0;
        for _ in 0..200 {
            app.update();
            let steering = app.world().get::<crate::creatures::body::Steering>(pig);
            pressing += u32::from(steering.is_some_and(|to| to.speed > 0.0));
        }
        assert!(pressing < 60, "it walked against it for {pressing} ticks");
    }
}

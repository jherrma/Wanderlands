//! Arrows (`specification/MOBS.md`, Arrows): an arrow flies from where it was
//! shot, hurts the player it hits, sticks in the block it hits when it
//! misses, and stays in the world for the player to pick up until its time is
//! over.
//!
//! Whatever shoots spawns an [`arrow`] and says how it flies ([`Flight`]), as
//! the archer does ([`super::shooting`]).
//!
//! An arrow is an entity of its own and no lying item of the world, so it is
//! never saved, and it is gone at once when its chunk is unloaded. One that
//! hit the player, or whose block is taken away, falls to the ground and lies
//! there as a dropped item does ([`crate::inventory::drops`]).
//!
//! One shot at a creature hurts that creature by the same rules as the player. An
//! arrow flies past every other creature.
//!
//! Not here yet: the sound of an arrow that hits.

use bevy::math::ops;
use bevy::prelude::*;

use super::Creature;
use super::appearing::difficulty_of;
use super::body::{CreatureBody, CreatureBox, yaw_along};
use super::fleeing::HurtBy;
use super::ground::CreatureWorld;
use super::health::Living;
use super::kinds::Damages;
use crate::app_state::AppState;
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::push_back::pushed_back;
use crate::difficulty::Difficulty;
use crate::inventory::Inventory;
use crate::inventory::drops::{LyingItem, distance_to_body, push_out};
use crate::inventory::floating::fall_or_float;
use crate::items::materials::ARROW_ID;
use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::player::events::{PlayerDid, PlayerEvent};
use crate::player::ground::Collision;
use crate::player::movement::{Body, WIDTH};
use crate::player::pointing::entry_distance;
use crate::scripting::content::active;
use crate::world::block_world::BlockWorld;

/// How far in front of the block it sticks in the place of an arrow is, in
/// blocks, so that rounding never puts it into the block.
const CLEAR: f32 = 1.0 / 32.0;

/// How an arrow flies, which its shooter decides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    /// The speed it is shot with, in blocks per tick.
    pub speed: f32,
    /// How much faster it moves down with each tick, in blocks per tick; 0
    /// lets it fly straight on.
    pub drop: f32,
}

/// An arrow in the world.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Arrow {
    /// Where its tip is; of one that sticks in a block, just outside it.
    pub place: Vec3,
    /// Where that was one tick ago, to draw it between ticks.
    pub before: Vec3,
    /// The unit vector it points along.
    pub direction: Vec3,
    state: State,
    /// The health points it takes from the player or the creature it hits; none
    /// unless its shooter says so ([`Arrow::dealing`]).
    damages: Damages,
    /// The creature it was shot at, if not at the player, and the one that shot.
    aimed_at: Option<(Entity, Entity)>,
    /// The ticks since it came to rest, once it has.
    rested: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    Flying {
        /// In blocks per tick.
        velocity: Vec3,
        drop: f32,
    },
    /// In a block; `out` points out of the face it went in through.
    Stuck { out: Vec3 },
    /// Falling to the ground or lying there, as an item does.
    Lying(LyingItem),
}

/// An arrow shot from `from` along `direction`. It ends with the player's
/// stay in the world. `None` where these give it no way to fly.
pub fn arrow(
    from: Vec3,
    direction: Vec3,
    flight: Flight,
) -> Option<(Arrow, DespawnOnExit<AppState>)> {
    let direction = direction.try_normalize()?;
    let velocity = direction * flight.speed;
    if !(from.is_finite() && velocity.is_finite() && flight.drop.is_finite()) {
        return None;
    }
    let arrow = Arrow {
        place: from,
        before: from,
        direction,
        state: State::Flying {
            velocity,
            drop: flight.drop,
        },
        damages: Damages([0.0; 4]),
        aimed_at: None,
        rested: None,
    };
    Some((arrow, DespawnOnExit(AppState::InGame)))
}

/// An arrow with its tip at `place` that points where somebody turned by `yaw` and
/// `pitch` looks, as a game shows it whose rules do not move it.
pub fn told(place: Vec3, (yaw, pitch): (f32, f32)) -> Option<(Arrow, DespawnOnExit<AppState>)> {
    let still = Flight {
        speed: 0.0,
        drop: 0.0,
    };
    arrow(place, ahead(yaw, pitch), still)
}

/// Where somebody turned by `yaw` and `pitch` looks.
fn ahead(yaw: f32, pitch: f32) -> Vec3 {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z
}

impl Arrow {
    /// Moves it from `before` to `place`, and turns it as [`told`] does.
    pub fn go_to(&mut self, before: Vec3, place: Vec3, (yaw, pitch): (f32, f32)) {
        (self.before, self.place) = (before, place);
        self.direction = ahead(yaw, pitch);
    }

    /// How somebody is turned who looks where it points.
    pub fn turn(&self) -> (f32, f32) {
        let ahead = self.direction;
        let yaw = ahead.xz().try_normalize().map_or(0.0, yaw_along);
        (yaw, ops::asin(ahead.y.clamp(-1.0, 1.0)))
    }

    /// The same arrow, which takes the health points `damages`
    /// (`game-mechanics/CREATURES.md`, Hostile creatures: damage).
    pub(super) fn dealing(self, damages: Damages) -> Self {
        Self { damages, ..self }
    }

    /// The same arrow, shot by the creature `by` at the creature `creature`.
    pub(super) fn aimed_at(self, creature: Entity, by: Entity) -> Self {
        Self {
            aimed_at: Some((creature, by)),
            ..self
        }
    }

    /// Whether it no longer flies: it sticks in a block or lies as an item
    /// does.
    pub(super) fn has_landed(&self) -> bool {
        !matches!(self.state, State::Flying { .. })
    }

    /// Lets it fall to the ground from where it is.
    fn let_fall(&mut self) {
        self.direction = self
            .direction
            .with_y(0.0)
            .try_normalize()
            .unwrap_or(Vec3::X);
        self.state = State::Lying(LyingItem {
            key: 0,
            chunk: BlockWorld::chunk_of(self.place.floor().as_ivec3()),
            stack: ItemStack::new(ARROW_ID, 1),
            position: self.place,
            velocity: Vec3::ZERO,
            ticks_lying: 0,
            can_pick_up: true,
        });
    }

    /// One tick of an arrow that no longer flies: it stays in its block while
    /// that holds it, and otherwise falls and lies as an item does.
    fn stay<W: CreatureWorld>(&mut self, world: &W) {
        let collision = |pos: IVec3| world.collision(pos);
        if let State::Stuck { out } = self.state {
            let held = is_filled(self.place - out * (2.0 * CLEAR), collision);
            if held && !is_filled(self.place, collision) {
                self.rested = self.rested.map(|ticks| ticks + 1);
                return;
            }
            self.let_fall();
        }
        if let State::Lying(item) = &mut self.state {
            let holds = |pos: IVec3| world.is_loaded(pos);
            push_out(item, collision, holds);
            fall_or_float(item, collision, holds, |pos| world.water_level(pos));
            self.place = item.position;
            self.rested = match self.rested {
                Some(ticks) => Some(ticks + 1),
                None => (item.velocity == Vec3::ZERO).then_some(0),
            };
        }
    }
}

/// The boxes that the blocks whose places the box from `low` to `high`
/// touches fill. A block may reach up into the place above its own, as a
/// fence does, so those below count too.
fn boxes_near(
    low: Vec3,
    high: Vec3,
    collision: impl Fn(IVec3) -> Collision,
) -> impl Iterator<Item = CreatureBox> {
    let (low, high) = (low.floor().as_ivec3() - IVec3::Y, high.floor().as_ivec3());
    (low.x..=high.x)
        .flat_map(move |x| (low.y..=high.y).map(move |y| (x, y)))
        .flat_map(move |(x, y)| (low.z..=high.z).map(move |z| IVec3::new(x, y, z)))
        .flat_map(move |pos| {
            let corner = pos.as_vec3();
            collision(pos).boxes().map(move |(low, high)| CreatureBox {
                min: corner + low,
                max: corner + high,
            })
        })
}

/// Whether a block fills the place `point`.
fn is_filled(point: Vec3, collision: impl Fn(IVec3) -> Collision) -> bool {
    boxes_near(point, point, collision)
        .any(|area| area.min.cmplt(point).all() && area.max.cmpgt(point).all())
}

/// Where the way from `from` by `way` first meets a block, as the share of
/// the way before it, and the direction out of the face it meets.
pub(super) fn first_block(
    from: Vec3,
    way: Vec3,
    collision: impl Fn(IVec3) -> Collision,
) -> Option<(f32, Vec3)> {
    // Piece by piece, none longer than a block, so that only blocks near the
    // way are looked at.
    let pieces = way.length().ceil().max(1.0);
    let piece = way / pieces;
    (0..pieces as u32).find_map(|n| {
        let start = from + piece * n as f32;
        let end = start + piece;
        let (share, area) = boxes_near(start.min(end), start.max(end), &collision)
            .filter_map(|area| Some((entry_distance(start, piece, area)?, area)))
            .filter(|(share, _)| *share <= 1.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let met = start + piece * share;
        // The face it comes in through is the nearest of those it flies
        // towards.
        let out = [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .filter(|axis| axis.dot(piece) != 0.0)
            .map(|axis| {
                let towards = axis.dot(piece).signum();
                let face = if towards > 0.0 { area.min } else { area.max };
                ((met - face).dot(axis).abs(), axis * -towards)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(Vec3::Y, |(_, out)| out);
        Some(((n as f32 + share) / pieces, out))
    })
}

/// The player's body as a box.
pub(super) fn body_box(body: &Body) -> CreatureBox {
    let half = Vec3::new(WIDTH / 2.0, 0.0, WIDTH / 2.0);
    CreatureBox {
        min: body.feet - half,
        max: body.feet + half + Vec3::Y * body.height(),
    }
}

/// Where the way from `from` by `way` enters the hit box of the creature of
/// `body`, as the share of the way before it.
pub(super) fn creature_met(body: &CreatureBody, from: Vec3, way: Vec3) -> Option<f32> {
    let (from, way, area) = body.hit_box().from_inside(from, way);
    entry_distance(from, way, area)
}

/// The creatures an arrow may hit: those alive.
type Shot = (With<Creature>, Without<Body>, Living);

/// One tick of every arrow: it flies on, into the player, the creature it was shot
/// at or a block if one is in its way, whichever comes first, or stays where it came to rest. It is
/// gone where the world is not loaded, and lava and fire destroy one that lies
/// in them as they do any item on the ground.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(crate) fn move_arrows<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    difficulty: Option<Res<Difficulty>>,
    mut arrows: Query<(Entity, &mut Arrow)>,
    mut players: Query<(&GameMode, &mut Body, &mut Health), Without<Creature>>,
    mut creatures: Query<(&mut CreatureBody, &mut Health), Shot>,
    mut hurts: MessageWriter<HurtBy>,
) {
    let difficulty = difficulty_of(difficulty);
    let collision = |pos: IVec3| world.collision(pos);
    for (entity, mut arrow) in &mut arrows {
        arrow.before = arrow.place;
        if let State::Flying { velocity, drop } = arrow.state {
            let block = first_block(arrow.place, velocity, collision);
            let free = block.map_or(1.0, |(share, _)| share);
            // The dead are not hit until they return to the world.
            let hit = players
                .iter_mut()
                .filter(|(.., health)| !health.is_gone())
                .filter_map(|(mode, body, health)| {
                    let share = entry_distance(arrow.place, velocity, body_box(&body))?;
                    (share <= free).then_some((share, *mode, body, health))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let free = hit.as_ref().map_or(free, |(share, ..)| *share);
            let foe = arrow.aimed_at.and_then(|(creature, by)| {
                let (body, health) = creatures.get_mut(creature).ok()?;
                let share = creature_met(&body, arrow.place, velocity)?;
                (share <= free && !health.is_gone()).then_some((share, creature, by, body, health))
            });
            let damage = Damage {
                source: Source::Hit,
                amount: arrow.damages.on(difficulty),
            };
            if let Some((share, creature, by, mut body, mut health)) = foe {
                let does = health.hit(Target::Creature, damage);
                // Away from where the arrow came from.
                let from = body.feet - velocity;
                if does.hurts {
                    hurts.write(HurtBy {
                        creature,
                        by: Some(by),
                        from,
                    });
                }
                if does.pushes {
                    let size = (body.form.width, body.form.height);
                    body.feet = pushed_back(body.feet, size, from, body.yaw, collision);
                }
                arrow.place += velocity * share;
                arrow.let_fall();
            } else if let Some((share, mode, mut body, mut health)) = hit {
                if health.hit(Target::Player(mode), damage).pushes {
                    let size = (WIDTH, body.height());
                    // Away from where the arrow came from.
                    let from = body.feet - velocity;
                    body.feet = pushed_back(body.feet, size, from, body.yaw, collision);
                }
                arrow.place += velocity * share;
                arrow.let_fall();
            } else if let Some((share, out)) = block {
                arrow.place += velocity * share + out * CLEAR;
                arrow.state = State::Stuck { out };
                arrow.rested = Some(0);
            } else {
                arrow.place += velocity;
                let velocity = velocity - Vec3::Y * drop;
                arrow.direction = velocity.try_normalize().unwrap_or(arrow.direction);
                arrow.state = State::Flying { velocity, drop };
            }
        } else {
            arrow.stay(&*world);
        }
        let place = arrow.place.floor().as_ivec3();
        let flies = matches!(arrow.state, State::Flying { .. });
        if !world.is_loaded(place) || (!flies && world.burns(place)) {
            commands.entity(entity).despawn();
        }
    }
}

/// The player picks up every resting arrow within the pickup distance that
/// fits into the inventory, as any item on the ground
/// (`game-mechanics/MISC.md`, Picking up). After that, one that has rested its
/// time disappears. How near and how long is in the script
/// `data/scripts/core/carrying.lua`.
pub(crate) fn pick_up_arrows(
    mut commands: Commands,
    arrows: Query<(Entity, &Arrow)>,
    mut players: Query<(Entity, &Body, &Health, &mut Inventory)>,
    mut events: MessageWriter<PlayerDid>,
) {
    let rules = active().carrying();
    for (entity, arrow) in &arrows {
        let Some(rested) = arrow.rested else {
            continue;
        };
        let one = ItemStack::new(ARROW_ID, 1);
        let picked = players
            .iter_mut()
            .find_map(|(player, body, health, mut inventory)| {
                let picks = !health.is_gone()
                    && distance_to_body(arrow.place, body) <= rules.picks_up_within
                    && inventory.room_for(&one) > 0
                    && inventory.add(&one) > 0;
                picks.then_some(player)
            });
        if let Some(player) = picked {
            events.write(PlayerDid {
                player,
                event: PlayerEvent::Pickup,
            });
        }
        if picked.is_some() || rested >= rules.arrow_lies {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::def::GRASS_BLOCK_ID;
    use crate::creatures::kinds::ARCHER;
    use crate::creatures::tests::{Meadow, app_in_the_meadow};
    use crate::inventory::STACK_LIMIT;
    use crate::player::health::{MAX_HEALTH, full_health};
    use crate::player::testing::OwnPlayer;

    /// No spec gives how an arrow flies; the rules tested here hold for any
    /// flight.
    const FLIGHTS: [Flight; 3] = [
        Flight {
            speed: 0.3,
            drop: 0.0,
        },
        Flight {
            speed: 1.7,
            drop: 0.01,
        },
        Flight {
            speed: 9.0,
            drop: 0.05,
        },
    ];
    const FLIGHT: Flight = FLIGHTS[1];
    /// Where the arrows of the tests start: they fly along +X, at the height
    /// of the chest of a player on the ground.
    const START: Vec3 = Vec3::new(0.5, 66.3, 0.5);
    const PLAYER: Vec3 = Vec3::new(8.5, 65.0, 0.5);

    /// The meadow on `difficulty` in `mode`, with a player at [`PLAYER`] and
    /// a wall across the way of the arrows from x = `wall` on.
    fn app_with(difficulty: Difficulty, mode: GameMode, wall: i32) -> App {
        let mut app = app_in_the_meadow();
        app.play_in(mode);
        app.insert_resource(difficulty);
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for y in 65..70 {
            meadow.put(IVec3::new(wall, y, 0), GRASS_BLOCK_ID);
        }
        app.give((Body::at(PLAYER, 0.0), full_health()));
        app
    }

    fn shoot(app: &mut App, flight: Flight) {
        let damages = ARCHER.shoots.map(|shooter| shooter.damages);
        let shot = arrow(START, Vec3::X, flight)
            .zip(damages)
            .map(|((arrow, end), damages)| (arrow.dealing(damages), end));
        assert!(shot.is_some(), "it can fly");
        app.world_mut().spawn_batch(shot);
    }

    fn run(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    /// Runs until the arrow has come to rest.
    fn run_to_rest(app: &mut App) {
        for _ in 0..200 {
            app.update();
            if arrow_of(app).is_none_or(|arrow| arrow.rested.is_some()) {
                return;
            }
        }
    }

    fn arrow_of(app: &mut App) -> Option<Arrow> {
        let mut arrows = app.world_mut().query::<&Arrow>();
        arrows.iter(app.world()).next().cloned()
    }

    fn player_of(app: &mut App) -> (Vec3, f32) {
        let mut players = app.world_mut().query::<(&Body, &Health)>();
        players
            .iter(app.world())
            .next()
            .map_or((Vec3::ZERO, 0.0), |(body, health)| {
                (body.feet, health.points)
            })
    }

    /// An inventory with no room, so that a player leaves an arrow beside them
    /// where it lies.
    fn full() -> Inventory {
        let mut inventory = Inventory::default();
        while inventory.add(&ItemStack::new(GRASS_BLOCK_ID, STACK_LIMIT)) > 0 {}
        inventory
    }

    /// The arrows the player carries.
    fn carried(app: &App) -> u32 {
        app.own_if_any::<Inventory>().map_or(0, |inventory| {
            let stacks = inventory.hotbar().iter().chain(inventory.grid()).flatten();
            stacks
                .filter(|stack| stack.id == ARROW_ID)
                .map(|stack| stack.count)
                .sum()
        })
    }

    #[test]
    fn an_arrow_sticks_in_the_block_before_the_player_and_stays_there() {
        // specification/MOBS.md, Archer: an arrow does not pass through solid
        // blocks; Arrows: it sticks in the block it hit and stays there.
        for flight in FLIGHTS {
            let mut app = app_with(Difficulty::Hard, GameMode::Survival, 5);
            shoot(&mut app, flight);
            run_to_rest(&mut app);
            let stuck = arrow_of(&mut app).map(|arrow| arrow.place);
            assert!(
                stuck.is_some_and(|at| at.x < 5.0 && at.x > 4.9 && at.y > 65.5),
                "{flight:?}: in the side of the wall, at {stuck:?}"
            );
            run(&mut app, 50);
            assert_eq!(arrow_of(&mut app).map(|arrow| arrow.place), stuck);
            assert_eq!(player_of(&mut app), (PLAYER, MAX_HEALTH), "behind it");
        }
    }

    #[test]
    fn an_arrow_does_not_push_a_player_who_just_returned() {
        // specification/PLAYER.md, Death and return.
        for flight in FLIGHTS {
            let mut app = app_with(Difficulty::Hard, GameMode::Survival, 12);
            let mut players = app
                .world_mut()
                .query_filtered::<&mut Health, Without<Creature>>();
            for mut health in players.iter_mut(app.world_mut()) {
                *health = health.safe_for(100);
            }
            shoot(&mut app, flight);
            run(&mut app, 60);
            assert_eq!(player_of(&mut app), (PLAYER, MAX_HEALTH), "{flight:?}");
        }
    }

    #[test]
    fn an_arrow_hurts_the_player_by_the_difficulty_and_not_in_creative() {
        // game-mechanics/CREATURES.md, Hostile creatures: damage: 2, 3 and 4.
        for (difficulty, mode, amount) in [
            (Difficulty::Easy, GameMode::Survival, 2.0),
            (Difficulty::Medium, GameMode::Survival, 3.0),
            (Difficulty::Hard, GameMode::Survival, 4.0),
            (Difficulty::Hard, GameMode::Creative, 0.0),
        ] {
            for flight in FLIGHTS {
                let mut app = app_with(difficulty, mode, 12);
                shoot(&mut app, flight);
                run(&mut app, 60);
                let (feet, health) = player_of(&mut app);
                assert_eq!(
                    MAX_HEALTH - health,
                    amount,
                    "{difficulty:?} {mode:?} {flight:?}"
                );
                // specification/TOOLS-AND-WEAPONS.md, Being hit: pushed away
                // from what hit; a hit that does no damage pushes nothing.
                assert_eq!(feet.x > PLAYER.x, amount > 0.0, "pushed to {feet}");
            }
        }
    }

    #[test]
    fn an_arrow_that_hit_the_player_comes_to_rest_on_the_ground() {
        // specification/MOBS.md, Arrows: whether it missed or not.
        let mut app = app_with(Difficulty::Easy, GameMode::Survival, 12);
        app.give(full());
        shoot(&mut app, FLIGHT);
        run_to_rest(&mut app);
        let place = arrow_of(&mut app).map(|arrow| arrow.place);
        assert_eq!(place.map(|at| at.y), Some(65.0), "at {place:?}");
        run(&mut app, 50);
        assert_eq!(arrow_of(&mut app).map(|arrow| arrow.place), place);
    }

    #[test]
    fn the_player_picks_up_a_resting_arrow_near_them_if_it_fits() {
        // game-mechanics/MISC.md, Picking up: within 1 block of the body, and
        // a full inventory picks up nothing.
        for (feet, room, picked) in [
            (Vec3::new(4.2, 65.0, 0.5), true, 1),
            (Vec3::new(4.2, 65.0, 0.5), false, 0),
            (Vec3::new(3.5, 65.0, 4.5), true, 0),
        ] {
            let mut app = app_with(Difficulty::Easy, GameMode::Survival, 5);
            shoot(&mut app, FLIGHT);
            run_to_rest(&mut app);
            app.give(if room { Inventory::default() } else { full() });
            let mut bodies = app.world_mut().query::<&mut Body>();
            for mut body in bodies.iter_mut(app.world_mut()) {
                body.feet = feet;
            }
            run(&mut app, 2);
            assert_eq!(carried(&app), picked, "from {feet}, room: {room}");
            // specification/ITEMS.md: picking up an item makes a sound.
            let sounds = app.world().get_resource::<Messages<PlayerDid>>();
            let heard = sounds.map_or(0, |sounds| sounds.get_cursor().read(sounds).count());
            assert_eq!(heard, picked as usize, "heard from {feet}, room: {room}");
            assert_eq!(arrow_of(&mut app).is_none(), picked > 0);
        }
    }

    #[test]
    fn an_arrow_disappears_two_minutes_after_it_came_to_rest() {
        // game-mechanics/MISC.md, Items on the ground: 2400 ticks.
        for wall in [5, 12] {
            let mut app = app_with(Difficulty::Easy, GameMode::Survival, wall);
            app.give(full());
            shoot(&mut app, FLIGHT);
            run_to_rest(&mut app);
            run(&mut app, 2399);
            assert!(arrow_of(&mut app).is_some(), "wall at {wall}");
            run(&mut app, 1);
            assert!(arrow_of(&mut app).is_none(), "wall at {wall}");
        }
    }

    #[test]
    fn an_arrow_is_gone_at_once_when_its_chunk_is_unloaded() {
        // specification/MOBS.md, Arrows: it does not wait for the chunk.
        let mut app = app_with(Difficulty::Easy, GameMode::Survival, 5);
        shoot(&mut app, FLIGHT);
        run_to_rest(&mut app);
        app.world_mut().resource_mut::<Meadow>().loaded = 2;
        run(&mut app, 1);
        app.world_mut().resource_mut::<Meadow>().loaded = 64;
        run(&mut app, 1);
        assert!(arrow_of(&mut app).is_none());
    }

    #[test]
    fn an_arrow_whose_block_is_taken_away_falls_to_the_ground() {
        // No spec says it in words: a thing lying in the world does not hang
        // in the air (specification/ITEMS.md, Inventory and stacking).
        let mut app = app_with(Difficulty::Easy, GameMode::Survival, 5);
        shoot(&mut app, FLIGHT);
        run_to_rest(&mut app);
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for y in 65..70 {
            meadow.take(IVec3::new(5, y, 0));
        }
        run(&mut app, 30);
        assert_eq!(arrow_of(&mut app).map(|arrow| arrow.place.y), Some(65.0));
    }

    #[test]
    fn an_arrow_with_no_way_to_fly_is_not_shot() {
        for direction in [Vec3::ZERO, Vec3::NAN] {
            assert!(arrow(START, direction, FLIGHT).is_none(), "{direction}");
        }
    }
}

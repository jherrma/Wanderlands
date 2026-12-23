//! Creatures find their way around blocks to where they want to go
//! (`specification/MOBS.md`, How creatures move).
//!
//! Whatever decides for a creature gives it a [`Goal`] and changes or removes
//! it as it likes, at every tick if need be, as when it hunts a player who
//! moves. This module finds the way, sets the creature's [`Steering`] at every
//! tick and tells in its [`Way`] how it stands. Without a goal the creature
//! rests. Giving a goal instead of setting the steering is what keeps a
//! creature from walking into water or off a high drop.
//!
//! All creatures share one allowance of search in each tick; those that find
//! no turn wait for the next one, the longest waiting first.
//!
//! Not here yet: a creature that is in the water by accident does not make for
//! the shore (issue #239), and the murkling does not climb walls.

use bevy::prelude::*;

use super::Creature;
use super::body::{CreatureBody, Steering, squares_in};
use super::ground::CreatureWorld;
use super::health::Living;
use super::kinds::{Form, kind};
use super::search::{Found, search};
use super::steps::{Squares, column_of};
use crate::tick::TICKS_PER_SECOND;

/// How many places the searches of one tick may go on from together; the last
/// search is finished all the same.
const PLACES_IN_A_TICK: usize = 256;
/// The ticks before a creature whose goal moved searches again.
const GOAL_MOVED_TICKS: u32 = 10;
/// The ticks before a creature that found no way searches again, as the world
/// may have changed. They double each time it finds none again, up to the
/// longest wait.
const NO_WAY_TICKS: u32 = 2 * TICKS_PER_SECOND as u32;
const LONGEST_NO_WAY_TICKS: u32 = 16 * TICKS_PER_SECOND as u32;
/// A creature that gets no nearer to the next place of its way for this many
/// ticks is held up.
const HELD_UP_TICKS: u32 = 10;
/// A goal this near, in blocks, is walked to in a straight line where the
/// ground between is even, without a search. No rule of the game: it lets a
/// creature close in on a player who moves.
const STRAIGHT: f32 = 4.0;
/// How far from the middle of a column its feet may be to be there.
const AT: f32 = 0.01;
/// How far above or below its goal a creature may be to have reached it.
const SAME_LEVEL: f32 = 1.0;

/// Where a creature wants to go.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Way)]
pub struct Goal {
    /// The place on the ground it makes for.
    pub place: Vec3,
    /// How fast it walks there, in blocks per second.
    pub speed: f32,
    /// How near is enough, in blocks; 0 to go to the very square.
    pub within: f32,
}

impl Goal {
    /// Whether a creature with its feet at `feet` is there. One that `swims`
    /// keeps its level, so it is there above and below too.
    fn is_reached(&self, feet: Vec3, swims: bool) -> bool {
        let place = if swims {
            self.place.with_y(feet.y)
        } else {
            self.place
        };
        feet.distance_squared(place) <= self.within * self.within
            || (column_of(feet) == column_of(place) && (feet.y - place.y).abs() < SAME_LEVEL)
    }
}

/// How a creature's way to its goal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Progress {
    /// It is on its way, or about to search for one.
    #[default]
    OnTheWay,
    /// It is where it wants to be.
    Arrived,
    /// There is no way: it stays where it is. It looks again now and then;
    /// whatever gave the goal may give it another.
    NoWay,
}

/// The way of a creature that has a [`Goal`].
#[derive(Component, Debug, Clone, PartialEq, Default)]
pub struct Way {
    progress: Progress,
    /// The places on the way, and which of them it makes for now.
    places: Vec<Vec3>,
    next: usize,
    /// Whether it goes straight to the goal, which holds only while the ground
    /// is even.
    straight: bool,
    /// The goal the way was last searched for.
    sought: Option<Vec3>,
    /// The ticks since that search.
    waited: u32,
    /// How long it waits to search again after it found no way; 0 once it
    /// got on again.
    patience: u32,
    /// The least distance to the next place so far, and the ticks since it
    /// last became less.
    nearest: f32,
    held_up: u32,
    /// Whether it was held up and has reached no place since.
    was_held_up: bool,
}

impl Way {
    pub fn progress(&self) -> Progress {
        self.progress
    }

    /// Whether it needs a search now for `goal`.
    fn wants_search(&self, goal: &Goal) -> bool {
        let Some(sought) = self.sought else {
            return true;
        };
        let moved = goal.place.floor() != sought.floor();
        match self.progress {
            Progress::Arrived => false,
            Progress::OnTheWay if self.next >= self.places.len() => true,
            _ if moved => self.waited >= GOAL_MOVED_TICKS,
            Progress::OnTheWay => false,
            Progress::NoWay => self.waited >= self.patience,
        }
    }

    /// Makes straight for `goal`, over even ground with nothing in the way.
    fn go_straight(&mut self, goal: Vec3) {
        if self.places[..] != [goal] {
            self.drop_way();
            self.places = vec![goal];
            self.straight = true;
        }
        self.progress = Progress::OnTheWay;
        self.sought = Some(goal);
        self.waited = 0;
    }

    /// Gives up the way it is on.
    fn drop_way(&mut self) {
        self.places.clear();
        self.straight = false;
        self.next = 0;
        self.held_up = 0;
        self.nearest = f32::INFINITY;
    }

    fn no_way(&mut self) {
        self.drop_way();
        self.progress = Progress::NoWay;
        self.was_held_up = false;
        self.patience = (self.patience * 2).clamp(NO_WAY_TICKS, LONGEST_NO_WAY_TICKS);
    }

    /// Takes the way a search found from `feet` to the goal at `goal`.
    fn take<W: CreatureWorld>(
        &mut self,
        found: Found,
        goal: Vec3,
        (squares, form, feet): (&Squares<W>, Form, Vec3),
    ) {
        self.drop_way();
        self.sought = Some(goal);
        self.waited = 0;
        self.progress = Progress::OnTheWay;
        match found {
            Found::Way(places) | Found::Part(places) => self.places = places,
            Found::Nothing => self.no_way(),
        }
        // It need not go back to the middle of the square it is in.
        if let [start, second, ..] = self.places[..]
            && start.y == second.y
            && squares.is_straight(form, feet, second)
        {
            self.next = 1;
        }
    }

    /// Where the body goes in this tick on its way: to the next place, or on
    /// to the one after it once it is there and can still get to that.
    fn follow<W: CreatureWorld>(
        &mut self,
        speed: f32,
        body: &CreatureBody,
        swims: bool,
        squares: &Squares<W>,
    ) -> Steering {
        let in_a_tick = speed / TICKS_PER_SECOND as f32;
        let Some(&place) = self.places.get(self.next) else {
            return Steering::default();
        };
        let mut to = place;
        let mut apart = (to - body.feet).xz();
        let level = body.feet.y - place.y;
        let before = self.next.checked_sub(1).and_then(|at| self.places.get(at));
        let after = self.places.get(self.next + 1).copied();
        // A creature that jumped up here need not wait to land, unless the way
        // goes down.
        let jumped = before.is_none_or(|before| before.y <= place.y)
            && after.is_some_and(|after| after.y >= place.y);
        let is_there = level.abs() < AT || (level > 0.0 && jumped);
        // It goes on without a stop where the way goes straight on.
        let straight_on = after.is_some_and(|after| {
            let (come, go) = (apart, (after - place).xz());
            after.y == place.y && come.perp_dot(go).abs() < AT && come.dot(go) >= 0.0
        });
        let near = if straight_on { in_a_tick } else { AT };
        if is_there && apart.length_squared() <= (near * near).max(AT * AT) {
            self.next += 1;
            self.nearest = f32::INFINITY;
            self.held_up = 0;
            self.was_held_up = false;
            self.patience = 0;
            let Some(after) = after else {
                return Steering::default();
            };
            let by = column_of(after) - column_of(place);
            if squares.step(body.form, swims, place, by) != Some(after) {
                // The blocks have changed.
                self.drop_way();
                return Steering::default();
            }
            to = after;
            apart = (to - body.feet).xz();
        }
        let distance = apart.length();
        if distance <= AT && to == place {
            // Over the place, not yet down on it.
            return Steering::default();
        }
        if distance < self.nearest - AT * in_a_tick {
            self.nearest = distance;
            self.held_up = 0;
        } else {
            self.held_up += 1;
        }
        if self.held_up > HELD_UP_TICKS {
            if self.was_held_up {
                self.no_way();
                self.waited = 0;
            } else {
                self.drop_way();
                self.was_held_up = true;
            }
            return Steering::default();
        }
        // Not past the place, where the way may turn beside a drop.
        Steering::walk(apart, speed.min(distance * TICKS_PER_SECOND as f32))
    }
}

/// What finding ways reads and changes of a creature.
type Walking = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    &'static Goal,
    &'static mut Way,
    &'static mut Steering,
);

/// One tick of every creature that has a goal: those that need a way search
/// for one, as far as the tick's allowance goes, and all of them go on along
/// theirs.
pub(super) fn find_ways<W: CreatureWorld>(world: Res<W>, mut creatures: Query<Walking, Living>) {
    let squares = Squares::of(&*world);
    let mut searching: Vec<(u32, Entity)> = Vec::new();
    for (entity, creature, body, goal, mut way, mut steering) in &mut creatures {
        let swims = kind(creature.kind).is_some_and(|kind| kind.swims);
        way.waited = way.waited.saturating_add(1);
        let to = if !(goal.place.is_finite() && goal.speed > 0.0 && goal.speed.is_finite()) {
            way.no_way();
            Steering::default()
        } else if goal.is_reached(body.feet, swims) {
            way.drop_way();
            way.progress = Progress::Arrived;
            way.patience = 0;
            Steering::default()
        } else {
            if way.progress == Progress::Arrived {
                // The goal moved on, or something moved the creature.
                way.progress = Progress::OnTheWay;
            }
            let ready = if swims {
                squares_in(body.creature_box()).all(|pos| world.is_water(pos))
            } else {
                body.on_ground
            };
            // One that was held up on its straight way waits as any other.
            let waits = way.progress == Progress::NoWay && !way.wants_search(goal);
            if ready
                && !swims
                && !waits
                && body.feet.distance_squared(goal.place) <= STRAIGHT * STRAIGHT
                && squares.is_even(body.form, body.feet, goal.place)
            {
                way.go_straight(goal.place);
            } else if ready {
                if way.straight {
                    way.drop_way();
                }
                if way.wants_search(goal) {
                    searching.push((way.waited, entity));
                }
            }
            way.follow(goal.speed, body, swims, &squares)
        };
        steering.set_if_neq(to);
    }
    // The longest waiting first; of equal ones in the order of the world.
    searching.sort_by_key(|&(waited, _)| std::cmp::Reverse(waited));
    let mut looked_at = 0;
    for (_, entity) in searching {
        if looked_at >= PLACES_IN_A_TICK {
            break;
        }
        let Ok((_, creature, body, goal, mut way, mut steering)) = creatures.get_mut(entity) else {
            continue;
        };
        let swims = kind(creature.kind).is_some_and(|kind| kind.swims);
        let form = body.form;
        let found = match squares.place_of(form, swims, body.feet) {
            Some(start) => search(
                &squares,
                (form, swims),
                start,
                goal.place,
                |place| goal.is_reached(place, swims),
                &mut looked_at,
            ),
            None => Found::Nothing,
        };
        way.take(found, goal.place, (&squares, form, body.feet));
        steering.set_if_neq(way.follow(goal.speed, body, swims, &squares));
    }
}

/// A creature that had a goal and has none now.
type Aimless = (With<Way>, Without<Goal>);

/// A creature whose goal was taken away rests.
pub(super) fn rest(mut commands: Commands, mut creatures: Query<(Entity, &mut Steering), Aimless>) {
    for (creature, mut steering) in &mut creatures {
        *steering = Steering::default();
        commands.entity(creature).remove::<Way>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::fence::{FENCE, FENCE_GATE_ID};
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::state::{BlockStates, OPEN, YES};
    use crate::creatures::body::has_room;
    use crate::creatures::creature;
    use crate::creatures::draws::Draws;
    use crate::creatures::kinds::{COW, CreatureKind, FISH, GLOOMER, KINDS};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::player::ground::Ground;
    use crate::player::movement::CONTACT;
    use crate::save::OpenWorld;
    use crate::worldgen::WorldSeed;

    /// A test app in a meadow in which no creature appears by itself, on a
    /// difficulty that has hostile ones.
    fn meadow_app() -> App {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Easy;
        app
    }

    /// The middle of the column (x, z) on the ground of the meadow.
    fn on_the_ground(x: i32, z: i32) -> Vec3 {
        Vec3::new(x as f32 + 0.5, 65.0, z as f32 + 0.5)
    }

    /// The columns `reach` blocks around the middle one, the edge only.
    fn ring(reach: i32) -> impl Iterator<Item = IVec2> {
        (-reach..=reach)
            .flat_map(move |z| (-reach..=reach).map(move |x| IVec2::new(x, z)))
            .filter(move |at| at.abs().max_element() == reach)
    }

    fn meadow(app: &mut App) -> Mut<'_, Meadow> {
        app.world_mut().resource_mut::<Meadow>()
    }

    fn give_goal(app: &mut App, creature: Entity, place: Vec3, speed: f32) {
        app.world_mut().entity_mut(creature).insert(Goal {
            place,
            speed,
            within: 0.0,
        });
    }

    fn feet(app: &App, creature: Entity) -> Vec3 {
        let body = app.world().get::<CreatureBody>(creature);
        body.map(|body| body.feet).unwrap_or(Vec3::NAN)
    }

    fn progress(app: &App, creature: Entity) -> Option<Progress> {
        app.world().get::<Way>(creature).map(Way::progress)
    }

    /// Lets `creature` walk until its way has come to an end, for at most
    /// `ticks` ticks, and gives how it stands and the places it was in.
    fn walk(app: &mut App, creature: Entity, ticks: u32) -> (Option<Progress>, Vec<Vec3>) {
        let mut places = Vec::new();
        for _ in 0..ticks {
            app.update();
            places.push(feet(app, creature));
            let now = progress(app, creature);
            if now != Some(Progress::OnTheWay) {
                return (now, places);
            }
        }
        (progress(app, creature), places)
    }

    #[test]
    fn a_creature_walks_around_a_wall_to_its_goal() {
        // At the speed of a wandering cow and at that of a hunting murkling
        // (game-mechanics/CREATURES.md).
        for (kind, speed) in [(&COW, 1.0), (&GLOOMER, 6.0)] {
            let mut app = meadow_app();
            for z in -4..=4 {
                for y in 65..=66 {
                    meadow(&mut app).put(IVec3::new(3, y, z), STONE_ID);
                }
            }
            let creature = put(&mut app, kind, on_the_ground(0, 0));
            give_goal(&mut app, creature, on_the_ground(6, 0), speed);
            let (end, places) = walk(&mut app, creature, 900);
            assert_eq!(end, Some(Progress::Arrived), "{} {places:?}", kind.id);
            // Never against the wall: it is on the move all the time, but for
            // the moments in which it lands and turns.
            let stood = places.windows(2).filter(|two| two[0] == two[1]).count();
            assert!(stood < 10, "{} stood still for {stood} ticks", kind.id);
        }
    }

    #[test]
    fn a_creature_with_no_way_to_its_goal_stays_where_it_is() {
        let mut app = meadow_app();
        for at in ring(2) {
            for y in 65..=66 {
                meadow(&mut app).put(IVec3::new(at.x, y, at.y), STONE_ID);
            }
        }
        let start = on_the_ground(0, 0);
        let cow = put(&mut app, &COW, start);
        for goal in [on_the_ground(6, 0), Vec3::NAN, Vec3::splat(1.0e30)] {
            give_goal(&mut app, cow, goal, 1.0);
            for _ in 0..100 {
                app.update();
            }
            assert_eq!(progress(&app, cow), Some(Progress::NoWay), "{goal}");
            assert_eq!(feet(&app, cow), start, "{goal}");
        }
    }

    #[test]
    fn a_goal_out_of_reach_in_the_open_is_approached_and_then_given_up() {
        // The goal is walled in, so the search ends before it is through.
        let mut app = meadow_app();
        for at in ring(2) {
            for y in 65..=66 {
                meadow(&mut app).put(IVec3::new(at.x, y, at.y), STONE_ID);
            }
        }
        let gloomer = put(&mut app, &GLOOMER, on_the_ground(20, 0));
        give_goal(&mut app, gloomer, on_the_ground(0, 0), 5.5);
        let (end, places) = walk(&mut app, gloomer, 400);
        assert_eq!(end, Some(Progress::NoWay), "{places:?}");
        assert!(feet(&app, gloomer).x < 5.0, "it is at the wall");
        let there = feet(&app, gloomer);
        for _ in 0..100 {
            app.update();
        }
        assert_eq!(feet(&app, gloomer), there, "and stays there");
    }

    #[test]
    fn a_creature_walks_off_a_drop_of_three_blocks_and_of_no_more() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves, Moving.
        for (height, end) in [(3, Progress::Arrived), (4, Progress::NoWay)] {
            let mut app = meadow_app();
            for at in (0..=1).flat_map(ring) {
                for y in 65..65 + height {
                    meadow(&mut app).put(IVec3::new(at.x, y, at.y), STONE_ID);
                }
            }
            let start = on_the_ground(0, 0) + Vec3::Y * height as f32;
            let cow = put(&mut app, &COW, start);
            give_goal(&mut app, cow, on_the_ground(5, 3), 1.0);
            assert_eq!(walk(&mut app, cow, 400).0, Some(end), "{height} blocks");
        }
    }

    #[test]
    fn a_creature_goes_around_water_and_never_into_it() {
        for dry in [false, true] {
            let mut app = meadow_app();
            for at in ring(3).chain(ring(4)) {
                if !(dry && at.x < 0 && at.y == 1) {
                    meadow(&mut app).put(IVec3::new(at.x, 64, at.y), WATER_ID);
                }
            }
            let cow = put(&mut app, &COW, on_the_ground(0, 0));
            give_goal(&mut app, cow, on_the_ground(7, 0), 1.0);
            let (end, places) = walk(&mut app, cow, 900);
            let expected = if dry {
                Progress::Arrived
            } else {
                Progress::NoWay
            };
            assert_eq!(end, Some(expected), "a dry way: {dry}");
            assert!(places.iter().all(|feet| feet.y == 65.0), "it stays dry");
        }
    }

    #[test]
    fn a_creature_goes_through_an_open_fence_gate_and_not_a_closed_one() {
        let mut app = meadow_app();
        for at in ring(2) {
            meadow(&mut app).put(IVec3::new(at.x, 65, at.y), FENCE.id);
        }
        let gate = IVec3::new(-2, 65, 1);
        meadow(&mut app).put(gate, FENCE_GATE_ID);
        // Not even from a block beside it does it get over.
        meadow(&mut app).put(gate + IVec3::X, STONE_ID);
        let cow = put(&mut app, &COW, on_the_ground(0, 0));
        give_goal(&mut app, cow, on_the_ground(5, 0), 1.0);
        assert_eq!(walk(&mut app, cow, 100).0, Some(Progress::NoWay));

        let mut open = BlockStates::new();
        assert!(open.set(OPEN, YES).is_ok());
        meadow(&mut app).put_in_states(gate, FENCE_GATE_ID, open);
        // It looks again after a while.
        let mut through = false;
        for _ in 0..600 {
            app.update();
            through |= column_of(feet(&app, cow)) == gate.xz();
        }
        assert_eq!(progress(&app, cow), Some(Progress::Arrived));
        assert!(through, "it went through the gate");
    }

    #[test]
    fn a_creature_stops_when_the_blocks_ahead_change() {
        // On its last way out of a pen, a gate closes right in front of it, a
        // deep pit opens, or water runs in.
        let pit: Vec<(i32, Option<&str>)> = (61..=64).map(|y| (y, None)).collect();
        for (change, when) in [
            (vec![(65, Some(FENCE_GATE_ID))], 2.55),
            (pit, 2.0),
            (vec![(64, Some(WATER_ID))], 2.0),
        ] {
            let mut app = meadow_app();
            for at in ring(3).filter(|&at| at != IVec2::new(3, 0)) {
                meadow(&mut app).put(IVec3::new(at.x, 65, at.y), FENCE.id);
            }
            let gloomer = put(&mut app, &GLOOMER, on_the_ground(0, 0));
            give_goal(&mut app, gloomer, on_the_ground(7, 0), 1.0);
            let mut ticks = 0;
            while feet(&app, gloomer).x < when && ticks < 100 {
                app.update();
                ticks += 1;
            }
            for &(y, block) in &change {
                match block {
                    Some(id) => meadow(&mut app).put(IVec3::new(3, y, 0), id),
                    None => meadow(&mut app).take(IVec3::new(3, y, 0)),
                }
            }
            let end = walk(&mut app, gloomer, 60).0;
            assert_eq!(end, Some(Progress::NoWay), "{change:?}");
            assert!(feet(&app, gloomer).x < 3.0, "{change:?}");
        }
    }

    #[test]
    fn a_ditch_that_opens_on_the_straight_way_to_a_goal_stops_a_creature() {
        let mut app = meadow_app();
        let cow = put(&mut app, &COW, on_the_ground(0, 0));
        give_goal(&mut app, cow, on_the_ground(0, 3), 1.0);
        for _ in 0..10 {
            app.update();
        }
        assert!(feet(&app, cow).z > 0.6, "it is on its way");
        for (x, y) in (-20..=20).flat_map(|x| (60..=64).map(move |y| (x, y))) {
            meadow(&mut app).take(IVec3::new(x, y, 2));
        }
        let (_, places) = walk(&mut app, cow, 80);
        assert!(places.iter().all(|feet| feet.y == 65.0), "{places:?}");
    }

    #[test]
    fn only_creatures_lower_than_a_block_take_a_gap_one_block_high() {
        // The sizes are those of game-mechanics/CREATURES.md, Creatures:
        // sizes.
        for kind in KINDS
            .iter()
            .filter(|kind| !kind.swims && kind.flies.is_none())
        {
            for young in [false, true] {
                let mut app = meadow_app();
                for at in ring(2) {
                    for y in 65..=67 {
                        if (at.x, at.y, y) != (2, 0, 65) {
                            meadow(&mut app).put(IVec3::new(at.x, y, at.y), STONE_ID);
                        }
                    }
                }
                let start = on_the_ground(0, 0);
                let bundle = creature(kind, young, start, 0.0);
                let creature = app.world_mut().spawn(bundle).id();
                give_goal(&mut app, creature, on_the_ground(5, 0), 2.0);
                let expected = if kind.form(young).height < 1.0 {
                    Progress::Arrived
                } else {
                    Progress::NoWay
                };
                let end = walk(&mut app, creature, 300).0;
                assert_eq!(end, Some(expected), "{} young: {young}", kind.id);
            }
        }
    }

    #[test]
    fn a_creature_follows_a_goal_that_moves_and_rests_without_one() {
        let mut app = meadow_app();
        let gloomer = put(&mut app, &GLOOMER, on_the_ground(0, 0));
        for tick in 0..200 {
            // A walking player, in blocks per second.
            let place = Vec3::new(4.0, 65.0, 0.5 + 4.0 * tick as f32 / 20.0);
            app.world_mut().entity_mut(gloomer).insert(Goal {
                place,
                speed: 5.5,
                within: 1.5,
            });
            app.update();
            if tick > 100 {
                let apart = feet(&app, gloomer).distance(place);
                assert!(apart < 4.0, "{apart} blocks behind at tick {tick}");
            }
        }
        // It turns around before it reaches the old goal, and stops at once
        // when it has none.
        give_goal(&mut app, gloomer, on_the_ground(0, 60), 1.0);
        walk(&mut app, gloomer, 20);
        let before = feet(&app, gloomer);
        give_goal(&mut app, gloomer, on_the_ground(0, 0), 1.0);
        walk(&mut app, gloomer, 60);
        assert!(feet(&app, gloomer).z < before.z);
        app.world_mut().entity_mut(gloomer).remove::<Goal>();
        app.update();
        app.update();
        let there = feet(&app, gloomer);
        app.update();
        assert_eq!(feet(&app, gloomer), there);
    }

    #[test]
    fn a_fish_finds_its_way_in_the_water_and_not_out_of_it() {
        let mut app = meadow_app();
        for at in (0..=6).flat_map(ring) {
            meadow(&mut app).put(IVec3::new(at.x, 64, at.y), WATER_ID);
        }
        for z in -5..=6 {
            meadow(&mut app).put(IVec3::new(2, 64, z), STONE_ID);
        }
        // A dry ditch at the level of the water.
        for x in 7..=9 {
            meadow(&mut app).take(IVec3::new(x, 64, 0));
        }
        let fish = put(&mut app, &FISH, Vec3::new(0.5, 64.3, 0.5));
        give_goal(&mut app, fish, Vec3::new(4.5, 64.0, 0.5), 2.0);
        assert_eq!(walk(&mut app, fish, 400).0, Some(Progress::Arrived));
        give_goal(&mut app, fish, on_the_ground(9, 0), 2.0);
        assert_eq!(walk(&mut app, fish, 400).0, Some(Progress::NoWay));
    }

    #[test]
    fn on_random_ground_a_body_can_walk_every_way_that_is_found() {
        // The search and the body follow the same rules: a creature arrives
        // where the search knows a way, and never stands in a block.
        const SIZE: i32 = 7;
        let mut arrived = 0;
        for seed in 0..40 {
            let mut draws = Draws::named(WorldSeed::chosen(seed), "test/ground");
            let mut app = meadow_app();
            for at in ring(SIZE + 1) {
                for y in 65..=70 {
                    meadow(&mut app).put(IVec3::new(at.x, y, at.y), STONE_ID);
                }
            }
            for at in (1..=SIZE).flat_map(ring) {
                let (high, roof) = (draws.below(10), draws.one_in(6));
                for y in 65..65 + [0, 0, 0, 0, 1, 1, 1, 2, 2, 3][high as usize] {
                    meadow(&mut app).put(IVec3::new(at.x, y, at.y), STONE_ID);
                }
                if roof {
                    meadow(&mut app).put(IVec3::new(at.x, 67, at.y), STONE_ID);
                }
                if draws.one_in(12) {
                    meadow(&mut app).put(IVec3::new(at.x, 65, at.y), FENCE.id);
                }
            }
            let walkers: Vec<&CreatureKind> = KINDS
                .iter()
                .filter(|kind| !kind.swims && kind.flies.is_none())
                .collect();
            let kind = draws.pick(&walkers).unwrap_or(&COW);
            let goal = on_the_ground(draws.below(13) as i32 - 6, draws.below(13) as i32 - 6);
            let creature = put(&mut app, kind, on_the_ground(0, 0));
            let world = app.world().resource::<Meadow>();
            let known = search(
                &Squares::of(world),
                (kind.grown, false),
                on_the_ground(0, 0),
                goal,
                |place| column_of(place) == column_of(goal) && (place.y - goal.y).abs() < 1.0,
                &mut 0,
            );
            let speed = [1.0, 3.0, 6.0][draws.below(3) as usize];
            give_goal(&mut app, creature, goal, speed);
            let (end, places) = walk(&mut app, creature, 1200);
            let expected = match known {
                Found::Way(_) => Progress::Arrived,
                _ => Progress::NoWay,
            };
            let case = format!("seed {seed}: {} to {goal} at {speed}: {known:?}", kind.id);
            assert_eq!(end, Some(expected), "{case}, at {:?}", places.last());
            arrived += u32::from(end == Some(Progress::Arrived));
            let world = app.world().resource::<Meadow>();
            for &feet in &places {
                let mut area = CreatureBody::at(kind.grown, feet, 0.0).creature_box();
                // It may touch a block, to the precision of the numbers.
                (area.min, area.max) = (area.min + CONTACT, area.max - CONTACT);
                assert!(has_room(area, |pos| world.collision(pos)), "{case} {feet}");
            }
        }
        assert!((8..=32).contains(&arrived), "both happen: {arrived} of 40");
    }
}

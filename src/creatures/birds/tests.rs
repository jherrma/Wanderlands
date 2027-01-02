use super::*;
use crate::app_state::AppState;
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::stone::STONE_ID;
use crate::creatures::appearing::Appearing;
use crate::creatures::events::{CreatureDid, CreatureEvent};
use crate::creatures::kinds::{BLACKBIRD, BLUE_TIT, OWL, ROBIN, SPARROW};
use crate::creatures::saved::CreaturesToSave;
use crate::creatures::saved::{SavedCreature, SavedCreatures};
use crate::creatures::tests::{Meadow, app_in_the_meadow, tell_of_a_hit};
use crate::inventory::drops::ItemWorld;
use crate::worldgen::WorldSeed;

const NOON: u32 = 6_000;
/// `game-mechanics/LIGHT.md`, Sky light and time of day.
const DAWN: u32 = 22_000;
const DUSK: u32 = 12_000;

/// The middle of the top of the leaves at (x, z) of a tree of [`plant`].
fn on_the_tree(x: i32, z: i32) -> Vec3 {
    Vec3::new(x as f32 + 0.5, 71.0, z as f32 + 0.5)
}

/// Whether a bird with its feet at `feet` sits on leaves.
fn is_on_leaves(meadow: &Meadow, feet: Vec3) -> bool {
    is_seat(meadow, leaves::ID, feet)
}

/// Puts the crown of a tree, three by three blocks, around (x, z).
fn plant(app: &mut App, x: i32, z: i32) {
    let mut meadow = app.world_mut().resource_mut::<Meadow>();
    for (dx, dz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
        meadow.put(IVec3::new(x + dx, 70, z + dz), leaves::ID);
    }
}

fn set_time(app: &mut App, tick: u32) {
    app.insert_resource(PlayTime {
        start: tick,
        ticks: 0,
        ..default()
    });
}

/// A test app in a meadow at the tick of the day `tick` with the crowns of
/// trees around the columns `trees` and a player at `player`. The time stands
/// still.
fn app_at(tick: u32, trees: &[(i32, i32)], player: Vec3) -> (App, Entity) {
    let mut app = app_in_the_meadow();
    app.world_mut().resource_mut::<Meadow>().loaded = 90;
    for &(x, z) in trees {
        plant(&mut app, x, z);
    }
    set_time(&mut app, tick);
    // Every chunk has had its animals.
    let settled = app.world().resource::<Meadow>().settled_chunks();
    app.world_mut().resource_mut::<Appearing>().settle(settled);
    app.insert_resource(CreatureDraws::of(WorldSeed::chosen(4)));
    let player = app.world_mut().spawn(Body::at(player, 0.0)).id();
    (app, player)
}

/// [`app_at`], with no day birds but those a test puts there.
fn app_without_others(tick: u32, trees: &[(i32, i32)], player: Vec3) -> (App, Entity) {
    let (mut app, player) = app_at(tick, trees, player);
    app.insert_non_send(script_with("ENOUGH_BY_DAY = 8", "ENOUGH_BY_DAY = 0"));
    (app, player)
}

fn put_bird(app: &mut App, kind: &CreatureKind, feet: Vec3) -> Entity {
    let bird = creature(kind, false, feet, 0.0);
    let bird = app.world_mut().spawn(bird).id();
    app.update();
    app.update();
    bird
}

fn feet(app: &App, bird: Entity) -> Option<Vec3> {
    let body = app.world().get::<CreatureBody>(bird);
    body.map(|body| body.feet)
}

fn sits(app: &App, bird: Entity) -> bool {
    app.world().get::<Bird>(bird).is_some_and(Bird::sits)
}

/// Where `bird` is after each of `ticks` ticks, as long as it is there.
fn watch(app: &mut App, bird: Entity, ticks: u32) -> Vec<Vec3> {
    let mut places = Vec::new();
    for _ in 0..ticks {
        app.update();
        places.extend(feet(app, bird));
    }
    places
}

/// The birds that are there: their kinds and places.
fn birds(app: &mut App) -> Vec<(&'static str, Vec3)> {
    let mut birds = app
        .world_mut()
        .query_filtered::<(&Creature, &CreatureBody), With<Bird>>();
    let birds = birds.iter(app.world());
    birds
        .map(|(creature, body)| (creature.kind, body.feet))
        .collect()
}

const FAR_OFF: Vec3 = Vec3::new(0.5, 65.0, 40.5);

#[test]
fn day_birds_of_all_kinds_appear_at_dawn_in_the_trees_around_a_player() {
    // game-mechanics/BIRDS.md, Appearing and leaving.
    let player = Vec3::new(0.5, 65.0, 0.5);
    let (mut app, _) = app_at(DAWN, &a_wood(), player);
    let mut kinds = std::collections::BTreeSet::new();
    let mut before = 0;
    for _ in 0..600 {
        app.update();
        let now = birds(&mut app);
        assert!(now.len() <= before + 1, "one after another");
        if now.len() > before {
            let (kind, seat) = now[now.len() - 1];
            kinds.insert(kind);
            assert!(is_on_leaves(app.world().resource::<Meadow>(), seat));
            let apart = seat.distance(player);
            assert!((16.0..=64.0).contains(&apart), "{apart} blocks away");
        }
        before = now.len();
    }
    assert_eq!(before, 8, "eight are around the player");
    // Eight more, to see every kind.
    for _ in 0..3 {
        take_all_birds(&mut app);
        watch(&mut app, Entity::PLACEHOLDER, 400);
        kinds.extend(birds(&mut app).iter().map(|(kind, _)| *kind));
    }
    let all = [&SPARROW, &ROBIN, &BLACKBIRD, &BLUE_TIT].map(|kind| kind.id);
    assert_eq!(kinds, all.into_iter().collect());
}

fn set_state(app: &mut App, state: AppState) {
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(state);
    app.update();
}

/// The player leaves the world and enters, at the first tick of the day, one
/// whose save held `saved`, or a new one.
fn enter(app: &mut App, saved: Option<SavedCreatures>) {
    set_state(app, AppState::MainMenu);
    app.insert_resource(CreatureDraws::of(WorldSeed::chosen(4)));
    app.world_mut().remove_resource::<SavedCreatures>();
    if let Some(saved) = saved {
        app.insert_resource(saved);
    }
    set_time(app, 0);
    set_state(app, AppState::InGame);
}

/// `ticks` ticks in which the time goes on.
fn live_on(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.world_mut().resource_mut::<PlayTime>().ticks += 1;
        app.update();
    }
}

fn take_all_birds(app: &mut App) {
    let mut there = app.world_mut().query_filtered::<Entity, With<Bird>>();
    let there: Vec<Entity> = there.iter(app.world()).collect();
    for bird in there {
        app.world_mut().despawn(bird);
    }
}

fn a_wood() -> Vec<(i32, i32)> {
    (-3..=3)
        .flat_map(|x| (-3..=3).map(move |z| (x * 8, z * 8)))
        .collect()
}

#[test]
fn a_new_world_starts_with_its_day_birds() {
    // game-mechanics/BIRDS.md, Appearing and leaving: they appear as at dawn, 8
    // around the player.
    let (mut app, _) = app_at(0, &a_wood(), Vec3::new(0.5, 65.0, 0.5));
    enter(&mut app, None);
    live_on(&mut app, 600);
    let there = birds(&mut app);
    assert_eq!(there.len(), 8);
    assert!(there.iter().all(|(kind, _)| *kind != OWL.id), "{there:?}");
}

#[test]
fn a_world_entered_again_has_its_birds_and_no_more_than_that() {
    // specification/BIRDS.md, When they come and go; issue #1245: no more birds
    // than the limit.
    let (mut app, _) = app_at(0, &a_wood(), Vec3::new(0.5, 65.0, 0.5));
    enter(&mut app, None);
    live_on(&mut app, 600);
    use bevy::ecs::system::RunSystemOnce;
    let saved = app
        .world_mut()
        .run_system_once(|creatures: CreaturesToSave| creatures.snapshot());
    enter(&mut app, saved.ok());
    live_on(&mut app, 3);
    assert_eq!(birds(&mut app).len(), 8, "those of the save");
    live_on(&mut app, 600);
    assert_eq!(birds(&mut app).len(), 8);
}

#[test]
fn a_player_who_comes_to_a_wood_later_in_the_day_finds_day_birds_there() {
    // specification/BIRDS.md, When they come and go; game-mechanics/BIRDS.md: by
    // day 8 within 64 blocks. Long after the dawn and shortly before the dusk.
    for tick in [NOON, DUSK - 700] {
        let (mut app, player) = app_at(tick, &a_wood(), Vec3::new(85.5, 65.0, 85.5));
        live_on(&mut app, 50);
        assert_eq!(birds(&mut app), [], "the trees are too far away");
        let among_trees = Body::at(Vec3::new(0.5, 65.0, 0.5), 0.0);
        app.world_mut().entity_mut(player).insert(among_trees);
        live_on(&mut app, 600);
        assert_eq!(birds(&mut app).len(), 8, "half a minute after {tick}");
    }
}

#[test]
fn a_player_in_a_wood_hears_birds_by_day() {
    // Issue #1420; specification/BIRDS.md, What the player hears; game-mechanics/
    // SOUND.md, Reach and timing: a call carries 48 blocks. In each of some worlds,
    // within a minute of coming there.
    let player = Vec3::new(0.5, 65.0, 0.5);
    for seed in 0..5 {
        let (mut app, _) = app_at(NOON, &a_wood(), player);
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(seed)));
        let mut heard = 0;
        for _ in 0..1_200 {
            app.update();
            let mut sounds = app.world_mut().resource_mut::<Messages<CreatureDid>>();
            for it in sounds.drain() {
                heard += u32::from(it.at.distance(player) < 44.0);
            }
        }
        assert!(heard >= 3, "seed {seed}: {heard} calls");
    }
}

#[test]
fn no_day_bird_appears_without_trees_at_dusk_or_by_night() {
    // game-mechanics/BIRDS.md, Appearing and leaving.
    let trees = [(24, 0), (-24, 0), (0, 24)];
    for (tick, trees) in [
        (DAWN, &trees[..0]),
        (NOON, &trees[..0]),
        (DUSK, &trees),
        (18_000, &trees),
        (DAWN - 1, &trees),
    ] {
        let (mut app, _) = app_at(tick, trees, Vec3::new(0.5, 65.0, 0.5));
        for _ in 0..300 {
            app.update();
        }
        let mut there = birds(&mut app);
        // At dusk an owl may come.
        there.retain(|(kind, _)| tick != DUSK || *kind != OWL.id);
        assert_eq!(there, [], "at {tick}, trees: {trees:?}");
    }
}

#[test]
fn a_bird_sits_flies_to_another_seat_near_by_and_sits_again() {
    // game-mechanics/BIRDS.md, Moving: 5 to 20 seconds, 16 blocks, 6 blocks per
    // second.
    let (mut app, _) = app_without_others(NOON, &[(0, 0), (9, 4), (-6, 9)], FAR_OFF);
    let bird = put_bird(&mut app, &SPARROW, on_the_tree(0, 0));
    let places = watch(&mut app, bird, 3000);
    assert_eq!(places.len(), 3000, "it stays");
    let mut stood = 0;
    let mut seats = vec![places[0]];
    for two in places.windows(2) {
        let step = two[0].distance(two[1]);
        assert!(step < 6.0 / 20.0 + 0.001, "{step} blocks in a tick");
        if step == 0.0 {
            stood += 1;
            continue;
        }
        if stood > 0 {
            assert!((99..=401).contains(&stood) || seats.len() == 1, "{stood}");
            let seat = two[0];
            assert!(
                is_on_leaves(app.world().resource::<Meadow>(), seat),
                "{seat}"
            );
            let last = seats[seats.len() - 1];
            assert!(last.distance(seat) <= 16.0);
            seats.push(seat);
        }
        stood = 0;
    }
    assert!(seats.len() > 5, "{seats:?}");
}

#[test]
fn a_bird_does_not_fly_through_blocks() {
    // A wall between two trees, and a roof over the way over it.
    let (mut app, _) = app_without_others(NOON, &[(-5, 0), (5, 0)], FAR_OFF);
    let mut meadow = app.world_mut().resource_mut::<Meadow>();
    for (y, z) in (65..=73).flat_map(|y| (-12..=12).map(move |z| (y, z))) {
        meadow.put(IVec3::new(0, y, z), STONE_ID);
    }
    let bird = put_bird(&mut app, &BLACKBIRD, on_the_tree(-5, 0));
    let mut sides = std::collections::BTreeSet::new();
    for _ in 0..4000 {
        app.update();
        let Some(at) = feet(&app, bird) else { break };
        let meadow = app.world().resource::<Meadow>();
        let area = CreatureBody::at(BLACKBIRD.grown, at, 0.0).creature_box();
        let free = has_room(area, |pos| {
            crate::player::ground::Ground::collision(meadow, pos)
        });
        assert!(free, "in a block at {at}");
        sides.insert(at.x > 0.0);
    }
    assert_eq!(sides.len(), 2, "it gets over the wall");
}

#[test]
fn a_block_put_in_its_way_turns_a_flying_bird() {
    let (mut app, _) = app_without_others(NOON, &[(-6, 0), (6, 0)], FAR_OFF);
    let bird = put_bird(&mut app, &ROBIN, on_the_tree(-6, 0));
    let mut shut = false;
    for _ in 0..1500 {
        app.update();
        let Some(at) = feet(&app, bird) else { break };
        if !shut && at.x > -3.0 && at.x < 0.0 {
            shut = true;
            let mut meadow = app.world_mut().resource_mut::<Meadow>();
            for (y, z) in (65..=85).flat_map(|y| (-20..=20).map(move |z| (y, z))) {
                meadow.put(IVec3::new(1, y, z), STONE_ID);
            }
        }
        assert!(!shut || at.x < 1.0, "it flew through at {at}");
    }
    assert!(shut, "it was on its way");
}

#[test]
fn a_bird_flies_off_from_a_player_who_comes_near_or_hurts_it() {
    // game-mechanics/BIRDS.md, Moving: 4 blocks.
    for (near, hurt, flies) in [(5.0, false, false), (3.9, false, true), (30.0, true, true)] {
        let (mut app, player) = app_without_others(NOON, &[(0, 0), (10, 0)], FAR_OFF);
        let seat = on_the_tree(0, 0);
        let bird = put_bird(&mut app, &ROBIN, seat);
        assert!(sits(&app, bird));
        app.world_mut()
            .entity_mut(player)
            .insert(Body::at(seat - Vec3::X * near, 0.0));
        if hurt {
            app.world_mut().entity_mut(bird).insert(Health::of(1.0));
            tell_of_a_hit(&mut app, bird, seat);
        }
        let places = watch(&mut app, bird, 10);
        let flew = places.last() != Some(&seat);
        assert_eq!(flew, flies, "{near} away, hurt: {hurt}");
        if flies {
            watch(&mut app, bird, 60);
            let there = feet(&app, bird).unwrap_or(seat);
            // Another leaf seat, on this tree or the other, not near the player.
            assert!(sits(&app, bird) && there != seat, "it sits at {there}");
            assert!(is_on_leaves(app.world().resource::<Meadow>(), there));
            let player = seat - Vec3::X * near;
            assert!(there.distance(player) > 4.0, "it sits at {there}");
        }
    }
}

#[test]
fn a_bird_whose_seat_is_gone_flies_to_another_tree_or_away() {
    // specification/BIRDS.md, How they behave.
    for another in [true, false] {
        let trees: &[(i32, i32)] = if another {
            &[(0, 0), (10, 0)]
        } else {
            &[(0, 0)]
        };
        let (mut app, _) = app_without_others(NOON, trees, FAR_OFF);
        let bird = put_bird(&mut app, &BLUE_TIT, on_the_tree(0, 0));
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            meadow.take(IVec3::new(x, 70, z));
        }
        watch(&mut app, bird, 400);
        let there = feet(&app, bird);
        assert_eq!(there.is_some(), another, "{there:?}");
        assert_eq!(sits(&app, bird), another);
    }
}

#[test]
fn day_birds_leave_one_by_one_at_dusk_and_are_gone_far_from_the_player() {
    // game-mechanics/BIRDS.md, Appearing and leaving: at a random moment of the
    // dusk; 32 blocks.
    let player = Vec3::new(0.5, 65.0, 0.5);
    let (mut app, _) = app_without_others(DUSK, &[(10, 0), (-10, 0), (0, 10), (0, -10)], player);
    app.add_systems(FixedUpdate, |mut time: ResMut<PlayTime>| time.ticks += 1);
    for (x, z) in [(10, 0), (-10, 0), (0, 10), (0, -10), (11, 1), (-11, -1)] {
        put_bird(&mut app, &SPARROW, on_the_tree(x, z));
    }
    let mut left = Vec::new();
    let mut last: Vec<Vec3> = Vec::new();
    for _ in 0..2400 {
        app.update();
        // An owl may come meanwhile.
        let sparrows = birds(&mut app)
            .into_iter()
            .filter(|(kind, _)| *kind == SPARROW.id);
        let now: Vec<Vec3> = sparrows.map(|(_, at)| at).collect();
        if now.len() < last.len() {
            let farthest = last
                .iter()
                .map(|at| at.distance(player))
                .fold(0.0, f32::max);
            assert!(farthest > 31.0, "gone {farthest} blocks away");
        }
        left.push(now.len());
        last = now;
    }
    assert_eq!(left[100], 6, "not all at once");
    assert_eq!(left.last(), Some(&0), "all are gone");
    left.dedup();
    assert!(left.len() > 3, "one after another: {left:?}");
}

#[test]
fn a_bird_calls_now_and_then_as_it_sits_and_never_as_it_flies() {
    // game-mechanics/BIRDS.md, Calls: a chance of 1 in 8 in each second.
    let (mut app, _) = app_without_others(NOON, &[(0, 0), (13, 0), (0, 13)], FAR_OFF);
    let flock: Vec<Entity> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| (x, z)))
        .map(|(x, z)| put_bird(&mut app, &ROBIN, on_the_tree(x, z)))
        .collect();
    let (mut sat, mut flew, mut calls) = (0, 0, 0);
    // Not so long that a new group of animals comes.
    for _ in 0..4700 {
        app.world_mut()
            .resource_mut::<Messages<CreatureDid>>()
            .clear();
        app.update();
        let sitting: Vec<Vec3> = flock
            .iter()
            .filter(|&&bird| sits(&app, bird))
            .filter_map(|&bird| feet(&app, bird))
            .collect();
        sat += sitting.len();
        flew += flock.len() - sitting.len();
        let mut sounds = app.world_mut().resource_mut::<Messages<CreatureDid>>();
        for sound in sounds.drain() {
            assert_eq!((sound.kind, sound.event), (ROBIN.id, CreatureEvent::Call));
            let from = |at: &Vec3| sound.at.distance(*at) < 0.5;
            assert!(sitting.iter().any(from), "from where one sits");
            calls += 1;
        }
    }
    assert!(flew > 1000, "they flew for {flew} ticks");
    let expected = sat / (8 * 20);
    assert!(
        calls > expected / 2 && calls < expected * 2,
        "{calls} calls, about {expected} are due"
    );
}

#[test]
fn a_bird_tells_that_it_is_hurt_or_killed() {
    // specification/BIRDS.md, What the player hears.
    let (mut app, _) = app_without_others(NOON, &[(0, 0)], FAR_OFF);
    let bird = put_bird(&mut app, &SPARROW, on_the_tree(0, 0));
    for (left, event) in [(1.0, CreatureEvent::Hurt), (0.0, CreatureEvent::Death)] {
        if let Some(mut health) = app.world_mut().get_mut::<Health>(bird) {
            health.points = left;
        }
        app.world_mut()
            .resource_mut::<Messages<CreatureDid>>()
            .clear();
        app.update();
        let mut sounds = app.world_mut().resource_mut::<Messages<CreatureDid>>();
        let heard: Vec<_> = sounds.drain().map(|it| (it.kind, it.event)).collect();
        assert_eq!(heard, [(SPARROW.id, event)]);
    }
}

#[test]
fn a_killed_bird_falls_and_drops_nothing() {
    // specification/BIRDS.md, The birds.
    let (mut app, _) = app_without_others(NOON, &[(0, 0)], FAR_OFF);
    let bird = put_bird(&mut app, &SPARROW, on_the_tree(0, 0));
    app.world_mut().entity_mut(bird).insert(Health::of(0.0));
    for _ in 0..60 {
        app.update();
    }
    assert!(feet(&app, bird).is_none(), "it is gone");
    assert!(app.world().resource::<Meadow>().lying_items().is_empty());
}

#[test]
fn a_bird_of_a_save_is_back_in_its_tree_and_goes_on() {
    // specification/BIRDS.md: birds are saved with the world.
    let (mut app, _) = app_without_others(NOON, &[(0, 0), (9, 0)], FAR_OFF);
    let seat = on_the_tree(0, 0);
    app.insert_resource(SavedCreatures {
        creatures: vec![SavedCreature {
            kind: BLACKBIRD.id.to_owned(),
            young: false,
            feet: seat,
            yaw: 1.0,
            health: 1.0,
            burning: default(),
            home: seat.xz(),
        }],
        settled: Vec::new(),
    });
    use bevy::ecs::system::RunSystemOnce;
    let back = app
        .world_mut()
        .run_system_once(crate::creatures::saved::bring_back);
    assert!(back.is_ok());
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(birds(&mut app), [(BLACKBIRD.id, seat)]);
    for _ in 0..600 {
        app.update();
    }
    assert_ne!(birds(&mut app), [(BLACKBIRD.id, seat)], "it flew on");
    assert_eq!(birds(&mut app).len(), 1);
}

/// A test app just before a dusk in which the time goes on, with nine players
/// far from each other, each among trees.
fn app_at_dusk(seed: u64) -> (App, Vec<Vec3>) {
    let places: Vec<(i32, i32)> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| (x * 200, z * 200)))
        .collect();
    let (mut app, first) = app_without_others(DUSK - 2, &[], Vec3::ZERO);
    app.world_mut().despawn(first);
    app.world_mut().resource_mut::<Meadow>().loaded = 300;
    let settled = app.world().resource::<Meadow>().settled_chunks();
    app.world_mut().resource_mut::<Appearing>().settle(settled);
    let mut players = Vec::new();
    for (x, z) in places {
        for (dx, dz) in (-2..=2).flat_map(|dx| (-2..=2).map(move |dz| (dx, dz))) {
            plant(&mut app, x + dx * 12, z + dz * 12);
        }
        let player = Vec3::new(x as f32 + 0.5, 65.0, z as f32 + 0.5);
        app.world_mut().spawn(Body::at(player, 0.0));
        players.push(player);
    }
    app.insert_resource(CreatureDraws::of(WorldSeed::chosen(seed)));
    app.add_systems(FixedUpdate, |mut time: ResMut<PlayTime>| time.ticks += 1);
    (app, players)
}

/// How many of `birds` are nearer to each of `players` than to the others.
fn birds_of_each(birds: &[(&'static str, Vec3)], players: &[Vec3]) -> Vec<usize> {
    let near = |player: &Vec3| {
        let near = birds.iter().filter(|(_, at)| at.distance(*player) < 100.0);
        near.count()
    };
    players.iter().map(near).collect()
}

#[test]
fn an_owl_comes_at_about_one_dusk_in_four_and_never_two() {
    // game-mechanics/BIRDS.md, Appearing and leaving.
    let mut came = 0;
    for seed in 0..6 {
        let (mut app, players) = app_at_dusk(seed);
        for _ in 0..2010 {
            app.update();
        }
        let owls = birds(&mut app);
        assert!(owls.iter().all(|(kind, _)| *kind == OWL.id), "{owls:?}");
        let of_each = birds_of_each(&owls, &players);
        assert!(of_each.iter().all(|&owls| owls <= 1), "{of_each:?}");
        came += owls.len();
    }
    // 54 chances of 1 in 4.
    assert!((6..=22).contains(&came), "about 13 are due: {came}");
}

#[test]
fn an_owl_comes_in_a_tree_16_to_64_blocks_away() {
    // game-mechanics/BIRDS.md, Appearing and leaving.
    let (mut app, players) = app_at_dusk(1);
    let (mut before, mut came) = (0, 0);
    for _ in 0..2010 {
        app.update();
        let owls = birds(&mut app);
        if owls.len() > before {
            let (_, seat) = owls[owls.len() - 1];
            assert!(is_on_leaves(app.world().resource::<Meadow>(), seat));
            let apart = |player: &Vec3| (16.0..=64.0).contains(&seat.distance(*player));
            assert!(players.iter().any(apart), "{seat}");
            came += 1;
        }
        before = owls.len();
    }
    assert!(came > 0, "one came");
}

#[test]
fn no_owl_comes_where_one_is_near() {
    // game-mechanics/BIRDS.md, Appearing and leaving.
    for seed in 0..3 {
        let (mut app, players) = app_at_dusk(seed);
        for player in &players {
            let seat = *player + Vec3::new(24.0, 6.0, 24.0);
            app.world_mut().spawn(creature(&OWL, false, seat, 0.0));
        }
        for _ in 0..2010 {
            app.update();
        }
        let of_each = birds_of_each(&birds(&mut app), &players);
        assert_eq!(of_each, [1; 9], "seed {seed}");
    }
}

#[test]
fn an_owl_is_about_all_night_hoots_as_it_sits_and_leaves_at_dawn() {
    // specification/BIRDS.md; game-mechanics/BIRDS.md, Calls: 1 in 16 in each
    // second.
    let player = Vec3::new(0.5, 65.0, 30.5);
    let (mut app, _) = app_at(18_000, &[(0, 0), (12, 0)], player);
    let owl = put_bird(&mut app, &OWL, on_the_tree(0, 0));
    let (mut sat, mut hoots, mut flew) = (0, 0, 0);
    for _ in 0..4700 {
        app.world_mut()
            .resource_mut::<Messages<CreatureDid>>()
            .clear();
        app.update();
        let sits = sits(&app, owl);
        let mut sounds = app.world_mut().resource_mut::<Messages<CreatureDid>>();
        let heard = sounds.drain().filter(|sound| sound.kind == OWL.id).count();
        assert!(sits || heard == 0, "it flies");
        sat += usize::from(sits);
        flew += usize::from(!sits);
        hoots += heard;
    }
    assert!(flew > 50, "it flies from tree to tree");
    let expected = sat / (16 * 20);
    assert!(
        hoots > expected / 3 && hoots < expected * 5 / 3,
        "{hoots} hoots, about {expected} are due"
    );
    set_time(&mut app, DAWN);
    app.add_systems(FixedUpdate, |mut time: ResMut<PlayTime>| time.ticks += 1);
    // The day birds that come meanwhile are no owls.
    watch(&mut app, owl, 2400);
    assert!(feet(&app, owl).is_none(), "it is gone by day");
}

/// The script of the base game with `right` in it replaced by `wrong`.
fn script_with(right: &str, wrong: &str) -> BirdScript {
    let (name, source) = crate::assets::built_in::BuiltIn::BIRDS_SCRIPT;
    assert!(source.contains(right), "the script says `{right}`");
    BirdScript::of(name, &source.replacen(right, wrong, 1))
}

#[test]
fn birds_live_as_the_script_says() {
    // AGENTS.md rule 62: nothing of this is held in the code besides.
    let player = Vec3::new(0.5, 65.0, 0.5);
    let (mut app, _) = app_at(DAWN, &a_wood(), player);
    app.insert_non_send(script_with("ENOUGH_BY_DAY = 8", "ENOUGH_BY_DAY = 3"));
    watch(&mut app, Entity::PLACEHOLDER, 600);
    assert_eq!(birds(&mut app).len(), 3);

    for (shy, flies) in [("SHY = 4", false), ("SHY = 7", true)] {
        let seat = on_the_tree(0, 0);
        let (mut app, player) = app_at(NOON, &[(0, 0), (12, 0)], FAR_OFF);
        app.insert_non_send(script_with("SHY = 4", shy));
        let bird = put_bird(&mut app, &ROBIN, seat);
        app.world_mut()
            .entity_mut(player)
            .insert(Body::at(seat - Vec3::X * 6.0, 0.0));
        watch(&mut app, bird, 10);
        assert_eq!(feet(&app, bird) != Some(seat), flies, "{shy}");
    }
}

#[test]
fn birds_stay_where_they_are_once_the_script_fails_and_the_player_reads_it_once() {
    // AGENTS.md rules 28 and 35.
    let seat = on_the_tree(0, 0);
    for (function, tick, stays) in [
        ("rules", DAWN, true),
        ("sits", NOON, true),
        ("moves_on", NOON, true),
        ("day_bird", DAWN, true),
        // Nothing asks for an owl at dawn.
        ("owl", DAWN, false),
    ] {
        // By day others would come before the function fails, but not in trees as
        // near to the player as these.
        let player = Vec3::new(0.5, 65.0, if tick == DAWN { 30.5 } else { 12.5 });
        let (mut app, _) = app_at(tick, &[(0, 0), (5, 0)], player);
        app.init_resource::<MessageLog>();
        let right = format!("function {function}(");
        let wrong = format!("function {function}() error('broken') end function unused(");
        app.insert_non_send(script_with(&right, &wrong));
        app.world_mut().spawn(creature(&ROBIN, false, seat, 0.0));
        watch(&mut app, Entity::PLACEHOLDER, 600);
        let mut all = app.world_mut().query::<(&Creature, &CreatureBody)>();
        let there: Vec<Vec3> = all.iter(app.world()).map(|(_, body)| body.feet).collect();
        if stays {
            assert_eq!(there, [seat], "{function}");
        } else {
            assert!(there.len() > 1, "{function}: others come");
        }
        let log = app.world().resource::<MessageLog>();
        let told = log.messages().filter(|it| it.text.contains("broken"));
        assert_eq!(told.count(), usize::from(stays), "{function}");
    }
}

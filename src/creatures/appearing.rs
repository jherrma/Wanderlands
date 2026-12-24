//! Creatures appear (`specification/MOBS.md`, Where and when creatures
//! appear; `game-mechanics/CREATURES.md`, Creatures: appearing and vanishing,
//! Hostile creatures: spawn limits, Friendly creatures and wolves).
//!
//! Friendly creatures and wolves come in groups, on land that is made for the
//! first time and near a player as time passes. Hostile creatures come one at
//! a time and by chance, in the dark around a player, up to the limit of the
//! difficulty.
//!
//! Each chunk gets its creatures once, however often it is unloaded and
//! loaded again: which ones had theirs is saved with the world. A world saved
//! before creatures were gets them when it is next entered.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::body::{CreatureBody, CreatureBox};
use super::draws::{CreatureDraws, Draws};
use super::ground::CreatureWorld;
use super::kinds::{CreatureKind, KINDS, Nature, kind};
use super::places::{in_the_sea, is_dark, on_full_ground, on_the_land};
use super::{Creature, creature};
use crate::day_night::PlayTime;
use crate::difficulty::Difficulty;
use crate::light::open_sky_level;
use crate::player::movement::Body;
use crate::save::OpenWorld;
use crate::tick::TICKS_PER_SECOND;
use crate::world::block_world::CHUNK_WIDTH;
use crate::worldgen::terrain::Terrain;
use crate::worldgen::{Biome, Tuning, WorldSeed};

/// One chunk in this many gets a group when it is first made.
const CHUNKS_FOR_A_GROUP: u32 = 8;
/// The least and the most creatures of a group on the land, and of fish.
const GROUP: (u32, u32) = (2, 4);
const FISH_GROUP: (u32, u32) = (2, 8);
/// One in this many friendly creatures that appear in the wild is young.
const YOUNG_ONE_IN: u32 = 16;
/// The ticks after which a new group may appear near a player: 4 minutes.
const NEW_GROUP_TICKS: u32 = 4 * 60 * TICKS_PER_SECOND as u32;
/// With this many friendly creatures around a player no new group appears.
const ENOUGH_FRIENDLY: usize = 16;
/// Creatures appear farther than this from every player.
const TOO_NEAR: f32 = 24.0;
// The light of a torch in the player's hand counts as that of a placed one
// (`specification/PLAYER.md`, Light in hand), but no light reaches as far as
// creatures appear, so it is not asked for here.
const _: () = assert!(TOO_NEAR > crate::light::BRIGHTEST as f32);
/// Around a player means within this many blocks of them.
pub(super) const AROUND: f32 = 128.0;

/// How many newly made chunks one tick looks at, so that entering a world
/// holds up no frame. No rule of the game: every chunk gets its turn.
const CHUNKS_IN_A_TICK: usize = 8;
/// How many random columns of a chunk are tried for each creature of a
/// group, and how many chunks, one each tick, for a new group near a player.
/// No rules of the game: they end the search where hardly any place fits.
const COLUMNS_TRIED: u32 = 16;
const CHUNKS_TRIED: u32 = 64;
/// How many random columns, one each tick, are tried for a hostile creature
/// that is due. No rule of the game either.
const HOSTILE_COLUMNS_TRIED: u32 = 64;

/// The most hostile creatures around a player on `difficulty`
/// (`game-mechanics/CREATURES.md`, Hostile creatures: spawn limits).
pub fn most_hostile(difficulty: Difficulty) -> usize {
    match difficulty {
        Difficulty::Peaceful => 0,
        Difficulty::Easy => 8,
        Difficulty::Medium => 16,
        Difficulty::Hard => 32,
    }
}

/// Whether a hostile creature falls due for a player in this tick on
/// `difficulty`. The chance of a second is spread over its ticks, so that one
/// comes at any moment.
fn falls_due(difficulty: Difficulty, draws: &mut Draws) -> bool {
    let one_in_each_second = match difficulty {
        Difficulty::Peaceful => return false,
        Difficulty::Easy => 12,
        Difficulty::Medium => 10,
        Difficulty::Hard => 8,
    };
    draws.one_in(one_in_each_second * TICKS_PER_SECOND as u32)
}

/// The difficulty of the world the player is in; that of a world made
/// without a choice where none is open.
pub(super) fn difficulty_of(world: Option<&OpenWorld>) -> Difficulty {
    world.map_or_else(
        || crate::save::NewWorldSettings::default().difficulty,
        |world| world.difficulty,
    )
}

/// How the search for creatures that are to appear stands.
#[derive(Resource, Debug, Default)]
pub struct Appearing {
    /// What the land is made from.
    land: Option<(WorldSeed, Tuning)>,
    /// The chunks that had their chance of a group.
    settled: HashSet<IVec2>,
    /// The ticks since a new group was last due.
    waited: u32,
    /// How many chunks may still be tried for the new group now due.
    tries: u32,
    /// The players for whom a hostile creature is due, each with how many
    /// columns may still be tried for it.
    hostile_due: HashMap<Entity, u32>,
}

impl Appearing {
    /// The chunks that had their chance of a group, row by row.
    pub(super) fn settled(&self) -> Vec<IVec2> {
        let mut settled: Vec<IVec2> = self.settled.iter().copied().collect();
        settled.sort_by_key(|chunk| (chunk.y, chunk.x));
        settled
    }

    /// `chunks` had their chance of a group before the world was saved.
    pub(super) fn settle(&mut self, chunks: impl IntoIterator<Item = IVec2>) {
        self.settled.extend(chunks);
    }
}

thread_local! {
    /// The land this thread told the biome of a column of last, which keeps
    /// what it worked out about the columns around it. It holds only what
    /// follows from the seed and the tuning, so it changes no answer.
    static KEPT: Cell<Option<Terrain>> = const { Cell::new(None) };
}

/// The biome of `column` in the land made from `seed` and `tuning`.
fn biome_at((seed, tuning): (WorldSeed, Tuning), column: IVec2) -> Biome {
    let land = KEPT
        .take()
        .filter(|land| land.is_of(seed, tuning))
        .unwrap_or_else(|| Terrain::tuned(seed, tuning));
    let biome = land.biome(column);
    KEPT.set(Some(land));
    biome
}

/// A random column of `chunk`.
fn column_in(chunk: IVec2, draws: &mut Draws) -> IVec2 {
    let across = CHUNK_WIDTH.unsigned_abs();
    let within = IVec2::new(draws.below(across) as i32, draws.below(across) as i32);
    chunk * CHUNK_WIDTH + within
}

/// A creature that appears: its kind, whether it is young, and its body.
type Newcomer = (&'static CreatureKind, bool, CreatureBody);

/// A group of one kind for `chunk`, whose biomes `biome` gives: the kind is
/// one that lives in the biome of a random column, and every creature of it
/// has a place in the chunk that suits it, apart from the creatures that fill
/// `others`, and that `allowed` lets through.
/// Fewer than drawn, or none, where the chunk has too few such places.
pub fn group_in(
    world: &impl CreatureWorld,
    biome: impl Fn(IVec2) -> Biome,
    chunk: IVec2,
    draws: &mut Draws,
    others: &[CreatureBox],
    allowed: impl Fn(Vec3) -> bool,
) -> Vec<Newcomer> {
    let home = biome(column_in(chunk, draws));
    let suited: Vec<&'static CreatureKind> = KINDS
        .iter()
        .filter(|kind| kind.home.contains(&home))
        .collect();
    let Some(kind) = draws.pick(&suited) else {
        return Vec::new();
    };
    let count = draws.between(if kind.swims { FISH_GROUP } else { GROUP });
    let mut group: Vec<Newcomer> = Vec::new();
    for _ in 0..count {
        let young = kind.nature == Nature::Friendly && draws.one_in(YOUNG_ONE_IN);
        let form = kind.form(young);
        for _ in 0..COLUMNS_TRIED {
            let column = column_in(chunk, draws);
            if !kind.home.contains(&biome(column)) {
                continue;
            }
            let body = if kind.swims {
                in_the_sea(world, form, column, draws)
            } else {
                on_the_land(world, form, column, draws)
            };
            let apart = |body: &CreatureBody| {
                let own = group.iter().map(|(_, _, body)| body.hit_box().around());
                is_apart(body, own.chain(others.iter().copied()))
            };
            if let Some(body) = body.filter(|body| allowed(body.feet) && apart(body)) {
                group.push((kind, young, body));
                break;
            }
        }
    }
    group
}

/// Whether `body` reaches into none of `others`.
fn is_apart(body: &CreatureBody, mut others: impl Iterator<Item = CreatureBox>) -> bool {
    let area = body.hit_box().around();
    others.all(|other| (0..3).any(|i| area.min[i] >= other.max[i] || area.max[i] <= other.min[i]))
}

fn spawn(commands: &mut Commands, (kind, young, body): Newcomer) {
    commands.spawn(creature(kind, young, body.feet, body.yaw));
}

/// Whether `place` is farther than [`TOO_NEAR`] from every player.
fn far_from_all(place: Vec3, players: &[Vec3]) -> bool {
    players
        .iter()
        .all(|player| player.distance_squared(place) > TOO_NEAR * TOO_NEAR)
}

/// Whether `place` is around the player at `player`.
fn around(player: Vec3, place: Vec3) -> bool {
    player.distance_squared(place) <= AROUND * AROUND
}

/// Friendly creatures and wolves appear: on each chunk made for the first
/// time, and near a player as time passes. The debug world generation tool
/// makes the land again with other inputs: its creatures go with it.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn groups_appear<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    draws: Option<ResMut<CreatureDraws>>,
    mut appearing: ResMut<Appearing>,
    players: Query<&Body>,
    creatures: Query<(Entity, &Creature, &CreatureBody)>,
) {
    let Some(mut draws) = draws else { return };
    let land = world.land();
    if appearing.land.is_some_and(|known| known != land) {
        for (creature, ..) in &creatures {
            commands.entity(creature).despawn();
        }
        *appearing = Appearing::default();
        return;
    }
    appearing.land = Some(land);
    let biome = |column| biome_at(land, column);
    let taken: Vec<CreatureBox> = creatures
        .iter()
        .map(|(_, _, body)| body.hit_box().around())
        .collect();
    let chunks = world.settled_chunks();
    let new: Vec<IVec2> = chunks
        .iter()
        .copied()
        .filter(|chunk| !appearing.settled.contains(chunk))
        .take(CHUNKS_IN_A_TICK)
        .collect();
    for chunk in new {
        appearing.settled.insert(chunk);
        let mut draws = Draws::at(draws.seed, "creatures/new_land", chunk);
        if draws.one_in(CHUNKS_FOR_A_GROUP) {
            for newcomer in group_in(&*world, biome, chunk, &mut draws, &taken, |_| true) {
                spawn(&mut commands, newcomer);
            }
        }
    }

    appearing.waited += 1;
    if appearing.waited >= NEW_GROUP_TICKS {
        appearing.waited = 0;
        appearing.tries = CHUNKS_TRIED;
    }
    if appearing.tries == 0 {
        return;
    }
    appearing.tries -= 1;
    let players: Vec<Vec3> = players.iter().map(|body| body.feet).collect();
    let draws = &mut draws.over_time;
    let few_near = |player: Vec3| {
        let friendly = creatures.iter().filter(|(_, creature, body)| {
            kind(creature.kind).is_some_and(|kind| kind.nature == Nature::Friendly)
                && around(player, body.feet)
        });
        friendly.count() < ENOUGH_FRIENDLY
    };
    let lonely: Vec<Vec3> = players.iter().copied().filter(|&at| few_near(at)).collect();
    let (Some(player), Some(chunk)) = (draws.pick(&lonely), draws.pick(&chunks)) else {
        return;
    };
    let group = group_in(&*world, biome, chunk, draws, &taken, |place| {
        far_from_all(place, &players) && around(player, place)
    });
    if !group.is_empty() {
        appearing.tries = 0;
    }
    for newcomer in group {
        spawn(&mut commands, newcomer);
    }
}

/// Hostile creatures appear in the dark: now and then one falls due for a
/// player with fewer around them than the limit. One random column is tried for
/// it at each tick until a place is found; with none after
/// [`HOSTILE_COLUMNS_TRIED`] it does not appear.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn hostile_appear<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    open: Option<Res<OpenWorld>>,
    time: Option<Res<PlayTime>>,
    draws: Option<ResMut<CreatureDraws>>,
    mut appearing: ResMut<Appearing>,
    players: Query<(Entity, &Body)>,
    creatures: Query<(&Creature, &CreatureBody)>,
) {
    let Some(mut draws) = draws else { return };
    let difficulty = difficulty_of(open.as_deref());
    let most = most_hostile(difficulty);
    if most == 0 {
        appearing.hostile_due.clear();
        return;
    }
    let open_sky = open_sky_level(time.map_or(0, |time| time.time_of_day()));
    let (seekers, players): (Vec<Entity>, Vec<Vec3>) = players
        .iter()
        .map(|(entity, body)| (entity, body.feet))
        .unzip();
    let mut hostile: Vec<Vec3> = creatures
        .iter()
        .filter(|(creature, _)| super::is_hostile(creature))
        .map(|(_, body)| body.feet)
        .collect();
    let kinds: Vec<&'static CreatureKind> = KINDS
        .iter()
        .filter(|kind| kind.nature == Nature::Hostile)
        .collect();
    let mut chunks = None;
    for (seeker, &player) in seekers.into_iter().zip(&players) {
        let full = |hostile: &[Vec3], player: Vec3| {
            hostile.iter().filter(|&&at| around(player, at)).count() >= most
        };
        let draws = &mut draws.hostile;
        let falls_due = falls_due(difficulty, draws);
        if full(&hostile, player) {
            appearing.hostile_due.remove(&seeker);
            continue;
        }
        if falls_due {
            let tries = HOSTILE_COLUMNS_TRIED;
            appearing.hostile_due.insert(seeker, tries);
        }
        let Some(tries) = appearing.hostile_due.get_mut(&seeker) else {
            continue;
        };
        *tries -= 1;
        if *tries == 0 {
            appearing.hostile_due.remove(&seeker);
        }
        let chunks = chunks.get_or_insert_with(|| world.settled_chunks());
        let (Some(chunk), Some(kind)) = (draws.pick(chunks), draws.pick(&kinds)) else {
            return;
        };
        let column = column_in(chunk, draws);
        let Some(body) = on_full_ground(&*world, kind.grown, column, draws) else {
            continue;
        };
        let place = body.feet;
        let allowed = around(player, place)
            && far_from_all(place, &players)
            && is_apart(
                &body,
                creatures.iter().map(|(_, other)| other.hit_box().around()),
            )
            && !players
                .iter()
                .any(|&other| around(other, place) && full(&hostile, other));
        // The light last: it takes the longest to work out.
        if allowed && is_dark(world.light_at(place.floor().as_ivec3()), open_sky) {
            appearing.hostile_due.remove(&seeker);
            hostile.push(place);
            spawn(&mut commands, (kind, false, body));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::creatures::kinds::{COW, GLOOMER};
    use crate::creatures::tests::{Meadow, app_in, creatures, put};
    use crate::creatures::wandering::Home;
    use crate::light::place::PlaceLight;
    use crate::world::streaming::MadeWorld;

    /// The groups of many draws in a flat meadow whose land is all `biome`.
    fn groups_of(biome: Biome) -> Vec<Vec<Newcomer>> {
        let world = Meadow::default();
        let mut draws = Draws::named(WorldSeed::chosen(3), "test");
        (0..150)
            .map(|_| group_in(&world, |_| biome, IVec2::ZERO, &mut draws, &[], |_| true))
            .collect()
    }

    #[test]
    fn each_biome_has_the_animals_that_live_there() {
        // specification/BIOMES.md, The MVP biomes; specification/MOBS.md, The
        // MVP creatures. No creature is named for the desert and the conifer
        // forest, and the meadow has no sea for fish.
        let expected: [(Biome, &[&str]); 6] = [
            (Biome::Plains, &["chicken", "cow", "horse", "pig", "sheep"]),
            (Biome::Forest, &["chicken", "cow", "pig", "wolf"]),
            (Biome::Mountains, &["sheep", "wolf"]),
            (Biome::Desert, &[]),
            (Biome::ConiferForest, &[]),
            (Biome::Ocean, &[]),
        ];
        for (biome, kinds) in expected {
            let found: BTreeSet<&str> = groups_of(biome)
                .iter()
                .flatten()
                .filter_map(|(kind, ..)| kind.id.rsplit(':').next())
                .collect();
            assert_eq!(found.into_iter().collect::<Vec<_>>(), kinds, "{biome:?}");
        }
    }

    #[test]
    fn a_group_is_two_to_four_of_one_kind_standing_apart() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves.
        let groups = groups_of(Biome::Forest);
        let sizes: BTreeSet<usize> = groups.iter().map(Vec::len).collect();
        assert_eq!(sizes, BTreeSet::from([2, 3, 4]));
        for group in groups {
            assert!(group.iter().all(|(kind, ..)| kind.id == group[0].0.id));
            for (at, (_, _, body)) in group.iter().enumerate() {
                let others = group[at + 1..].iter().map(|(_, _, b)| b.hit_box().around());
                assert!(is_apart(body, others));
            }
        }
    }

    #[test]
    fn some_friendly_creatures_that_appear_are_young_and_no_wolf_is() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves: 1 in 16.
        let all: Vec<Newcomer> = groups_of(Biome::Forest).into_iter().flatten().collect();
        let (wolves, friendly): (Vec<_>, Vec<_>) = all
            .iter()
            .partition(|(kind, ..)| kind.nature == Nature::Neutral);
        assert!(!wolves.is_empty() && wolves.iter().all(|(_, young, _)| !young));
        let young = friendly.iter().filter(|(_, young, _)| *young).count();
        let expected = friendly.len() / 16;
        assert!(
            young > expected / 3 && young < expected * 3,
            "{young} of {} are young",
            friendly.len()
        );
    }

    /// A player in `app`, standing in the middle of the meadow.
    fn put_player(app: &mut App) -> Vec3 {
        let feet = Vec3::new(0.5, 65.0, 0.5);
        app.world_mut().spawn(Body::at(feet, 0.0));
        feet
    }

    fn places(app: &mut App) -> Vec<Vec3> {
        let mut bodies = app.world_mut().query::<&CreatureBody>();
        bodies.iter(app.world()).map(|body| body.feet).collect()
    }

    /// Lets `ticks` ticks pass.
    fn wait(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    #[test]
    fn land_gets_its_animals_once_however_often_it_is_loaded() {
        // specification/MOBS.md: placed when a part of the land is first
        // made. On peaceful too: friendly creatures follow no difficulty.
        let mut app = app_in(Meadow::default(), Difficulty::Peaceful);
        wait(&mut app, 10);
        let settled = app.world().resource::<Meadow>().settled_chunks().len();
        assert_eq!(app.world().resource::<Appearing>().settled.len(), settled);
        let before = creatures(&mut app);
        assert!(before > 0, "one chunk in 8 has a group");
        app.world_mut().resource_mut::<Meadow>().loaded = 0;
        wait(&mut app, 5);
        assert_eq!(creatures(&mut app), before, "they do not vanish");
        app.world_mut().resource_mut::<Meadow>().loaded = 64;
        wait(&mut app, 10);
        assert_eq!(creatures(&mut app), before, "and no more come");
    }

    /// An app whose land has had its animals and lost them all, with a player,
    /// one tick before a new group is due. The land reaches 32 blocks from
    /// the player to each side, so that much of it is too near.
    fn app_before_a_new_group() -> (App, Vec3) {
        let mut meadow = Meadow::default();
        meadow.loaded = 48;
        let mut app = app_in(meadow, Difficulty::Peaceful);
        wait(&mut app, 10);
        let all: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<Creature>>()
            .iter(app.world())
            .collect();
        for creature in all {
            app.world_mut().despawn(creature);
        }
        let player = put_player(&mut app);
        app.world_mut().resource_mut::<Appearing>().waited = NEW_GROUP_TICKS - 1;
        (app, player)
    }

    #[test]
    fn a_new_group_comes_near_a_player_but_not_too_near() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves,
        // Appearing: every 4 minutes, no nearer than 24 blocks.
        let (mut app, player) = app_before_a_new_group();
        wait(&mut app, CHUNKS_TRIED);
        let first = places(&mut app).len();
        assert!((1..=4).contains(&first), "{first} came");
        for _ in 0..8 {
            app.world_mut().resource_mut::<Appearing>().waited = NEW_GROUP_TICKS - 1;
            wait(&mut app, CHUNKS_TRIED);
        }
        // Where each came, as they wander afterwards.
        let mut homes = app.world_mut().query::<&Home>();
        let homes: Vec<Vec2> = homes.iter(app.world()).map(|home| home.0).collect();
        assert!(homes.len() > first, "and more come after them");
        for home in homes {
            let apart = home.distance(player.xz());
            assert!(apart > 24.0 && apart <= 128.0, "{apart} blocks away");
        }
    }

    #[test]
    fn no_new_group_comes_where_sixteen_friendly_creatures_are() {
        let (mut app, _) = app_before_a_new_group();
        for x in 0..16 {
            put(&mut app, &COW, Vec3::new(x as f32 * 2.0, 65.0, 8.5));
        }
        wait(&mut app, CHUNKS_TRIED);
        assert_eq!(creatures(&mut app), 16);
    }

    /// A test app at night on `difficulty` in a meadow lit by `light`, and
    /// where a player stands in it.
    fn app_at_night(difficulty: Difficulty, light: PlaceLight) -> (App, Vec3) {
        let mut app = app_in(Meadow::lit(light), difficulty);
        app.world_mut().resource_mut::<PlayTime>().start = 18_000;
        let player = put_player(&mut app);
        (app, player)
    }

    /// The hostile creatures that appear during `ticks` ticks: when, and where.
    fn appear(app: &mut App, ticks: u32) -> Vec<(u32, Vec3)> {
        let mut known: BTreeSet<Entity> = BTreeSet::new();
        let mut appeared = Vec::new();
        for tick in 0..=ticks {
            let mut found = app
                .world_mut()
                .query::<(Entity, &Creature, &CreatureBody)>();
            for (entity, creature, body) in found.iter(app.world()) {
                let new = crate::creatures::is_hostile(creature) && known.insert(entity);
                if new && tick > 0 {
                    appeared.push((tick, body.feet));
                }
            }
            app.update();
        }
        appeared
    }

    #[test]
    fn hostile_creatures_come_in_the_dark_now_and_then_and_one_at_a_time() {
        // game-mechanics/CREATURES.md, Creatures: appearing and vanishing: 1 in
        // 8 in each second on hard, never within 24 blocks, only within 128.
        let (mut app, player) = app_at_night(Difficulty::Hard, PlaceLight::DARK);
        let appeared = appear(&mut app, 200 * TICKS_PER_SECOND as u32);
        let count = appeared.len();
        assert!((13..=40).contains(&count), "about 25 come: {count}");
        let mut waits: Vec<u32> = appeared.windows(2).map(|two| two[1].0 - two[0].0).collect();
        waits.sort_unstable();
        assert!(waits.first() > Some(&0), "never two at once");
        let (shortest, longest) = (waits.first(), waits.last());
        assert!(
            longest > shortest.map(|wait| wait * 4).as_ref(),
            "at random moments: {waits:?}"
        );
        for (_, place) in appeared {
            let apart = place.distance(player);
            assert!(apart > 24.0 && apart <= 128.0, "{apart} blocks away");
        }
    }

    #[test]
    fn hostile_creatures_come_a_little_more_often_on_a_harder_level() {
        // The same section: 1 in 12, 1 in 10 and 1 in 8 in each second.
        for (difficulty, one_in) in [
            (Difficulty::Easy, 12.0),
            (Difficulty::Medium, 10.0),
            (Difficulty::Hard, 8.0),
        ] {
            let mut draws = Draws::named(WorldSeed::chosen(5), "test/chance");
            let seconds = 20_000;
            let ticks = 0..seconds * TICKS_PER_SECOND as u32;
            let due = ticks.filter(|_| falls_due(difficulty, &mut draws)).count();
            let found = f64::from(seconds) / due as f64;
            assert!(
                (found - one_in).abs() < 0.6,
                "{difficulty:?}: one in {found} seconds"
            );
        }
    }

    #[test]
    fn no_more_hostile_creatures_come_than_the_difficulty_allows() {
        // game-mechanics/CREATURES.md, Hostile creatures: spawn limits; none
        // on peaceful.
        for (difficulty, most) in [
            (Difficulty::Peaceful, 0),
            (Difficulty::Easy, 8),
            (Difficulty::Medium, 16),
            (Difficulty::Hard, 32),
        ] {
            let (mut app, _) = app_at_night(difficulty, PlaceLight::DARK);
            // All but one of the limit are there, near enough to the player
            // that they do not vanish.
            for i in 1..most {
                let (x, z) = (i % 8 * 2 - 8, i / 8 * 2 - 28);
                put(&mut app, &GLOOMER, Vec3::new(x as f32, 65.0, z as f32));
            }
            let mut found = 0;
            for _ in 0..80 * TICKS_PER_SECOND as u32 {
                app.update();
                let mut kinds = app.world_mut().query::<&Creature>();
                let there = kinds.iter(app.world());
                let hostile = there.filter(|creature| crate::creatures::is_hostile(creature));
                found = found.max(hostile.count());
            }
            assert_eq!(found, most as usize, "the most at once on {difficulty:?}");
        }
    }

    #[test]
    fn no_hostile_creature_comes_where_it_is_too_bright_or_a_block_gives_light() {
        // Issue #222: even where the light there is 7 or less.
        for (light, comes) in [
            (PlaceLight::DARK, true),
            (
                PlaceLight {
                    sky_by_day: 0,
                    blocks: 1,
                },
                false,
            ),
        ] {
            let (mut app, _) = app_at_night(Difficulty::Hard, light);
            let appeared = appear(&mut app, 60 * TICKS_PER_SECOND as u32);
            assert_eq!(!appeared.is_empty(), comes, "{light:?}");
        }
        let (mut app, _) = app_at_night(Difficulty::Hard, PlaceLight::OPEN);
        app.world_mut().resource_mut::<PlayTime>().start = 6_000;
        let appeared = appear(&mut app, 60 * TICKS_PER_SECOND as u32);
        assert!(appeared.is_empty(), "in the open by day");
    }

    #[test]
    fn the_made_world_has_animals_on_its_grass_which_is_dark_only_by_night() {
        let world = MadeWorld::new_world(WorldSeed::chosen(31));
        let chunks = world.settled_chunks();
        assert_eq!(chunks.len(), 1, "the middle one of nine");
        let mut draws = Draws::named(WorldSeed::chosen(3), "test");
        let biome = |column| biome_at(world.land(), column);
        let group = (0..20)
            .map(|_| group_in(&world, biome, chunks[0], &mut draws, &[], |_| true))
            .find(|group| !group.is_empty())
            .unwrap_or_default();
        assert!(!group.is_empty(), "the start lies in the plains");
        for (_, _, body) in group {
            let at = body.feet.floor().as_ivec3();
            let ground = BlockAccess::block_id(&world, at - IVec3::Y);
            assert!(
                ground.is_some_and(|id| id.ends_with("grass_block") || id.ends_with("sand")),
                "on {ground:?}"
            );
            let light = world.light_at(at);
            assert!(is_dark(light, open_sky_level(18_000)), "by night");
            assert!(!is_dark(light, open_sky_level(6_000)), "at noon");
        }
    }
}

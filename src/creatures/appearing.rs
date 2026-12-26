//! Creatures appear (`specification/MOBS.md`, Where and when creatures
//! appear; `game-mechanics/CREATURES.md`, Creatures: appearing and vanishing,
//! Hostile creatures: spawn limits, Friendly creatures and wolves).
//!
//! Friendly creatures and wolves come in groups, on land that is made for the
//! first time and near a player as time passes. Hostile creatures come one at
//! a time and by chance, in the dark around a player, up to the limit of the
//! difficulty. The script `data/scripts/core/appearing.lua` says which come
//! where and when ([`crate::scripting::appearing`]). Here is found out what it
//! asks, and kept which land had its creatures and for how long is searched.
//!
//! Each chunk gets its creatures once, however often it is unloaded and
//! loaded again: which ones had theirs is saved with the world. A world saved
//! before creatures were gets them when it is next entered.

use std::cell::{Cell, OnceCell};
use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::body::{CreatureBody, CreatureBox};
use super::draws::{CreatureDraws, Draws};
use super::ground::CreatureWorld;
use super::kinds::{CreatureKind, Nature, kind};
use super::places::{body_with_room, highest_block, random_floor, water_down};
use super::{Creature, creature};
use crate::blocks::family::{Family, family};
use crate::day_night::PlayTime;
use crate::difficulty::Difficulty;
use crate::light::open_sky_level;
use crate::messages::MessageLog;
use crate::player::movement::Body;
use crate::scripting::appearing::{
    AppearingRules, AppearingScript, Highest, Land, LightThere, What,
};
use crate::scripting::stopped::answer;
use crate::world::block_world::CHUNK_WIDTH;
use crate::worldgen::terrain::Terrain;
use crate::worldgen::{Biome, Tuning, WorldSeed};

/// How many newly made chunks one tick looks at, so that entering a world
/// holds up no frame. No rule of the game: every chunk gets its turn.
const CHUNKS_IN_A_TICK: usize = 8;

/// The difficulty of the world the player is in; that of a world made
/// without a choice where none is open.
pub(super) fn difficulty_of(world: Option<Res<Difficulty>>) -> Difficulty {
    world.as_deref().copied().unwrap_or_default()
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
    /// Whether the player has entered a new world, one whose land never had
    /// creatures.
    pub(super) in_new_world: bool,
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

/// A creature that appears: its kind, whether it is young, and its body.
type Newcomer = (&'static CreatureKind, bool, CreatureBody);

/// The creatures that are there, as the systems here read them.
type There<'w, 's> = Query<'w, 's, (Entity, &'static Creature, &'static CreatureBody)>;

/// What the script of appearing asks and wants, in one tick.
struct Around<'a, W> {
    world: &'a W,
    /// The biome of a column.
    biome: &'a dyn Fn(IVec2) -> Biome,
    draws: &'a mut Draws,
    rules: AppearingRules,
    /// The chunks whose blocks and light are known everywhere, once they are asked for.
    chunks: OnceCell<Vec<IVec2>>,
    players: &'a [Vec3],
    /// The nature of the creatures that are counted, and where they are.
    counted: Vec<(Nature, Vec3)>,
    /// Whether a creature that is there reaches into the box.
    is_taken: &'a dyn Fn(CreatureBox) -> bool,
    /// The light level of the open sky now.
    open_sky: u8,
    /// The places found, until a creature appears there.
    found: Vec<Option<Newcomer>>,
    /// Those that appear.
    came: Vec<Newcomer>,
}

impl<'a, W> Around<'a, W> {
    /// Around new land, where nobody is counted.
    fn new(
        world: &'a W,
        rules: AppearingRules,
        biome: &'a dyn Fn(IVec2) -> Biome,
        draws: &'a mut Draws,
        is_taken: &'a dyn Fn(CreatureBox) -> bool,
    ) -> Self {
        Self {
            world,
            biome,
            draws,
            rules,
            chunks: OnceCell::new(),
            players: &[],
            counted: Vec::new(),
            is_taken,
            open_sky: 0,
            found: Vec::new(),
            came: Vec::new(),
        }
    }

    fn feet(&self, place: usize) -> Option<Vec3> {
        let found = self.found.get(place)?.as_ref();
        found.map(|(_, _, body)| body.feet)
    }
}

impl<W: CreatureWorld> Land for Around<'_, W> {
    fn whole(&mut self, least: u32, most: u32) -> u32 {
        self.draws.between((least, most))
    }

    fn chunk(&mut self) -> Option<IVec2> {
        let chunks = self.chunks.get_or_init(|| self.world.settled_chunks());
        self.draws.pick(chunks)
    }

    fn biome(&self, column: IVec2) -> Biome {
        (self.biome)(column)
    }

    fn highest(&self, column: IVec2, below: Option<i32>) -> Option<Highest<'_>> {
        let (y, id) = highest_block(self.world, column, below)?;
        let what = match family(id) {
            Family::Leaves => What::Leaves,
            Family::Plant(_) => What::Plant,
            _ => What::Other,
        };
        Some(Highest { y, id, what })
    }

    fn water(&self, from: IVec3) -> u32 {
        water_down(self.world, from)
    }

    fn floor(&mut self, column: IVec2) -> Option<i32> {
        let rules = self.rules;
        let carries = |full, see_through| rules.carries(full, see_through);
        random_floor(self.world, column, carries, self.draws)
    }

    fn players(&self) -> usize {
        self.players.len()
    }

    fn count(&self, player: usize, nature: Nature, within: f32) -> Option<usize> {
        let player = self.players.get(player)?;
        let near = |feet: Vec3| player.distance_squared(feet) <= within * within;
        let there = self.counted.iter().copied();
        let came = self.came.iter();
        let came = came.map(|(kind, _, body)| (kind.nature, body.feet));
        let all = there.chain(came);
        Some(all.filter(|&(its, at)| its == nature && near(at)).count())
    }

    fn room(&mut self, kind: &'static CreatureKind, young: bool, at: IVec3) -> Option<usize> {
        let body = body_with_room(self.world, kind.form(young), kind.swims, at, self.draws)?;
        self.found.push(Some((kind, young, body)));
        Some(self.found.len() - 1)
    }

    fn apart(&self, player: usize, place: usize) -> Option<f64> {
        let (player, place) = (self.players.get(player)?, self.feet(place)?);
        // The root of the square as the bodies have it, exact enough that comparing it with a
        // whole number gives the same as comparing the squares.
        Some(f64::from(player.distance_squared(place)).sqrt())
    }

    fn light(&self, place: usize) -> Option<LightThere> {
        let light = self.world.light_at(self.feet(place)?.floor().as_ivec3());
        Some(LightThere {
            level: light.level(self.open_sky),
            from_blocks: light.blocks,
        })
    }

    fn appears(&mut self, place: usize) -> Option<bool> {
        let found = self.found.get_mut(place)?;
        let area = found.as_ref()?.2.hit_box().around();
        let mut came = self.came.iter();
        if came.any(|(_, _, other)| meet(area, other.hit_box().around())) || (self.is_taken)(area) {
            return Some(false);
        }
        self.came.extend(found.take());
        Some(true)
    }
}

/// Whether `one` and `other` reach into each other.
fn meet(one: CreatureBox, other: CreatureBox) -> bool {
    (0..3).all(|i| one.min[i] < other.max[i] && one.max[i] > other.min[i])
}

/// Whether one of `creatures` reaches into `area`.
fn is_taken(creatures: &There, area: CreatureBox) -> bool {
    let mut boxes = creatures.iter().map(|(_, _, body)| body.hit_box().around());
    boxes.any(|other| meet(area, other))
}

/// The natures and places of `creatures`.
fn counted(creatures: &There) -> Vec<(Nature, Vec3)> {
    let nature = |creature: &Creature| kind(creature.kind).map(|kind| kind.nature);
    let counted = creatures.iter();
    counted
        .filter_map(|(_, creature, body)| Some((nature(creature)?, body.feet)))
        .collect()
}

fn spawn(commands: &mut Commands, newcomers: Vec<Newcomer>) {
    for (kind, young, body) in newcomers {
        commands.spawn(creature(kind, young, body.feet, body.yaw));
    }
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
    mut script: NonSendMut<AppearingScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut appearing: ResMut<Appearing>,
    players: Query<&Body>,
    creatures: There,
) {
    let Some(mut draws) = draws else { return };
    let Some(rules) = answer(script.rules(), &mut messages) else {
        return;
    };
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
    let is_taken = |area| is_taken(&creatures, area);
    let chunks = world.settled_chunks();
    let new: Vec<IVec2> = chunks
        .iter()
        .copied()
        .filter(|chunk| !appearing.settled.contains(chunk))
        .take(CHUNKS_IN_A_TICK)
        .collect();
    for chunk in new {
        let mut draws = Draws::at(draws.seed, "creatures/new_land", chunk);
        let mut around = Around::new(&*world, rules, &biome, &mut draws, &is_taken);
        let asked = script.new_land(&mut around, chunk * CHUNK_WIDTH);
        if answer(asked, &mut messages).is_none() {
            // The chunk gets its creatures once the script works again.
            return;
        }
        appearing.settled.insert(chunk);
        spawn(&mut commands, around.came);
    }

    appearing.waited += 1;
    if appearing.waited >= rules.new_group_every {
        appearing.waited = 0;
        appearing.tries = rules.new_group_tries;
    }
    if appearing.tries == 0 {
        return;
    }
    appearing.tries -= 1;
    let players: Vec<Vec3> = players.iter().map(|body| body.feet).collect();
    let mut around = Around {
        chunks: OnceCell::from(chunks),
        players: &players,
        counted: counted(&creatures),
        ..Around::new(&*world, rules, &biome, &mut draws.over_time, &is_taken)
    };
    let Some(came) = answer(script.new_group(&mut around), &mut messages) else {
        return;
    };
    if came {
        appearing.tries = 0;
    }
    spawn(&mut commands, around.came);
}

/// Hostile creatures appear in the dark: now and then one falls due for a
/// player with fewer around them than the limit. The script is asked for it at
/// each tick, and tries one random column, until it came or enough were tried.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn hostile_appear<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    (difficulty, time): (Option<Res<Difficulty>>, Option<Res<PlayTime>>),
    draws: Option<ResMut<CreatureDraws>>,
    mut script: NonSendMut<AppearingScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut appearing: ResMut<Appearing>,
    players: Query<(Entity, &Body)>,
    creatures: There,
) {
    let Some(mut draws) = draws else { return };
    let Some(rules) = answer(script.rules(), &mut messages) else {
        return;
    };
    let (most, one_in) = rules.hostile(difficulty_of(difficulty));
    let due = &mut appearing.hostile_due;
    if most == 0 {
        due.clear();
        return;
    }
    let (seekers, players): (Vec<Entity>, Vec<Vec3>) = players
        .iter()
        .map(|(entity, body)| (entity, body.feet))
        .unzip();
    let biome = |column| biome_at(world.land(), column);
    let is_taken = |area| is_taken(&creatures, area);
    let mut around = Around {
        players: &players,
        counted: counted(&creatures),
        open_sky: open_sky_level(time.map_or(0, |time| time.time_of_day())),
        ..Around::new(&*world, rules, &biome, &mut draws.hostile, &is_taken)
    };
    for (at, seeker) in seekers.into_iter().enumerate() {
        let falls_due = around.draws.one_in(one_in);
        let near = around.count(at, Nature::Hostile, rules.hostile_around);
        if near >= Some(most as usize) {
            due.remove(&seeker);
            continue;
        }
        if falls_due {
            due.insert(seeker, rules.hostile_tries);
        }
        let Some(tries) = due.get_mut(&seeker) else {
            continue;
        };
        *tries -= 1;
        let was_last = *tries == 0;
        let asked = script.hostile(&mut around, at, most);
        let Some(came) = answer(asked, &mut messages) else {
            return;
        };
        if came || was_last {
            due.remove(&seeker);
        }
    }
    spawn(&mut commands, around.came);
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::creatures::kinds::{COW, GLOOMER};
    use crate::creatures::tests::{Meadow, app_in, creatures, put};
    use crate::creatures::wandering::Home;
    use crate::light::place::PlaceLight;
    use crate::messages::MessageLog;
    use crate::tick::TICKS_PER_SECOND;
    use crate::world::streaming::MadeWorld;

    fn rules_of(script: &mut AppearingScript) -> AppearingRules {
        let rules = script.rules().ok().flatten();
        assert!(rules.is_some(), "the script gives its rules");
        rules.unwrap_or_else(|| unreachable!())
    }

    /// The place the function `function` of the script finds for a grown creature of `kind` in
    /// `column`.
    pub(in crate::creatures) fn place_by_the_script(
        function: &str,
        world: &impl CreatureWorld,
        kind: &CreatureKind,
        column: IVec2,
        draws: &mut Draws,
    ) -> Option<CreatureBody> {
        let mut script = AppearingScript::with(&format!(
            "function test(land, id, x, z)
                 for _, kind in land.kinds do
                     local place = kind.id == id and {function}(land, kind, false, x, z)
                     if place then land:appears(place) end
                 end
             end"
        ));
        let rules = rules_of(&mut script);
        let mut around = Around::new(world, rules, &|_| Biome::Plains, draws, &|_| false);
        let asked = script.ask_for("test", &mut around, (kind.id, column.x, column.y));
        assert!(asked.is_ok(), "{asked:?}");
        around.came.first().map(|(_, _, body)| *body)
    }

    /// `count` groups for `chunk` of `world`, whose biomes `biome` gives.
    fn groups_in(
        world: &impl CreatureWorld,
        biome: &dyn Fn(IVec2) -> Biome,
        chunk: IVec2,
        count: usize,
    ) -> Vec<Vec<Newcomer>> {
        let mut script = AppearingScript::with(
            "function test(land, x, z)
                 group(land, x, z, function() return true end)
             end",
        );
        let rules = rules_of(&mut script);
        let mut draws = Draws::named(WorldSeed::chosen(3), "test");
        let groups = (0..count).map(|_| {
            let mut around = Around::new(world, rules, biome, &mut draws, &|_| false);
            let lowest = chunk * CHUNK_WIDTH;
            let asked = script.ask_for("test", &mut around, (lowest.x, lowest.y));
            assert!(asked.is_ok(), "{asked:?}");
            around.came
        });
        groups.collect()
    }

    /// The groups of many draws in a flat meadow whose land is all `biome`.
    fn groups_of(biome: Biome) -> Vec<Vec<Newcomer>> {
        groups_in(&Meadow::default(), &|_| biome, IVec2::ZERO, 150)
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
                let area = body.hit_box().around();
                let mut others = group[at + 1..].iter().map(|(_, _, b)| b.hit_box().around());
                assert!(!others.any(|other| meet(area, other)));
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

    fn new_group_every() -> u32 {
        rules_of(&mut AppearingScript::default()).new_group_every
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
        app.world_mut().resource_mut::<Appearing>().waited = new_group_every() - 1;
        (app, player)
    }

    #[test]
    fn a_new_group_comes_near_a_player_but_not_too_near() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves,
        // Appearing: every 4 minutes, no nearer than 24 blocks.
        let (mut app, player) = app_before_a_new_group();
        let tries = rules_of(&mut AppearingScript::default()).new_group_tries;
        wait(&mut app, tries);
        let first = places(&mut app).len();
        assert!((1..=4).contains(&first), "{first} came");
        for _ in 0..8 {
            app.world_mut().resource_mut::<Appearing>().waited = new_group_every() - 1;
            wait(&mut app, tries);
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
        let tries = rules_of(&mut AppearingScript::default()).new_group_tries;
        for x in 0..16 {
            put(&mut app, &COW, Vec3::new(x as f32 * 2.0, 65.0, 8.5));
        }
        wait(&mut app, tries);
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
        let rules = rules_of(&mut AppearingScript::default());
        for (difficulty, one_in) in [
            (Difficulty::Easy, 12.0),
            (Difficulty::Medium, 10.0),
            (Difficulty::Hard, 8.0),
        ] {
            let mut draws = Draws::named(WorldSeed::chosen(5), "test/chance");
            let seconds = 20_000;
            let ticks = 0..seconds * TICKS_PER_SECOND as u32;
            let (_, in_a_tick) = rules.hostile(difficulty);
            let due = ticks.filter(|_| draws.one_in(in_a_tick)).count();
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
        let biome = |column| biome_at(world.land(), column);
        let mut script = AppearingScript::default();
        let mut is_dark = |light: PlaceLight, time| {
            script.is_dark(light.level(open_sky_level(time)), light.blocks)
        };
        let group = groups_in(&world, &biome, chunks[0], 20)
            .into_iter()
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
            assert!(is_dark(light, 18_000), "by night");
            assert!(!is_dark(light, 6_000), "at noon");
        }
    }

    #[test]
    fn no_hostile_creature_comes_near_any_of_several_players_or_beyond_the_most_of_one() {
        // specification/MOBS.md, The distance rule: never near any player; game-
        // mechanics/CREATURES.md, Hostile creatures: spawn limits: around each player.
        let (mut app, first) = app_at_night(Difficulty::Easy, PlaceLight::DARK);
        app.world_mut().resource_mut::<Meadow>().loaded = 128;
        let players = [first, first + Vec3::X * 60.0, first - Vec3::X * 120.0];
        for &feet in &players[1..] {
            app.world_mut().spawn(Body::at(feet, 0.0));
        }
        let mut known: BTreeSet<Entity> = BTreeSet::new();
        for _ in 0..200 * TICKS_PER_SECOND as u32 {
            app.update();
            let mut found = app
                .world_mut()
                .query::<(Entity, &Creature, &CreatureBody)>();
            let hostile = found.iter(app.world());
            let hostile: Vec<(Entity, Vec3)> = hostile
                .filter(|(_, creature, _)| crate::creatures::is_hostile(creature))
                .map(|(entity, _, body)| (entity, body.feet))
                .collect();
            for &(entity, place) in &hostile {
                if !known.insert(entity) {
                    continue;
                }
                for player in players {
                    let apart = place.distance(player);
                    assert!(apart > 24.0, "{place} is near {player}");
                    // More may wander there later.
                    let around = |at: Vec3| at.distance(player) <= 128.0;
                    let near = hostile.iter().filter(|(_, at)| around(*at)).count();
                    assert!(apart > 128.0 || near <= 8, "{near} around {player}");
                }
            }
        }
        assert!(known.len() > 8, "one player alone has 8 at most");
    }

    #[test]
    fn nothing_appears_once_the_script_fails_and_the_player_reads_it_once() {
        // AGENTS.md rules 28 and 35.
        let good = "function rules()
                 return { new_group_every = 1, new_group_tries = 1, hostile_tries = 1,
                          hostile_around = 128 }
             end
             function hostile_most() return 8, 1 end
             function carries_hostile() return true end
             function new_land() end
             function new_group() return false end
             function hostile() return false end";
        let comes = "local place = land:room(land.kinds[1], false, 40, 65, 40)
             if place then land:appears(place) end";
        for (function, settles) in [
            ("rules", false),
            ("new_land", false),
            ("new_group", true),
            ("hostile", true),
        ] {
            let mut app = app_in(Meadow::lit(PlaceLight::DARK), Difficulty::Hard);
            for creature in app
                .world_mut()
                .query_filtered::<Entity, With<Creature>>()
                .iter(app.world())
                .collect::<Vec<_>>()
            {
                app.world_mut().despawn(creature);
            }
            *app.world_mut().resource_mut::<Appearing>() = Appearing::default();
            app.init_resource::<MessageLog>();
            put_player(&mut app);
            app.insert_non_send(AppearingScript::test(&format!(
                "{good}
                 function {function}(land) if land then {comes} end error('broken') end"
            )));
            wait(&mut app, 5);
            assert_eq!(creatures(&mut app), 0, "{function}");
            let settled = !app.world().resource::<Appearing>().settled.is_empty();
            assert_eq!(
                settled, settles,
                "{function}: the chunks that had their creatures"
            );
            let log = app.world().resource::<MessageLog>();
            let told = log.messages().filter(|it| it.text.contains("broken"));
            assert_eq!(told.count(), 1, "{function}");
        }
    }
}

//! Crops grow (issue #712; `specification/BLOCKS.md`, Crops;
//! `game-mechanics/CROPS.md`, Crops) as the script `data/scripts/core/crops.lua`
//! says: where a crop grows, how long it waits at a stage and what it becomes
//! then. This area counts the ticks of every crop in a loaded chunk and finds
//! out the light, and asks the script only when a wait begins and when it is
//! over.
//!
//! The wait of a crop stands still where it does not grow: on tilled dirt that
//! is dry ([`super::soil_water`]), while the light level at the crop is too
//! low, as at night in the open without a torch near, placed or in the
//! player's hand, and while a chunk beside the crop's own is not loaded, as
//! the light there is not known then. It runs only while its chunk is loaded,
//! and starts again at that stage when the chunk is loaded again.
//!
//! Bonemeal moves a crop on at once (`data/scripts/core/using.lua`); the wait it
//! was in goes on from where it stood.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::access::BlockAccess;
use crate::blocks::soil_water::{self, SoilWorld};
use crate::blocks::state::BlockStates;
use crate::day_night::PlayTime;
use crate::light::in_hand::TorchInHand;
use crate::light::place::PlaceLight;
use crate::light::world::LitWorld;
use crate::light::{BlockLight, open_sky_level, torch_light};
use crate::messages::MessageLog;
use crate::scripting::ScriptError;
use crate::scripting::block_changes::Around;
use crate::scripting::crops::{CropScript, GrowsWhere, SoilScript};
use crate::scripting::stopped::answer;
use crate::world::block_world::CHUNK_WIDTH;
use crate::worldgen::WorldSeed;

/// The world crops grow in. The code that holds the blocks implements it.
pub trait CropWorld: BlockAccess {
    /// The seed of the world, for the draws of the script.
    fn seed(&self) -> WorldSeed;
    /// Every crop in a loaded chunk, in a fixed order.
    fn crop_places(&self) -> Vec<IVec3>;
    /// Gives the crop at `pos`, which has the full id `id`, the states
    /// `states`. Returns whether it did.
    fn set_crop(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool;
    /// A number that changes whenever a block of `chunk` changes or the chunk
    /// is made or unloaded; 0 while the chunk is not loaded.
    fn light_stamp(&self, chunk: IVec2) -> u64;
    /// The light at each of `places`, which lie in one chunk, apart from the
    /// time of day.
    fn lights_at(&self, places: &[IVec3]) -> Vec<PlaceLight>;
    /// The light that a torch at `place` gives, on its own; `None` where it
    /// cannot be worked out.
    fn light_of_torch(&self, place: IVec3) -> Option<BlockLight>;
}

/// How far each crop is, by place, and the light at the crops that could grow.
#[derive(Resource, Debug, Clone, Default)]
pub struct CropGrowth {
    waits: BTreeMap<(i32, i32, i32), Wait>,
    lights: BTreeMap<(i32, i32), ChunkLights>,
    /// The chunk whose light was worked out last.
    last_lit: Option<(i32, i32)>,
    /// The light of the torches in the players' hands, once a crop needs it.
    torches: Vec<TorchLight>,
}

/// The light of a torch, its place, and the stamps of the chunks around it
/// that the light was worked out from.
#[derive(Debug, Clone)]
struct TorchLight {
    from: (IVec3, [u64; 9]),
    light: Option<BlockLight>,
}

/// The light at the crops of one chunk that could grow, and the stamps of
/// the chunks it was worked out from: light comes from no farther than the
/// chunks beside this one.
#[derive(Debug, Clone)]
struct ChunkLights {
    stamps: [u64; 9],
    lights: BTreeMap<(i32, i32, i32), PlaceLight>,
}

/// How long a crop has waited at its stage where it grows, in ticks.
#[derive(Debug, Clone, Default)]
struct Wait {
    waited: u32,
    given: Option<Given>,
    /// The stamp of its chunk when it and the block under it were looked at:
    /// they are looked at again only once the stamp has changed.
    seen: Option<u64>,
    /// Whether the block under it lets it grow.
    stands_right: bool,
}

/// How long the script said a crop waits, `None` for one that does not grow
/// any more, and the crop it said that of. It is asked again for another one.
#[derive(Debug, Clone)]
struct Given {
    id: String,
    states: BlockStates,
    ticks: Option<u32>,
}

impl Wait {
    /// Finds out whether the crop at `pos` stands where it grows, and forgets
    /// what the script said of another crop there.
    fn look(&mut self, world: &impl CropWorld, rule: &GrowsWhere, pos: IVec3) {
        self.stands_right = stands_right(world, rule, pos);
        if self.stands_right {
            let states = world.block_states(pos);
            let id = world.block_id(pos);
            self.given
                .take_if(|given| id != Some(given.id.as_str()) || states != given.states);
        }
    }
}

/// The places of the crops that wait where they could grow, by chunk.
type Growing = BTreeMap<(i32, i32), Vec<IVec3>>;

/// The chunk that holds the place `pos`.
fn chunk_of(pos: IVec3) -> (i32, i32) {
    pos.xz().div_euclid(IVec2::splat(CHUNK_WIDTH)).into()
}

/// The stamps of the chunk `chunk` and the eight around it.
fn stamps_around(world: &impl CropWorld, chunk: (i32, i32)) -> [u64; 9] {
    std::array::from_fn(|i| {
        let beside = IVec2::new(i as i32 % 3 - 1, i as i32 / 3 - 1);
        world.light_stamp(IVec2::from(chunk).saturating_add(beside))
    })
}

impl CropGrowth {
    /// Works out the light at the crops of `growing`, by chunk, where a block
    /// near them changed since: for one chunk each tick, as it takes about a
    /// millisecond, in turn, so that a chunk with changes at every tick does
    /// not keep the others waiting. Until its turn comes a chunk keeps the
    /// light it had, and a crop with none known does not grow.
    fn light_up(&mut self, world: &impl CropWorld, growing: &Growing) {
        self.lights.retain(|chunk, _| growing.contains_key(chunk));
        let outdated = |chunk: &(i32, i32), crops: &[IVec3]| {
            self.lights.get(chunk).is_none_or(|known| {
                known.stamps != stamps_around(world, *chunk)
                    || crops
                        .iter()
                        .any(|&pos| !known.lights.contains_key(&pos.into()))
            })
        };
        let waiting: Vec<(i32, i32)> = growing
            .iter()
            .filter(|(chunk, crops)| outdated(chunk, crops))
            .map(|(&chunk, _)| chunk)
            .collect();
        let next = waiting
            .iter()
            .find(|&&chunk| self.last_lit.is_none_or(|last| chunk > last))
            .or(waiting.first());
        let Some((&chunk, crops)) = next.and_then(|chunk| growing.get_key_value(chunk)) else {
            return;
        };
        let lights = world.lights_at(crops);
        self.lights.insert(
            chunk,
            ChunkLights {
                stamps: stamps_around(world, chunk),
                lights: crops.iter().map(|&pos| pos.into()).zip(lights).collect(),
            },
        );
        self.last_lit = Some(chunk);
    }

    /// Whether the torch in a player's hand, at `torch`, gives the crop at
    /// `pos` the light level `least`. Its light is worked out only for a crop
    /// near enough, and again when the player comes to another block or a
    /// block near them changes.
    fn lit_by_torch(
        &mut self,
        world: &impl CropWorld,
        torch: IVec3,
        pos: IVec3,
        least: u8,
    ) -> bool {
        // Light loses at least a level with each block.
        let near = torch_light().saturating_sub(least);
        if pos.chebyshev_distance(torch) > u32::from(near) {
            return false;
        }
        let from = (torch, stamps_around(world, chunk_of(torch)));
        let known = (self.torches.iter()).position(|known| known.from == from);
        let known = known.unwrap_or_else(|| {
            self.torches.retain(|known| known.from.0 != torch);
            let light = world.light_of_torch(torch);
            self.torches.push(TorchLight { from, light });
            self.torches.len() - 1
        });
        let light = self.torches[known].light.as_ref();
        light.is_some_and(|light| light.at(pos) >= least)
    }
}

/// Whether the crop at `pos` stands on a block that lets it grow.
fn stands_right(world: &impl CropWorld, rule: &GrowsWhere, pos: IVec3) -> bool {
    let below = pos - IVec3::Y;
    if world.block_id(below) != Some(rule.below.as_str()) {
        return false;
    }
    let states = world.block_states(below);
    rule.states
        .iter()
        .all(|(name, value)| states.get(name) == Some(value))
}

/// What the light in the world comes from in a tick, besides its blocks.
#[derive(Debug, Clone)]
pub struct Sources {
    /// The light level of the open sky.
    pub open_sky: u8,
    /// Where the torches in the players' hands give their light.
    pub torches: Vec<IVec3>,
}

/// One tick of growth in `world`, the tick `now`, as `script` says. Returns
/// whether a block changed. The error of a script that fails is given once;
/// no crop grows then.
pub fn tick<W: CropWorld>(
    world: &mut W,
    growth: &mut CropGrowth,
    script: &mut CropScript,
    Sources { open_sky, torches }: &Sources,
    now: u64,
) -> Result<bool, ScriptError> {
    let Some((rule, script)) = script.ready()? else {
        return Ok(false);
    };
    let places = world.crop_places();
    let kept: BTreeSet<(i32, i32, i32)> = places.iter().map(|&pos| pos.into()).collect();
    growth.waits.retain(|place, _| kept.contains(place));
    let mut growing = Growing::new();
    let mut asks = Vec::new();
    // The chunk of the last crop, and its stamp.
    let mut last = None;
    for pos in places {
        let chunk = chunk_of(pos);
        let stamp = match last {
            Some((at, stamp)) if at == chunk => stamp,
            _ => world.light_stamp(chunk.into()),
        };
        last = Some((chunk, stamp));
        let wait = growth.waits.entry(pos.into()).or_default();
        if wait.seen != Some(stamp) {
            wait.look(world, rule, pos);
            wait.seen = Some(stamp);
        }
        if !wait.stands_right {
            continue;
        }
        match &wait.given {
            Some(Given { ticks: None, .. }) => continue,
            Some(_) => {}
            None => asks.push(pos),
        }
        growing.entry(chunk).or_default().push(pos);
    }
    let around = Around {
        world: &*world,
        seed: world.seed(),
        now,
    };
    let Some(waits) = script.waits(around, asks.iter().map(|&pos| (pos, ())))? else {
        return Ok(false);
    };
    // Those left over wait on until the script is asked about them.
    for (pos, ticks) in asks.into_iter().zip(waits) {
        let wait = growth.waits.entry(pos.into()).or_default();
        wait.given = Some(Given {
            id: world.block_id(pos).unwrap_or_default().to_owned(),
            states: world.block_states(pos),
            ticks,
        });
        if ticks.is_none() {
            wait.waited = 0;
            if let Some(crops) = growing.get_mut(&chunk_of(pos)) {
                crops.retain(|&other| other != pos);
            }
        }
    }
    growing.retain(|_, crops| !crops.is_empty());
    // A chunk that is not loaded would be read as open air.
    growing.retain(|&chunk, _| !stamps_around(world, chunk).contains(&0));
    (growth.torches).retain(|known| torches.contains(&known.from.0));
    growth.light_up(&*world, &growing);
    let mut moving_on = Vec::new();
    for pos in growing.into_values().flatten() {
        let light = growth
            .lights
            .get(&chunk_of(pos))
            .and_then(|known| known.lights.get(&pos.into()).copied());
        let Some(light) = light else {
            continue;
        };
        let lit = light.level(*open_sky) >= rule.light
            || (torches.iter()).any(|&torch| growth.lit_by_torch(&*world, torch, pos, rule.light));
        if !lit {
            continue;
        }
        let wait = growth.waits.entry(pos.into()).or_default();
        wait.waited = wait.waited.saturating_add(1);
        let ticks = wait.given.as_ref().and_then(|given| given.ticks);
        if ticks.is_some_and(|ticks| wait.waited >= ticks) {
            moving_on.push(pos);
        }
    }
    let Some(become_so) = script.becomes(around, moving_on.iter().map(|&pos| (pos, ())))? else {
        return Ok(false);
    };
    if become_so.is_empty() {
        return Ok(false);
    }
    // A crop lets the same light through at every stage: light that was right
    // before stays right.
    let mut right = growth.lights.clone();
    right.retain(|&chunk, known| known.stamps == stamps_around(world, chunk));
    let mut changed = false;
    for (pos, states) in moving_on.into_iter().zip(become_so) {
        if let Some(states) = states {
            let id = world.block_id(pos).unwrap_or_default().to_owned();
            if !world.set_crop(pos, &id, &states) {
                continue;
            }
            changed = true;
        }
        if let Some(wait) = growth.waits.get_mut(&pos.into()) {
            wait.waited = 0;
        }
    }
    for chunk in right.into_keys() {
        if let Some(known) = growth.lights.get_mut(&chunk) {
            known.stamps = stamps_around(world, chunk);
        }
    }
    Ok(changed)
}

/// How many ticks the script has the crop at `pos` wait at its stage, for
/// tests; 0 for one that does not grow.
#[cfg(test)]
pub(crate) fn wait_at(world: &impl CropWorld, pos: IVec3) -> u64 {
    let around = Around {
        world,
        seed: world.seed(),
        now: 0,
    };
    let mut script = CropScript::default();
    let waits = script
        .ready()
        .and_then(|ready| ready.map_or(Ok(None), |(_, script)| script.waits(around, [(pos, ())])));
    let wait = waits
        .ok()
        .flatten()
        .and_then(|waits| waits.first().copied());
    wait.flatten().map_or(0, u64::from)
}

/// Crop growth in the world `W`, and the tilled dirt that turns wet and dry
/// under the crops. The world area adds it for the world it
/// shows.
pub struct CropGrowthPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for CropGrowthPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: CropWorld + SoilWorld + LitWorld + Resource<Mutability = Mutable>> Plugin
    for CropGrowthPlugin<W>
{
    fn build(&self, app: &mut App) {
        app.init_resource::<CropGrowth>()
            .init_resource::<CropScript>()
            .init_resource::<SoilScript>()
            .add_systems(
                FixedUpdate,
                (soil_water::soak::<W>, grow::<W>).chain().run_if(playing),
            )
            .add_systems(OnExit(AppState::InGame), forget);
    }
}

/// One tick of growth. The world counts as changed only when a crop moves
/// on, so it is not drawn again on every tick.
fn grow<W: CropWorld + LitWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut growth: ResMut<CropGrowth>,
    mut script: ResMut<CropScript>,
    time: Option<Res<PlayTime>>,
    torches: TorchInHand,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let sources = Sources {
        open_sky: open_sky_level(time.as_ref().map_or(0, |time| time.time_of_day())),
        torches: torches.places(&*world),
    };
    let ran = tick(
        world.bypass_change_detection(),
        &mut growth,
        &mut script,
        &sources,
        time.map_or(0, |time| time.now()),
    );
    if answer(ran.map(Some), &mut messages) == Some(true) {
        world.set_changed();
    }
}

/// Forgets the waits of the world the player leaves; the scripts start anew.
fn forget(
    mut growth: ResMut<CropGrowth>,
    mut crops: ResMut<CropScript>,
    mut soil: ResMut<SoilScript>,
) {
    *growth = CropGrowth::default();
    *crops = CropScript::default();
    *soil = SoilScript::default();
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashMap;

    use super::*;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::blocks::kinds::crops::{self, Crop, GROWN_STAGE, TILLED_DIRT_ID};
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::kinds::torch;
    use crate::inventory::Inventory;
    use crate::items::stack::ItemStack;
    use crate::player::movement::Body;
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// A world of a few blocks, whose tilled dirt stays as wet or dry as it
    /// was made. The light is the same everywhere.
    struct Field {
        blocks: HashMap<IVec3, (String, BlockStates)>,
        light: PlaceLight,
        /// The stamp every chunk has, and the chunk that has another one at
        /// every look.
        stamp: u64,
        restless: Option<IVec2>,
        /// How often a chunk was looked at.
        looks: Cell<u64>,
    }

    impl Field {
        /// A crop of `crop` planted at `at` on wet or dry tilled dirt.
        fn planted(crop: Crop, at: IVec3, wet: bool) -> Field {
            let mut blocks = HashMap::new();
            blocks.insert(at, (crop.id().to_owned(), crops::stage_states(0)));
            let mut field = Field {
                blocks,
                light: PlaceLight::OPEN,
                stamp: 1,
                restless: None,
                looks: Cell::new(0),
            };
            field.wet(at - IVec3::Y, wet);
            field
        }

        /// Puts wet or dry tilled dirt at `soil`.
        fn wet(&mut self, soil: IVec3, wet: bool) {
            let states = crops::with_wet(&BlockStates::new(), wet);
            self.blocks
                .insert(soil, (TILLED_DIRT_ID.to_owned(), states));
            self.stamp += 1;
        }

        fn stage(&self, pos: IVec3) -> u8 {
            self.blocks
                .get(&pos)
                .map_or(0, |(_, states)| crops::stage(states))
        }
    }

    impl BlockAccess for Field {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(|(id, _)| id.as_str())
        }
        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.blocks
                .get(&pos)
                .map(|(_, states)| states.clone())
                .unwrap_or_default()
        }
        fn holds(&self, _pos: IVec3) -> bool {
            true
        }
        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.blocks.remove(&pos).is_some()
        }
        fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
            self.blocks
                .insert(pos, (id.to_owned(), BlockStates::new()))
                .is_none()
        }
        fn drop_item(&mut self, _pos: IVec3, _stack: ItemStack) {}
    }

    impl CropWorld for Field {
        fn seed(&self) -> WorldSeed {
            WorldSeed::chosen(7)
        }
        fn crop_places(&self) -> Vec<IVec3> {
            let mut places: Vec<IVec3> = self
                .blocks
                .iter()
                .filter(|(_, (id, _))| Crop::from_id(id).is_some())
                .map(|(&pos, _)| pos)
                .collect();
            places.sort_by_key(|pos| (pos.x, pos.y, pos.z));
            places
        }
        fn set_crop(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
            self.blocks.insert(pos, (id.to_owned(), states.clone()));
            self.stamp += 1;
            true
        }
        fn light_stamp(&self, chunk: IVec2) -> u64 {
            self.looks.set(self.looks.get() + 1);
            if self.restless == Some(chunk) {
                1_000_000 + self.looks.get()
            } else {
                self.stamp
            }
        }
        fn lights_at(&self, places: &[IVec3]) -> Vec<PlaceLight> {
            vec![self.light; places.len()]
        }
        fn light_of_torch(&self, _place: IVec3) -> Option<BlockLight> {
            None
        }
    }

    const AT: IVec3 = IVec3::new(3, 65, -2);

    /// Runs `ticks` by day.
    fn run(field: &mut Field, growth: &mut CropGrowth, ticks: u64) {
        run_under(field, growth, ticks, 15);
    }

    /// Runs `ticks` while the open sky has the light level `open_sky`.
    fn run_under(field: &mut Field, growth: &mut CropGrowth, ticks: u64, open_sky: u8) {
        let mut script = CropScript::default();
        let sources = Sources {
            open_sky,
            torches: Vec::new(),
        };
        for now in 0..ticks {
            assert!(tick(field, growth, &mut script, &sources, now).is_ok());
        }
    }

    #[test]
    fn a_crop_on_wet_tilled_dirt_is_grown_after_10_to_15_minutes() {
        // game-mechanics/CROPS.md, Crops: 10 to 15 minutes, 20 ticks a
        // second; 8 stages from 0 to 7.
        let mut field = Field::planted(Crop::Wheat, AT, true);
        let mut growth = CropGrowth::default();
        run(&mut field, &mut growth, 10 * 60 * 20 - 8);
        assert!(field.stage(AT) < GROWN_STAGE, "not grown before 10 minutes");
        run(&mut field, &mut growth, 5 * 60 * 20 + 8);
        assert_eq!(field.stage(AT), GROWN_STAGE, "grown by 15 minutes");
        run(&mut field, &mut growth, 20 * 60 * 20);
        assert_eq!(field.stage(AT), GROWN_STAGE, "a grown crop stays grown");
    }

    #[test]
    fn crops_stay_as_they_are_once_their_script_failed_whose_error_is_given_once() {
        // AGENTS.md rules 28 and 35.
        let grows = "function grows_where() return { light = 0, below = { block = \
             'wanderlands:block:tilled_dirt' } } end";
        for broken in [
            "function wait() error('no') end",
            "function wait() return 0 end",
            "function wait() while true do end end",
            "function wait() return 1 end function becomes() return { set = { growth_stage = 8 } } end",
        ] {
            let mut field = Field::planted(Crop::Wheat, AT, true);
            let mut growth = CropGrowth::default();
            let mut script = CropScript::of(("test", &format!("{grows} {broken}")));
            let sources = Sources {
                open_sky: 15,
                torches: Vec::new(),
            };
            let mut ran = |now| tick(&mut field, &mut growth, &mut script, &sources, now);
            assert!(ran(0).is_err(), "{broken}");
            assert_eq!(ran(1), Ok(false), "{broken}: only once");
            assert_eq!(field.stage(AT), 0, "{broken}");
        }
    }

    #[test]
    fn a_crop_grows_through_its_stages_one_at_a_time() {
        // specification/BLOCKS.md, Crops: stages the player can see.
        let mut field = Field::planted(Crop::Carrot, AT, true);
        let mut growth = CropGrowth::default();
        let wait = wait_at(&field, AT);
        for stage in 1..=GROWN_STAGE {
            run(&mut field, &mut growth, wait);
            assert_eq!(field.stage(AT), stage);
        }
    }

    #[test]
    fn a_crop_on_dry_tilled_dirt_does_not_grow() {
        // game-mechanics/CROPS.md, Crops.
        let mut field = Field::planted(Crop::Potato, AT, false);
        let mut growth = CropGrowth::default();
        run(&mut field, &mut growth, 15 * 60 * 20 + 1);
        assert_eq!(field.stage(AT), 0);
    }

    #[test]
    fn a_crop_keeps_the_time_it_has_grown_while_its_tilled_dirt_is_dry() {
        // game-mechanics/CROPS.md, Crops: on dry tilled dirt a crop keeps its
        // stage and the time it has grown, and goes on from there.
        let mut field = Field::planted(Crop::Potato, AT, true);
        let mut growth = CropGrowth::default();
        let wait = wait_at(&field, AT);
        run(&mut field, &mut growth, wait - 10);
        field.wet(AT - IVec3::Y, false);
        run(&mut field, &mut growth, wait * 2);
        assert_eq!(field.stage(AT), 0, "dry");
        field.wet(AT - IVec3::Y, true);
        run(&mut field, &mut growth, 9);
        assert_eq!(field.stage(AT), 0, "the dry time does not count");
        run(&mut field, &mut growth, 1);
        assert_eq!(field.stage(AT), 1, "the time before does");
    }

    #[test]
    fn a_crop_grows_only_at_light_level_9_or_more() {
        // game-mechanics/CROPS.md, Crops; the light level is the higher of
        // the light from the sky at this time and the light from blocks.
        for crop in Crop::ALL {
            for (open_sky, blocks, stage) in [(8, 0, 0), (9, 0, 1), (4, 8, 0), (4, 9, 1)] {
                let mut field = Field::planted(crop, AT, true);
                field.light.blocks = blocks;
                let mut growth = CropGrowth::default();
                let wait = wait_at(&field, AT);
                run_under(&mut field, &mut growth, wait, open_sky);
                assert_eq!(
                    field.stage(AT),
                    stage,
                    "{crop:?} under a sky of {open_sky} with {blocks} from blocks"
                );
            }
        }
    }

    #[test]
    fn a_crop_keeps_the_time_it_has_grown_while_it_is_too_dark() {
        // Issue #736: a crop goes on once the light is back.
        let mut field = Field::planted(Crop::Wheat, AT, true);
        let mut growth = CropGrowth::default();
        let wait = wait_at(&field, AT);
        run(&mut field, &mut growth, wait - 10);
        run_under(&mut field, &mut growth, wait * 2, 4);
        assert_eq!(field.stage(AT), 0, "dark");
        run(&mut field, &mut growth, 9);
        assert_eq!(field.stage(AT), 0, "the dark time does not count");
        run(&mut field, &mut growth, 1);
        assert_eq!(field.stage(AT), 1, "the time before does");
    }

    #[test]
    fn a_chunk_that_changes_at_every_tick_does_not_keep_others_from_new_light() {
        let mut field = Field::planted(Crop::Wheat, AT, true);
        let far = AT + IVec3::X * 160;
        field
            .blocks
            .insert(far, (Crop::Wheat.id().to_owned(), crops::stage_states(0)));
        field.wet(far - IVec3::Y, true);
        // The chunk of the first crop, which comes first in the order.
        field.restless = Some(AT.xz().div_euclid(IVec2::splat(CHUNK_WIDTH)));
        field.light = PlaceLight::DARK;
        let mut growth = CropGrowth::default();
        run(&mut field, &mut growth, 4);
        field.light = PlaceLight::OPEN;
        field.stamp += 1;
        let wait = wait_at(&field, far);
        run(&mut field, &mut growth, wait + 1);
        assert_eq!(field.stage(far), 1, "it had its turn at the second tick");
    }

    #[test]
    fn a_crop_in_the_open_grows_by_day_and_waits_by_night() {
        // game-mechanics/CROPS.md, Crops: a crop grows at light level 9 or
        // more; game-mechanics/LIGHT.md, Sky light and time of day: the open
        // sky has 15 by day and 4 by night.
        let mut made = MadeWorld::new(WorldSeed::chosen(31));
        for x in -1..=1 {
            for z in -1..=1 {
                made.make_chunk(IVec2::new(x, z));
            }
        }
        let crop = IVec3::new(8, 200, 8);
        let wet = crops::with_wet(&BlockStates::new(), true);
        let placed = made.set_block_with_states(crop - IVec3::Y, TILLED_DIRT_ID, &wet);
        assert_eq!(placed, Ok(()));
        let planted = crops::stage_states(0);
        let placed = made.set_block_with_states(crop, Crop::Wheat.id(), &planted);
        assert_eq!(placed, Ok(()));
        let wait = wait_at(&made, crop);
        let mut world = World::new();
        world.insert_resource(made);
        world.init_resource::<CropGrowth>();
        world.init_resource::<CropScript>();
        let grow = world.register_system(grow::<MadeWorld>);
        // Midnight, and then noon.
        for (start, stage) in [(18_000, 0), (6_000, 1)] {
            world.insert_resource(PlayTime {
                start,
                ticks: 0,
                ..default()
            });
            for _ in 0..=wait {
                assert!(world.run_system(grow).is_ok());
            }
            let states = world.resource::<MadeWorld>().block_states(crop);
            assert_eq!(crops::stage(states), stage, "at tick {start}");
        }
    }

    #[test]
    fn a_torch_in_hand_lets_a_crop_grow_as_a_placed_torch_does() {
        // specification/PLAYER.md, Light in hand: the light counts for crops
        // growing while the torch is held. game-mechanics/LIGHT.md: a torch
        // gives 14, one less with each block, and the open sky 4 at midnight;
        // game-mechanics/CROPS.md: a crop grows at light level 9 or more.
        let mut made = MadeWorld::new(WorldSeed::chosen(31));
        for x in -1..=1 {
            for z in -1..=1 {
                made.make_chunk(IVec2::new(x, z));
            }
        }
        let crop = IVec3::new(8, 200, 8);
        let wet = crops::with_wet(&BlockStates::new(), true);
        let placed = made.set_block_with_states(crop - IVec3::Y, TILLED_DIRT_ID, &wet);
        assert_eq!(placed, Ok(()));
        let planted = crops::stage_states(0);
        let placed = made.set_block_with_states(crop, Crop::Wheat.id(), &planted);
        assert_eq!(placed, Ok(()));
        let wait = wait_at(&made, crop);
        let mut hotbar = std::array::from_fn(|_| None);
        hotbar[0] = Some(ItemStack::new(torch::ITEM_ID, 1));
        hotbar[1] = Some(ItemStack::new(Crop::Wheat.planted_item(), 1));
        let mut world = World::new();
        world.insert_resource(made);
        world.insert_resource(PlayTime {
            start: 18_000,
            ticks: 0,
            ..default()
        });
        world.init_resource::<CropGrowth>();
        world.init_resource::<CropScript>();
        let inventory = Inventory::from_slots(hotbar, std::array::from_fn(|_| None), 0);
        // Another player, with nothing in hand, stands far away: the torch of any
        // player counts.
        world.spawn(Body::at(Vec3::new(-500.0, 200.0, 0.0), 0.0));
        let player = (world.spawn((Body::at(Vec3::ZERO, 0.0), inventory))).id();
        let grow = world.register_system(grow::<MadeWorld>);
        let mut stage_after = |away: i32, slot: usize, wall: &str| {
            if let Some(mut inventory) = world.get_mut::<Inventory>(player) {
                inventory.select(slot);
            }
            let feet = (crop + IVec3::X * away).as_vec3() + Vec3::new(0.5, 0.0, 0.5);
            world.entity_mut(player).insert(Body::at(feet, 0.0));
            let beside = crop + IVec3::X * 2;
            // Only a wall that changes is set, as setting a block makes the
            // light be worked out again.
            let mut made = world.resource_mut::<MadeWorld>();
            if made.block_id(beside).unwrap_or(AIR_ID) != wall {
                assert_eq!(made.set_block(beside, wall), Ok(()));
            }
            for _ in 0..=wait {
                assert!(world.run_system(grow).is_ok());
            }
            crops::stage(world.resource::<MadeWorld>().block_states(crop))
        };
        let (torch, seeds) = (0, 1);
        assert_eq!(stage_after(6, torch, AIR_ID), 0, "level 8");
        assert_eq!(stage_after(5, torch, AIR_ID), 1, "level 9");
        assert_eq!(stage_after(5, seeds, AIR_ID), 1, "no torch in hand");
        assert_eq!(stage_after(5, torch, AIR_ID), 2, "the torch again");
        // Around a block between them the light goes two blocks more.
        assert_eq!(stage_after(5, torch, STONE_ID), 2, "behind a block");
        assert_eq!(stage_after(3, torch, STONE_ID), 3, "nearer");
        assert_eq!(stage_after(6, torch, AIR_ID), 3, "too far again");
    }
}

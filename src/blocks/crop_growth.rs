//! Crops grow (issue #712; `specification/BLOCKS.md`, Crops;
//! `game-mechanics/CROPS.md`, Crops): every crop in a loaded chunk moves one
//! growth stage on each time its wait runs out, until it is grown. A crop
//! whose tilled dirt is dry does not grow: its wait stands still until the
//! tilled dirt is wet again ([`super::soil_water`]). It stands still in the
//! same way while the light level at the crop is too low, as at night in the
//! open without a torch near, placed or in the player's hand, and while a
//! chunk beside the crop's own is not loaded, as the light there is not known
//! then.
//!
//! Each crop waits the same number of ticks at each stage, so its whole
//! growth lies between 10 and 15 minutes; the wait differs from one place to
//! the next, drawn from the world's seed, so a field does not ripen all in
//! one tick. A crop's wait runs only while its chunk is loaded, and starts
//! again at that stage when the chunk is loaded again.
//!
//! Bonemeal moves a crop on at once (`data/scripts/core/using.lua`); the wait it
//! was in goes on from where it stood.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::access::BlockAccess;
use crate::blocks::kinds::crops::{self, Crop, GROWN_STAGE, LEAST_LIGHT_TO_GROW, TILLED_DIRT_ID};
use crate::blocks::soil_water::{self, SoilWorld};
use crate::day_night::PlayTime;
use crate::light::in_hand::TorchInHand;
use crate::light::place::PlaceLight;
use crate::light::world::LitWorld;
use crate::light::{BlockLight, open_sky_level, torch_light};
use crate::world::block_world::CHUNK_WIDTH;
use crate::worldgen::WorldSeed;

/// The name of the seeded stream the waits are drawn from.
const DRAWS: &str = "crop_growth";

/// The world crops grow in. The code that holds the blocks implements it.
pub trait CropWorld: BlockAccess {
    /// The seed of the world, for the waits.
    fn seed(&self) -> WorldSeed;
    /// Every crop in a loaded chunk, in a fixed order.
    fn crop_places(&self) -> Vec<IVec3>;
    /// Sets the crop at `pos` to `stage`, keeping its kind.
    fn set_stage(&mut self, pos: IVec3, id: &str, stage: u8) -> bool;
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

/// How long each crop has waited at its stage on wet tilled dirt with enough
/// light, in ticks, by place, and the light at the crops that could grow.
#[derive(Resource, Debug, Clone, Default)]
pub struct CropGrowth {
    waited: BTreeMap<(i32, i32, i32), u64>,
    lights: BTreeMap<(i32, i32), ChunkLights>,
    /// The chunk whose light was worked out last.
    last_lit: Option<(i32, i32)>,
    /// The light of the torch in the player's hand, once a crop needs it.
    torch: Option<TorchLight>,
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

/// The crops on wet tilled dirt that are not grown yet, by chunk, each with
/// its place and its stage.
type Growing = BTreeMap<(i32, i32), Vec<(IVec3, Crop, u8)>>;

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
        let outdated = |chunk: &(i32, i32), crops: &[(IVec3, Crop, u8)]| {
            self.lights.get(chunk).is_none_or(|known| {
                known.stamps != stamps_around(world, *chunk)
                    || crops
                        .iter()
                        .any(|(pos, ..)| !known.lights.contains_key(&(*pos).into()))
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
        let places: Vec<IVec3> = crops.iter().map(|&(pos, ..)| pos).collect();
        let lights = world.lights_at(&places);
        self.lights.insert(
            chunk,
            ChunkLights {
                stamps: stamps_around(world, chunk),
                lights: places.into_iter().map(Into::into).zip(lights).collect(),
            },
        );
        self.last_lit = Some(chunk);
    }

    /// Whether the torch in the player's hand, at `torch`, gives the crop at
    /// `pos` enough light to grow. Its light is worked out only for a crop
    /// near enough, and again when the player comes to another block or a
    /// block near them changes.
    fn lit_by_torch(&mut self, world: &impl CropWorld, torch: IVec3, pos: IVec3) -> bool {
        // Light loses at least a level with each block.
        let near = torch_light().saturating_sub(LEAST_LIGHT_TO_GROW);
        if pos.chebyshev_distance(torch) > u32::from(near) {
            return false;
        }
        let from = (torch, stamps_around(world, chunk_of(torch)));
        let known = self.torch.take().filter(|known| known.from == from);
        let known = self.torch.insert(known.unwrap_or_else(|| TorchLight {
            from,
            light: world.light_of_torch(torch),
        }));
        let light = known.light.as_ref();
        light.is_some_and(|light| light.at(pos) >= LEAST_LIGHT_TO_GROW)
    }
}

/// The ticks the crop at `pos` waits at each stage in the world of `seed`.
pub fn wait_at(seed: WorldSeed, pos: IVec3) -> u64 {
    let mut stream = seed.stream_at(DRAWS, pos.x, pos.z);
    let draw = stream.next_u64() ^ u64::from(pos.y as u32).rotate_left(29);
    crops::ticks_per_stage(draw)
}

/// One tick of growth in `world` while the open sky has the light level
/// `open_sky` and the torch in the player's hand, if there is one, gives its
/// light at `torch`. Returns whether a block changed.
pub fn tick<W: CropWorld>(
    world: &mut W,
    growth: &mut CropGrowth,
    open_sky: u8,
    torch: Option<IVec3>,
) -> bool {
    let seed = world.seed();
    let places = world.crop_places();
    let kept: BTreeSet<(i32, i32, i32)> = places.iter().map(|&pos| pos.into()).collect();
    growth.waited.retain(|place, _| kept.contains(place));
    let mut growing = Growing::new();
    for pos in places {
        let Some(crop) = world.block_id(pos).and_then(Crop::from_id) else {
            continue;
        };
        let stage = crops::stage(&world.block_states(pos));
        if stage >= GROWN_STAGE {
            growth.waited.remove(&pos.into());
            continue;
        }
        let soil = pos - IVec3::Y;
        let wet = world.block_id(soil) == Some(TILLED_DIRT_ID)
            && crops::is_wet(&world.block_states(soil));
        if wet {
            growing
                .entry(chunk_of(pos))
                .or_default()
                .push((pos, crop, stage));
        }
    }
    // A chunk that is not loaded would be read as open air.
    growing.retain(|&chunk, _| !stamps_around(world, chunk).contains(&0));
    growth.light_up(&*world, &growing);
    let mut moving_on = Vec::new();
    for (pos, crop, stage) in growing.into_values().flatten() {
        let light = growth
            .lights
            .get(&chunk_of(pos))
            .and_then(|known| known.lights.get(&pos.into()).copied());
        let Some(light) = light else {
            continue;
        };
        let lit = light.level(open_sky) >= LEAST_LIGHT_TO_GROW
            || torch.is_some_and(|torch| growth.lit_by_torch(&*world, torch, pos));
        if !lit {
            continue;
        }
        let waited = growth.waited.entry(pos.into()).or_insert(0);
        *waited = waited.saturating_add(1);
        if *waited < wait_at(seed, pos) {
            continue;
        }
        moving_on.push((pos, crop, stage));
    }
    if moving_on.is_empty() {
        return false;
    }
    // A crop lets the same light through at every stage: light that was right
    // before stays right.
    let mut right = growth.lights.clone();
    right.retain(|&chunk, known| known.stamps == stamps_around(world, chunk));
    let mut changed = false;
    for (pos, crop, stage) in moving_on {
        if world.set_stage(pos, crop.id(), stage + 1) {
            growth.waited.insert(pos.into(), 0);
            changed = true;
        }
    }
    for chunk in right.into_keys() {
        if let Some(known) = growth.lights.get_mut(&chunk) {
            known.stamps = stamps_around(world, chunk);
        }
    }
    changed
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
    time: Option<Res<PlayTime>>,
    torch: TorchInHand,
) {
    let open_sky = open_sky_level(time.map_or(0, |time| time.time_of_day()));
    let torch = torch.place(&*world);
    if tick(
        world.bypass_change_detection(),
        &mut growth,
        open_sky,
        torch,
    ) {
        world.set_changed();
    }
}

/// Forgets the waits of the world the player leaves.
fn forget(mut growth: ResMut<CropGrowth>) {
    *growth = CropGrowth::default();
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashMap;

    use super::*;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::kinds::torch;
    use crate::blocks::state::BlockStates;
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
        fn set_stage(&mut self, pos: IVec3, id: &str, stage: u8) -> bool {
            self.blocks
                .insert(pos, (id.to_owned(), crops::stage_states(stage)));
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

    fn run(field: &mut Field, growth: &mut CropGrowth, ticks: u64) {
        run_under(field, growth, ticks, 15);
    }

    /// Runs `ticks` while the open sky has the light level `open_sky`.
    fn run_under(field: &mut Field, growth: &mut CropGrowth, ticks: u64, open_sky: u8) {
        for _ in 0..ticks {
            tick(field, growth, open_sky, None);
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
    fn a_crop_grows_through_its_stages_one_at_a_time() {
        // specification/BLOCKS.md, Crops: stages the player can see.
        let mut field = Field::planted(Crop::Carrot, AT, true);
        let mut growth = CropGrowth::default();
        let wait = wait_at(field.seed(), AT);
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
        let wait = wait_at(field.seed(), AT);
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
                let wait = wait_at(field.seed(), AT);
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
        let wait = wait_at(field.seed(), AT);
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
        let wait = wait_at(field.seed(), far);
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
        let wait = wait_at(made.seed(), crop);
        let mut world = World::new();
        world.insert_resource(made);
        world.init_resource::<CropGrowth>();
        let grow = world.register_system(grow::<MadeWorld>);
        // Midnight, and then noon.
        for (start, stage) in [(18_000, 0), (6_000, 1)] {
            world.insert_resource(PlayTime { start, ticks: 0 });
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
        let wait = wait_at(made.seed(), crop);
        let mut hotbar = std::array::from_fn(|_| None);
        hotbar[0] = Some(ItemStack::new(torch::ITEM_ID, 1));
        hotbar[1] = Some(ItemStack::new(Crop::Wheat.planted_item(), 1));
        let mut world = World::new();
        world.insert_resource(made);
        world.insert_resource(Inventory::from_slots(
            hotbar,
            std::array::from_fn(|_| None),
            0,
        ));
        world.insert_resource(PlayTime {
            start: 18_000,
            ticks: 0,
        });
        world.init_resource::<CropGrowth>();
        let player = world.spawn(Body::at(Vec3::ZERO, 0.0)).id();
        let grow = world.register_system(grow::<MadeWorld>);
        let mut stage_after = |away: i32, slot: usize, wall: &str| {
            world.resource_mut::<Inventory>().select(slot);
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

//! Crops grow (issue #712; `specification/BLOCKS.md`, Crops;
//! `game-mechanics/CROPS.md`, Crops): every crop in a loaded chunk moves one
//! growth stage on each time its wait runs out, until it is grown. A crop
//! whose tilled dirt is dry does not grow: it waits until water comes near.
//!
//! Each crop waits the same number of ticks at each stage, so its whole
//! growth lies between 10 and 15 minutes; the wait differs from one place to
//! the next, drawn from the world's seed, so a field does not ripen all in
//! one tick. A crop's wait runs only while its chunk is loaded, and starts
//! again at that stage when the chunk is loaded again.
//!
//! Not here yet: the light a crop needs to grow (no block light exists yet)
//! and bonemeal.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::WATER_ID;
use crate::blocks::kinds::crops::{self, Crop, GROWN_STAGE, TILLED_DIRT_ID};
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
}

/// How long each crop has waited at its stage, in ticks, by place.
#[derive(Resource, Debug, Clone, Default)]
pub struct CropGrowth {
    waited: BTreeMap<(i32, i32, i32), u64>,
}

/// The ticks the crop at `pos` waits at each stage in the world of `seed`.
pub fn wait_at(seed: WorldSeed, pos: IVec3) -> u64 {
    let mut stream = seed.stream_at(DRAWS, pos.x, pos.z);
    let draw = stream.next_u64() ^ u64::from(pos.y as u32).rotate_left(29);
    crops::ticks_per_stage(draw)
}

/// One tick of growth in `world`. Returns whether a block changed.
pub fn tick<W: CropWorld>(world: &mut W, growth: &mut CropGrowth) -> bool {
    let seed = world.seed();
    let places = world.crop_places();
    let kept: std::collections::BTreeSet<(i32, i32, i32)> =
        places.iter().map(|&pos| pos.into()).collect();
    growth.waited.retain(|place, _| kept.contains(place));
    let mut changed = false;
    for pos in places {
        let Some(crop) = world.block_id(pos).and_then(Crop::from_id) else {
            continue;
        };
        let stage = crops::stage(&world.block_states(pos));
        if stage >= GROWN_STAGE {
            growth.waited.remove(&pos.into());
            continue;
        }
        let waited = growth.waited.entry(pos.into()).or_insert(0);
        *waited = waited.saturating_add(1);
        if *waited < wait_at(seed, pos) {
            continue;
        }
        let soil = pos - IVec3::Y;
        let wet = world.block_id(soil) == Some(TILLED_DIRT_ID)
            && crops::is_wet(soil, |at| world.block_id(at) == Some(WATER_ID));
        if !wet {
            continue;
        }
        if world.set_stage(pos, crop.id(), stage + 1) {
            growth.waited.insert(pos.into(), 0);
            changed = true;
        }
    }
    changed
}

/// Crop growth in the world `W`. The world area adds it for the world it
/// shows.
pub struct CropGrowthPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for CropGrowthPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: CropWorld + Resource<Mutability = Mutable>> Plugin for CropGrowthPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<CropGrowth>()
            .add_systems(FixedUpdate, grow::<W>.run_if(playing))
            .add_systems(OnExit(AppState::InGame), forget);
    }
}

/// One tick of growth. The world counts as changed only when a crop moves
/// on, so it is not drawn again on every tick.
fn grow<W: CropWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut growth: ResMut<CropGrowth>,
) {
    if tick(world.bypass_change_detection(), &mut growth) {
        world.set_changed();
    }
}

/// Forgets the waits of the world the player leaves.
fn forget(mut growth: ResMut<CropGrowth>) {
    *growth = CropGrowth::default();
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::blocks::state::BlockStates;
    use crate::items::stack::ItemStack;

    /// A world of a few blocks.
    struct Field {
        blocks: HashMap<IVec3, (String, BlockStates)>,
    }

    impl Field {
        /// A crop of `crop` planted at `at` on tilled dirt, with water
        /// `water` blocks away along x at the dirt's height, if any.
        fn planted(crop: Crop, at: IVec3, water: Option<i32>) -> Field {
            let mut blocks = HashMap::new();
            blocks.insert(at, (crop.id().to_owned(), crops::stage_states(0)));
            blocks.insert(
                at - IVec3::Y,
                (TILLED_DIRT_ID.to_owned(), BlockStates::new()),
            );
            if let Some(away) = water {
                let pos = at - IVec3::Y + IVec3::new(away, 0, 0);
                blocks.insert(pos, (WATER_ID.to_owned(), BlockStates::new()));
            }
            Field { blocks }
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
            true
        }
    }

    const AT: IVec3 = IVec3::new(3, 65, -2);

    fn run(field: &mut Field, growth: &mut CropGrowth, ticks: u64) {
        for _ in 0..ticks {
            tick(field, growth);
        }
    }

    #[test]
    fn a_crop_on_wet_tilled_dirt_is_grown_after_10_to_15_minutes() {
        // game-mechanics/CROPS.md, Crops: 10 to 15 minutes, 20 ticks a
        // second; 8 stages from 0 to 7.
        let mut field = Field::planted(Crop::Wheat, AT, Some(4));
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
        let mut field = Field::planted(Crop::Carrot, AT, Some(1));
        let mut growth = CropGrowth::default();
        let wait = wait_at(field.seed(), AT);
        for stage in 1..=GROWN_STAGE {
            run(&mut field, &mut growth, wait);
            assert_eq!(field.stage(AT), stage);
        }
    }

    #[test]
    fn a_crop_on_dry_tilled_dirt_does_not_grow() {
        // game-mechanics/CROPS.md, Crops: water farther than 4 blocks.
        let mut field = Field::planted(Crop::Potato, AT, Some(5));
        let mut growth = CropGrowth::default();
        run(&mut field, &mut growth, 15 * 60 * 20 + 1);
        assert_eq!(field.stage(AT), 0);
    }

    #[test]
    fn a_dry_crop_grows_once_water_comes_near() {
        let mut field = Field::planted(Crop::Potato, AT, None);
        let mut growth = CropGrowth::default();
        let wait = wait_at(field.seed(), AT);
        run(&mut field, &mut growth, wait * 2);
        assert_eq!(field.stage(AT), 0, "dry");
        field.blocks.insert(
            AT + IVec3::new(0, -1, 2),
            (WATER_ID.to_owned(), BlockStates::new()),
        );
        run(&mut field, &mut growth, 1);
        assert_eq!(field.stage(AT), 1, "its wait ran out while it was dry");
    }

    #[test]
    fn crops_in_different_places_wait_different_times() {
        let seed = WorldSeed::chosen(7);
        let waits: std::collections::BTreeSet<u64> = (0..16)
            .map(|x| wait_at(seed, IVec3::new(x, 65, 0)))
            .collect();
        assert!(waits.len() > 1, "the waits differ: {waits:?}");
    }
}

//! Taking a chunk's blocks, with their states, out of the made world for a
//! save, and putting a saved chunk's blocks back with their states and
//! fluid levels.

use std::collections::BTreeMap;

use bevy::math::IVec2;

use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::placeholder::PLACEHOLDER_ID;
use crate::blocks::state::BlockStates;
use crate::ids::is_valid_id;
use crate::world::block_world::{
    BlockWorld, CHUNK_PLACES, CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL,
};
use crate::world::registry::{AIR, BlockKind, BlockRegistry};
use crate::world::streaming::{MadeWorld, SetBlockError};

use super::chunk::{
    BAND_PLACES, BANDS, BandBlocks, ChunkSave, GroundItem, HIGHEST_FLUID_LEVEL, LocalPlace,
    PlacedSoil,
};

/// Every place of a chunk, as places inside it.
#[cfg(test)]
fn places() -> impl Iterator<Item = LocalPlace> {
    let width = CHUNK_WIDTH as u8;
    (LOWEST_LEVEL as u16..=HIGHEST_LEVEL as u16).flat_map(move |y| {
        (0..width).flat_map(move |z| (0..width).map(move |x| LocalPlace::new(x, y, z)))
    })
}

/// The blocks of a made chunk, for a save; `None` when the chunk is not
/// made or lies beyond the range of block coordinates.
///
/// The chunk's stored blocks are read band by band, in place order, without
/// looking up any place (issue #501): a band of air with no fluid level is
/// skipped at once, and each other band is put into the save whole. The
/// save is the same as setting every place of the chunk one by one.
pub fn capture_chunk(world: &MadeWorld, chunk: IVec2) -> Option<ChunkSave> {
    let blocks = world.chunk_blocks(chunk)?;
    let corner = BlockWorld::chunk_corner(chunk)?;
    let mut save = ChunkSave::new(chunk);
    let levels = fluid_levels_in(world, chunk, corner);
    for band in 0..BANDS {
        let start = usize::from(band) * BAND_PLACES;
        let places = start..start + BAND_PLACES;
        let band_levels = levels.range(places.clone());
        let kinds = blocks
            .stored
            .and_then(|(kinds, _)| kinds.get(places.clone()))
            .filter(|kinds| kinds.iter().any(|&kind| kind != AIR));
        let Some(kinds) = kinds else {
            if band_levels.clone().next().is_some() {
                put_band(&mut save, band, BandCopy::air(), band_levels, start);
            }
            continue;
        };
        let states = blocks
            .stored
            .map(|(_, states)| states.range(places.clone()));
        let copy = BandCopy::of(blocks.registry, kinds, states, start);
        put_band(&mut save, band, copy, band_levels, start);
    }
    save.ground_items = world
        .items_in(chunk)
        .map(|item| GroundItem {
            stack: item.stack.clone(),
            position: item.position,
            velocity: item.velocity,
            ticks_lying: item.ticks_lying,
        })
        .collect();
    save.soils = world
        .soil_waits_in(chunk)
        .filter_map(|(pos, wait)| {
            let place = LocalPlace::new(
                u8::try_from(pos.x - corner.x).ok()?,
                u16::try_from(pos.y).ok()?,
                u8::try_from(pos.z - corner.y).ok()?,
            );
            Some(PlacedSoil { place, wait })
        })
        .collect();
    Some(save)
}

/// The fluid levels of a chunk's places, by the place's index in the chunk
/// (level by level, row by row, as the stored blocks are indexed).
fn fluid_levels_in(world: &MadeWorld, chunk: IVec2, corner: IVec2) -> BTreeMap<usize, u8> {
    let width = CHUNK_WIDTH as usize;
    world
        .fluid_levels()
        .filter(|&(pos, level)| {
            BlockWorld::chunk_of(pos) == chunk
                && (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&pos.y)
                // A level the world holds is always valid; were it not, the
                // place keeps no level rather than failing the save.
                && level <= HIGHEST_FLUID_LEVEL
        })
        .map(|(pos, level)| {
            // Each part is in range: the place lies in the chunk and inside
            // the world height.
            let x = (pos.x - corner.x) as usize;
            let z = (pos.z - corner.y) as usize;
            let y = (pos.y - LOWEST_LEVEL) as usize;
            (y * width * width + z * width + x, level)
        })
        .collect()
}

/// One band of a chunk, copied for a save.
struct BandCopy {
    /// The blocks the band uses, air first.
    palette: Vec<(String, BlockStates)>,
    /// The palette index of each place.
    indices: Box<[u16]>,
    /// The places, by index in the chunk, whose id could not be saved: they
    /// are left as air and keep no fluid level.
    refused: Vec<usize>,
    /// Whether any place holds a block that is not air.
    any_block: bool,
}

impl BandCopy {
    fn air() -> Self {
        BandCopy {
            palette: vec![(AIR_ID.to_owned(), BlockStates::new())],
            indices: vec![0; BAND_PLACES].into_boxed_slice(),
            refused: Vec::new(),
            any_block: false,
        }
    }

    /// The band whose places hold `kinds` and, where they have any, the
    /// `states`; the first place's index in the chunk is `start`.
    fn of<'a>(
        registry: &BlockRegistry,
        kinds: &[BlockKind],
        states: Option<impl Iterator<Item = (&'a usize, &'a BlockStates)>>,
        start: usize,
    ) -> Self {
        let mut copy = Self::air();
        // What each palette entry was made from: a kind, with its states
        // when it has any. Air is entry 0.
        let mut keys: Vec<(BlockKind, Option<&BlockStates>)> = vec![(AIR, None)];
        let mut cannot_save: Vec<BlockKind> = Vec::new();
        let mut last = 0usize;
        let mut states = states.map(Iterator::peekable);
        for (offset, (&kind, slot)) in kinds.iter().zip(copy.indices.iter_mut()).enumerate() {
            let index = start + offset;
            let mut own_states = None;
            if let Some(states) = states.as_mut() {
                while let Some(&(&at, found)) = states.peek() {
                    if at > index {
                        break;
                    }
                    if at == index && !found.is_empty() {
                        own_states = Some(found);
                    }
                    states.next();
                }
            }
            if kind == AIR {
                continue;
            }
            let key = (kind, own_states);
            let found = if keys.get(last) == Some(&key) {
                Some(last)
            } else {
                keys.iter().position(|known| *known == key)
            };
            let entry = match found {
                Some(entry) => entry,
                None => {
                    // An id the world holds is always valid; were it not,
                    // the place is left as air rather than failing the
                    // whole save.
                    if cannot_save.contains(&kind) {
                        copy.refused.push(index);
                        continue;
                    }
                    // A kind the registry cannot name is air.
                    let Some(id) = registry.id(kind) else {
                        continue;
                    };
                    if !is_valid_id(id) {
                        cannot_save.push(kind);
                        copy.refused.push(index);
                        continue;
                    }
                    let entry_states = own_states.cloned().unwrap_or_default();
                    copy.palette.push((id.to_owned(), entry_states));
                    keys.push(key);
                    keys.len() - 1
                }
            };
            last = entry;
            copy.any_block = true;
            // The palette has at most one entry per place and air, so every
            // entry fits.
            *slot = entry as u16;
        }
        copy
    }
}

/// Puts a copied band and its fluid levels into the save, unless it holds
/// nothing at all: then the save leaves the band out, as it does for a band
/// no place of which was ever set.
fn put_band<'a>(
    save: &mut ChunkSave,
    band: u8,
    copy: BandCopy,
    levels: impl Iterator<Item = (&'a usize, &'a u8)>,
    start: usize,
) {
    let fluids: BTreeMap<u16, u8> = levels
        .filter(|(index, _)| !copy.refused.contains(index))
        .map(|(&index, &level)| ((index - start) as u16, level))
        .collect();
    if !copy.any_block && fluids.is_empty() {
        return;
    }
    // Every part of the copy is valid, so the band is always put; were it
    // not, the band is left as air rather than failing the whole save.
    let _ = save.put_band(band, copy.palette, copy.indices, fluids);
}

/// Puts a saved chunk's blocks into the made world, every place of it, made
/// or not, replacing what it held. A band damaged in the save is filled with
/// the placeholder block (`specification/WORLD.md`, Saves: the damaged parts
/// are shown as placeholders), never with what the seed makes.
///
/// The chunk is built band by band from the save's palettes and put into
/// the world whole (issue #500): each palette entry is looked up once, no
/// place is looked up or written by itself, a band of air costs nothing
/// more, and the chunk is not first made from the seed. When the chunk
/// cannot be put back, the world is left as it was.
pub fn restore_chunk(world: &mut MadeWorld, saved: &ChunkSave) -> Result<(), SetBlockError> {
    let chunk = saved.chunk();
    let Some(corner) = BlockWorld::chunk_corner(chunk) else {
        return Err(SetBlockError::NotMade(chunk));
    };
    let mut kinds = vec![AIR; CHUNK_PLACES].into_boxed_slice();
    let mut states = BTreeMap::new();
    let mut levels = Vec::new();
    for band in 0..BANDS {
        let start = usize::from(band) * BAND_PLACES;
        let Some(slots) = kinds.get_mut(start..start + BAND_PLACES) else {
            continue;
        };
        match saved.band_blocks(band) {
            BandBlocks::Air => {}
            BandBlocks::Damaged => slots.fill(world.kind_of(PLACEHOLDER_ID)?),
            BandBlocks::Blocks {
                palette,
                indices,
                fluids,
            } => {
                let entries = palette
                    .iter()
                    .map(|(id, _)| world.kind_of(id))
                    .collect::<Result<Vec<_>, _>>()?;
                for (offset, (slot, &entry)) in slots.iter_mut().zip(indices).enumerate() {
                    let entry = usize::from(entry);
                    // A save's indices always name an entry; were one not,
                    // the place is air.
                    let kind = entries.get(entry).copied().unwrap_or(AIR);
                    *slot = kind;
                    if let Some((_, own)) = palette.get(entry)
                        && kind != AIR
                        && !own.is_empty()
                    {
                        states.insert(start + offset, own.clone());
                    }
                }
                levels.extend(
                    fluids
                        .iter()
                        .map(|(&index, &level)| (start + usize::from(index), level)),
                );
            }
        }
    }
    world.load_chunk(chunk, kinds, states, &levels)?;
    world.forget_items_in(chunk);
    for item in &saved.ground_items {
        world.load_item(
            chunk,
            item.stack.clone(),
            item.position,
            item.velocity,
            item.ticks_lying,
        );
    }
    for soil in &saved.soils {
        world.load_soil_wait(soil.place.in_world(corner), soil.wait);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use bevy::math::IVec3;

    use super::*;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::blocks::state::NO_STATES;
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::file::{open_world, write_world};
    use crate::save::metadata::WorldSettings;
    use crate::worldgen::WorldSeed;

    /// Every block of a chunk, by id; air is `None`.
    fn blocks(world: &MadeWorld, chunk: IVec2) -> Vec<Option<String>> {
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        places()
            .map(|place| world.block_id(place.in_world(corner)).map(str::to_owned))
            .collect()
    }

    // The user's decision: each dropped item's position is saved and
    // restored, and items that do not join on the ground stay apart after a
    // reload too.
    #[test]
    fn dropped_items_reload_at_their_places_through_a_save_file() {
        use crate::items::stack::ItemStack;
        use bevy::math::Vec3;

        let seed = WorldSeed::chosen(78);
        let chunk = IVec2::new(2, -3);
        let mut world = MadeWorld::new(seed);
        world.make_chunk(chunk);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        // 0.1 and 0.3 are not exact in binary: the places read back to the bit.
        let here = Vec3::new(corner.x as f32 + 3.1, 70.3, corner.y as f32 + 9.7);
        let dirt = ItemStack::new("wanderlands:item:dirt", 1);
        world.put_item(here, dirt.clone(), true);
        world.put_item(here, dirt.clone(), true);
        world.put_item(
            here + Vec3::X,
            ItemStack::new("gone_pack:item:gem", 64),
            true,
        );
        world.drop_item(
            IVec3::new(corner.x + 5, 66, corner.y + 1),
            "wanderlands:item:sand",
            2,
        );
        let lying = |world: &MadeWorld| {
            world
                .items_in(chunk)
                .map(|item| {
                    (
                        item.stack.clone(),
                        item.position.to_array().map(f32::to_bits),
                    )
                })
                .collect::<Vec<_>>()
        };
        let before = lying(&world);
        assert_eq!(before.len(), 4);

        let settings = WorldSettings {
            name: "Items".to_owned(),
            seed,
            time_of_day: 0,
            difficulty: Difficulty::Peaceful,
            game_mode: GameMode::Survival,
            player_chunk: chunk,
            player: None,
            inventory: None,
            vitals: None,
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(
            write_world(
                &mut bytes,
                &settings,
                &saved,
                &Default::default(),
                &Default::default()
            )
            .is_ok()
        );
        let loaded = open_world(Cursor::new(&bytes[..]))
            .ok()
            .and_then(|mut opened| opened.load_chunk(chunk));
        let mut reloaded = MadeWorld::new(seed);
        if let Some(loaded) = loaded {
            assert!(loaded.damage.is_empty(), "{:?}", loaded.damage);
            assert_eq!(restore_chunk(&mut reloaded, &loaded.chunk), Ok(()));
        }
        assert_eq!(
            lying(&reloaded),
            before,
            "the same items, at the same places"
        );
    }

    // game-mechanics/MISC.md, Items on the ground: the time an item has lain
    // counts only while its chunk is loaded, and a saved item keeps it, so
    // after a reload it lies only for the time it had left.
    #[test]
    fn an_item_lies_only_its_time_left_after_a_reload() {
        use crate::inventory::drops::age;
        use crate::items::stack::ItemStack;
        use bevy::math::Vec3;

        let seed = WorldSeed::chosen(79);
        let chunk = IVec2::new(1, 1);
        let mut world = MadeWorld::new(seed);
        world.make_chunk(chunk);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let here = Vec3::new(corner.x as f32 + 4.5, 70.0, corner.y as f32 + 4.5);
        world.put_item(here, ItemStack::new("wanderlands:item:dirt", 1), true);
        let lies = crate::scripting::content::active().carrying().item_lies;
        let lain = lies / 2;
        for _ in 0..lain {
            age(world.items_mut());
        }

        let settings = WorldSettings {
            name: "Aging".to_owned(),
            seed,
            time_of_day: 0,
            difficulty: Difficulty::Peaceful,
            game_mode: GameMode::Survival,
            player_chunk: chunk,
            player: None,
            inventory: None,
            vitals: None,
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(
            write_world(
                &mut bytes,
                &settings,
                &saved,
                &Default::default(),
                &Default::default()
            )
            .is_ok()
        );
        let loaded = open_world(Cursor::new(&bytes[..]))
            .ok()
            .and_then(|mut opened| opened.load_chunk(chunk));
        let mut reloaded = MadeWorld::new(seed);
        if let Some(loaded) = loaded {
            assert_eq!(restore_chunk(&mut reloaded, &loaded.chunk), Ok(()));
        }
        assert_eq!(reloaded.items_in(chunk).count(), 1, "the item reloads");
        for _ in 1..lies - lain {
            age(reloaded.items_mut());
        }
        assert_eq!(
            reloaded.items_in(chunk).count(),
            1,
            "still there one tick before the time it had left is over"
        );
        age(reloaded.items_mut());
        assert_eq!(
            reloaded.items_in(chunk).count(),
            0,
            "gone once the time it had left is over"
        );
    }

    // Acceptance: a changed chunk reloads identical into a world of the same
    // seed, through a save file.
    #[test]
    fn a_changed_chunk_reloads_identical() {
        let seed = WorldSeed::chosen(77);
        let chunk = IVec2::new(-1, 2);
        let mut world = MadeWorld::new(seed);
        world.make_chunk(chunk);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let changes = [
            (IVec3::new(corner.x, 0, corner.y), AIR_ID),
            (
                IVec3::new(corner.x + 3, 140, corner.y + 4),
                "wanderlands:block:furnace",
            ),
            (
                IVec3::new(corner.x + 15, 255, corner.y + 15),
                "gone_pack:block:lamp",
            ),
        ];
        for (pos, id) in changes {
            assert_eq!(world.set_block(pos, id), Ok(()), "{id} at {pos}");
        }
        let changed = blocks(&world, chunk);
        let mut fresh = MadeWorld::new(seed);
        fresh.make_chunk(chunk);
        assert!(blocks(&fresh, chunk) != changed, "the chunk was changed");

        let settings = WorldSettings {
            name: "Test".to_owned(),
            seed,
            time_of_day: 0,
            difficulty: Difficulty::Peaceful,
            game_mode: GameMode::Survival,
            player_chunk: chunk,
            player: None,
            inventory: None,
            vitals: None,
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(
            write_world(
                &mut bytes,
                &settings,
                &saved,
                &Default::default(),
                &Default::default()
            )
            .is_ok()
        );
        let loaded = open_world(Cursor::new(&bytes[..]))
            .ok()
            .and_then(|mut opened| opened.load_chunk(chunk));
        let mut reloaded = MadeWorld::new(seed);
        if let Some(loaded) = loaded {
            assert!(loaded.damage.is_empty(), "{:?}", loaded.damage);
            assert_eq!(restore_chunk(&mut reloaded, &loaded.chunk), Ok(()));
        }
        assert!(
            blocks(&reloaded, chunk) == changed,
            "the chunk reloads identical"
        );
    }

    // Issue #418, acceptance: a world saved and reopened gives back the same
    // blocks, states included, and a saved chunk is put back with its states
    // the same way a block is placed.
    #[test]
    fn block_states_reload_identical_through_a_save_file() {
        use crate::blocks::state::{BlockStates, ORIENTATION, TREE_TYPE};
        use crate::save::chunk::tests::sample_states;

        let seed = WorldSeed::chosen(31);
        let chunk = IVec2::new(4, -6);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let mut world = MadeWorld::new(seed);
        world.make_chunk(chunk);
        for (place, id, states) in sample_states() {
            let pos = place.in_world(corner);
            assert_eq!(world.set_block_with_states(pos, id, &states), Ok(()));
            assert_eq!(world.block_states(pos), &states, "{id} keeps its states");
        }
        let log = IVec3::new(corner.x + 9, 80, corner.y + 9);
        let lying = BlockStates::new()
            .with(TREE_TYPE, "birch")
            .and_then(|s| s.with(ORIENTATION, "z"))
            .unwrap_or_default();
        assert_eq!(
            world.set_block_with_states(log, "wanderlands:block:log", &lying),
            Ok(())
        );

        let settings = WorldSettings {
            name: "States".to_owned(),
            seed,
            time_of_day: 0,
            difficulty: Difficulty::Peaceful,
            game_mode: GameMode::Creative,
            player_chunk: chunk,
            player: None,
            inventory: None,
            vitals: None,
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(
            write_world(
                &mut bytes,
                &settings,
                &saved,
                &Default::default(),
                &Default::default()
            )
            .is_ok()
        );
        let loaded = open_world(Cursor::new(&bytes[..]))
            .ok()
            .and_then(|mut opened| opened.load_chunk(chunk));
        let mut reloaded = MadeWorld::new(seed);
        assert!(loaded.is_some(), "the save holds the chunk");
        if let Some(loaded) = loaded {
            assert!(loaded.damage.is_empty(), "{:?}", loaded.damage);
            assert_eq!(restore_chunk(&mut reloaded, &loaded.chunk), Ok(()));
        }
        for (place, id, states) in sample_states() {
            let pos = place.in_world(corner);
            assert_eq!(reloaded.block_id(pos), Some(id), "{pos}");
            assert_eq!(reloaded.block_states(pos), &states, "{id} at {pos}");
        }
        assert_eq!(
            reloaded.block_states(log),
            &lying,
            "the log keeps its orientation"
        );
        let floor = IVec3::new(corner.x, 0, corner.y);
        assert_eq!(
            reloaded.block_states(floor),
            &BlockStates::new(),
            "a block without states has none after loading"
        );
    }

    // game-mechanics/BLOCKS.md, Blocks: ids and states: a furnace's facing
    // and whether it is lit are its states, which the save keeps
    // (game-mechanics/SAVING.md, Save file), so a burning furnace that faces
    // east shows its lit front to the east again after the world is saved and
    // opened.
    #[test]
    fn a_furnace_keeps_its_front_and_its_fire_through_a_save_file() {
        use crate::blocks::kinds::furnace::{self, FURNACE_ID};
        use crate::render::flat_world::DrawnWorld;

        let seed = WorldSeed::chosen(31);
        let chunk = IVec2::new(1, 1);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let mut world = MadeWorld::new(seed);
        world.make_chunk(chunk);
        let at = IVec3::new(corner.x + 5, 120, corner.y + 5);
        // Yaw a quarter turn to the left looks west, so the player stands
        // east of the furnace and its front faces east.
        let placed = furnace::placed_states(std::f32::consts::FRAC_PI_2);
        let burning = furnace::with_lit(&placed, true);
        assert_eq!(
            world.set_block_with_states(at, FURNACE_ID, &burning),
            Ok(())
        );

        let settings = WorldSettings {
            name: "Furnace".to_owned(),
            seed,
            time_of_day: 0,
            difficulty: Difficulty::Peaceful,
            game_mode: GameMode::Survival,
            player_chunk: chunk,
            player: None,
            inventory: None,
            vitals: None,
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(
            write_world(
                &mut bytes,
                &settings,
                &saved,
                &Default::default(),
                &Default::default()
            )
            .is_ok()
        );
        let loaded = open_world(Cursor::new(&bytes[..]))
            .ok()
            .and_then(|mut opened| opened.load_chunk(chunk));
        assert!(loaded.is_some(), "the save holds the chunk");
        let mut reloaded = MadeWorld::new(seed);
        if let Some(loaded) = loaded {
            assert_eq!(restore_chunk(&mut reloaded, &loaded.chunk), Ok(()));
        }
        assert_eq!(reloaded.block_id(at), Some(FURNACE_ID));
        assert!(furnace::is_lit(reloaded.block_states(at)), "still lit");
        assert_eq!(
            DrawnWorld::face_look(&reloaded, at, IVec3::X).0.as_deref(),
            Some(furnace::FRONT_LIT_TEXTURE),
            "the lit front still faces east"
        );
    }

    // specification/FIRE.md: a fire is saved with its age and burns on after
    // the world is opened again.
    #[test]
    fn a_fire_keeps_its_age_and_burns_on_through_a_save_file() {
        use crate::fire::{self, FIRE_ID};

        let seed = WorldSeed::chosen(31);
        let chunk = IVec2::new(1, 1);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let mut world = MadeWorld::new(seed);
        world.make_chunk(chunk);
        let at = IVec3::new(corner.x + 5, 120, corner.y + 5);
        let burning = fire::age_states(7);
        assert_eq!(world.set_block_with_states(at, FIRE_ID, &burning), Ok(()));

        let settings = WorldSettings {
            name: "Fire".to_owned(),
            seed,
            time_of_day: 0,
            difficulty: Difficulty::Peaceful,
            game_mode: GameMode::Survival,
            player_chunk: chunk,
            player: None,
            inventory: None,
            vitals: None,
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(
            write_world(
                &mut bytes,
                &settings,
                &saved,
                &Default::default(),
                &Default::default()
            )
            .is_ok()
        );
        let loaded = open_world(Cursor::new(&bytes[..]))
            .ok()
            .and_then(|mut opened| opened.load_chunk(chunk));
        assert!(loaded.is_some(), "the save holds the chunk");
        let mut reloaded = MadeWorld::new(seed);
        if let Some(loaded) = loaded {
            assert_eq!(restore_chunk(&mut reloaded, &loaded.chunk), Ok(()));
        }
        assert_eq!(fire::age(reloaded.block_states(at)), 7);
        assert_eq!(
            reloaded.fire_places(),
            [at],
            "it is among the fires that burn"
        );
    }

    // Issue #426, acceptance: a chunk is made and saved with levels 0 to 255
    // only (game-mechanics/WORLD.md, World height).
    #[test]
    fn a_made_chunk_has_no_level_above_255() {
        let chunk = IVec2::new(0, 0);
        let mut world = MadeWorld::new(WorldSeed::chosen(5));
        world.make_chunk(chunk);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let above = IVec3::new(corner.x, 256, corner.y);
        assert!(
            world.set_block(above, "wanderlands:block:stone").is_err(),
            "no block is placed at level 256"
        );
        assert_eq!(world.block_id(above), None, "nothing is made at level 256");
        assert!(
            world.set_block(
                IVec3::new(corner.x, 255, corner.y),
                "wanderlands:block:stone"
            ) == Ok(()),
            "a block is placed at level 255"
        );
        let saved = capture_chunk(&world, chunk);
        assert!(
            saved
                .iter()
                .all(|save| save.block(LocalPlace::new(0, 256, 0)).is_none()),
            "the save holds no level above 255"
        );
        assert_eq!(
            saved.and_then(|save| save.block(LocalPlace::new(0, 255, 0)).map(str::to_owned)),
            Some("wanderlands:block:stone".to_owned()),
            "the save holds level 255"
        );
    }

    // Issue #34, acceptance (specification/WORLD.md, Saves): a band of a
    // chunk whose blocks cannot be read is put back as placeholder blocks,
    // every place of it, never as what the seed makes and never as a hole;
    // the bands that read back whole are as the save held them.
    #[test]
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn a_damaged_band_is_put_back_as_placeholder_blocks() {
        use crate::save::chunk::{decode, encode};

        let chunk = IVec2::new(2, -3);
        let mut saved = ChunkSave::new(chunk);
        let kept = LocalPlace::new(7, 64, 7);
        assert_eq!(
            saved.set_block(LocalPlace::new(0, 0, 0), "wanderlands:block:bedrock"),
            Ok(())
        );
        assert_eq!(saved.set_block(kept, "wanderlands:block:furnace"), Ok(()));
        let mut bytes = encode(&saved);
        // The header is 13 bytes; the first band, band 0, starts with its
        // number and its length, then its own bytes, checked by its CRC-32.
        bytes[13 + 1 + 4] ^= 0xff;
        let decoded = decode(&bytes, chunk);
        let Some((damaged, found)) = decoded else {
            panic!("the chunk itself is still readable");
        };
        assert_eq!(found.bands, vec![0], "only band 0 is damaged");

        let mut world = MadeWorld::new(WorldSeed::chosen(9));
        assert_eq!(restore_chunk(&mut world, &damaged), Ok(()));
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        for place in places().filter(|place| place.y < 16) {
            assert_eq!(
                world.block_id(place.in_world(corner)),
                Some(PLACEHOLDER_ID),
                "{place:?} of the damaged band"
            );
        }
        assert_eq!(
            world.block_id(kept.in_world(corner)),
            Some("wanderlands:block:furnace"),
            "a whole band is as the save held it"
        );
        assert_eq!(
            world.block_id(LocalPlace::new(7, 16, 7).in_world(corner)),
            None,
            "air of a whole band stays air"
        );
    }

    // A chunk the save lost altogether is placeholder blocks from the lowest
    // level to the highest.
    #[test]
    fn a_lost_chunk_is_put_back_as_placeholder_blocks() {
        let chunk = IVec2::new(0, 1);
        let mut world = MadeWorld::new(WorldSeed::chosen(9));
        assert_eq!(
            restore_chunk(&mut world, &ChunkSave::all_damaged(chunk)),
            Ok(())
        );
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        assert!(
            places().all(|place| world.block_id(place.in_world(corner)) == Some(PLACEHOLDER_ID)),
            "every place of the lost chunk is a placeholder"
        );
    }

    // Issue #491: the made world is the played world, so its fluid levels
    // are saved with its blocks and come back with them.
    #[test]
    fn fluid_levels_reload_with_their_blocks() {
        let seed = WorldSeed::chosen(12);
        let chunk = IVec2::new(1, 1);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let water = IVec3::new(corner.x + 2, 150, corner.y + 3);
        let mut world = MadeWorld::new(seed);
        world.make_chunk(chunk);
        assert_eq!(
            world.load_block(
                water,
                crate::blocks::breaking::WATER_ID,
                &NO_STATES,
                Some(3)
            ),
            Ok(())
        );
        let saved = capture_chunk(&world, chunk);
        let mut reloaded = MadeWorld::new(seed);
        if let Some(saved) = &saved {
            assert_eq!(restore_chunk(&mut reloaded, saved), Ok(()));
        }
        assert_eq!(reloaded.fluid_level(water), Some(3));
        assert_eq!(
            reloaded.block_id(water),
            Some(crate::blocks::breaking::WATER_ID)
        );
    }

    /// The capture as it was before issue #501: every place of the chunk
    /// looked up one by one. The quick capture must give the same save.
    pub(crate) fn capture_place_by_place(world: &MadeWorld, chunk: IVec2) -> Option<ChunkSave> {
        if !world.is_made(chunk) {
            return None;
        }
        let corner = BlockWorld::chunk_corner(chunk)?;
        let mut save = ChunkSave::new(chunk);
        for place in places() {
            let pos = place.in_world(corner);
            if let Some(id) = world.block_id(pos)
                && save
                    .set_block_with_states(place, id, world.block_states(pos))
                    .is_err()
            {
                continue;
            }
            if let Some(level) = world.fluid_level(pos)
                && save.set_fluid_level(place, Some(level)).is_err()
            {
                continue;
            }
        }
        Some(save)
    }

    /// A world of a few made chunks with every kind of change a save keeps:
    /// blocks broken and placed, unknown ids, states, fluid levels on water
    /// and on air, at band edges and at the lowest and highest level.
    pub(crate) fn changed_world() -> (MadeWorld, Vec<IVec2>) {
        use crate::blocks::state::{BlockStates, ORIENTATION, TREE_TYPE};

        let mut world = MadeWorld::new(WorldSeed::chosen(501));
        let chunks = vec![
            IVec2::new(0, 0),
            IVec2::new(1, 0),
            IVec2::new(-1, 2),
            IVec2::new(3, -2),
        ];
        for &chunk in &chunks {
            world.make_chunk(chunk);
        }
        let corner = BlockWorld::chunk_corner(IVec2::new(1, 0)).unwrap_or_default();
        let at = |x: i32, y: i32, z: i32| IVec3::new(corner.x + x, y, corner.y + z);
        let lying = BlockStates::new()
            .with(TREE_TYPE, "birch")
            .and_then(|s| s.with(ORIENTATION, "z"))
            .unwrap_or_default();
        let changes: [(IVec3, &str, BlockStates, Option<u8>); 9] = [
            (at(0, 0, 0), AIR_ID, BlockStates::new(), None),
            (
                at(5, 15, 5),
                "wanderlands:block:furnace",
                BlockStates::new(),
                None,
            ),
            (at(5, 16, 5), "wanderlands:block:log", lying.clone(), None),
            (at(6, 16, 5), "wanderlands:block:log", lying, None),
            (
                at(7, 100, 7),
                "gone_pack:block:lamp",
                BlockStates::new(),
                None,
            ),
            (
                at(15, 255, 15),
                "wanderlands:block:stone",
                BlockStates::new(),
                None,
            ),
            (
                at(2, 150, 3),
                crate::blocks::breaking::WATER_ID,
                BlockStates::new(),
                Some(3),
            ),
            (at(3, 200, 3), AIR_ID, BlockStates::new(), Some(1)),
            (
                at(9, 64, 9),
                crate::blocks::breaking::WATER_ID,
                BlockStates::new(),
                Some(8),
            ),
        ];
        for (pos, id, states, level) in changes {
            assert_eq!(world.load_block(pos, id, &states, level), Ok(()), "{id}");
        }
        (world, chunks)
    }

    // Issue #501: the quick capture holds exactly what the place-by-place
    // capture held, so the save file is the same byte for byte.
    #[test]
    fn the_quick_capture_saves_the_same_bytes_as_a_place_by_place_copy() {
        use crate::save::chunk::encode;

        let (world, chunks) = changed_world();
        for chunk in chunks {
            let quick = capture_chunk(&world, chunk);
            let slow = capture_place_by_place(&world, chunk);
            assert!(quick.is_some(), "{chunk} is captured");
            assert!(quick == slow, "{chunk} holds the same blocks");
            assert_eq!(
                quick.as_ref().map(encode),
                slow.as_ref().map(encode),
                "{chunk} is stored as the same bytes"
            );
        }
    }

    // Issue #501: a chunk of air only, or with a fluid level in air only, is
    // captured as the place-by-place copy captured it.
    #[test]
    fn a_chunk_of_air_is_captured_as_before() {
        use crate::save::chunk::encode;

        let mut world = MadeWorld::new(WorldSeed::chosen(3));
        let chunk = IVec2::new(0, 0);
        world.make_chunk(chunk);
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        for place in places() {
            let pos = place.in_world(corner);
            if world.block_id(pos).is_some() {
                assert_eq!(world.set_block(pos, AIR_ID), Ok(()));
            }
        }
        let air = IVec3::new(corner.x + 1, 40, corner.y + 1);
        assert_eq!(world.load_block(air, AIR_ID, &NO_STATES, Some(2)), Ok(()));
        let quick = capture_chunk(&world, chunk);
        let slow = capture_place_by_place(&world, chunk);
        assert_eq!(quick.as_ref().map(encode), slow.as_ref().map(encode));
        assert_eq!(
            quick.and_then(|save| save.fluid_level(LocalPlace::new(1, 40, 1))),
            Some(2)
        );
    }

    // Issue #500: a chunk put back holds exactly what it held when it was
    // captured: every block, state and fluid level, damaged bands aside.
    #[test]
    fn a_restored_chunk_is_the_same_place_by_place() {
        let (world, chunks) = changed_world();
        let mut reloaded = MadeWorld::new(world.seed());
        for &chunk in &chunks {
            let saved = capture_chunk(&world, chunk);
            assert!(saved.is_some(), "{chunk} is captured");
            if let Some(saved) = &saved {
                assert_eq!(restore_chunk(&mut reloaded, saved), Ok(()));
            }
            let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
            let differs = places().map(|place| place.in_world(corner)).find(|&pos| {
                world.block_id(pos) != reloaded.block_id(pos)
                    || world.block_states(pos) != reloaded.block_states(pos)
                    || world.fluid_level(pos) != reloaded.fluid_level(pos)
            });
            assert_eq!(differs, None, "{chunk} differs");
            assert!(reloaded.is_changed(chunk), "{chunk} is kept again");
        }
        assert!(!reloaded.has_touched(), "falling is not woken");
        assert!(
            reloaded.take_fluid_touched().is_empty(),
            "the fluids are not woken"
        );
    }

    #[test]
    fn a_chunk_not_made_is_not_captured() {
        let world = MadeWorld::new(WorldSeed::chosen(1));
        assert_eq!(capture_chunk(&world, IVec2::ZERO), None);
    }
}

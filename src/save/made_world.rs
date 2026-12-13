//! Taking a chunk's blocks, with their states, out of the made world for a
//! save, and putting a saved chunk's blocks back with their states and
//! fluid levels.

use bevy::math::IVec2;

use crate::blocks::kinds::placeholder::PLACEHOLDER_ID;
use crate::blocks::state::NO_STATES;
use crate::world::block_world::{BlockWorld, CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};
use crate::world::streaming::{MadeWorld, SetBlockError};

use super::chunk::{ChunkSave, LocalPlace};

/// Every place of a chunk, as places inside it.
fn places() -> impl Iterator<Item = LocalPlace> {
    let width = CHUNK_WIDTH as u8;
    (LOWEST_LEVEL as u16..=HIGHEST_LEVEL as u16).flat_map(move |y| {
        (0..width).flat_map(move |z| (0..width).map(move |x| LocalPlace::new(x, y, z)))
    })
}

/// The blocks of a made chunk, for a save; `None` when the chunk is not
/// made or lies beyond the range of block coordinates.
pub fn capture_chunk(world: &MadeWorld, chunk: IVec2) -> Option<ChunkSave> {
    if !world.made_chunks().contains(&chunk) {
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
            // An id the world holds is always valid; were it not, the place
            // is left as air rather than failing the whole save.
            continue;
        }
        if let Some(level) = world.fluid_level(pos)
            && save.set_fluid_level(place, Some(level)).is_err()
        {
            // A level the world holds is always valid; were it not, the
            // place keeps no level rather than failing the save.
            continue;
        }
    }
    Some(save)
}

/// Puts a saved chunk's blocks into the made world, every place of it. A
/// band damaged in the save is filled with the placeholder block
/// (`specification/WORLD.md`, Saves: the damaged parts are shown as
/// placeholders), never with what the seed makes.
pub fn restore_chunk(world: &mut MadeWorld, saved: &ChunkSave) -> Result<(), SetBlockError> {
    let chunk = saved.chunk();
    let Some(corner) = BlockWorld::chunk_corner(chunk) else {
        return Err(SetBlockError::NotMade(chunk));
    };
    world.make_chunk(chunk);
    for place in places() {
        // Every place of `places` lies inside the chunk, so `None` means the
        // place's band was damaged in the save.
        let (id, states) = match (saved.block(place), saved.block_states(place)) {
            (Some(id), Some(states)) => (id, states),
            _ => (PLACEHOLDER_ID, &NO_STATES),
        };
        world.load_block(place.in_world(corner), id, states, saved.fluid_level(place))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use bevy::math::IVec3;

    use super::*;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::file::{open_world, write_world};
    use crate::save::metadata::WorldSettings;
    use crate::worldgen::WorldSeed;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Every block of a chunk, by id; air is `None`.
    fn blocks(world: &MadeWorld, chunk: IVec2) -> Vec<Option<String>> {
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        places()
            .map(|place| world.block_id(place.in_world(corner)).map(str::to_owned))
            .collect()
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
                "wanderlands:furnace",
            ),
            (
                IVec3::new(corner.x + 15, 255, corner.y + 15),
                "gone_pack:lamp",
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
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(write_world(&mut bytes, &settings, &saved).is_ok());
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
            world.set_block_with_states(log, "wanderlands:log", &lying),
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
        };
        let mut bytes = Vec::new();
        let saved = capture_chunk(&world, chunk).into_iter().collect::<Vec<_>>();
        assert!(write_world(&mut bytes, &settings, &saved).is_ok());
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
            world.set_block(above, "wanderlands:stone").is_err(),
            "no block is placed at level 256"
        );
        assert_eq!(world.block_id(above), None, "nothing is made at level 256");
        assert!(
            world.set_block(IVec3::new(corner.x, 255, corner.y), "wanderlands:stone") == Ok(()),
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
            Some("wanderlands:stone".to_owned()),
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
            saved.set_block(LocalPlace::new(0, 0, 0), "wanderlands:bedrock"),
            Ok(())
        );
        assert_eq!(saved.set_block(kept, "wanderlands:furnace"), Ok(()));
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
            Some("wanderlands:furnace"),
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

    #[test]
    fn a_chunk_not_made_is_not_captured() {
        let world = MadeWorld::new(WorldSeed::chosen(1));
        assert_eq!(capture_chunk(&world, IVec2::ZERO), None);
    }
}

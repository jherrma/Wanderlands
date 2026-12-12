//! Taking a chunk's blocks out of the made world for a save, and putting a
//! saved chunk's blocks back.

use bevy::math::IVec2;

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
        if let Some(id) = world.block_id(place.in_world(corner))
            && save.set_block(place, id).is_err()
        {
            // An id the world holds is always valid; were it not, the place
            // is left as air rather than failing the whole save.
            continue;
        }
    }
    Some(save)
}

/// Puts a saved chunk's blocks into the made world. The chunk is first made
/// from the seed; every band the save holds whole then replaces what was
/// made, so a band damaged in the save keeps the blocks made from the seed.
pub fn restore_chunk(world: &mut MadeWorld, saved: &ChunkSave) -> Result<(), SetBlockError> {
    let chunk = saved.chunk();
    let Some(corner) = BlockWorld::chunk_corner(chunk) else {
        return Err(SetBlockError::NotMade(chunk));
    };
    world.make_chunk(chunk);
    for place in places() {
        if let Some(id) = saved.block(place) {
            world.set_block(place.in_world(corner), id)?;
        }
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

    #[test]
    fn a_chunk_not_made_is_not_captured() {
        let world = MadeWorld::new(WorldSeed::chosen(1));
        assert_eq!(capture_chunk(&world, IVec2::ZERO), None);
    }
}

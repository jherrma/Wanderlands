//! The simulation distance and the view distance: how far from a player the
//! world keeps working, and how far it is shown.

use bevy::math::IVec3;
use bevy::prelude::Resource;

use super::block_world::BlockWorld;
use crate::settings::Settings;

/// The distances the player can choose, both for the simulation distance and
/// for the view distance: the odd squares of 3 by 3 to 25 by 25 chunks, from
/// 9 to 625 chunks (`game-mechanics/WORLD.md`, Simulation distance). A new
/// player starts with 25 for both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChunkDistance {
    Chunks9,
    #[default]
    Chunks25,
    Chunks49,
    Chunks81,
    Chunks121,
    Chunks169,
    Chunks225,
    Chunks289,
    Chunks361,
    Chunks441,
    Chunks529,
    Chunks625,
}

impl ChunkDistance {
    /// The side of the square, in chunks.
    pub const fn side(self) -> i32 {
        match self {
            ChunkDistance::Chunks9 => 3,
            ChunkDistance::Chunks25 => 5,
            ChunkDistance::Chunks49 => 7,
            ChunkDistance::Chunks81 => 9,
            ChunkDistance::Chunks121 => 11,
            ChunkDistance::Chunks169 => 13,
            ChunkDistance::Chunks225 => 15,
            ChunkDistance::Chunks289 => 17,
            ChunkDistance::Chunks361 => 19,
            ChunkDistance::Chunks441 => 21,
            ChunkDistance::Chunks529 => 23,
            ChunkDistance::Chunks625 => 25,
        }
    }

    /// Every distance, nearest first.
    pub const ALL: [ChunkDistance; 12] = [
        ChunkDistance::Chunks9,
        ChunkDistance::Chunks25,
        ChunkDistance::Chunks49,
        ChunkDistance::Chunks81,
        ChunkDistance::Chunks121,
        ChunkDistance::Chunks169,
        ChunkDistance::Chunks225,
        ChunkDistance::Chunks289,
        ChunkDistance::Chunks361,
        ChunkDistance::Chunks441,
        ChunkDistance::Chunks529,
        ChunkDistance::Chunks625,
    ];

    /// The distance of `chunks` chunks as the settings hold it
    /// (`crate::settings::DISTANCE_CHOICES`), or the nearest one.
    pub fn of_chunks(chunks: u32) -> Self {
        Self::ALL
            .into_iter()
            .min_by_key(|distance| distance.chunks().unsigned_abs().abs_diff(chunks))
            .unwrap_or_default()
    }

    /// How many chunks the square holds.
    pub const fn chunks(self) -> i32 {
        self.side() * self.side()
    }

    /// Whether `place` lies within this distance of a player at `player`: in
    /// the square of chunks centred on the player's chunk.
    pub fn reaches(self, player: IVec3, place: IVec3) -> bool {
        let apart = (BlockWorld::chunk_of(place) - BlockWorld::chunk_of(player)).abs();
        let half = self.side() / 2;
        apart.x <= half && apart.y <= half
    }
}

/// The player's two distance settings (`specification/MENUS.md`, Settings).
/// Both are performance settings and both start at 25 chunks.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DistanceSettings {
    /// How far from the player the world keeps working.
    pub simulation: ChunkDistance,
    /// How far from the player the world is shown.
    pub view: ChunkDistance,
}

impl DistanceSettings {
    /// The two distances the player's settings hold. The simulation
    /// distance is never the larger one: the settings keep it at or below
    /// the view distance, and so does this.
    pub fn of(settings: &Settings) -> Self {
        let settings = settings.checked();
        Self {
            simulation: ChunkDistance::of_chunks(settings.simulation_distance),
            view: ChunkDistance::of_chunks(settings.view_distance),
        }
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::kinds::furnace::Furnaces;
    use crate::world::block_world::CHUNK_WIDTH;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn simulation_distances_are_the_odd_squares_and_25_to_start() {
        // game-mechanics/WORLD.md, Simulation distance: the odd squares from
        // 3 by 3 to 25 by 25 chunks.
        let sides: Vec<i32> = ChunkDistance::ALL.iter().map(|d| d.side()).collect();
        assert_eq!(sides, (3..=25).step_by(2).collect::<Vec<i32>>());
        for distance in ChunkDistance::ALL {
            assert_eq!(distance.chunks(), distance.side() * distance.side());
        }
        assert_eq!(ChunkDistance::default().chunks(), 25);
    }

    #[test]
    fn every_distance_of_the_settings_is_a_distance_of_the_world() {
        use crate::settings::DISTANCE_CHOICES;
        let of_settings = DISTANCE_CHOICES.map(|chunks| ChunkDistance::of_chunks(chunks).chunks());
        assert_eq!(of_settings.map(|chunks| chunks as u32), DISTANCE_CHOICES);
        assert_eq!(
            ChunkDistance::ALL.map(|distance| distance.chunks() as u32),
            DISTANCE_CHOICES
        );
    }

    #[test]
    fn the_distances_follow_the_settings() {
        let mut settings = Settings::default();
        settings.set_view_distance(81);
        settings.set_simulation_distance(9);
        assert_eq!(
            DistanceSettings::of(&settings),
            DistanceSettings {
                simulation: ChunkDistance::Chunks9,
                view: ChunkDistance::Chunks81,
            }
        );
    }

    #[test]
    fn settings_with_a_simulation_distance_above_the_view_distance_are_clamped() {
        // A settings resource put together by hand, past its setters.
        let settings = Settings {
            view_distance: 9,
            simulation_distance: 81,
            ..Settings::default()
        };
        let distances = DistanceSettings::of(&settings);
        assert_eq!(distances.view, ChunkDistance::Chunks9);
        assert_eq!(distances.simulation, ChunkDistance::Chunks9);
    }

    #[test]
    fn a_new_player_starts_with_25_chunks_for_both_distances() {
        // game-mechanics/WORLD.md, Simulation distance: both start at 25.
        let settings = DistanceSettings::default();
        assert_eq!(settings.simulation.chunks(), 25, "simulation distance");
        assert_eq!(settings.view.chunks(), 25, "view distance");
    }

    #[test]
    fn a_wider_simulation_distance_reaches_further() {
        let player = IVec3::new(0, 64, 0);
        let place = IVec3::new(4 * CHUNK_WIDTH, 64, -4 * CHUNK_WIDTH);
        assert!(!ChunkDistance::Chunks49.reaches(player, place));
        assert!(ChunkDistance::Chunks81.reaches(player, place));
    }

    #[test]
    fn chunks_count_from_their_west_and_north_edge_below_zero_too() {
        // A place at -1 lies in chunk -1, not chunk 0.
        let player = IVec3::new(-1, 64, 0);
        let place = IVec3::new(CHUNK_WIDTH, 64, 0);
        assert!(!ChunkDistance::Chunks9.reaches(player, place));
        assert!(ChunkDistance::Chunks9.reaches(IVec3::ZERO, place));
    }

    #[test]
    fn a_furnace_works_within_the_simulation_distance_and_not_beyond() {
        // 25 chunks: the 5 by 5 chunks round the player's chunk, two chunks
        // (32 blocks) to each side.
        let player = [IVec3::new(8, 64, 8)];
        let near = IVec3::new(8 + 2 * CHUNK_WIDTH, 64, 8 - 2 * CHUNK_WIDTH);
        let far = IVec3::new(8 + 3 * CHUNK_WIDTH, 64, 8);
        let mut furnaces = Furnaces::default();
        furnaces.place(near);
        furnaces.place(far);
        let working: Vec<IVec3> = furnaces
            .working(&player, |player, place| {
                ChunkDistance::Chunks25.reaches(player, place)
            })
            .collect();
        assert_eq!(working, vec![near]);
    }

    #[test]
    fn no_player_means_no_furnace_works() {
        let mut furnaces = Furnaces::default();
        furnaces.place(IVec3::ZERO);
        assert_eq!(
            furnaces
                .working(&[], |player, place| ChunkDistance::Chunks81
                    .reaches(player, place))
                .count(),
            0
        );
    }
}

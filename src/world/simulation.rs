//! The simulation distance and the view distance: how far from a player the
//! world keeps working, and how far it is shown.

use bevy::math::IVec3;
use bevy::prelude::Resource;

use super::block_world::BlockWorld;

/// The side of the smallest and of the largest square of chunks the player
/// can choose as the view distance (`game-mechanics/WORLD.md`, Simulation
/// distance).
const SMALLEST_SIDE: u32 = 3;
const LARGEST_SIDE: u32 = 25;

/// How many view distances the player can choose: one for each odd side
/// from the smallest to the largest.
pub const DISTANCE_COUNT: usize = ((LARGEST_SIDE - SMALLEST_SIDE) / 2 + 1) as usize;

/// The view distances the player can choose, in chunks, which are the
/// simulation distances too (`game-mechanics/WORLD.md`, Simulation
/// distance): the odd squares of 3 by 3 to 25 by 25 chunks around the
/// player, smallest first.
pub const DISTANCE_CHOICES: [u32; DISTANCE_COUNT] = {
    let mut choices = [0; DISTANCE_COUNT];
    let mut i = 0;
    while i < DISTANCE_COUNT {
        let side = SMALLEST_SIDE + 2 * i as u32;
        choices[i] = side * side;
        i += 1;
    }
    choices
};

/// The distance a new player starts with, for both distances
/// (`game-mechanics/WORLD.md`, Simulation distance).
pub const STARTING_DISTANCE: u32 = 25;

/// The choice of [`DISTANCE_CHOICES`] nearest to `chunks`, the smaller one
/// when two are equally near. A settings file changed by hand, or written
/// by a game with other choices, so still gives a distance the game has.
pub const fn nearest_distance(chunks: u32) -> u32 {
    let mut nearest = DISTANCE_CHOICES[0];
    let mut i = 1;
    while i < DISTANCE_COUNT {
        let choice = DISTANCE_CHOICES[i];
        if choice.abs_diff(chunks) < nearest.abs_diff(chunks) {
            nearest = choice;
        }
        i += 1;
    }
    nearest
}

/// The distances the player can choose, both for the simulation distance and
/// for the view distance: the odd squares of 3 by 3 to 25 by 25 chunks, from
/// 9 to 625 chunks (`game-mechanics/WORLD.md`, Simulation distance). A new
/// player starts with 25 for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkDistance {
    /// The side of the square, in chunks: an odd number, so the square is
    /// centred on the player's chunk.
    side: i32,
}

impl Default for ChunkDistance {
    fn default() -> Self {
        Self::of_chunks(STARTING_DISTANCE)
    }
}

impl ChunkDistance {
    /// The side of the square, in chunks.
    pub const fn side(self) -> i32 {
        self.side
    }

    /// Every distance, nearest first: one for each of
    /// [`DISTANCE_CHOICES`].
    pub const ALL: [ChunkDistance; DISTANCE_COUNT] = {
        let mut all = [ChunkDistance { side: 0 }; DISTANCE_COUNT];
        let mut i = 0;
        while i < DISTANCE_COUNT {
            all[i] = ChunkDistance::of_chunks(DISTANCE_CHOICES[i]);
            i += 1;
        }
        all
    };

    /// The distance of `chunks` chunks as the settings hold it
    /// ([`DISTANCE_CHOICES`]), or the nearest one.
    pub const fn of_chunks(chunks: u32) -> Self {
        Self {
            side: nearest_distance(chunks).isqrt() as i32,
        }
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

/// The two distances the player chose (`specification/MENUS.md`,
/// Settings). The player sets the view distance only; the simulation
/// distance follows it. Both start at 25 chunks.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DistanceSettings {
    /// How far from the player the world keeps working.
    pub simulation: ChunkDistance,
    /// How far from the player the world is shown.
    pub view: ChunkDistance,
}

impl DistanceSettings {
    /// The two distances for a view distance of `chunks` chunks, or the
    /// nearest one the player can choose: the simulation distance follows it
    /// (`game-mechanics/WORLD.md`, Simulation distance).
    pub const fn of_view(chunks: u32) -> Self {
        let view = ChunkDistance::of_chunks(chunks);
        Self {
            simulation: view,
            view,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::furnace::Furnaces;
    use crate::world::block_world::CHUNK_WIDTH;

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
    fn the_distances_to_choose_from_are_the_odd_squares_from_3_by_3_to_25_by_25_chunks() {
        // game-mechanics/WORLD.md, Simulation distance.
        let odd_squares: Vec<u32> = (3..=25).step_by(2).map(|side| side * side).collect();
        assert_eq!(DISTANCE_CHOICES.to_vec(), odd_squares);
    }

    #[test]
    fn a_distance_that_is_no_choice_becomes_the_nearest_choice() {
        assert_eq!(nearest_distance(0), 9);
        assert_eq!(nearest_distance(30), 25);
        assert_eq!(nearest_distance(48), 49);
        assert_eq!(nearest_distance(u32::MAX), 625, "25 by 25, the largest");
        for choice in DISTANCE_CHOICES {
            assert_eq!(nearest_distance(choice), choice);
        }
    }

    #[test]
    fn the_simulation_distance_follows_the_view_distance() {
        // game-mechanics/WORLD.md, Simulation distance: the view distance is
        // the player's only choice, and the world keeps working as far as it
        // is shown.
        for distance in ChunkDistance::ALL {
            assert_eq!(
                DistanceSettings::of_view(distance.chunks() as u32),
                DistanceSettings {
                    simulation: distance,
                    view: distance,
                }
            );
        }
    }

    #[test]
    fn a_wider_simulation_distance_reaches_further() {
        let player = IVec3::new(0, 64, 0);
        let place = IVec3::new(4 * CHUNK_WIDTH, 64, -4 * CHUNK_WIDTH);
        assert!(!ChunkDistance::of_chunks(49).reaches(player, place));
        assert!(ChunkDistance::of_chunks(81).reaches(player, place));
    }

    #[test]
    fn chunks_count_from_their_west_and_north_edge_below_zero_too() {
        // A place at -1 lies in chunk -1, not chunk 0.
        let player = IVec3::new(-1, 64, 0);
        let place = IVec3::new(CHUNK_WIDTH, 64, 0);
        assert!(!ChunkDistance::of_chunks(9).reaches(player, place));
        assert!(ChunkDistance::of_chunks(9).reaches(IVec3::ZERO, place));
    }

    #[test]
    fn no_player_means_no_furnace_works() {
        let mut furnaces = Furnaces::default();
        furnaces.place(IVec3::ZERO);
        assert_eq!(
            furnaces
                .working(&[], |player, place| ChunkDistance::of_chunks(81)
                    .reaches(player, place))
                .count(),
            0
        );
    }
}

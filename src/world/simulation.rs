//! The simulation distance: how far from a player the world keeps working.

use bevy::math::{IVec2, IVec3};

use super::block_world::CHUNK_WIDTH;

/// The simulation distances the player can choose: 9, 25, 49 and 81 chunks,
/// the squares of 3 by 3 to 9 by 9 chunks (`game-mechanics/WORLD.md`,
/// Simulation distance). A new player starts with 25.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SimulationDistance {
    Chunks9,
    #[default]
    Chunks25,
    Chunks49,
    Chunks81,
}

impl SimulationDistance {
    /// The side of the square, in chunks.
    pub const fn side(self) -> i32 {
        match self {
            SimulationDistance::Chunks9 => 3,
            SimulationDistance::Chunks25 => 5,
            SimulationDistance::Chunks49 => 7,
            SimulationDistance::Chunks81 => 9,
        }
    }

    /// How many chunks the square holds.
    pub const fn chunks(self) -> i32 {
        self.side() * self.side()
    }

    /// Whether `place` lies within this distance of a player at `player`: in
    /// the square of chunks centred on the player's chunk.
    pub fn reaches(self, player: IVec3, place: IVec3) -> bool {
        let apart = (chunk_of(place) - chunk_of(player)).abs();
        let half = self.side() / 2;
        apart.x <= half && apart.y <= half
    }
}

/// The chunk that holds `place`, as (x, z) in chunks.
fn chunk_of(place: IVec3) -> IVec2 {
    IVec2::new(
        place.x.div_euclid(CHUNK_WIDTH),
        place.z.div_euclid(CHUNK_WIDTH),
    )
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn simulation_distances_are_the_odd_squares_and_25_to_start() {
        // game-mechanics/WORLD.md, Simulation distance.
        let all = [
            SimulationDistance::Chunks9,
            SimulationDistance::Chunks25,
            SimulationDistance::Chunks49,
            SimulationDistance::Chunks81,
        ];
        assert_eq!(all.map(SimulationDistance::chunks), [9, 25, 49, 81]);
        assert_eq!(SimulationDistance::default().chunks(), 25);
    }

    #[test]
    fn a_wider_simulation_distance_reaches_further() {
        let player = IVec3::new(0, 64, 0);
        let place = IVec3::new(4 * CHUNK_WIDTH, 64, -4 * CHUNK_WIDTH);
        assert!(!SimulationDistance::Chunks49.reaches(player, place));
        assert!(SimulationDistance::Chunks81.reaches(player, place));
    }

    #[test]
    fn chunks_count_from_their_west_and_north_edge_below_zero_too() {
        // A place at -1 lies in chunk -1, not chunk 0.
        let player = IVec3::new(-1, 64, 0);
        let place = IVec3::new(CHUNK_WIDTH, 64, 0);
        assert!(!SimulationDistance::Chunks9.reaches(player, place));
        assert!(SimulationDistance::Chunks9.reaches(IVec3::ZERO, place));
    }
}

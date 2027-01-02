//! The order of the tracks in a world (`specification/SOUND.md`, Shuffle).

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::time::Duration;

use super::Track;
use crate::worldgen::seed::SplitMix64;

/// Picks the tracks by chance: each of the pool once before any of them again,
/// and none twice in a row. The pool may change between two picks: a new track
/// is one that is still to be played, and one that is gone is left out.
pub(super) struct Shuffle {
    numbers: SplitMix64,
    /// What has been played since every track last had its turn.
    played: HashSet<Track>,
    last: Option<Track>,
}

impl Default for Shuffle {
    /// Another order each time the game runs.
    fn default() -> Self {
        // Without the system's random numbers the order is the same each time.
        Self::seeded(getrandom::u64().unwrap_or(0x5eed_50f6))
    }
}

impl Shuffle {
    pub(super) fn seeded(seed: u64) -> Self {
        Self {
            numbers: SplitMix64(seed),
            played: HashSet::new(),
            last: None,
        }
    }

    /// The track of `pool` to play next, if it has any. The only track of a
    /// pool is played again and again.
    pub(super) fn next(&mut self, pool: &[Track]) -> Option<Track> {
        let mut left: Vec<Track> = pool.to_vec();
        left.retain(|track| !self.played.contains(track));
        if left.is_empty() {
            self.played.clear();
            left = pool.to_vec();
        }
        if left.len() > 1 {
            left.retain(|track| Some(*track) != self.last);
        }
        let count = u64::try_from(left.len()).ok().filter(|count| *count > 0)?;
        let at = usize::try_from(self.numbers.next_u64() % count).ok()?;
        let track = left.get(at).copied()?;
        self.played.insert(track);
        self.last = Some(track);
        Some(track)
    }

    /// A random time within `range`, which is in milliseconds.
    pub(super) fn duration(&mut self, range: RangeInclusive<u64>) -> Duration {
        let (least, most) = range.into_inner();
        let more = self.numbers.next_u64() % (most.saturating_sub(least) + 1);
        Duration::from_millis(least + more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POOL: [Track; 5] = ["a", "b", "c", "d", "e"];

    #[test]
    fn every_track_plays_once_before_any_repeats_and_none_twice_in_a_row() {
        // specification/SOUND.md, Shuffle.
        for seed in 0..50 {
            let mut shuffle = Shuffle::seeded(seed);
            let heard: Vec<Track> = (0..50).filter_map(|_| shuffle.next(&POOL)).collect();
            for round in heard.chunks(POOL.len()) {
                let different: HashSet<&Track> = round.iter().collect();
                assert_eq!(different.len(), POOL.len(), "{round:?} of seed {seed}");
            }
            let twice = heard.windows(2).find(|pair| pair[0] == pair[1]);
            assert_eq!(twice, None, "seed {seed}");
        }
    }

    #[test]
    fn the_order_is_another_for_another_seed() {
        // specification/SOUND.md, Shuffle: always played shuffled.
        let order = |seed| {
            let mut shuffle = Shuffle::seeded(seed);
            POOL.map(|_| shuffle.next(&POOL))
        };
        let orders: HashSet<_> = (0..20).map(order).collect();
        assert!(orders.len() > 10, "{} orders of 20", orders.len());
    }

    #[test]
    fn a_new_track_joins_those_still_to_be_played_and_a_gone_one_is_left_out() {
        // specification/SOUND.md, Shuffle.
        for seed in 0..20 {
            let mut shuffle = Shuffle::seeded(seed);
            let first = shuffle.next(&POOL[..3]);
            // "a" is gone, "d" and "e" are new.
            let rest: HashSet<Track> = POOL[1..]
                .iter()
                .copied()
                .filter(|track| Some(*track) != first)
                .collect();
            let heard: Vec<Track> = (rest.iter())
                .filter_map(|_| shuffle.next(&POOL[1..]))
                .collect();
            assert_eq!(heard.iter().copied().collect::<HashSet<_>>(), rest);
        }
    }
}

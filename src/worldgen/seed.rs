//! The world seed and the random streams made from it.
//!
//! Every world has a seed, a 64-bit whole number (`specification/WORLD.md`,
//! "Seeds and generation"). Each part of world making asks the seed for its
//! own stream by name. A stream depends only on the seed and the name, so the
//! same seed and name give the same numbers on every platform, in every
//! thread and in whatever order the streams are made.
//!
//! The numbers come from xoshiro256** (Blackman and Vigna, "Scrambled linear
//! pseudorandom number generators", ACM TOMS 47(4), 2021). Its four words of
//! state are filled by SplitMix64 from a 64-bit key, as the paper recommends.
//! The key is the FNV-1a hash (64-bit) of the seed's eight bytes, little
//! endian, followed by the name's UTF-8 bytes, passed through the SplitMix64
//! finaliser. All of it is integer arithmetic with wrapping, which gives the
//! same result on every target.

use std::error::Error;
use std::fmt;

use bevy::math::IVec3;

/// The seed of a world. It decides everything world generation makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldSeed(u64);

impl WorldSeed {
    /// A seed the player chose.
    pub const fn chosen(value: u64) -> Self {
        Self(value)
    }

    /// A random seed for a new world, taken from the operating system's
    /// random source. Call it once, before world making starts, and keep the
    /// result: from then on it is used like a chosen seed.
    pub fn random() -> Result<Self, RandomSeedError> {
        getrandom::u64().map(Self).map_err(RandomSeedError)
    }

    /// The seed as a number, to show to the player and to save.
    pub const fn value(self) -> u64 {
        self.0
    }

    /// The random stream with this name, for one part of world making.
    pub fn stream(self, name: &str) -> SeedStream {
        SeedStream::new(stream_key(self.0, name))
    }

    /// The random stream with this name for one place of the world, given
    /// by two whole numbers (a column, or a chunk). It depends only on the
    /// seed, the name and the place, so whichever chunk asks for the stream
    /// of a place gets the same numbers.
    pub fn stream_at(self, name: &str, x: i32, z: i32) -> SeedStream {
        let place = u64::from(x as u32) | (u64::from(z as u32) << 32);
        SeedStream::new(mix(stream_key(self.0, name) ^ mix(place)))
    }

    /// The random stream with this name for one thing that has the number
    /// `number`, at the time `time`. It depends only on the seed, the name and
    /// these two.
    pub fn stream_for(self, name: &str, number: u64, time: u64) -> SeedStream {
        let whose = mix(stream_key(self.0, name) ^ mix(number));
        SeedStream::new(mix(whose ^ mix(time)))
    }

    /// The random stream with this name for the block at `pos`, at the time
    /// `time`.
    pub fn stream_of_block(self, name: &str, pos: IVec3, time: u64) -> SeedStream {
        // World coordinates lie within 28 bits and heights within 8, so each
        // place has a number of its own.
        let across = |along: i32| u64::from(along as u32 & 0x0FFF_FFFF);
        let place = across(pos.x) << 36 | across(pos.z) << 8 | u64::from(pos.y as u32 & 0xFF);
        self.stream_for(name, place, time)
    }
}

/// The operating system could not give a random seed.
#[derive(Debug)]
pub struct RandomSeedError(getrandom::Error);

impl fmt::Display for RandomSeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no random seed available from the system: {}", self.0)
    }
}

impl Error for RandomSeedError {}

/// A stream of random numbers for one part of world making. Make it with
/// [`WorldSeed::stream`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedStream {
    state: [u64; 4],
}

impl SeedStream {
    fn new(key: u64) -> Self {
        let mut splitmix = SplitMix64(key);
        Self {
            state: [
                splitmix.next_u64(),
                splitmix.next_u64(),
                splitmix.next_u64(),
                splitmix.next_u64(),
            ],
        }
    }

    /// The next number of the stream: 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.state;
        let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }
}

/// SplitMix64 (Steele, Lea and Flood, "Fast splittable pseudorandom number
/// generators", OOPSLA 2014), used to fill the state of a stream and wherever
/// a few random numbers are made from one seed.
#[derive(Debug, Clone)]
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    /// The next random number.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(self.0)
    }
}

/// The finaliser of SplitMix64: mixes every bit of a number into every other.
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_64(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// The key of the stream `name` of `seed`. The seed always takes eight bytes,
/// so no other seed and name give the same bytes to hash.
fn stream_key(seed: u64, name: &str) -> u64 {
    let hash = fnv1a_64(FNV_OFFSET_BASIS, &seed.to_le_bytes());
    mix(fnv1a_64(hash, name.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seeds spread over the whole range, the ends included.
    const SAMPLE_SEEDS: [u64; 8] = [
        0,
        1,
        2,
        42,
        0x0123_4567_89ab_cdef,
        u64::MAX / 2,
        u64::MAX - 1,
        u64::MAX,
    ];

    const SAMPLE_NAMES: [&str; 6] = ["terrain", "caves", "ores", "trees", "biomes", ""];

    fn first_numbers(mut stream: SeedStream, count: usize) -> Vec<u64> {
        (0..count).map(|_| stream.next_u64()).collect()
    }

    #[test]
    fn a_random_seed_used_again_gives_the_same_numbers() {
        let random = WorldSeed::random();
        assert!(random.is_ok(), "the system gives a random seed: {random:?}");
        let Ok(seed) = random else {
            return;
        };
        let reused = WorldSeed::chosen(seed.value());
        for name in SAMPLE_NAMES {
            assert_eq!(
                first_numbers(seed.stream(name), 64),
                first_numbers(reused.stream(name), 64),
                "the reported seed {} gives back the same stream {name:?}",
                seed.value()
            );
        }
    }

    #[test]
    fn the_same_seed_and_name_give_the_same_numbers() {
        for value in SAMPLE_SEEDS {
            for name in SAMPLE_NAMES {
                assert_eq!(
                    first_numbers(WorldSeed::chosen(value).stream(name), 256),
                    first_numbers(WorldSeed::chosen(value).stream(name), 256),
                    "seed {value}, stream {name:?}"
                );
            }
        }
    }

    #[test]
    fn different_names_give_different_numbers() {
        for value in SAMPLE_SEEDS {
            let seed = WorldSeed::chosen(value);
            for (i, a) in SAMPLE_NAMES.iter().enumerate() {
                for b in &SAMPLE_NAMES[i + 1..] {
                    assert_ne!(
                        first_numbers(seed.stream(a), 4),
                        first_numbers(seed.stream(b), 4),
                        "seed {value}: streams {a:?} and {b:?} must differ"
                    );
                }
            }
        }
    }

    #[test]
    fn different_seeds_give_different_numbers() {
        for name in SAMPLE_NAMES {
            for (i, a) in SAMPLE_SEEDS.iter().enumerate() {
                for b in &SAMPLE_SEEDS[i + 1..] {
                    assert_ne!(
                        first_numbers(WorldSeed::chosen(*a).stream(name), 4),
                        first_numbers(WorldSeed::chosen(*b).stream(name), 4),
                        "stream {name:?}: seeds {a} and {b} must differ"
                    );
                }
            }
        }
    }

    #[test]
    fn a_place_stream_depends_on_the_seed_the_name_and_the_place() {
        let seed = WorldSeed::chosen(7);
        let at = |name: &str, x, z| first_numbers(seed.stream_at(name, x, z), 4);
        assert_eq!(at("trees", 3, -5), at("trees", 3, -5));
        assert_ne!(at("trees", 3, -5), at("trees", -5, 3), "x and z apart");
        assert_ne!(at("trees", 3, -5), at("trees", 4, -5));
        assert_ne!(at("trees", 3, -5), at("caves", 3, -5));
        assert_ne!(
            at("trees", 3, -5),
            first_numbers(WorldSeed::chosen(8).stream_at("trees", 3, -5), 4)
        );
    }

    #[test]
    fn a_stream_for_a_thing_depends_on_its_number_and_the_time() {
        let seed = WorldSeed::chosen(7);
        let of = |name: &str, number, time| first_numbers(seed.stream_for(name, number, time), 4);
        assert_eq!(of("birds", 3, 5), of("birds", 3, 5));
        assert_ne!(
            of("birds", 3, 5),
            of("birds", 5, 3),
            "number and time apart"
        );
        assert_ne!(of("birds", 3, 5), of("birds", 4, 5));
        assert_ne!(of("birds", 3, 5), of("birds", 3, 6));
        assert_ne!(of("birds", 3, 5), of("drops", 3, 5));
    }

    #[test]
    fn the_order_of_asking_does_not_change_the_numbers() {
        let seed = WorldSeed::chosen(7);
        let forwards: Vec<Vec<u64>> = SAMPLE_NAMES
            .iter()
            .map(|name| first_numbers(seed.stream(name), 32))
            .collect();
        let mut backwards: Vec<Vec<u64>> = SAMPLE_NAMES
            .iter()
            .rev()
            .map(|name| first_numbers(seed.stream(name), 32))
            .collect();
        backwards.reverse();
        assert_eq!(forwards, backwards);
    }

    #[test]
    fn using_one_stream_does_not_change_another() {
        let seed = WorldSeed::chosen(7);
        let untouched = first_numbers(seed.stream("caves"), 32);
        let mut busy = seed.stream("terrain");
        for _ in 0..1000 {
            busy.next_u64();
        }
        assert_eq!(first_numbers(seed.stream("caves"), 32), untouched);
    }

    #[test]
    fn streams_made_in_threads_match_streams_made_in_one_thread() {
        let seed = WorldSeed::chosen(0x0123_4567_89ab_cdef);
        let serial: Vec<Vec<u64>> = SAMPLE_NAMES
            .iter()
            .map(|name| first_numbers(seed.stream(name), 256))
            .collect();
        let threaded: Vec<Vec<u64>> = std::thread::scope(|scope| {
            let handles: Vec<_> = SAMPLE_NAMES
                .iter()
                .map(|name| scope.spawn(move || first_numbers(seed.stream(name), 256)))
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap_or_default())
                .collect()
        });
        assert_eq!(serial, threaded);
    }

    // The tests below pin the three published algorithms to their published
    // outputs. These numbers are the same on every platform, which is what
    // keeps a seed's world the same everywhere.

    #[test]
    fn xoshiro256starstar_matches_its_reference_outputs() {
        // Reference outputs of the authors' C code (xoshiro256starstar.c)
        // for the state {1, 2, 3, 4}. The first three also follow by hand
        // from the algorithm in the paper.
        let mut stream = SeedStream {
            state: [1, 2, 3, 4],
        };
        let expected: [u64; 10] = [
            11520,
            0,
            1509978240,
            1215971899390074240,
            1216172134540287360,
            607988272756665600,
            16172922978634559625,
            8476171486693032832,
            10595114339597558777,
            2904607092377533576,
        ];
        let actual: Vec<u64> = (0..expected.len()).map(|_| stream.next_u64()).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn splitmix64_matches_its_reference_outputs() {
        // Reference outputs of the authors' C code (splitmix64.c) for the
        // seed 1234567.
        let mut splitmix = SplitMix64(1_234_567);
        let expected: [u64; 5] = [
            6457827717110365317,
            3203168211198807973,
            9817491932198370423,
            4593380528125082431,
            16408922859458223821,
        ];
        let actual: Vec<u64> = (0..expected.len()).map(|_| splitmix.next_u64()).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn fnv1a_64_matches_its_published_test_vectors() {
        // Test vectors of the FNV hash's authors (FNV-1a, 64 bits).
        assert_eq!(fnv1a_64(FNV_OFFSET_BASIS, b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(FNV_OFFSET_BASIS, b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_64(FNV_OFFSET_BASIS, b"foobar"), 0x8594_4171_f739_67e8);
    }
}

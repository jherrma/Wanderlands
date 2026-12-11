//! World ids (`game-mechanics/SAVING.md`, Save locations, World ids): a fixed
//! id of 8 characters from `a` to `z`, `A` to `Z` and `0` to `9`, made when
//! the world is made and never shared with another world.

use std::fmt;

/// How many characters a world id has.
pub const WORLD_ID_LENGTH: usize = 8;

/// The characters a world id is made of.
const ALPHABET: &[u8; 62] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The largest multiple of 62 that fits in a byte: random bytes at or above
/// it are thrown away, so every character is equally likely.
const FAIR_LIMIT: u8 = 248;

/// How many ids are tried before giving up. Each try collides only if the
/// player already has a world with that id, so running out means the random
/// source is broken.
const MAX_TRIES: usize = 1000;

/// A world's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldId([u8; WORLD_ID_LENGTH]);

impl WorldId {
    /// Reads an id, for example from a world file's name. Anything that is
    /// not 8 characters from the id alphabet is refused.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes: [u8; WORLD_ID_LENGTH] = text.as_bytes().try_into().ok()?;
        bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric())
            .then_some(Self(bytes))
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        // Only ASCII letters and digits are ever stored.
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// Whether two ids differ only in upper and lower case. On a file
    /// system that ignores case, two such worlds would share one file.
    pub fn same_ignoring_case(&self, other: &WorldId) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }

    /// A new id that `taken` says no world has. `random` fills a buffer
    /// with random bytes.
    pub fn new_unused<R, T>(mut random: R, mut taken: T) -> Result<Self, WorldIdError>
    where
        R: FnMut(&mut [u8]) -> Result<(), WorldIdError>,
        T: FnMut(&WorldId) -> bool,
    {
        for _ in 0..MAX_TRIES {
            let id = Self::random(&mut random)?;
            if !taken(&id) {
                return Ok(id);
            }
        }
        Err(WorldIdError::NoFreeId)
    }

    /// One random id, each character equally likely.
    fn random<R>(random: &mut R) -> Result<Self, WorldIdError>
    where
        R: FnMut(&mut [u8]) -> Result<(), WorldIdError>,
    {
        let mut id = [0u8; WORLD_ID_LENGTH];
        let mut filled = 0;
        let mut buffer = [0u8; WORLD_ID_LENGTH];
        // Each round asks for the characters still missing and keeps about
        // 97 % of its bytes, so this ends quickly unless the random source
        // gives only unusable bytes.
        for _ in 0..MAX_TRIES {
            let wanted = buffer
                .get_mut(..WORLD_ID_LENGTH - filled)
                .unwrap_or_default();
            random(wanted)?;
            for byte in wanted.iter().filter(|byte| **byte < FAIR_LIMIT) {
                if let Some(slot) = id.get_mut(filled) {
                    *slot = ALPHABET[usize::from(*byte) % ALPHABET.len()];
                    filled += 1;
                }
            }
            if filled == WORLD_ID_LENGTH {
                return Ok(Self(id));
            }
        }
        Err(WorldIdError::NoFreeId)
    }
}

impl fmt::Display for WorldId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why no world id could be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldIdError {
    /// The operating system's random source failed.
    Random(String),
    /// Every id tried was taken: the random source repeats itself.
    NoFreeId,
}

impl fmt::Display for WorldIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Random(reason) => write!(f, "no random source for a world id: {reason}"),
            Self::NoFreeId => write!(f, "no unused world id could be made"),
        }
    }
}

impl std::error::Error for WorldIdError {}

/// Fills a buffer from the operating system's random source.
pub fn system_random(buffer: &mut [u8]) -> Result<(), WorldIdError> {
    getrandom::fill(buffer).map_err(|error| WorldIdError::Random(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A counter that stands in for the random source: each call gives the
    /// next bytes of a fixed sequence.
    fn counting() -> impl FnMut(&mut [u8]) -> Result<(), WorldIdError> {
        let mut next = 0u8;
        move |buffer: &mut [u8]| {
            for byte in buffer {
                *byte = next;
                next = next.wrapping_add(1);
            }
            Ok(())
        }
    }

    fn in_the_alphabet(id: &WorldId) -> bool {
        id.as_str().len() == 8
            && id
                .as_str()
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_uppercase() || c.is_ascii_digit())
    }

    #[test]
    fn a_world_id_has_8_characters_from_the_id_alphabet() {
        for _ in 0..200 {
            let id = WorldId::new_unused(system_random, |_| false);
            assert!(id.as_ref().is_ok_and(in_the_alphabet), "{id:?}");
        }
    }

    #[test]
    fn a_new_world_id_is_never_one_that_is_taken() {
        let mut taken = HashSet::new();
        let mut random = counting();
        // The counter gives 32 different ids before it repeats.
        for _ in 0..20 {
            let id = WorldId::new_unused(&mut random, |id| taken.contains(id));
            assert!(id.is_ok(), "an id was made: {id:?}");
            if let Ok(id) = id {
                assert!(taken.insert(id), "{id} was handed out twice");
            }
        }
    }

    #[test]
    fn a_taken_id_is_skipped_for_the_next_one() {
        // The first id the random source gives is taken: the game makes
        // another one.
        let first = WorldId::new_unused(counting(), |_| false);
        let second = WorldId::new_unused(counting(), |id| Ok(*id) == first);
        assert!(first.is_ok() && second.is_ok());
        assert_ne!(first, second);
    }

    #[test]
    fn a_random_source_that_always_repeats_is_an_error_not_a_hang() {
        let always_zero = |buffer: &mut [u8]| {
            buffer.fill(0);
            Ok(())
        };
        let first = WorldId::new_unused(always_zero, |_| false);
        let again = WorldId::new_unused(always_zero, |id| Ok(*id) == first);
        assert_eq!(again, Err(WorldIdError::NoFreeId));
    }

    #[test]
    fn every_character_of_the_alphabet_can_appear() {
        let mut seen = HashSet::new();
        let mut random = counting();
        for _ in 0..40 {
            if let Ok(id) = WorldId::new_unused(&mut random, |_| false) {
                seen.extend(id.as_str().chars());
            }
        }
        assert_eq!(seen.len(), 62, "a to z, A to Z and 0 to 9");
    }

    #[test]
    fn parse_accepts_ids_and_refuses_everything_else() {
        assert!(WorldId::parse("aZ09bY18").is_some());
        for bad in [
            "",
            "abc",
            "abcdefghi",
            "abcd-fgh",
            "abcdéfg",
            "abcd fgh",
            "abcdefg_",
        ] {
            assert_eq!(WorldId::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn parse_gives_back_the_same_text() {
        for _ in 0..50 {
            if let Ok(id) = WorldId::new_unused(system_random, |_| false) {
                assert_eq!(WorldId::parse(id.as_str()), Some(id));
            }
        }
    }

    #[test]
    fn ids_that_differ_only_in_case_count_as_the_same() {
        let (lower, upper) = (WorldId::parse("abcdefgh"), WorldId::parse("ABCDefgh"));
        assert!(lower.is_some() && upper.is_some(), "both are ids");
        if let (Some(lower), Some(upper)) = (lower, upper) {
            assert!(lower.same_ignoring_case(&upper));
            assert_ne!(lower, upper);
        }
    }
}

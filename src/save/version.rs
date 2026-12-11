//! The two versions every save records, and the notice a save of another
//! format gives (`specification/WORLD.md`, Saves; `game-mechanics/SAVING.md`,
//! Save versions).

use std::fmt;
use std::str::FromStr;

/// A version written as three numbers separated by dots, such as `4.0.3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Version {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A text that is not three numbers separated by dots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAVersion(pub String);

impl fmt::Display for NotAVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a version of three numbers", self.0)
    }
}

impl FromStr for Version {
    type Err = NotAVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || NotAVersion(text.to_owned());
        let mut parts = text.split('.');
        let mut number = || -> Result<u32, NotAVersion> {
            let part = parts.next().ok_or_else(error)?;
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(error());
            }
            part.parse().map_err(|_| error())
        };
        let version = Version::new(number()?, number()?, number()?);
        if parts.next().is_some() {
            return Err(error());
        }
        Ok(version)
    }
}

/// The layout version this game writes and reads. It changes only with a
/// layout change an older game cannot read.
pub const SAVE_FORMAT: Version = Version::new(1, 0, 0);

/// The version of this game, written into every save as `last_saved_with`.
pub fn game_version() -> Version {
    let number = |text: &str| text.parse().unwrap_or(0);
    Version::new(
        number(env!("CARGO_PKG_VERSION_MAJOR")),
        number(env!("CARGO_PKG_VERSION_MINOR")),
        number(env!("CARGO_PKG_VERSION_PATCH")),
    )
}

/// The parts of a world that a save format may or may not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    /// The blocks of the chunks.
    Blocks,
    /// The levels of water and lava.
    FluidLevels,
    /// Water and lava that are still spreading.
    SpreadingFluids,
    /// Items lying in the world.
    ItemsOnTheGround,
    /// The items in furnaces.
    FurnaceItems,
}

/// Each feature and the save format that first holds it.
const FEATURES: [(Feature, Version); 5] = [
    (Feature::Blocks, Version::new(1, 0, 0)),
    (Feature::FluidLevels, Version::new(1, 0, 0)),
    (Feature::SpreadingFluids, Version::new(1, 0, 0)),
    (Feature::ItemsOnTheGround, Version::new(1, 0, 0)),
    (Feature::FurnaceItems, Version::new(1, 0, 0)),
];

/// What the player is told when a save's format differs from the game's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatNotice {
    /// The format of the save.
    pub save_format: Version,
    /// The format of this game.
    pub game_format: Version,
    /// The features of this game's format that the save's format does not
    /// have. Empty when the save is of a newer format than the game: the game
    /// cannot know what that format holds.
    pub unavailable: Vec<Feature>,
}

/// The notice for a save of format `save_format` opened by a game of format
/// `game_format`; `None` when the two are the same. The game version that
/// last wrote the save plays no part.
pub fn format_notice(save_format: Version, game_format: Version) -> Option<FormatNotice> {
    (save_format != game_format).then(|| FormatNotice {
        save_format,
        game_format,
        unavailable: FEATURES
            .iter()
            .filter(|&&(_, since)| save_format < since && since <= game_format)
            .map(|&(feature, _)| feature)
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    // game-mechanics/SAVING.md: three numbers separated by dots, such as 4.0.3.
    #[test]
    fn versions_are_three_numbers_separated_by_dots() {
        assert_eq!("4.0.3".parse(), Ok(Version::new(4, 0, 3)));
        assert_eq!(Version::new(4, 0, 3).to_string(), "4.0.3");
        for bad in [
            "", "4", "4.0", "4.0.3.1", "4..3", "a.b.c", "-1.0.0", "4.0.3 ", "+4.0.3",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_game_version_and_the_save_format_are_written_as_three_numbers() {
        for version in [game_version(), SAVE_FORMAT] {
            assert_eq!(version.to_string().parse(), Ok(version));
        }
    }

    // specification/WORLD.md: a save of the same format gives no notice.
    #[test]
    fn the_same_format_gives_no_notice() {
        assert_eq!(format_notice(SAVE_FORMAT, SAVE_FORMAT), None);
    }

    // specification/WORLD.md: an older format names the features it lacks.
    #[test]
    fn an_older_format_names_the_features_it_lacks() {
        let notice = format_notice(Version::new(0, 9, 0), Version::new(1, 0, 0));
        let unavailable = notice.map(|n| n.unavailable).unwrap_or_default();
        assert!(unavailable.contains(&Feature::Blocks));
        assert!(unavailable.contains(&Feature::FurnaceItems));
    }

    // A newer format still gives a notice, since the formats differ.
    #[test]
    fn a_newer_format_gives_a_notice() {
        let notice = format_notice(Version::new(2, 0, 0), Version::new(1, 0, 0));
        assert!(notice.is_some(), "the formats differ");
    }
}

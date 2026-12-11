//! The metadata entry of a save: a JSON file with the world's name, seed,
//! time of day, difficulty, game mode, the two versions and the chunk the
//! player was in (`specification/WORLD.md`, Saves).

use std::fmt;

use bevy::math::IVec2;
use serde::{Deserialize, Serialize};

use crate::day_night::DAY_LENGTH_TICKS;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::worldgen::WorldSeed;

use super::version::Version;

/// The settings of a world that a save keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldSettings {
    /// The name the player sees.
    pub name: String,
    pub seed: WorldSeed,
    /// The tick of the day, from 0 to one less than a day's length
    /// (`game-mechanics/LIGHT.md`, Sky light and time of day).
    pub time_of_day: u32,
    pub difficulty: Difficulty,
    pub game_mode: GameMode,
    /// The chunk the player was in when the save was made.
    pub player_chunk: IVec2,
}

/// What the metadata entry of a save holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub settings: WorldSettings,
    /// The game version that last wrote the save.
    pub last_saved_with: Version,
    /// The version of the save's layout.
    pub save_format: Version,
}

/// The difficulty a save gets when its own difficulty is damaged: missing,
/// or not one of the four levels. A placeholder no spec sets: easy is the
/// kindest level that removes nothing from the world (on peaceful, hostile
/// creatures vanish, `specification/DIFFICULTY.md`).
pub const DAMAGED_DIFFICULTY_FALLBACK: Difficulty = Difficulty::Easy;

/// A setting of the metadata that was damaged and replaced, so the world
/// still opens (`specification/WORLD.md`, Saves).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataDamage {
    /// The difficulty is missing or is not a level; the world has
    /// [`DAMAGED_DIFFICULTY_FALLBACK`] instead.
    Difficulty,
}

/// Why the metadata could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadMetadata(pub String);

impl fmt::Display for BadMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the world's metadata cannot be read: {}", self.0)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum DifficultyName {
    Peaceful,
    Easy,
    Medium,
    Hard,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum GameModeName {
    Survival,
    Creative,
}

/// The JSON form. Fields a later format adds are ignored when read.
#[derive(Serialize, Deserialize)]
struct MetadataJson {
    last_saved_with: String,
    save_format: String,
    name: String,
    seed: u64,
    time_of_day: u32,
    /// Read as any JSON value, so a damaged difficulty is replaced rather
    /// than losing the whole metadata.
    #[serde(default)]
    difficulty: serde_json::Value,
    game_mode: GameModeName,
    player_chunk: [i32; 2],
}

impl Metadata {
    /// The JSON text of the metadata entry.
    pub fn to_json(&self) -> Result<Vec<u8>, BadMetadata> {
        let s = &self.settings;
        if s.time_of_day >= DAY_LENGTH_TICKS {
            return Err(BadMetadata(format!(
                "time of day {} is not a tick of the day",
                s.time_of_day
            )));
        }
        let json = MetadataJson {
            last_saved_with: self.last_saved_with.to_string(),
            save_format: self.save_format.to_string(),
            name: s.name.clone(),
            seed: s.seed.value(),
            time_of_day: s.time_of_day,
            difficulty: serde_json::to_value(match s.difficulty {
                Difficulty::Peaceful => DifficultyName::Peaceful,
                Difficulty::Easy => DifficultyName::Easy,
                Difficulty::Medium => DifficultyName::Medium,
                Difficulty::Hard => DifficultyName::Hard,
            })
            .map_err(|error| BadMetadata(error.to_string()))?,
            game_mode: match s.game_mode {
                GameMode::Survival => GameModeName::Survival,
                GameMode::Creative => GameModeName::Creative,
            },
            player_chunk: [s.player_chunk.x, s.player_chunk.y],
        };
        serde_json::to_vec_pretty(&json).map_err(|error| BadMetadata(error.to_string()))
    }

    /// Reads the metadata entry. Every field must be present and valid,
    /// except the difficulty: a damaged difficulty is replaced by
    /// [`DAMAGED_DIFFICULTY_FALLBACK`] and listed in the damage returned.
    pub fn from_json(bytes: &[u8]) -> Result<(Self, Vec<MetadataDamage>), BadMetadata> {
        let json: MetadataJson =
            serde_json::from_slice(bytes).map_err(|error| BadMetadata(error.to_string()))?;
        let version = |text: &str| {
            text.parse::<Version>()
                .map_err(|error| BadMetadata(error.to_string()))
        };
        if json.time_of_day >= DAY_LENGTH_TICKS {
            return Err(BadMetadata(format!(
                "time of day {} is not a tick of the day",
                json.time_of_day
            )));
        }
        let mut damage = Vec::new();
        let difficulty = match serde_json::from_value::<DifficultyName>(json.difficulty) {
            Ok(DifficultyName::Peaceful) => Difficulty::Peaceful,
            Ok(DifficultyName::Easy) => Difficulty::Easy,
            Ok(DifficultyName::Medium) => Difficulty::Medium,
            Ok(DifficultyName::Hard) => Difficulty::Hard,
            Err(_) => {
                damage.push(MetadataDamage::Difficulty);
                DAMAGED_DIFFICULTY_FALLBACK
            }
        };
        let metadata = Metadata {
            last_saved_with: version(&json.last_saved_with)?,
            save_format: version(&json.save_format)?,
            settings: WorldSettings {
                name: json.name,
                seed: WorldSeed::chosen(json.seed),
                time_of_day: json.time_of_day,
                difficulty,
                game_mode: match json.game_mode {
                    GameModeName::Survival => GameMode::Survival,
                    GameModeName::Creative => GameMode::Creative,
                },
                player_chunk: IVec2::new(json.player_chunk[0], json.player_chunk[1]),
            },
        };
        Ok((metadata, damage))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn metadata() -> Metadata {
        Metadata {
            settings: WorldSettings {
                name: "Hill \"camp\" ünd more".to_owned(),
                seed: WorldSeed::chosen(u64::MAX - 7),
                time_of_day: DAY_LENGTH_TICKS - 1,
                difficulty: Difficulty::Hard,
                game_mode: GameMode::Creative,
                player_chunk: IVec2::new(-3, 12),
            },
            last_saved_with: Version::new(0, 1, 0),
            save_format: Version::new(1, 0, 0),
        }
    }

    // Every field reads back as it was written, the largest seed included.
    #[test]
    fn metadata_reads_back_identical() {
        let json = metadata().to_json().unwrap_or_default();
        assert_eq!(Metadata::from_json(&json), Ok((metadata(), Vec::new())));
    }

    // specification/DIFFICULTY.md: four levels; a world saved with any of
    // them reads back with that level.
    #[test]
    fn every_difficulty_reads_back() {
        for level in Difficulty::ALL {
            let mut written = metadata();
            written.settings.difficulty = level;
            let json = written.to_json().unwrap_or_default();
            let read = Metadata::from_json(&json).map(|(read, _)| read.settings.difficulty);
            assert_eq!(read, Ok(level));
        }
    }

    // specification/WORLD.md, Saves: a damaged save is never a crash; the
    // damaged part is replaced and reported, and the rest reads back.
    #[test]
    fn a_damaged_difficulty_falls_back_and_is_reported() {
        let good = String::from_utf8(metadata().to_json().unwrap_or_default()).unwrap_or_default();
        for damaged in [
            good.replace("\"hard\"", "\"impossible\""),
            good.replace("\"hard\"", "3"),
            good.replace("\"hard\"", "null"),
            good.replace("\"hard\"", "\"Hard\""),
            good.replace("\"difficulty\"", "\"dificulty\""),
        ] {
            let mut expected = metadata();
            expected.settings.difficulty = DAMAGED_DIFFICULTY_FALLBACK;
            assert_eq!(
                Metadata::from_json(damaged.as_bytes()),
                Ok((expected, vec![MetadataDamage::Difficulty])),
                "{damaged}"
            );
        }
    }

    // specification/WORLD.md: the metadata names each field it holds.
    #[test]
    fn the_metadata_names_every_field() {
        let json = metadata().to_json().unwrap_or_default();
        let text = String::from_utf8(json).unwrap_or_default();
        for field in [
            "last_saved_with",
            "save_format",
            "name",
            "seed",
            "time_of_day",
            "difficulty",
            "game_mode",
            "player_chunk",
        ] {
            assert!(text.contains(&format!("\"{field}\"")), "{field} in {text}");
        }
    }

    // Malformed metadata is an error, never a crash.
    #[test]
    fn malformed_metadata_is_an_error() {
        let good = String::from_utf8(metadata().to_json().unwrap_or_default()).unwrap_or_default();
        let bad = [
            String::new(),
            "{".to_owned(),
            "[]".to_owned(),
            good.replace("\"creative\"", "3"),
            good.replace("\"1.0.0\"", "\"one\""),
            good.replace("23999", "24000"),
            good.replace("\"seed\"", "\"sead\""),
        ];
        for text in bad {
            assert!(Metadata::from_json(text.as_bytes()).is_err(), "{text}");
        }
    }
}

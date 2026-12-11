//! The metadata entry of a save: a JSON file with the world's name, seed,
//! time of day, difficulty, game mode, the two versions, the chunk the
//! player was in and where the player stood (`specification/WORLD.md`,
//! Saves).

use std::fmt;

use std::f32::consts::FRAC_PI_2;

use bevy::math::{IVec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::day_night::DAY_LENGTH_TICKS;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::worldgen::WorldSeed;

use super::version::Version;

/// Where the player stood and which way they looked when the save was made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerPlace {
    /// The centre of the bottom of the player's box.
    pub feet: Vec3,
    /// The view's turn about the vertical axis, in radians.
    pub yaw: f32,
    /// The view's tilt up or down, in radians, from straight down to
    /// straight up.
    pub pitch: f32,
}

/// The settings of a world that a save keeps.
#[derive(Debug, Clone, PartialEq)]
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
    /// Where the player stood; `None` for a save made with no player in the
    /// world, or by a game that did not record it.
    pub player: Option<PlayerPlace>,
}

/// What the metadata entry of a save holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Metadata {
    pub settings: WorldSettings,
    /// The game version that last wrote the save.
    pub last_saved_with: Version,
    /// The version of the save's layout.
    pub save_format: Version,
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

/// The JSON form of [`PlayerPlace`]. The numbers are written as `f64`, which
/// holds every `f32` exactly, so they read back to the bit.
#[derive(Serialize, Deserialize)]
struct PlayerJson {
    feet: [f64; 3],
    yaw: f64,
    pitch: f64,
}

impl PlayerJson {
    fn of(place: &PlayerPlace) -> Self {
        Self {
            feet: place.feet.to_array().map(f64::from),
            yaw: f64::from(place.yaw),
            pitch: f64::from(place.pitch),
        }
    }

    /// The place, if every number is a finite `f32` and the tilt is between
    /// straight down and straight up.
    fn place(&self) -> Result<PlayerPlace, BadMetadata> {
        let number = |value: f64| {
            // `as` turns a value beyond the range of f32 into infinity, which
            // is refused below.
            let value = value as f32;
            if value.is_finite() {
                Ok(value)
            } else {
                Err(BadMetadata(format!("player place {value} is not a number")))
            }
        };
        let [x, y, z] = self.feet;
        let pitch = number(self.pitch)?;
        if !(-FRAC_PI_2..=FRAC_PI_2).contains(&pitch) {
            return Err(BadMetadata(format!(
                "player pitch {pitch} is beyond straight up or down"
            )));
        }
        Ok(PlayerPlace {
            feet: Vec3::new(number(x)?, number(y)?, number(z)?),
            yaw: number(self.yaw)?,
            pitch,
        })
    }
}

/// The JSON form. Fields a later format adds are ignored when read.
#[derive(Serialize, Deserialize)]
struct MetadataJson {
    last_saved_with: String,
    save_format: String,
    name: String,
    seed: u64,
    time_of_day: u32,
    difficulty: DifficultyName,
    game_mode: GameModeName,
    player_chunk: [i32; 2],
    /// Missing in a save made with no player in the world.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    player: Option<PlayerJson>,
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
            difficulty: match s.difficulty {
                Difficulty::Peaceful => DifficultyName::Peaceful,
                Difficulty::Easy => DifficultyName::Easy,
                Difficulty::Medium => DifficultyName::Medium,
                Difficulty::Hard => DifficultyName::Hard,
            },
            game_mode: match s.game_mode {
                GameMode::Survival => GameModeName::Survival,
                GameMode::Creative => GameModeName::Creative,
            },
            player_chunk: [s.player_chunk.x, s.player_chunk.y],
            player: s.player.as_ref().map(PlayerJson::of),
        };
        // A place that would not read back is refused, as on reading.
        if let Some(player) = &json.player {
            player.place()?;
        }
        serde_json::to_vec_pretty(&json).map_err(|error| BadMetadata(error.to_string()))
    }

    /// Reads the metadata entry. Every field must be present and valid.
    pub fn from_json(bytes: &[u8]) -> Result<Self, BadMetadata> {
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
        let player = json.player.as_ref().map(PlayerJson::place).transpose()?;
        Ok(Metadata {
            last_saved_with: version(&json.last_saved_with)?,
            save_format: version(&json.save_format)?,
            settings: WorldSettings {
                name: json.name,
                seed: WorldSeed::chosen(json.seed),
                time_of_day: json.time_of_day,
                difficulty: match json.difficulty {
                    DifficultyName::Peaceful => Difficulty::Peaceful,
                    DifficultyName::Easy => Difficulty::Easy,
                    DifficultyName::Medium => Difficulty::Medium,
                    DifficultyName::Hard => Difficulty::Hard,
                },
                game_mode: match json.game_mode {
                    GameModeName::Survival => GameMode::Survival,
                    GameModeName::Creative => GameMode::Creative,
                },
                player_chunk: IVec2::new(json.player_chunk[0], json.player_chunk[1]),
                player,
            },
        })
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
                // 0.1 and 1.3 are not exact in binary: they show that the
                // place reads back to the bit.
                player: Some(PlayerPlace {
                    feet: Vec3::new(-41.1, 1234.5, 200.3),
                    yaw: 1.3,
                    pitch: -0.5,
                }),
            },
            last_saved_with: Version::new(0, 1, 0),
            save_format: Version::new(1, 0, 0),
        }
    }

    // Every field reads back as it was written, the largest seed included.
    #[test]
    fn metadata_reads_back_identical() {
        let json = metadata().to_json().unwrap_or_default();
        assert_eq!(Metadata::from_json(&json), Ok(metadata()));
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
            "player",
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
            good.replace("\"hard\"", "\"impossible\""),
            good.replace("\"creative\"", "3"),
            good.replace("\"1.0.0\"", "\"one\""),
            good.replace("23999", "24000"),
            good.replace("\"seed\"", "\"sead\""),
            // A tilt beyond straight up, and a place beyond every f32.
            good.replace("-0.5", "2.5"),
            good.replace("1234.5", "1e39"),
        ];
        for text in bad {
            assert!(Metadata::from_json(text.as_bytes()).is_err(), "{text}");
        }
    }

    // specification/WORLD.md, Saves: a save keeps the player. The place
    // reads back to the bit, for every place a body can have.
    #[test]
    fn the_players_place_reads_back_to_the_bit() {
        let mut metadata = metadata();
        for (feet, yaw, pitch) in [
            (
                Vec3::new(f32::MIN_POSITIVE, -0.0, f32::MAX),
                -7.0e-8,
                FRAC_PI_2,
            ),
            (Vec3::new(-3.0e7, 0.333_333_34, 1.0e-30), 1.0e9, -FRAC_PI_2),
        ] {
            metadata.settings.player = Some(PlayerPlace { feet, yaw, pitch });
            let json = metadata.to_json().unwrap_or_default();
            let read = Metadata::from_json(&json)
                .ok()
                .and_then(|m| m.settings.player);
            let bits = |p: PlayerPlace| {
                (
                    p.feet.to_array().map(f32::to_bits),
                    p.yaw.to_bits(),
                    p.pitch.to_bits(),
                )
            };
            assert_eq!(read.map(bits), metadata.settings.player.map(bits));
        }
    }

    // A save made with no player in the world, or by a game that did not
    // record the player, reads with no player place.
    #[test]
    fn a_save_without_the_player_reads_with_no_place() {
        let mut without = metadata();
        without.settings.player = None;
        let json = without.to_json().unwrap_or_default();
        let text = String::from_utf8(json.clone()).unwrap_or_default();
        assert!(!text.contains("\"player\""), "{text}");
        assert_eq!(Metadata::from_json(&json), Ok(without));
    }

    // A place that would not read back is refused when saving.
    #[test]
    fn a_player_place_that_is_not_a_number_is_not_saved() {
        let mut metadata = metadata();
        for place in [
            PlayerPlace {
                feet: Vec3::new(f32::NAN, 0.0, 0.0),
                yaw: 0.0,
                pitch: 0.0,
            },
            PlayerPlace {
                feet: Vec3::ZERO,
                yaw: f32::INFINITY,
                pitch: 0.0,
            },
            PlayerPlace {
                feet: Vec3::ZERO,
                yaw: 0.0,
                pitch: 2.0,
            },
        ] {
            metadata.settings.player = Some(place);
            assert!(metadata.to_json().is_err(), "{place:?}");
        }
    }
}

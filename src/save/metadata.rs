//! The metadata entry of a save: a JSON file with the world's name, seed,
//! time of day, difficulty, game mode, the two versions, the chunk the
//! player was in, where the player stood, the inventory and the player's
//! health and hunger. The player is the one at this computer; the others are in
//! `super::players` (`specification/WORLD.md`, Saves).

use std::fmt;

use std::f32::consts::FRAC_PI_2;

use bevy::math::{IVec2, IVec3, Vec3};
use serde::{Deserialize, Serialize};

use crate::combat::burning::Burning;
use crate::combat::damage::Health;
use crate::day_night::day;
use crate::difficulty::Difficulty;
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::player::Vitals;
use crate::player::air::{FULL_AIR, PlayerAir};
use crate::player::health::{LONGEST_SAFE, MAX_HEALTH};
use crate::player::hunger::PlayerHunger;
use crate::player::movement::Body;
use crate::player::poisoning::Poisoning;
use crate::player::spawn::BedSpawn;
use crate::world::block_world::BlockWorld;
use crate::worldgen::WorldSeed;

use super::creatures::TOO_FAR;
use super::packs::WorldPacks;
use super::stack::StackJson;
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

impl PlayerPlace {
    /// Where `body` is.
    pub fn of(body: &Body) -> Self {
        Self {
            feet: body.feet,
            yaw: body.yaw,
            pitch: body.pitch,
        }
    }

    /// The body of a player who comes back there.
    pub fn body(self) -> Body {
        Body {
            pitch: self.pitch,
            ..Body::at(self.feet, self.yaw)
        }
    }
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
    /// The chunk the player was in when the save was made; the middle chunk
    /// for a damaged save that names one too far out.
    pub player_chunk: IVec2,
    /// Where the player stood; `None` for a save made with no player in the
    /// world, or by a game that did not record it, and for a damaged save that
    /// puts the player where nobody can stand.
    pub player: Option<PlayerPlace>,
    /// What the player's inventory held; `None` for a save made by a game
    /// that did not record it, which opens with an empty inventory.
    pub inventory: Option<Inventory>,
    /// The player's health and hunger; `None` for a save made with no player
    /// in the world, or by a game that did not record them, which opens with
    /// a new player's: full health, a full hunger bar and no saturation.
    pub vitals: Option<Vitals>,
    /// The world's feature packs; `None` for a save made before they were
    /// remembered.
    pub packs: Option<WorldPacks>,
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
pub(super) struct PlayerJson {
    feet: [f64; 3],
    yaw: f64,
    pitch: f64,
}

impl PlayerJson {
    pub(super) fn of(place: &PlayerPlace) -> Self {
        Self {
            feet: place.feet.to_array().map(f64::from),
            yaw: f64::from(place.yaw),
            pitch: f64::from(place.pitch),
        }
    }

    /// The place, if every number is a finite `f32` and the tilt is between
    /// straight down and straight up. `None` for one where no player can
    /// stand ([`TOO_FAR`]; a damaged save): the player starts at the world's
    /// start.
    pub(super) fn place(&self) -> Result<Option<PlayerPlace>, BadMetadata> {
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
        let place = PlayerPlace {
            feet: Vec3::new(number(x)?, number(y)?, number(z)?),
            yaw: number(self.yaw)?,
            pitch,
        };
        Ok((place.feet.abs().max_element() < TOO_FAR).then_some(place))
    }
}

/// The chunk the player was in. One where no player can stand ([`TOO_FAR`];
/// a damaged save) is the chunk in the middle of the world instead: the land
/// around the last chunks cannot be made.
fn chunk_of_player(chunk: [i32; 2]) -> IVec2 {
    let chunk = IVec2::from_array(chunk);
    let near = BlockWorld::chunk_corner(chunk)
        .is_some_and(|corner| corner.as_vec2().abs().max_element() < TOO_FAR);
    if near { chunk } else { IVec2::ZERO }
}

/// The JSON form of [`Inventory`]: the hotbar slots from key 1 to key 9, the
/// grid slots row by row, `null` for an empty slot, and the hotbar slot in
/// hand.
#[derive(Serialize, Deserialize)]
pub(super) struct InventoryJson {
    selected: usize,
    hotbar: Vec<Option<StackJson>>,
    grid: Vec<Option<StackJson>>,
}

impl InventoryJson {
    pub(super) fn of(inventory: &Inventory) -> Self {
        let json = |slot: &Option<ItemStack>| slot.as_ref().map(StackJson::of);
        Self {
            selected: inventory.selected(),
            hotbar: inventory.hotbar().iter().map(json).collect(),
            grid: inventory.grid().iter().map(json).collect(),
        }
    }

    /// The inventory. A damaged slot never stops the world from opening: a
    /// slot whose id or one of whose states breaks the rules, and a slot
    /// beyond the inventory's, is left out, and the inventory's own rules
    /// fix the counts and the slot in hand ([`Inventory::from_slots`]). An
    /// id that is valid but not present is kept (`game-mechanics/BLOCKS.md`,
    /// Ids).
    pub(super) fn inventory(self) -> Inventory {
        fn slots<const N: usize>(json: Vec<Option<StackJson>>) -> [Option<ItemStack>; N] {
            let mut slots: [Option<ItemStack>; N] = std::array::from_fn(|_| None);
            for (slot, json) in slots.iter_mut().zip(json) {
                *slot = json.and_then(StackJson::stack);
            }
            slots
        }
        Inventory::from_slots(slots(self.hotbar), slots(self.grid), self.selected)
    }
}

/// The JSON form of [`Vitals`]: the health, written as `f64`, which holds
/// every `f32` exactly, and the hunger's, the air's, the poisoning's
/// and the burning's numbers as the game counts them ([`PlayerHunger`],
/// [`PlayerAir`], [`Poisoning`], [`Burning`]).
#[derive(Serialize, Deserialize)]
pub(super) struct VitalsJson {
    health: f64,
    hunger: u32,
    saturation: u32,
    /// Exhaustion not yet spent, in the game's units of exhaustion.
    exhaustion: u32,
    /// Exhaustion of work since the last tick, not yet added to the store.
    work: u32,
    /// Ticks toward the next hurt from starving.
    starving: u32,
    /// Ticks toward the next point of healing.
    healing: u32,
    /// The air left, in the game's units of air. Missing in a save made
    /// before air was saved, which opens with full air.
    #[serde(default = "full_air")]
    air: u32,
    /// Ticks since the last hurt from drowning. Missing in a save made before
    /// air was saved, which opens with no recent hurt.
    #[serde(default = "no_recent_drowning_hit")]
    since_drowning_hit: u32,
    /// Ticks until poisoning wears off. Missing in a save made before there
    /// was poisoning, which opens with none.
    #[serde(default)]
    poisoned: u32,
    /// Meals eaten that can poison; missing as `poisoned` is.
    #[serde(default)]
    risky_meals: u32,
    /// Ticks until burning ends. Missing in a save made before lava set
    /// alight, which opens with none.
    #[serde(default)]
    burning: u32,
    /// The square of the bed that holds the spawn point ([`BedSpawn`]).
    /// Missing for the world's original spawn point, as in a save made
    /// before a bed could hold it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bed: Option<[i32; 3]>,
    /// Whether that bed is gone and the player has not returned since, so that
    /// they are told when they do. Missing in a save made before this was saved,
    /// which opens with no bed gone.
    #[serde(default)]
    bed_gone: bool,
    /// Whether the player is hurt inside a block that landed on them, or that
    /// is in the way where they returned. Missing in a save made before this was
    /// saved, which opens with no such hurt.
    #[serde(default)]
    buried: bool,
    /// Ticks since the last hurt inside that block. Missing in a save made
    /// before this was saved, which opens as if the player was just hurt.
    #[serde(default)]
    since_buried_hit: u32,
    /// Ticks left in which nothing hurts the player, who returned after death.
    /// Missing in a save made before there was such a time, which opens with
    /// none.
    #[serde(default)]
    safe: u32,
}

fn full_air() -> u32 {
    FULL_AIR
}

fn no_recent_drowning_hit() -> u32 {
    PlayerAir::default().since_hit
}

impl VitalsJson {
    pub(super) fn of(vitals: &Vitals) -> Self {
        let hunger = &vitals.hunger;
        Self {
            health: f64::from(vitals.health.points),
            hunger: hunger.points,
            saturation: hunger.saturation,
            exhaustion: hunger.exhaustion,
            work: hunger.work,
            starving: hunger.starving,
            healing: hunger.healing,
            air: vitals.air.units,
            since_drowning_hit: vitals.air.since_hit,
            poisoned: vitals.poisoning.left,
            risky_meals: vitals.poisoning.meals,
            burning: vitals.burning.left,
            bed: vitals.bed.bed().map(|square| square.to_array()),
            bed_gone: vitals.bed == BedSpawn::Gone,
            buried: vitals.buried.is_some(),
            since_buried_hit: vitals.buried.unwrap_or_default(),
            safe: vitals.health.safe_ticks(),
        }
    }

    /// The vitals. Numbers out of range never stop the world from opening
    /// (a count that is negative, not whole or too large for a `u32` is an
    /// error already when the file is read): health that is not a number is
    /// full, health is kept between 0 and the maximum, the time in which
    /// nothing hurts within [`LONGEST_SAFE`], and the hunger's, the
    /// air's, the poisoning's and the burning's numbers within what play can
    /// reach ([`PlayerHunger::within_limits`], [`PlayerAir::within_limits`],
    /// [`Poisoning::within_limits`], [`Burning::saved`],
    /// [`BedSpawn::saved`]).
    pub(super) fn vitals(&self) -> Vitals {
        // `as` turns a value beyond the range of f32 into infinity.
        let health = self.health as f32;
        let health = if health.is_finite() {
            health.clamp(0.0, MAX_HEALTH)
        } else {
            MAX_HEALTH
        };
        Vitals {
            health: Health::of(health).safe_for(self.safe.min(LONGEST_SAFE)),
            hunger: PlayerHunger {
                points: self.hunger,
                saturation: self.saturation,
                exhaustion: self.exhaustion,
                work: self.work,
                starving: self.starving,
                healing: self.healing,
            }
            .within_limits(),
            air: PlayerAir {
                units: self.air,
                since_hit: self.since_drowning_hit,
            }
            .within_limits(),
            poisoning: Poisoning {
                left: self.poisoned,
                meals: self.risky_meals,
            }
            .within_limits(),
            burning: Burning::saved(self.burning),
            bed: BedSpawn::saved(self.bed.map(IVec3::from_array), self.bed_gone),
            buried: self.buried.then_some(self.since_buried_hit),
        }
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
    /// Missing in a save made before the inventory was saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inventory: Option<InventoryJson>,
    /// Missing in a save made with no player in the world, or before health
    /// and hunger were saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vitals: Option<VitalsJson>,
    /// Missing in a save made before worlds remembered their packs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    packs: Option<WorldPacks>,
}

impl Metadata {
    /// The JSON text of the metadata entry.
    pub fn to_json(&self) -> Result<Vec<u8>, BadMetadata> {
        let s = &self.settings;
        if s.time_of_day >= day().lasts {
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
            inventory: s.inventory.as_ref().map(InventoryJson::of),
            vitals: s.vitals.as_ref().map(VitalsJson::of),
            packs: s.packs.clone(),
        };
        // A place that is not a number, or a tilt beyond straight up or down,
        // is refused, as on reading. One too far out ([`TOO_FAR`]) is written,
        // and left out on reading.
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
        if json.time_of_day >= day().lasts {
            return Err(BadMetadata(format!(
                "time of day {} is not a tick of the day",
                json.time_of_day
            )));
        }
        let player = match &json.player {
            Some(player) => player.place()?,
            None => None,
        };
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
                player_chunk: chunk_of_player(json.player_chunk),
                player,
                inventory: json.inventory.map(InventoryJson::inventory),
                vitals: json.vitals.as_ref().map(VitalsJson::vitals),
                packs: json.packs,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::packs::UsedPack;
    use crate::world::block_world::{HIGHEST_LEVEL, LOWEST_LEVEL};

    fn metadata() -> Metadata {
        Metadata {
            settings: WorldSettings {
                name: "Hill \"camp\" ünd more".to_owned(),
                seed: WorldSeed::chosen(u64::MAX - 7),
                time_of_day: day().lasts - 1,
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
                inventory: None,
                vitals: Some(some_vitals()),
                packs: Some(WorldPacks(vec![UsedPack {
                    id: "lamps".to_owned(),
                    version: "1.2.0".to_owned(),
                }])),
            },
            last_saved_with: Version::new(0, 1, 0),
            save_format: Version::new(1, 0, 0),
        }
    }

    /// Health and hunger in the middle of play: hurt by a split point, a bar
    /// below full, saturation left and every counter running.
    fn some_vitals() -> Vitals {
        Vitals {
            health: Health::of(13.5).safe_for(42),
            hunger: PlayerHunger {
                points: 17,
                saturation: 3,
                exhaustion: 4321,
                work: 150,
                starving: 0,
                healing: 23,
            },
            air: PlayerAir {
                units: 700,
                since_hit: 7,
            },
            poisoning: Poisoning { left: 60, meals: 3 },
            burning: Burning::saved(140),
            bed: BedSpawn::At(IVec3::new(-12, 70, 345)),
            buried: Some(7),
        }
    }

    // Every field reads back as it was written, the largest seed included.
    #[test]
    fn metadata_reads_back_identical() {
        let json = metadata().to_json().unwrap_or_default();
        assert_eq!(Metadata::from_json(&json), Ok(metadata()));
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
                Vec3::new(f32::MIN_POSITIVE, -0.0, TOO_FAR.next_down()),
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

    /// [`metadata`] read back after `change` was made to its JSON.
    fn read_changed(change: impl FnOnce(&mut serde_json::Value)) -> Option<WorldSettings> {
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata().to_json().unwrap_or_default()).unwrap_or_default();
        change(&mut json);
        Metadata::from_json(json.to_string().as_bytes())
            .ok()
            .map(|read| read.settings)
    }

    // AGENTS.md rule 28: a player at the end of the block coordinates or
    // beyond, where nobody can stand, does not stop a world from opening, as
    // long as the numbers fit a finite `f32`. The place is left out and all
    // else is read.
    #[test]
    fn a_player_place_at_the_end_of_the_world_is_left_out_not_a_failure() {
        for far in [f64::from(i32::MAX), f64::from(TOO_FAR), 1e30] {
            for axis in 0..3 {
                for far in [far, -far] {
                    let read =
                        read_changed(|json| json["player"]["feet"][axis] = serde_json::json!(far));
                    let mut expected = metadata().settings;
                    expected.player = None;
                    assert_eq!(read, Some(expected), "{far} on axis {axis}");
                }
            }
        }
    }

    // The same rule for the chunk the player was in.
    #[test]
    fn a_player_chunk_at_the_end_of_the_world_reads_as_the_middle_one() {
        let last = i32::MAX / 16;
        for far in [i32::MIN, -last - 1, -last, last, last + 1, i32::MAX] {
            for axis in 0..2 {
                let read = read_changed(|json| json["player_chunk"][axis] = serde_json::json!(far));
                let mut expected = metadata().settings;
                expected.player_chunk = IVec2::ZERO;
                assert_eq!(read, Some(expected), "{far} on axis {axis}");
            }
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

    /// An inventory with items in the hotbar and the grid, an unknown kind
    /// among them, and a slot other than the first in hand.
    fn some_inventory() -> Inventory {
        use crate::inventory::{GRID_SLOTS, HOTBAR_SLOTS};
        let mut hotbar: [Option<ItemStack>; HOTBAR_SLOTS] = Default::default();
        let mut grid: [Option<ItemStack>; GRID_SLOTS] = Default::default();
        hotbar[0] = Some(ItemStack::new("wanderlands:item:dirt", 64));
        hotbar[8] = Some(ItemStack::new("gone_pack:item:gem", 3));
        grid[26] = Some(ItemStack::new("wanderlands:item:sand", 1));
        Inventory::from_slots(hotbar, grid, 5)
    }

    // Not stated by the user, but kept: the inventory is saved with the
    // world, or the player's items would be lost on reload. A kind that is
    // not present is kept (game-mechanics/BLOCKS.md, Ids).
    #[test]
    fn the_inventory_reads_back_identical() {
        let mut metadata = metadata();
        metadata.settings.inventory = Some(some_inventory());
        let json = metadata.to_json().unwrap_or_default();
        assert_eq!(
            Metadata::from_json(&json).map(|m| m.settings.inventory),
            Ok(Some(some_inventory()))
        );
    }

    // specification/ITEMS.md, What an item is: planks keep their tree type
    // in the inventory when the world is saved and opened again.
    #[test]
    fn items_in_the_inventory_keep_their_states() {
        use crate::inventory::HOTBAR_SLOTS;
        let pine = crate::blocks::state::tree_states("pine");
        let mut hotbar: [Option<ItemStack>; HOTBAR_SLOTS] = Default::default();
        hotbar[2] = Some(ItemStack::new("wanderlands:item:planks", 4).with_states(pine));
        let inventory = Inventory::from_slots(hotbar, Default::default(), 0);
        let mut metadata = metadata();
        metadata.settings.inventory = Some(inventory.clone());
        let json = metadata.to_json().unwrap_or_default();
        assert_eq!(
            Metadata::from_json(&json).map(|m| m.settings.inventory),
            Ok(Some(inventory))
        );
    }

    // A save made before the inventory was saved has no "inventory" field;
    // it still opens, with no inventory recorded. This is such a save's
    // metadata, as the game wrote it before.
    #[test]
    fn a_save_from_before_the_inventory_opens_without_one() {
        let old = r#"{
          "last_saved_with": "0.1.0",
          "save_format": "2.0.0",
          "name": "Old world",
          "seed": 12345,
          "time_of_day": 600,
          "difficulty": "easy",
          "game_mode": "survival",
          "player_chunk": [0, -1],
          "player": { "feet": [8.5, 70.0, -7.5], "yaw": 0.0, "pitch": 0.0 }
        }"#;
        let read = Metadata::from_json(old.as_bytes());
        assert!(read.is_ok(), "{read:?}");
        assert_eq!(read.ok().map(|m| m.settings.inventory), Some(None));
    }

    // specification/WORLD.md, Saves, and specification/FOOD-AND-HUNGER.md:
    // health, hunger and saturation are saved with the player and read back
    // as they were, to the bit; so is the exhaustion on its way.
    #[test]
    fn the_players_health_and_hunger_read_back_identical() {
        let mut metadata = metadata();
        for health in [0.1, 0.5, 20.0, 0.0] {
            let vitals = Vitals {
                health: Health::of(health),
                ..some_vitals()
            };
            metadata.settings.vitals = Some(vitals);
            let json = metadata.to_json().unwrap_or_default();
            let read = Metadata::from_json(&json).map(|m| m.settings.vitals);
            assert_eq!(read, Ok(Some(vitals)));
        }
    }

    // specification/WORLD.md, Saves: the air is saved with the player and
    // reads back as it was, with the ticks since the last drowning hit.
    #[test]
    fn the_players_air_reads_back_identical() {
        let mut metadata = metadata();
        for air in [
            PlayerAir::default(),
            PlayerAir {
                units: 0,
                since_hit: 19,
            },
            some_vitals().air,
        ] {
            let vitals = Vitals {
                air,
                ..some_vitals()
            };
            metadata.settings.vitals = Some(vitals);
            let json = metadata.to_json().unwrap_or_default();
            let read = Metadata::from_json(&json).map(|m| m.settings.vitals);
            assert_eq!(read, Ok(Some(vitals)));
        }
    }

    // A save made before air was saved has "vitals" without air; it opens
    // with full air, as air runs down only while the eyes are under water
    // (specification/FLUIDS.md, Air under water) and that game had none.
    #[test]
    fn a_save_from_before_air_opens_with_full_air() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        if let Some(vitals) = json["vitals"].as_object_mut() {
            vitals.remove("air");
            vitals.remove("since_drowning_hit");
        }
        let read = Metadata::from_json(json.to_string().as_bytes())
            .map(|m| m.settings.vitals.map(|vitals| vitals.air));
        assert_eq!(read, Ok(Some(PlayerAir::default())));
    }

    // A save made before there was poisoning opens with a player who is not
    // poisoned, and one whose poisoning is damaged opens with no more of it
    // than a meal can give (game-mechanics/FOOD.md: 5 seconds).
    #[test]
    fn a_save_with_missing_or_damaged_poisoning_opens() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        let read = |json: &serde_json::Value| {
            Metadata::from_json(json.to_string().as_bytes())
                .map(|m| m.settings.vitals.map(|vitals| vitals.poisoning.left))
        };
        json["vitals"]["poisoned"] = serde_json::json!(u32::MAX);
        assert_eq!(read(&json), Ok(Some(100)), "damaged");
        if let Some(vitals) = json["vitals"].as_object_mut() {
            vitals.remove("poisoned");
            vitals.remove("risky_meals");
        }
        assert_eq!(read(&json), Ok(Some(0)), "missing");
    }

    // A save made before lava set alight opens with a player who does not
    // burn, and one whose burning is damaged opens with no more of it than
    // lava gives (game-mechanics/FLUIDS.md, Lava: 300 ticks).
    #[test]
    fn a_save_with_missing_or_damaged_burning_opens() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        let read = |json: &serde_json::Value| {
            Metadata::from_json(json.to_string().as_bytes())
                .map(|m| m.settings.vitals.map(|vitals| vitals.burning.left))
        };
        json["vitals"]["burning"] = serde_json::json!(u32::MAX);
        assert_eq!(read(&json), Ok(Some(300)), "damaged");
        if let Some(vitals) = json["vitals"].as_object_mut() {
            vitals.remove("burning");
        }
        assert_eq!(read(&json), Ok(Some(0)), "missing");
    }

    // A save made before there was a time without harm after returning opens
    // with none, and one whose time is damaged with no more of it than
    // returning gives (game-mechanics/PLAYER.md, Player: death and return: 5
    // seconds).
    #[test]
    fn a_save_with_a_missing_or_damaged_time_without_harm_opens() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        let read = |json: &serde_json::Value| {
            Metadata::from_json(json.to_string().as_bytes())
                .map(|m| m.settings.vitals.map(|vitals| vitals.health.safe_ticks()))
        };
        assert_eq!(read(&json), Ok(Some(42)), "as it was saved");
        json["vitals"]["safe"] = serde_json::json!(u32::MAX);
        assert_eq!(read(&json), Ok(Some(100)), "damaged");
        if let Some(vitals) = json["vitals"].as_object_mut() {
            vitals.remove("safe");
        }
        assert_eq!(read(&json), Ok(Some(0)), "missing");
    }

    // A save made before a bed could hold the spawn point opens with the
    // world's original one (specification/PLAYER.md, Spawn point).
    #[test]
    fn a_save_with_no_bed_opens_with_the_original_spawn_point() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        if let Some(vitals) = json["vitals"].as_object_mut() {
            assert!(vitals.remove("bed").is_some(), "the bed was saved");
        }
        let read = Metadata::from_json(json.to_string().as_bytes())
            .map(|m| m.settings.vitals.map(|vitals| vitals.bed));
        assert_eq!(read, Ok(Some(BedSpawn::None)));
    }

    // A bed that is gone stays so in a save: the message comes at the first
    // return, also after the world was left (specification/PLAYER.md, Spawn
    // point). A save made before this was saved opens with no bed gone.
    #[test]
    fn a_bed_that_is_gone_is_saved() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(Vitals {
            bed: BedSpawn::Gone,
            ..some_vitals()
        });
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        let read = |json: &serde_json::Value| {
            Metadata::from_json(json.to_string().as_bytes())
                .map(|m| m.settings.vitals.map(|vitals| vitals.bed))
        };
        assert_eq!(read(&json), Ok(Some(BedSpawn::Gone)));
        if let Some(vitals) = json["vitals"].as_object_mut() {
            assert!(vitals.remove("bed_gone").is_some(), "it was saved");
        }
        assert_eq!(read(&json), Ok(Some(BedSpawn::None)), "missing");
    }

    // A save made before this was saved opens with a player who is not hurt
    // inside a block (specification/PLAYER.md, Spawn point).
    #[test]
    fn a_save_from_before_the_hurt_inside_a_block_opens_without_it() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        if let Some(vitals) = json["vitals"].as_object_mut() {
            assert!(vitals.remove("buried").is_some(), "it was saved");
        }
        let read = Metadata::from_json(json.to_string().as_bytes())
            .map(|m| m.settings.vitals.map(|vitals| vitals.buried));
        assert_eq!(read, Ok(Some(None)));
    }

    // The same: a save from before the time since the last hurt was kept opens
    // with the player inside the block, and the time counts from the start.
    #[test]
    fn a_save_from_before_the_time_since_the_last_hurt_opens_without_it() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        if let Some(vitals) = json["vitals"].as_object_mut() {
            assert!(vitals.remove("since_buried_hit").is_some(), "it was saved");
        }
        let read = Metadata::from_json(json.to_string().as_bytes())
            .map(|m| m.settings.vitals.map(|vitals| vitals.buried));
        assert_eq!(read, Ok(Some(Some(0))));
    }

    // AGENTS.md rule 28: a bed square above or below the world or at the end
    // of the block coordinates, where no bed is, never stops a world from
    // opening. One that is not three whole numbers is an error when the file is
    // read, as with the other vitals.
    #[test]
    fn a_damaged_bed_outside_the_world_is_left_out_not_a_failure() {
        for bed in [
            [3, i32::MIN, 5],
            [3, LOWEST_LEVEL - 1, 5],
            [3, HIGHEST_LEVEL + 1, 5],
            [3, i32::MAX, 5],
            [i32::MIN, 70, 5],
            [i32::MAX, 70, 5],
            [3, 70, i32::MIN],
            [3, 70, i32::MAX],
        ] {
            let mut metadata = metadata();
            metadata.settings.vitals = Some(some_vitals());
            let mut json: serde_json::Value =
                serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
            json["vitals"]["bed"] = serde_json::json!(bed);
            let read = Metadata::from_json(json.to_string().as_bytes())
                .map(|m| m.settings.vitals.map(|vitals| vitals.bed));
            assert_eq!(read, Ok(Some(BedSpawn::None)), "a bed at {bed:?}");
        }
    }

    // AGENTS.md rule 28: damaged air never stops a world from opening; it is
    // brought within what play can reach.
    #[test]
    fn damaged_air_is_kept_within_limits_not_a_failure() {
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        json["vitals"]["air"] = serde_json::json!(u32::MAX);
        json["vitals"]["since_drowning_hit"] = serde_json::json!(u32::MAX);
        let read = Metadata::from_json(json.to_string().as_bytes())
            .map(|m| m.settings.vitals.map(|vitals| vitals.air));
        assert!(matches!(read, Ok(Some(_))), "it reads: {read:?}");
        let air = read.ok().flatten().unwrap_or_default();
        assert_eq!(air.units, FULL_AIR, "no more than a full supply");
        // Hits are never closer than 20 ticks (game-mechanics/PLAYER.md,
        // Player: falls, air and drowning), so counting beyond 20 ticks since
        // the last one tells nothing more.
        assert!(air.since_hit <= 20, "since the last hit {}", air.since_hit);
    }

    // A save made before health and hunger were saved has no "vitals" field;
    // it still opens, with none recorded. This is such a save's metadata,
    // as the game wrote it before.
    #[test]
    fn a_save_from_before_health_and_hunger_opens_without_them() {
        let old = r#"{
          "last_saved_with": "0.1.0",
          "save_format": "2.0.0",
          "name": "Old world",
          "seed": 12345,
          "time_of_day": 600,
          "difficulty": "easy",
          "game_mode": "survival",
          "player_chunk": [0, -1],
          "player": { "feet": [8.5, 70.0, -7.5], "yaw": 0.0, "pitch": 0.0 },
          "inventory": { "selected": 0, "hotbar": [], "grid": [] }
        }"#;
        let read = Metadata::from_json(old.as_bytes());
        assert!(read.is_ok(), "{read:?}");
        assert_eq!(read.ok().map(|m| m.settings.vitals), Some(None));
    }

    // AGENTS.md rule 28: damaged health and hunger never stop a world from
    // opening. Health that is not a number is full and health is kept
    // between none and the most (game-mechanics/PLAYER.md, 20); the bar
    // and saturation are at most full (game-mechanics/FOOD.md, 20 and 10).
    #[test]
    fn damaged_health_and_hunger_are_kept_within_limits_not_a_failure() {
        use crate::player::hunger::{MAX_HUNGER, MAX_SATURATION};
        let mut metadata = metadata();
        metadata.settings.vitals = Some(some_vitals());
        let good: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        for (health, expected) in [(-3.0, 0.0), (25.0, MAX_HEALTH), (1e39, MAX_HEALTH)] {
            let mut json = good.clone();
            json["vitals"]["health"] = serde_json::json!(health);
            json["vitals"]["hunger"] = serde_json::json!(u32::MAX);
            json["vitals"]["saturation"] = serde_json::json!(u32::MAX);
            let read = Metadata::from_json(json.to_string().as_bytes())
                .map(|m| m.settings.vitals.map(|v| (v.health.points, v.hunger)));
            assert!(matches!(read, Ok(Some(_))), "it reads: {read:?}");
            let (points, hunger) = read.ok().flatten().unwrap_or_default();
            assert_eq!(points, expected, "health {health}");
            assert_eq!(
                (hunger.points, hunger.saturation),
                (MAX_HUNGER, MAX_SATURATION)
            );
        }
    }

    // Damaged slots never stop a world from opening: a slot with an id that
    // breaks the id rules is left empty, a count beyond the limit is cut to
    // it, extra slots are left out and missing ones are empty.
    #[test]
    fn damaged_inventory_slots_are_left_out_not_a_failure() {
        let mut metadata = metadata();
        metadata.settings.inventory = Some(Inventory::default());
        let mut json: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        json["inventory"] = serde_json::json!({
            "selected": 99,
            "hotbar": [
                {"id": "Not An Id", "count": 5},
                {"id": "wanderlands:item:dirt", "count": 1000},
                null, null, null, null, null, null, null,
                {"id": "wanderlands:item:dirt", "count": 1}
            ],
            "grid": [{"id": "wanderlands:item:sand", "count": 0}]
        });
        let read = Metadata::from_json(json.to_string().as_bytes()).map(|m| m.settings.inventory);
        assert!(
            matches!(read, Ok(Some(_))),
            "it reads, with an inventory: {read:?}"
        );
        let read = read.ok().flatten().unwrap_or_default();
        use crate::inventory::Slot;
        assert_eq!(read.get(Slot::Hotbar(0)), None, "the bad id is left out");
        assert_eq!(
            read.get(Slot::Hotbar(1)),
            Some(&ItemStack::new("wanderlands:item:dirt", 64))
        );
        assert_eq!(read.get(Slot::Grid(0)), None, "no stack of 0 items");
        assert_eq!(read.selected(), 0);
        assert_eq!(read.hotbar().iter().flatten().count(), 1, "no tenth slot");
    }

    // AGENTS.md rule 28: a damaged time of day or slot in hand is an error or
    // is brought within what play can reach, never a crash.
    #[test]
    fn a_damaged_time_of_day_or_slot_in_hand_never_reaches_play() {
        let mut metadata = metadata();
        metadata.settings.inventory = Some(some_inventory());
        let good: serde_json::Value =
            serde_json::from_slice(&metadata.to_json().unwrap_or_default()).unwrap_or_default();
        for bad in [
            "-1",
            "24000",
            "4294967296",
            "1e300",
            "0.5",
            "null",
            "\"x\"",
            "[]",
        ] {
            let bad: serde_json::Value = serde_json::from_str(bad).unwrap_or_default();
            let mut late = good.clone();
            late["time_of_day"] = bad.clone();
            let read = Metadata::from_json(late.to_string().as_bytes());
            assert!(read.is_err(), "time of day {bad}: {read:?}");
            let mut beyond = good.clone();
            beyond["inventory"]["selected"] = bad.clone();
            if let Ok(read) = Metadata::from_json(beyond.to_string().as_bytes()) {
                let slot = read.settings.inventory.unwrap_or_default().selected();
                // specification/ITEMS.md: the hotbar has 9 slots.
                assert!(slot < 9, "slot in hand {bad}: {slot}");
            }
        }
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

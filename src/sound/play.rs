//! Playing a sound: in the world, or as the player's own. Its variant, its
//! variation in pitch and loudness, how far it reaches and the volume
//! setting (`game-mechanics/SOUND.md`; `specification/SOUND.md`, Goals).

use std::collections::HashMap;

use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, GlobalVolume, PlaybackMode,
    PlaybackSettings, SpatialAudioSink, SpatialListener, SpatialScale, Volume,
};
use bevy::prelude::*;

use super::creatures::creature_sounds;
use crate::assets::lookup::AssetLookup;
use crate::blocks::material::Material;
use crate::creatures::events::{CreatureDid, CreatureEvent};
use crate::creatures::kinds::CALL_REACH;
use crate::player::events::{PlayerDid, PlayerEvent};
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::settings::{MAX_VOLUME, Settings};
use crate::worldgen::seed::SplitMix64;

/// What a block does that makes its material's sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BlockEvent {
    /// One step on it.
    Step,
    /// Landing on it after a fall.
    Land,
    /// One tap while it is being broken.
    Dig,
    /// It breaks.
    Break,
    /// It is placed.
    Place,
}

impl BlockEvent {
    /// Every event that makes a block sound.
    pub const ALL: [BlockEvent; 5] = [
        BlockEvent::Step,
        BlockEvent::Land,
        BlockEvent::Dig,
        BlockEvent::Break,
        BlockEvent::Place,
    ];

    /// The name part of its sounds' names.
    pub fn key(self) -> &'static str {
        match self {
            BlockEvent::Step => "step",
            BlockEvent::Land => "land",
            BlockEvent::Dig => "dig",
            BlockEvent::Break => "break",
            BlockEvent::Place => "place",
        }
    }

    /// How many variants each material has of this sound
    /// (`game-mechanics/SOUND.md`, Loudness and length).
    pub fn variants(self) -> u32 {
        match self {
            BlockEvent::Step | BlockEvent::Dig => 4,
            BlockEvent::Land => 2,
            BlockEvent::Break | BlockEvent::Place => 3,
        }
    }

    /// The loudness of this sound of `material`, in dB below the loudest
    /// sound of play (`game-mechanics/SOUND.md`, Loudness and length): glass
    /// that breaks shatters, louder than other blocks breaking.
    pub fn loudness(self, material: Material) -> f32 {
        match self {
            BlockEvent::Step => -18.0,
            BlockEvent::Land => -12.0,
            BlockEvent::Dig => -16.0,
            BlockEvent::Break if material == Material::Glass => -4.0,
            BlockEvent::Break => -6.0,
            BlockEvent::Place => -8.0,
        }
    }
}

/// A sound a block of one kind makes when the player uses it, played where
/// it happens (`specification/SOUND.md`, Which events make a sound, Blocks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UseSound {
    /// A wooden door opens.
    DoorOpens,
    /// A wooden door closes.
    DoorCloses,
    /// A chest opens.
    ChestOpens,
    /// A chest closes.
    ChestCloses,
}

impl UseSound {
    /// Every sound of using a block.
    pub const ALL: [UseSound; 4] = [
        UseSound::DoorOpens,
        UseSound::DoorCloses,
        UseSound::ChestOpens,
        UseSound::ChestCloses,
    ];

    /// The name part of its sounds' names.
    pub fn key(self) -> &'static str {
        match self {
            UseSound::DoorOpens => "wooden_door_open",
            UseSound::DoorCloses => "wooden_door_close",
            UseSound::ChestOpens => "chest_open",
            UseSound::ChestCloses => "chest_close",
        }
    }

    /// How many variants it has (`game-mechanics/SOUND.md`, Loudness and
    /// length).
    pub fn variants(self) -> u32 {
        2
    }

    /// Its loudness in dB below the loudest sound of play
    /// (`game-mechanics/SOUND.md`, Loudness and length).
    pub fn loudness(self) -> f32 {
        -10.0
    }
}

/// A sound of using a block, to play where it happens.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct UseSoundAt {
    pub sound: UseSound,
    /// The player whose own game makes this sound too, also in the world of another.
    pub by: Option<Entity>,
    /// Where it happens, in blocks.
    pub at: Vec3,
}

/// A block sound to play where it happens.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct BlockSound {
    pub material: Material,
    pub event: BlockEvent,
    /// The player whose own game makes this sound too, also in the world of another.
    pub by: Option<Entity>,
    /// Where it happens, in blocks.
    pub at: Vec3,
}

/// A sound that the game tells of whose world it is, to play where it happens.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct ToldSound {
    pub sound: Sound,
    /// Where it happens, in blocks.
    pub at: Vec3,
}

impl PlayerEvent {
    /// Whether others near the player hear it too. No spec says so.
    pub fn is_heard_by_others(self) -> bool {
        matches!(self, PlayerEvent::Bite | PlayerEvent::ToolBreaks)
    }

    /// The part of its sounds' names that says what they are kept with, and
    /// the part that names them.
    pub fn key(self) -> &'static str {
        match self {
            PlayerEvent::Bite => "item/eating_bite",
            PlayerEvent::ToolBreaks => "item/tool_break",
            PlayerEvent::Pickup => "item/pickup",
            PlayerEvent::EyesUnder => "water/eyes_under",
            PlayerEvent::EyesOut => "water/eyes_out",
        }
    }

    /// How many variants it has (`game-mechanics/SOUND.md`, Loudness and
    /// length).
    pub fn variants(self) -> u32 {
        match self {
            PlayerEvent::Bite | PlayerEvent::Pickup => 3,
            PlayerEvent::ToolBreaks | PlayerEvent::EyesUnder | PlayerEvent::EyesOut => 1,
        }
    }

    /// Its loudness in dB below the loudest sound of play
    /// (`game-mechanics/SOUND.md`, Loudness and length).
    pub fn loudness(self) -> f32 {
        match self {
            PlayerEvent::Bite => -10.0,
            PlayerEvent::ToolBreaks => -4.0,
            PlayerEvent::Pickup | PlayerEvent::EyesUnder | PlayerEvent::EyesOut => -12.0,
        }
    }
}

/// A sound of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    /// A block of this material does this.
    Block(Material, BlockEvent),
    /// The player uses a block.
    Use(UseSound),
    /// The player's own.
    Player(PlayerEvent),
    /// A creature of the kind with this full id does this.
    Creature(&'static str, CreatureEvent),
}

impl Sound {
    /// Every sound of the game.
    pub fn all() -> impl Iterator<Item = Sound> {
        Material::ALL
            .into_iter()
            .flat_map(|material| BlockEvent::ALL.map(|event| Sound::Block(material, event)))
            .chain(UseSound::ALL.map(Sound::Use))
            .chain(PlayerEvent::ALL.map(Sound::Player))
            .chain(creature_sounds().map(|(kind, event)| Sound::Creature(kind, event)))
    }

    /// The logical name of its variant `variant`, from 1.
    pub fn name(self, variant: u32) -> String {
        format!("{}_{variant}", self.group())
    }

    /// What the logical names of all its variants begin with.
    pub fn group(self) -> String {
        match self {
            Sound::Block(material, event) => {
                format!("wanderlands:sound/block/{}_{}", material.key(), event.key())
            }
            Sound::Use(sound) => format!("wanderlands:sound/block/{}", sound.key()),
            Sound::Player(sound) => format!("wanderlands:sound/{}", sound.key()),
            Sound::Creature(kind, event) => event.group(kind),
        }
    }

    /// The one with this [`Self::group`], if the game has it.
    pub fn of_group(group: &str) -> Option<Self> {
        Self::all().find(|sound| sound.group() == group)
    }

    /// How many variants it has.
    pub fn variants(self) -> u32 {
        match self {
            Sound::Block(_, event) => event.variants(),
            Sound::Use(sound) => sound.variants(),
            Sound::Player(sound) => sound.variants(),
            Sound::Creature(_, event) => event.variants(),
        }
    }

    /// Its loudness in dB below the loudest sound of play.
    pub fn loudness(self) -> f32 {
        match self {
            Sound::Block(material, event) => event.loudness(material),
            Sound::Use(sound) => sound.loudness(),
            Sound::Player(sound) => sound.loudness(),
            Sound::Creature(kind, event) => event.loudness(kind),
        }
    }

    /// From how many blocks on it is silent (`game-mechanics/SOUND.md`, Reach and
    /// timing).
    fn silent_from(self) -> f32 {
        match self {
            Sound::Creature(kind, event) => event.reach(kind).unwrap_or(SILENT_FROM),
            _ => SILENT_FROM,
        }
    }

    /// The share of its loudness it is heard with `distance` blocks away: all of it up to
    /// `FULL_REACH`, none from where it is silent on, and evenly less in between.
    pub fn gain_at(self, distance: f32) -> f32 {
        let silent_from = self.silent_from();
        ((silent_from - distance) / (silent_from - FULL_REACH)).clamp(0.0, 1.0)
    }
}

/// Up to how far a sound is heard at full loudness, in blocks
/// (`game-mechanics/SOUND.md`, Reach and timing).
pub const FULL_REACH: f32 = 2.0;

/// From how far on a sound is silent that does not carry farther, in blocks
/// (`game-mechanics/SOUND.md`, Reach and timing).
const SILENT_FROM: f32 = 16.0;

/// The farthest any sound may carry, in blocks.
const MOST_REACH: f32 = CALL_REACH.1;

/// How far a sound's pitch may change each time it plays, as a share
/// (`game-mechanics/SOUND.md`, Variation).
pub const PITCH_VARIATION: f32 = 0.05;

/// How far a sound's loudness may change each time it plays, in dB
/// (`game-mechanics/SOUND.md`, Variation).
pub const LOUDNESS_VARIATION: f32 = 2.0;

/// Where the variety of sounds comes from: which variant plays, and how its
/// pitch and loudness change. Remembers the last variant of each sound, so
/// that none plays twice in a row.
#[derive(Resource, Debug, Clone)]
pub struct Variety {
    numbers: SplitMix64,
    last: HashMap<Sound, u32>,
}

impl Default for Variety {
    fn default() -> Self {
        Self::seeded(0x5eed_0f50_u64)
    }
}

impl Variety {
    /// A variety that starts from `seed`.
    pub fn seeded(seed: u64) -> Self {
        Self {
            numbers: SplitMix64(seed),
            last: HashMap::new(),
        }
    }

    /// A random number from -1 to 1.
    fn signed_unit(&mut self) -> f32 {
        // The top 24 bits give every f32 step from 0 to 1.
        let unit = (self.numbers.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        unit * 2.0 - 1.0
    }

    /// The variant, from 1, of `sound` to play now: any of them, but not the
    /// one that played last.
    pub fn pick(&mut self, sound: Sound) -> u32 {
        let count = sound.variants();
        let last = self.last.get(&sound).copied();
        let variant = match last {
            Some(last) if count > 1 => {
                // One of the others: count the variants from 1, skipping the last.
                let other = (self.numbers.next_u64() % u64::from(count - 1)) as u32 + 1;
                if other >= last { other + 1 } else { other }
            }
            _ => (self.numbers.next_u64() % u64::from(count)) as u32 + 1,
        };
        self.last.insert(sound, variant);
        variant
    }

    /// The speed a sound plays at, which changes its pitch: up to
    /// `PITCH_VARIATION` faster or slower.
    pub fn pitch(&mut self) -> f32 {
        1.0 + PITCH_VARIATION * self.signed_unit()
    }

    /// The change of a sound's loudness, in dB: up to `LOUDNESS_VARIATION`
    /// up or down.
    pub fn loudness(&mut self) -> f32 {
        LOUDNESS_VARIATION * self.signed_unit()
    }
}

/// The sounds, each variant ready to play, or missing when no source gives a
/// usable one; a missing variant stays silent.
#[derive(Resource, Debug, Clone, Default)]
pub struct SoundBank(HashMap<(Sound, u32), Handle<AudioSource>>);

impl SoundBank {
    /// The bank with every sound the lookup gives, added to `sources`.
    pub fn load(lookup: &AssetLookup, sources: &mut Assets<AudioSource>) -> Self {
        Self::of(|name| lookup.sound(name).map(|sound| sources.add(sound)))
    }

    /// The bank that plays `handle` for every sound.
    pub fn all_the_same(handle: Handle<AudioSource>) -> Self {
        Self::of(|_| Some(handle.clone()))
    }

    /// The bank with what `source` gives for the logical name of each variant.
    fn of(mut source: impl FnMut(&str) -> Option<Handle<AudioSource>>) -> Self {
        let variants = Sound::all()
            .flat_map(|sound| (1..=sound.variants()).map(move |variant| (sound, variant)));
        Self(
            variants
                .filter_map(|(sound, variant)| {
                    source(&sound.name(variant)).map(|handle| ((sound, variant), handle))
                })
                .collect(),
        )
    }

    /// Variant `variant` of `sound`, if any.
    pub fn get(&self, sound: Sound, variant: u32) -> Option<&Handle<AudioSource>> {
        self.0.get(&(sound, variant))
    }
}

/// The loudness a sound was started with before the volume setting, so that
/// a change of the setting applies to it at once.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseVolume(pub f32);

/// The space between the player's ears, in blocks.
const EAR_GAP: f32 = 0.4;

/// The engine's own fading with distance, which starts at one unit, is
/// moved out to `1 / SPATIAL_SCALE` blocks, beyond `MOST_REACH`, so that
/// only [`Sound::gain_at`] fades a sound.
const SPATIAL_SCALE: f32 = 1.0 / (MOST_REACH + 4.0);

/// The volume setting as a share of full loudness.
pub fn volume_share(settings: &Settings) -> f32 {
    settings.volume.min(MAX_VOLUME) as f32 / MAX_VOLUME as f32
}

/// Loads the sounds at startup.
pub(super) fn load_bank(
    mut commands: Commands,
    lookup: Res<AssetLookup>,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    commands.insert_resource(SoundBank::load(&lookup, &mut sources));
}

/// Gives the player ears where the view is. The engine's own panning gives
/// the ear nearer to a sound the lower volume (rodio 0.22 `Spatial`), so the
/// ears are named the other way round: its "left" ear lies on the player's
/// right, and a sound on the player's left is heard louder on the left.
pub(super) fn add_ears(
    mut commands: Commands,
    players: Query<Entity, (With<LocalPlayer>, Without<SpatialListener>)>,
) {
    for player in &players {
        commands.entity(player).insert(SpatialListener {
            left_ear_offset: Vec3::X * EAR_GAP / 2.0,
            right_ear_offset: Vec3::X * EAR_GAP / -2.0,
        });
    }
}

/// Starts each sound written since the last update: a sound of the world where
/// it happens, unless it is beyond the reach of the player's ears, and one of
/// the player's own at the same loudness wherever the player looks. The engine
/// multiplies its loudness by the volume setting when it starts. Another player is heard
/// where they are, if others hear what they do at all.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn play_sounds(
    mut commands: Commands,
    mut creatures: MessageReader<CreatureDid>,
    mut blocks: MessageReader<BlockSound>,
    mut uses: MessageReader<UseSoundAt>,
    mut told: MessageReader<ToldSound>,
    mut did: MessageReader<PlayerDid>,
    bank: Option<Res<SoundBank>>,
    mut variety: ResMut<Variety>,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    players: Query<(Option<&Body>, Has<LocalPlayer>)>,
) {
    let Some(bank) = bank else {
        blocks.clear();
        uses.clear();
        creatures.clear();
        told.clear();
        did.clear();
        return;
    };
    let ears = ears.single().ok().map(GlobalTransform::translation);
    let blocks = (blocks.read()).map(|it| (Sound::Block(it.material, it.event), it.at));
    let uses = uses.read().map(|it| (Sound::Use(it.sound), it.at));
    let creatures = (creatures.read()).map(|it| (Sound::Creature(it.kind, it.event), it.at));
    let told = told.read().map(|it| (it.sound, it.at));
    let mut own = Vec::new();
    let mut others = Vec::new();
    for PlayerDid { player, event } in did.read() {
        match players.get(*player) {
            // Whatever is picked up at once, lying items and arrows, is one sound.
            Ok((_, true)) if !own.contains(event) || *event != PlayerEvent::Pickup => {
                own.push(*event);
            }
            Ok((Some(body), false)) if event.is_heard_by_others() => {
                let mouth = body.feet + Vec3::Y * body.eye_height();
                others.push((Sound::Player(*event), mouth));
            }
            _ => {}
        }
    }
    let there = blocks.chain(uses).chain(creatures).chain(told);
    for (sound, at) in there.chain(others) {
        let gain = ears.map_or(0.0, |ears| sound.gain_at(ears.distance(at)));
        if gain > 0.0 {
            start(&mut commands, &bank, &mut variety, sound, gain, Some(at));
        }
    }
    for event in own {
        let sound = Sound::Player(event);
        start(&mut commands, &bank, &mut variety, sound, 1.0, None);
    }
}

/// Starts a variant of `sound` with the share `gain` of its loudness, unless
/// no source gives it: in the world at `at`, or, without a place, with no
/// direction and no fading.
fn start(
    commands: &mut Commands,
    bank: &SoundBank,
    variety: &mut Variety,
    sound: Sound,
    gain: f32,
    at: Option<Vec3>,
) {
    let variant = variety.pick(sound);
    let Some(handle) = bank.get(sound, variant) else {
        return;
    };
    let decibels = sound.loudness() + variety.loudness();
    let base = Volume::Decibels(decibels).to_linear() * gain;
    let mut started = commands.spawn((
        AudioPlayer(handle.clone()),
        PlaybackSettings {
            mode: PlaybackMode::Despawn,
            volume: Volume::Linear(base),
            speed: variety.pitch(),
            spatial: at.is_some(),
            spatial_scale: at.map(|_| SpatialScale::new(SPATIAL_SCALE)),
            ..PlaybackSettings::ONCE
        },
        BaseVolume(base),
    ));
    if let Some(at) = at {
        started.insert((
            Transform::from_translation(at),
            GlobalTransform::from_translation(at),
        ));
    }
}

/// Sets the loudness of all sounds to the volume setting, for sounds that
/// start from now on and for those playing.
pub(super) fn apply_volume(
    settings: Option<Res<Settings>>,
    mut volume: ResMut<GlobalVolume>,
    mut in_the_world: Query<(&mut SpatialAudioSink, &BaseVolume)>,
    mut own: Query<(&mut AudioSink, &BaseVolume)>,
) {
    let Some(settings) = settings else {
        return;
    };
    if !settings.is_changed() {
        return;
    }
    let share = volume_share(&settings);
    volume.volume = Volume::Linear(share);
    for (mut sink, base) in &mut in_the_world {
        sink.set_volume(Volume::Linear(base.0 * share));
    }
    for (mut sink, base) in &mut own {
        sink.set_volume(Volume::Linear(base.0 * share));
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use bevy::state::app::StatesPlugin;
    use rodio::Source;

    use super::*;
    use crate::app_state::{AppState, PauseState};
    use crate::creatures::kinds::{COW, ROBIN};
    use crate::player::testing::OwnPlayer;
    use crate::sound::SoundPlugin;

    #[test]
    fn the_game_ships_every_variant_of_every_block_sound() {
        // game-mechanics/SOUND.md: every material makes each block sound,
        // in as many variants as it lists, so none is silent in the base
        // game.
        let bank = SoundBank::load(&AssetLookup::default(), &mut Assets::default());
        for material in Material::ALL {
            for event in BlockEvent::ALL {
                for variant in 1..=event.variants() {
                    assert!(
                        bank.get(Sound::Block(material, event), variant).is_some(),
                        "{} is missing",
                        Sound::Block(material, event).name(variant),
                    );
                }
            }
        }
        // game-mechanics/SOUND.md, Loudness and length: a wooden door opens
        // or closes and a chest opens or closes, 2 variants each.
        for sound in UseSound::ALL {
            for variant in 1..=sound.variants() {
                assert!(
                    bank.get(Sound::Use(sound), variant).is_some(),
                    "{} is missing",
                    Sound::Use(sound).name(variant),
                );
            }
        }
    }

    /// How long variant `variant` of `sound` lasts, in seconds, if the game
    /// ships it.
    fn length_of(
        bank: &SoundBank,
        sources: &Assets<AudioSource>,
        sound: Sound,
        variant: u32,
    ) -> Option<f32> {
        let source = sources.get(bank.get(sound, variant)?)?;
        let take = rodio::Decoder::new(Cursor::new(source.bytes.clone())).ok()?;
        take.total_duration().map(|length| length.as_secs_f32())
    }

    #[test]
    fn the_players_own_sounds_ship_as_loud_long_and_varied_as_the_spec_says() {
        // game-mechanics/SOUND.md, Loudness and length: the rows of the
        // sounds that are the player's own.
        let mut sources = Assets::default();
        let bank = SoundBank::load(&AssetLookup::default(), &mut sources);
        let rows = [
            (PlayerEvent::Bite, -10.0, 0.1..=0.2, 3),
            (PlayerEvent::ToolBreaks, -4.0, 0.3..=0.6, 1),
            (PlayerEvent::Pickup, -12.0, 0.05..=0.12, 3),
            (PlayerEvent::EyesUnder, -12.0, 0.3..=0.5, 1),
            (PlayerEvent::EyesOut, -12.0, 0.3..=0.5, 1),
        ];
        assert_eq!(rows.len(), PlayerEvent::ALL.len(), "every one has a row");
        for (sound, loudness, seconds, variants) in rows {
            assert_eq!(sound.loudness(), loudness, "{sound:?}");
            assert_eq!(sound.variants(), variants, "{sound:?}");
            for variant in 1..=variants {
                let length = length_of(&bank, &sources, Sound::Player(sound), variant);
                assert!(
                    length.is_some_and(|length| seconds.contains(&length)),
                    "{sound:?} {variant} lasts {length:?} s"
                );
            }
        }
    }

    #[test]
    fn doors_and_chests_sound_as_loud_and_as_long_as_the_spec_says() {
        // game-mechanics/SOUND.md, Loudness and length: a wooden door opens
        // or closes at -10 dB within 0.2 to 0.4 seconds, a chest at -10 dB
        // within 0.4 to 0.8 seconds.
        let mut sources = Assets::default();
        let bank = SoundBank::load(&AssetLookup::default(), &mut sources);
        for (sound, seconds) in [
            (UseSound::DoorOpens, 0.2..=0.4),
            (UseSound::DoorCloses, 0.2..=0.4),
            (UseSound::ChestOpens, 0.4..=0.8),
            (UseSound::ChestCloses, 0.4..=0.8),
        ] {
            assert_eq!(sound.loudness(), -10.0, "{}", sound.key());
            for variant in 1..=sound.variants() {
                let length = length_of(&bank, &sources, Sound::Use(sound), variant);
                assert!(
                    length.is_some_and(|length| seconds.contains(&length)),
                    "{} lasts {length:?} s",
                    Sound::Use(sound).name(variant),
                );
            }
        }
    }

    #[test]
    fn logs_planks_and_stone_each_have_sounds_of_their_own() {
        // specification/SOUND.md, Goals: logs sound deeper and heavier than
        // planks, and both can be told from stone, so no recording of one
        // serves another.
        let mut sources = Assets::default();
        let bank = SoundBank::load(&AssetLookup::default(), &mut sources);
        for event in BlockEvent::ALL {
            let mut recordings = std::collections::HashSet::new();
            for material in [Material::Log, Material::Planks, Material::Stone] {
                for variant in 1..=event.variants() {
                    let sound = Sound::Block(material, event);
                    let bytes = bank
                        .get(sound, variant)
                        .and_then(|handle| sources.get(handle))
                        .map(|source| source.bytes.clone());
                    assert!(
                        recordings.insert(bytes),
                        "{} is the recording of another sound",
                        sound.name(variant),
                    );
                }
            }
        }
    }

    /// A sound that carries as far as most, and the call of a bird, each with where it
    /// is silent from (`game-mechanics/SOUND.md`, Reach and timing).
    fn reaches() -> [(Sound, f32); 3] {
        [
            (Sound::Block(Material::Stone, BlockEvent::Break), 16.0),
            (Sound::Creature(COW.id, CreatureEvent::Call), 16.0),
            (Sound::Creature(ROBIN.id, CreatureEvent::Call), 48.0),
        ]
    }

    #[test]
    fn a_sound_is_full_up_to_two_blocks_and_fades_evenly_to_the_end_of_its_reach() {
        // game-mechanics/SOUND.md, Reach and timing.
        for (sound, silent_from) in reaches() {
            for distance in [0.0, 0.5, 1.99, 2.0] {
                assert_eq!(sound.gain_at(distance), 1.0, "{sound:?} at {distance}");
            }
            for distance in [silent_from, silent_from + 0.01, 1000.0] {
                assert_eq!(sound.gain_at(distance), 0.0, "{sound:?} at {distance}");
            }
            for share in [0.25, 0.5, 0.75] {
                let heard = sound.gain_at(2.0 + share * (silent_from - 2.0));
                assert!((heard - (1.0 - share)).abs() < 1e-6, "{sound:?}: {heard}");
            }
        }
    }

    #[test]
    fn the_engine_does_not_fade_a_sound_within_its_reach_a_second_time() {
        // game-mechanics/SOUND.md, Reach and timing: it fades evenly. The engine
        // begins to fade at a distance of one unit.
        let farthest = reaches()
            .map(|(_, reach)| reach)
            .into_iter()
            .fold(0.0, f32::max);
        assert!((farthest + EAR_GAP) * SPATIAL_SCALE < 1.0);
    }

    #[test]
    fn no_variant_plays_twice_in_a_row() {
        // game-mechanics/SOUND.md, Variation.
        let mut variety = Variety::seeded(7);
        for event in BlockEvent::ALL {
            let mut last = None;
            for _ in 0..1000 {
                let variant = variety.pick(Sound::Block(Material::Stone, event));
                assert_ne!(Some(variant), last, "{event:?} played {variant} twice");
                last = Some(variant);
            }
        }
    }

    #[test]
    fn every_variant_of_a_sound_gets_its_turn() {
        // game-mechanics/SOUND.md, Loudness and length: each time it plays,
        // one of the variants is picked.
        let mut variety = Variety::seeded(11);
        for event in BlockEvent::ALL {
            let mut played = std::collections::BTreeSet::new();
            for _ in 0..200 {
                played.insert(variety.pick(Sound::Block(Material::Log, event)));
            }
            let all: std::collections::BTreeSet<u32> = (1..=event.variants()).collect();
            assert_eq!(played, all, "{event:?}");
        }
    }

    #[test]
    fn the_pitch_changes_by_up_to_five_percent() {
        // game-mechanics/SOUND.md, Variation.
        let mut variety = Variety::seeded(3);
        let speeds: Vec<f32> = (0..1000).map(|_| variety.pitch()).collect();
        assert!(speeds.iter().all(|speed| (0.95..=1.05).contains(speed)));
        assert!(
            speeds.iter().any(|speed| *speed < 0.97) && speeds.iter().any(|speed| *speed > 1.03),
            "the pitch must use the range, not stay the same"
        );
    }

    #[test]
    fn the_loudness_changes_by_up_to_two_decibels() {
        // game-mechanics/SOUND.md, Variation.
        let mut variety = Variety::seeded(5);
        let changes: Vec<f32> = (0..1000).map(|_| variety.loudness()).collect();
        assert!(changes.iter().all(|change| (-2.0..=2.0).contains(change)));
        assert!(
            changes.iter().any(|change| *change < -1.5)
                && changes.iter().any(|change| *change > 1.5),
            "the loudness must use the range, not stay the same"
        );
    }

    #[test]
    fn glass_breaking_is_louder_than_any_other_block_breaking() {
        // game-mechanics/SOUND.md, Loudness and length: glass shatters at
        // -4 dB, other blocks break at -6 dB.
        for material in Material::ALL.into_iter().filter(|m| *m != Material::Glass) {
            assert!(
                BlockEvent::Break.loudness(Material::Glass) > BlockEvent::Break.loudness(material),
                "{material:?}"
            );
        }
    }

    #[test]
    fn the_volume_runs_from_silent_to_full() {
        // game-mechanics/SOUND.md, Volume setting: 0% silent, 100% full.
        let at = |volume| Settings {
            volume,
            ..Settings::default()
        };
        assert_eq!(volume_share(&at(0)), 0.0);
        assert_eq!(volume_share(&at(100)), 1.0);
        assert_eq!(volume_share(&at(50)), 0.5);
    }

    /// An app in a world with the sound plugin, every block sound the same,
    /// and the player's ears at the origin.
    fn app_in_a_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .init_resource::<AssetLookup>()
            .insert_resource(Settings::default())
            .add_plugins(SoundPlugin);
        app.update();
        app.insert_resource(SoundBank::all_the_same(Handle::default()));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.world_mut().spawn((
            LocalPlayer,
            Body::at(Vec3::ZERO, 0.0),
            Transform::default(),
            GlobalTransform::default(),
        ));
        app.update();
        app
    }

    fn started(app: &mut App) -> Vec<Vec3> {
        let mut sounds = app
            .world_mut()
            .query_filtered::<&Transform, With<AudioPlayer>>();
        sounds.iter(app.world()).map(|at| at.translation).collect()
    }

    fn write(app: &mut App, at: Vec3) {
        app.world_mut().write_message(BlockSound {
            material: Material::Stone,
            by: None,
            event: BlockEvent::Place,
            at,
        });
    }

    #[test]
    fn a_sound_on_the_players_left_is_heard_louder_in_the_left_ear() {
        // specification/SOUND.md, Goals: the player hears it from its
        // direction. The engine gives the ear nearer to a sound the lower
        // volume, so the ear it calls left must lie on the player's right.
        let mut app = app_in_a_world();
        let mut ears = app.world_mut().query::<&SpatialListener>();
        let ears: Vec<_> = ears
            .iter(app.world())
            .map(|ears| (ears.left_ear_offset, ears.right_ear_offset))
            .collect();
        // The player's right is local +X.
        assert_eq!(ears.len(), 1, "the player has ears");
        assert!(
            ears.iter()
                .all(|(left, right)| left.x > 0.0 && right.x < 0.0),
            "{ears:?}"
        );
    }

    #[test]
    fn a_sound_within_reach_starts_where_it_happens() {
        let mut app = app_in_a_world();
        let at = Vec3::new(3.0, 1.0, -4.0);
        write(&mut app, at);
        app.update();
        assert_eq!(started(&mut app), vec![at]);
    }

    #[test]
    fn a_sound_beyond_the_reach_does_not_start() {
        // game-mechanics/SOUND.md, Reach and timing: silent from 16 blocks.
        let mut app = app_in_a_world();
        write(&mut app, Vec3::new(16.0, 0.0, 0.0));
        app.update();
        assert_eq!(started(&mut app), Vec::<Vec3>::new());
    }

    #[test]
    fn no_new_sound_starts_while_the_game_is_paused() {
        // specification/SOUND.md, Goals.
        let mut app = app_in_a_world();
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(PauseState::Paused);
        app.update();
        write(&mut app, Vec3::new(1.0, 0.0, 0.0));
        app.update();
        assert_eq!(started(&mut app), Vec::<Vec3>::new());
    }

    #[test]
    fn the_volume_setting_sets_the_loudness_of_all_sounds() {
        // specification/SOUND.md, Goals: a change applies at once.
        let mut app = app_in_a_world();
        app.world_mut().resource_mut::<Settings>().volume = 0;
        app.update();
        assert_eq!(
            app.world().resource::<GlobalVolume>().volume.to_linear(),
            0.0
        );
        app.world_mut().resource_mut::<Settings>().volume = 100;
        app.update();
        assert_eq!(
            app.world().resource::<GlobalVolume>().volume.to_linear(),
            1.0
        );
    }

    /// The sounds of the player's own that were started, each with its
    /// playback settings and whether it was placed in the world.
    fn started_own(app: &mut App) -> Vec<(PlaybackSettings, BaseVolume, bool)> {
        let mut sounds = app.world_mut().query_filtered::<(
            &PlaybackSettings,
            &BaseVolume,
            Option<&Transform>,
        ), With<AudioPlayer>>();
        sounds
            .iter(app.world())
            .map(|(settings, base, at)| (*settings, *base, at.is_some()))
            .collect()
    }

    fn own_did(app: &mut App, event: PlayerEvent) {
        let player = app.own_entity();
        app.world_mut().write_message(PlayerDid { player, event });
    }

    #[test]
    fn of_another_player_only_bites_and_a_breaking_tool_are_heard_where_they_are() {
        // Issue #1237: sounds are the same for all players; specification/SOUND.md,
        // Goals: the pickup is heard as the player's own.
        let mut app = app_in_a_world();
        let body = Body::at(Vec3::X, 0.0);
        let player = app.world_mut().spawn(body).id();
        for (event, heard) in [
            (PlayerEvent::Bite, 1),
            (PlayerEvent::ToolBreaks, 2),
            (PlayerEvent::Pickup, 2),
            (PlayerEvent::EyesUnder, 2),
            (PlayerEvent::EyesOut, 2),
        ] {
            app.world_mut().write_message(PlayerDid { player, event });
            app.update();
            let mouth = Vec3::new(1.0, body.eye_height(), 0.0);
            assert_eq!(started(&mut app), vec![mouth; heard], "{event:?}");
        }
    }

    fn write_bites(app: &mut App, count: usize) {
        for _ in 0..count {
            own_did(app, PlayerEvent::Bite);
        }
    }

    #[test]
    fn the_player_picks_up_many_things_with_one_sound() {
        // Issue #361: one sound for one or more items; the lying items and
        // the arrows each report their own.
        let mut app = app_in_a_world();
        own_did(&mut app, PlayerEvent::Pickup);
        own_did(&mut app, PlayerEvent::Pickup);
        app.update();
        assert_eq!(started_own(&mut app).len(), 1);
    }

    #[test]
    fn a_bite_is_heard_as_the_players_own_and_not_placed_in_the_world() {
        // specification/SOUND.md, Goals: eating is heard as the player's own,
        // at the same loudness wherever the player looks. It has no place
        // in the world, so the engine neither pans it nor fades it.
        let mut app = app_in_a_world();
        write_bites(&mut app, 1);
        app.update();
        let started = started_own(&mut app);
        assert_eq!(started.len(), 1, "one bite starts");
        let (settings, _, placed) = started[0];
        assert!(!settings.spatial, "the bite is not spatial");
        assert!(!placed, "the bite has no place in the world");
        assert!(matches!(settings.mode, PlaybackMode::Despawn));
    }

    #[test]
    fn a_bite_is_ten_decibels_below_the_loudest_sound_within_the_variation() {
        // game-mechanics/SOUND.md, Loudness and length: the eating bite is
        // at -10 dB; Variation: its loudness changes by up to 2 dB.
        let mut app = app_in_a_world();
        write_bites(&mut app, 100);
        app.update();
        let started = started_own(&mut app);
        assert_eq!(started.len(), 100);
        let quietest = Volume::Decibels(-12.0).to_linear();
        let loudest = Volume::Decibels(-8.0).to_linear();
        for (settings, base, _) in started {
            assert!(
                (quietest..=loudest).contains(&base.0),
                "the bite starts at {} dB",
                Volume::Linear(base.0).to_decibels()
            );
            assert_eq!(settings.volume, Volume::Linear(base.0));
        }
    }

    #[test]
    fn the_volume_setting_applies_to_a_playing_sound_of_the_players_own() {
        // specification/SOUND.md, Goals: the player sets the loudness of all
        // sounds, and a change applies at once. A sound of the player's own
        // plays on a sink that is not spatial.
        let mut app = app_in_a_world();
        let (player, _queue) = rodio::Player::new();
        let sound = app
            .world_mut()
            .spawn((AudioSink::new(player), BaseVolume(0.5)))
            .id();
        app.world_mut().resource_mut::<Settings>().volume = 50;
        app.update();
        let volume = |app: &App| {
            app.world()
                .get::<AudioSink>(sound)
                .map(|sink| sink.volume().to_linear())
        };
        assert_eq!(volume(&app), Some(0.25), "half of 0.5 at 50%");
        app.world_mut().resource_mut::<Settings>().volume = 100;
        app.update();
        assert_eq!(volume(&app), Some(0.5), "all of 0.5 at 100%");
    }
}

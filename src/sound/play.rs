//! Playing a sound: in the world, or as the player's own. Its variant, its
//! variation in pitch and loudness, how far it reaches and the volume
//! setting (`game-mechanics/SOUND.md`; `specification/SOUND.md`, Goals).

use std::collections::HashMap;

use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, GlobalVolume, PlaybackMode,
    PlaybackSettings, SpatialAudioSink, SpatialListener, SpatialScale, Volume,
};
use bevy::prelude::*;

use super::material::Material;
use crate::assets::lookup::AssetLookup;
use crate::player::movement::Body;
use crate::settings::{MAX_VOLUME, Settings};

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

/// The logical name of variant `variant` (from 1) of the sound `event` makes
/// on `material`.
pub fn block_sound_name(material: Material, event: BlockEvent, variant: u32) -> String {
    format!(
        "wanderlands:sound/block/{}_{}_{variant}",
        material.key(),
        event.key()
    )
}

/// A sound a block of one kind makes when the player uses it, played where
/// it happens (`specification/SOUND.md`, Which events make a sound, Blocks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UseSound {
    /// A wooden door opens.
    DoorOpens,
    /// A wooden door closes.
    DoorCloses,
}

impl UseSound {
    /// Every sound of using a block.
    pub const ALL: [UseSound; 2] = [UseSound::DoorOpens, UseSound::DoorCloses];

    /// The name part of its sounds' names.
    pub fn key(self) -> &'static str {
        match self {
            UseSound::DoorOpens => "wooden_door_open",
            UseSound::DoorCloses => "wooden_door_close",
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

/// The logical name of variant `variant` (from 1) of `sound`.
pub fn use_sound_name(sound: UseSound, variant: u32) -> String {
    format!("wanderlands:sound/block/{}_{variant}", sound.key())
}

/// A sound of using a block, to play where it happens.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct UseSoundAt {
    pub sound: UseSound,
    /// Where it happens, in blocks.
    pub at: Vec3,
}

/// A block sound to play where it happens.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct BlockSound {
    pub material: Material,
    pub event: BlockEvent,
    /// Where it happens, in blocks.
    pub at: Vec3,
}

/// A sound that is the player's own, heard at the same loudness wherever the
/// player looks (`specification/SOUND.md`, Goals).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerSound {
    /// One bite while the player eats (`specification/SOUND.md`, Which events
    /// make a sound, Items).
    Bite,
}

impl PlayerSound {
    /// Every sound of the player's own.
    pub const ALL: [PlayerSound; 1] = [PlayerSound::Bite];

    /// The name part of its sounds' names.
    pub fn key(self) -> &'static str {
        match self {
            PlayerSound::Bite => "eating_bite",
        }
    }

    /// How many variants it has (`game-mechanics/SOUND.md`, Loudness and
    /// length).
    pub fn variants(self) -> u32 {
        match self {
            PlayerSound::Bite => 3,
        }
    }

    /// Its loudness in dB below the loudest sound of play
    /// (`game-mechanics/SOUND.md`, Loudness and length).
    pub fn loudness(self) -> f32 {
        match self {
            PlayerSound::Bite => -10.0,
        }
    }
}

/// The logical name of variant `variant` (from 1) of `sound`.
pub fn player_sound_name(sound: PlayerSound, variant: u32) -> String {
    format!("wanderlands:sound/item/{}_{variant}", sound.key())
}

/// Up to how far a sound is heard at full loudness, in blocks
/// (`game-mechanics/SOUND.md`, Reach and timing).
pub const FULL_REACH: f32 = 2.0;

/// From how far on a sound is silent, in blocks (`game-mechanics/SOUND.md`,
/// Reach and timing).
pub const SILENT_FROM: f32 = 16.0;

/// The share of its loudness a sound `distance` blocks away is heard with: all
/// of it up to `FULL_REACH`, none from `SILENT_FROM` on, and evenly less in
/// between.
pub fn reach_gain(distance: f32) -> f32 {
    if distance <= FULL_REACH {
        1.0
    } else if distance >= SILENT_FROM {
        0.0
    } else {
        1.0 - (distance - FULL_REACH) / (SILENT_FROM - FULL_REACH)
    }
}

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
    state: u64,
    last: HashMap<Sound, u32>,
}

/// A sound whose last variant is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Sound {
    Block(Material, BlockEvent),
    Use(UseSound),
    Player(PlayerSound),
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
            state: seed,
            last: HashMap::new(),
        }
    }

    /// The next random number (splitmix64).
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A random number from -1 to 1.
    fn signed_unit(&mut self) -> f32 {
        // The top 24 bits give every f32 step from 0 to 1.
        let unit = (self.next() >> 40) as f32 / (1u64 << 24) as f32;
        unit * 2.0 - 1.0
    }

    /// The variant, from 1, of the sound `event` makes on `material` to play
    /// now: any of them, but not the one that played last.
    pub fn pick(&mut self, material: Material, event: BlockEvent) -> u32 {
        self.pick_of(Sound::Block(material, event), event.variants())
    }

    /// The variant, from 1, of the sound of using a block `sound` to play
    /// now: any of them, but not the one that played last.
    pub fn pick_use(&mut self, sound: UseSound) -> u32 {
        self.pick_of(Sound::Use(sound), sound.variants())
    }

    /// The variant, from 1, of `sound` to play now: any of them, but not the
    /// one that played last.
    pub fn pick_player(&mut self, sound: PlayerSound) -> u32 {
        self.pick_of(Sound::Player(sound), sound.variants())
    }

    fn pick_of(&mut self, sound: Sound, count: u32) -> u32 {
        let last = self.last.get(&sound).copied();
        let variant = match last {
            Some(last) if count > 1 => {
                // One of the others: count the variants from 1, skipping the last.
                let other = (self.next() % u64::from(count - 1)) as u32 + 1;
                if other >= last { other + 1 } else { other }
            }
            _ => (self.next() % u64::from(count)) as u32 + 1,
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
pub struct SoundBank {
    blocks: HashMap<(Material, BlockEvent, u32), Handle<AudioSource>>,
    uses: HashMap<(UseSound, u32), Handle<AudioSource>>,
    players: HashMap<(PlayerSound, u32), Handle<AudioSource>>,
}

impl SoundBank {
    /// The bank with every sound the lookup gives, added to `sources`.
    pub fn load(lookup: &AssetLookup, sources: &mut Assets<AudioSource>) -> Self {
        let mut blocks = HashMap::new();
        for material in Material::ALL {
            for event in BlockEvent::ALL {
                for variant in 1..=event.variants() {
                    let name = block_sound_name(material, event, variant);
                    if let Some(sound) = lookup.sound(&name) {
                        blocks.insert((material, event, variant), sources.add(sound));
                    }
                }
            }
        }
        let mut uses = HashMap::new();
        for sound in UseSound::ALL {
            for variant in 1..=sound.variants() {
                if let Some(source) = lookup.sound(&use_sound_name(sound, variant)) {
                    uses.insert((sound, variant), sources.add(source));
                }
            }
        }
        let mut players = HashMap::new();
        for sound in PlayerSound::ALL {
            for variant in 1..=sound.variants() {
                if let Some(source) = lookup.sound(&player_sound_name(sound, variant)) {
                    players.insert((sound, variant), sources.add(source));
                }
            }
        }
        Self {
            blocks,
            uses,
            players,
        }
    }

    /// The bank that plays `handle` for every sound.
    pub fn all_the_same(handle: Handle<AudioSource>) -> Self {
        let mut blocks = HashMap::new();
        for material in Material::ALL {
            for event in BlockEvent::ALL {
                for variant in 1..=event.variants() {
                    blocks.insert((material, event, variant), handle.clone());
                }
            }
        }
        let mut uses = HashMap::new();
        for sound in UseSound::ALL {
            for variant in 1..=sound.variants() {
                uses.insert((sound, variant), handle.clone());
            }
        }
        let mut players = HashMap::new();
        for sound in PlayerSound::ALL {
            for variant in 1..=sound.variants() {
                players.insert((sound, variant), handle.clone());
            }
        }
        Self {
            blocks,
            uses,
            players,
        }
    }

    /// Variant `variant` of the sound `event` makes on `material`, if any.
    pub fn block(
        &self,
        material: Material,
        event: BlockEvent,
        variant: u32,
    ) -> Option<&Handle<AudioSource>> {
        self.blocks.get(&(material, event, variant))
    }

    /// Variant `variant` of the sound of using a block `sound`, if any.
    pub fn use_sound(&self, sound: UseSound, variant: u32) -> Option<&Handle<AudioSource>> {
        self.uses.get(&(sound, variant))
    }

    /// Variant `variant` of `sound`, if any.
    pub fn player(&self, sound: PlayerSound, variant: u32) -> Option<&Handle<AudioSource>> {
        self.players.get(&(sound, variant))
    }
}

/// The loudness a sound was started with before the volume setting, so that
/// a change of the setting applies to it at once.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseVolume(pub f32);

/// The space between the player's ears, in blocks.
const EAR_GAP: f32 = 0.4;

/// The engine's own fading with distance, which starts at one unit, is
/// moved out to `1 / SPATIAL_SCALE` blocks, beyond `SILENT_FROM`, so that
/// only `reach_gain` fades a sound.
const SPATIAL_SCALE: f32 = 1.0 / 20.0;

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
    players: Query<Entity, (With<Body>, Without<SpatialListener>)>,
) {
    for player in &players {
        commands.entity(player).insert(SpatialListener {
            left_ear_offset: Vec3::X * EAR_GAP / 2.0,
            right_ear_offset: Vec3::X * EAR_GAP / -2.0,
        });
    }
}

/// Starts each block sound written since the last update, where it
/// happens, unless it is beyond the reach of the player's ears or no source
/// gives it. The engine multiplies its loudness by the volume setting when
/// it starts.
pub(super) fn play_block_sounds(
    mut commands: Commands,
    mut sounds: MessageReader<BlockSound>,
    bank: Option<Res<SoundBank>>,
    mut variety: ResMut<Variety>,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
) {
    let (Some(bank), Ok(ears)) = (bank, ears.single()) else {
        sounds.clear();
        return;
    };
    for sound in sounds.read() {
        let gain = reach_gain(ears.translation().distance(sound.at));
        if gain <= 0.0 {
            continue;
        }
        let variant = variety.pick(sound.material, sound.event);
        let Some(handle) = bank.block(sound.material, sound.event, variant) else {
            continue;
        };
        let decibels = sound.event.loudness(sound.material);
        spawn_in_world(
            &mut commands,
            &mut variety,
            handle,
            decibels,
            gain,
            sound.at,
        );
    }
}

/// Starts each sound of using a block written since the last update, where
/// it happens, as [`play_block_sounds`] does.
pub(super) fn play_use_sounds(
    mut commands: Commands,
    mut sounds: MessageReader<UseSoundAt>,
    bank: Option<Res<SoundBank>>,
    mut variety: ResMut<Variety>,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
) {
    let (Some(bank), Ok(ears)) = (bank, ears.single()) else {
        sounds.clear();
        return;
    };
    for sound in sounds.read() {
        let gain = reach_gain(ears.translation().distance(sound.at));
        if gain <= 0.0 {
            continue;
        }
        let variant = variety.pick_use(sound.sound);
        let Some(handle) = bank.use_sound(sound.sound, variant) else {
            continue;
        };
        let loudness = sound.sound.loudness();
        spawn_in_world(
            &mut commands,
            &mut variety,
            handle,
            loudness,
            gain,
            sound.at,
        );
    }
}

/// Starts `handle` at `at` in the world, `decibels` below the loudest sound
/// of play and changed by the variety, with the share `gain` of its loudness
/// that its distance leaves.
fn spawn_in_world(
    commands: &mut Commands,
    variety: &mut Variety,
    handle: &Handle<AudioSource>,
    decibels: f32,
    gain: f32,
    at: Vec3,
) {
    let decibels = decibels + variety.loudness();
    let base = Volume::Decibels(decibels).to_linear() * gain;
    commands.spawn((
        AudioPlayer(handle.clone()),
        PlaybackSettings {
            mode: PlaybackMode::Despawn,
            volume: Volume::Linear(base),
            speed: variety.pitch(),
            spatial: true,
            spatial_scale: Some(SpatialScale::new(SPATIAL_SCALE)),
            ..PlaybackSettings::ONCE
        },
        BaseVolume(base),
        Transform::from_translation(at),
        GlobalTransform::from_translation(at),
    ));
}

/// Starts each sound of the player's own written since the last update, at
/// the same loudness wherever the player looks: it is not placed in the
/// world, so it has no direction and does not fade. The engine multiplies
/// its loudness by the volume setting when it starts.
pub(super) fn play_player_sounds(
    mut commands: Commands,
    mut sounds: MessageReader<PlayerSound>,
    bank: Option<Res<SoundBank>>,
    mut variety: ResMut<Variety>,
) {
    let Some(bank) = bank else {
        sounds.clear();
        return;
    };
    for sound in sounds.read() {
        let variant = variety.pick_player(*sound);
        let Some(handle) = bank.player(*sound, variant) else {
            continue;
        };
        let decibels = sound.loudness() + variety.loudness();
        let base = Volume::Decibels(decibels).to_linear();
        commands.spawn((
            AudioPlayer(handle.clone()),
            PlaybackSettings {
                mode: PlaybackMode::Despawn,
                volume: Volume::Linear(base),
                speed: variety.pitch(),
                spatial: false,
                ..PlaybackSettings::ONCE
            },
            BaseVolume(base),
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
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::app_state::{AppState, PauseState};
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
                        bank.block(material, event, variant).is_some(),
                        "{} is missing",
                        block_sound_name(material, event, variant),
                    );
                }
            }
        }
        // game-mechanics/SOUND.md, Loudness and length: a wooden door opens
        // or closes, 2 variants each.
        for sound in UseSound::ALL {
            for variant in 1..=sound.variants() {
                assert!(
                    bank.use_sound(sound, variant).is_some(),
                    "{} is missing",
                    use_sound_name(sound, variant),
                );
            }
        }
    }

    #[test]
    fn a_sound_up_to_two_blocks_away_is_heard_at_full_loudness() {
        // game-mechanics/SOUND.md, Reach and timing: full loudness up to 2
        // blocks.
        for distance in [0.0, 0.5, 1.0, 1.99, 2.0] {
            assert_eq!(reach_gain(distance), 1.0, "at {distance} blocks");
        }
    }

    #[test]
    fn a_sound_from_sixteen_blocks_on_is_silent() {
        // game-mechanics/SOUND.md, Reach and timing: silent from 16 blocks on.
        for distance in [16.0, 16.01, 20.0, 1000.0] {
            assert_eq!(reach_gain(distance), 0.0, "at {distance} blocks");
        }
    }

    #[test]
    fn between_two_and_sixteen_blocks_a_sound_fades_evenly() {
        // game-mechanics/SOUND.md, Reach and timing: it fades evenly with
        // distance, so each block farther takes away the same share, and
        // halfway between 2 and 16 blocks half of it is left.
        assert!((reach_gain(9.0) - 0.5).abs() < 1e-6, "{}", reach_gain(9.0));
        let per_block = reach_gain(3.0) - reach_gain(4.0);
        assert!(per_block > 0.0);
        for whole in 2..15 {
            let near = reach_gain(whole as f32);
            let far = reach_gain((whole + 1) as f32);
            assert!(
                (near - far - per_block).abs() < 1e-6,
                "from {whole} to {} blocks it fades by {}, not by {per_block}",
                whole + 1,
                near - far
            );
        }
    }

    #[test]
    fn no_variant_plays_twice_in_a_row() {
        // game-mechanics/SOUND.md, Variation.
        let mut variety = Variety::seeded(7);
        for event in BlockEvent::ALL {
            let mut last = None;
            for _ in 0..1000 {
                let variant = variety.pick(Material::Stone, event);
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
                played.insert(variety.pick(Material::Wood, event));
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

    fn write_bites(app: &mut App, count: usize) {
        for _ in 0..count {
            app.world_mut().write_message(PlayerSound::Bite);
        }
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

//! The music (`specification/SOUND.md`, Music): the main menu theme in the main
//! menu and its submenus, again and again, and in a world the other tracks,
//! shuffled, with a silence between them.

mod shuffle;

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::time::Duration;

use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioPlugin, AudioSink, AudioSinkPlayback, PlaybackSettings,
    Volume,
};
use bevy::prelude::*;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::assets::music::MusicTrack;
use crate::settings::{MAX_VOLUME, Settings};
use shuffle::Shuffle;

/// The logical name of a track.
type Track = &'static str;

/// How long the silence between two tracks in the world can be, in
/// milliseconds: 1 to 5 minutes (`game-mechanics/SOUND.md`, Music).
const SILENCE: RangeInclusive<u64> = 60_000..=300_000;

/// Plays the music. Added after the engine's audio plugin; without that one,
/// as in a test, it picks the tracks and nothing is heard.
pub struct MusicPlugin;

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        if app.is_plugin_added::<AudioPlugin>() {
            app.add_audio_source::<MusicTrack>();
        } else {
            app.init_asset::<MusicTrack>();
        }
        app.init_resource::<MusicPlayer>()
            .add_systems(Update, (play_music, set_loudness).chain());
    }
}

/// What the music does now, and what it remembers from track to track.
#[derive(Resource, Default)]
struct MusicPlayer {
    now: Now,
    shuffle: Shuffle,
    /// The tracks that no source has in a usable form; they are passed over.
    unplayable: HashSet<Track>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Now {
    /// Nothing has played yet where the player is; music starts at once.
    #[default]
    Nothing,
    /// The track of this entity plays until the entity is gone.
    Plays(Entity),
    /// The silence after a track, with what is left of it.
    Silence(Duration),
}

/// The track an entity plays.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Plays(Track);

/// Stops a track that does not belong where the player is or that is switched
/// off, and starts the next one when it is time. The tracks that may play are
/// the main menu theme alone in the main menu, and all others in a world, also
/// while the game is paused.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
fn play_music(
    mut commands: Commands,
    app: Res<State<AppState>>,
    settings: Res<Settings>,
    lookup: Res<AssetLookup>,
    time: Res<Time<Real>>,
    mut tracks: ResMut<Assets<MusicTrack>>,
    mut player: ResMut<MusicPlayer>,
    playing: Query<&Plays>,
) {
    let player = &mut *player;
    let in_menu = *app.get() == AppState::MainMenu;
    let mut pool = match (settings.game_music, in_menu) {
        (false, _) => Vec::new(),
        (true, true) => vec![AssetLookup::MENU_THEME],
        (true, false) => lookup.world_music(),
    };
    pool.retain(|track| !player.unplayable.contains(track));

    player.now = match player.now {
        Now::Plays(entity) => match playing.get(entity) {
            Ok(Plays(track)) if pool.contains(track) => return,
            Ok(_) => {
                commands.entity(entity).despawn();
                Now::Nothing
            }
            Err(_) => Now::Silence(player.shuffle.duration(SILENCE)),
        },
        Now::Silence(left) => Now::Silence(left.saturating_sub(time.delta())),
        Now::Nothing => Now::Nothing,
    };
    if in_menu || pool.is_empty() {
        // A silence belongs between two tracks of a world.
        player.now = Now::Nothing;
    }
    if matches!(player.now, Now::Silence(left) if !left.is_zero()) {
        return;
    }
    let next = if in_menu {
        pool.first().copied()
    } else {
        player.shuffle.next(&pool)
    };
    let Some(name) = next else {
        return;
    };
    let Some(track) = lookup.music(name) else {
        player.unplayable.insert(name);
        return;
    };
    let track = if in_menu { track.repeating() } else { track };
    debug!("music: {name}");
    let started = commands.spawn((
        Plays(name),
        AudioPlayer(tracks.add(track)),
        // It waits for `set_loudness`: the engine starts every sound at the
        // loudness of the sounds, which is not that of the music.
        PlaybackSettings::DESPAWN.paused(),
    ));
    player.now = Now::Plays(started.id());
}

/// Gives the music the loudness of its setting, when it starts and whenever
/// the settings change, and lets a track that waits for it begin.
fn set_loudness(settings: Res<Settings>, mut playing: Query<&mut AudioSink, With<Plays>>) {
    for mut sink in &mut playing {
        let starts = sink.is_added();
        if starts || settings.is_changed() {
            let share = settings.music_volume.min(MAX_VOLUME) as f32 / MAX_VOLUME as f32;
            sink.set_volume(Volume::Linear(share));
        }
        if starts {
            sink.play();
        }
    }
}

#[cfg(test)]
mod tests;

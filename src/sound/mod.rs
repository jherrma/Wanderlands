//! What the player hears (`specification/SOUND.md`): the sounds of blocks and
//! of creatures, played where they happen, the player's own sounds, the
//! volume setting, and the music.

pub mod blocks;
pub mod creatures;
pub mod music;
pub mod play;

use bevy::audio::{AudioSource, GlobalVolume};
use bevy::prelude::*;

pub use blocks::BlockSoundsPlugin;
pub use creatures::CreatureSoundsPlugin;
pub use music::MusicPlugin;

use crate::app_state::moves_on;
use crate::creatures::events::CreatureDid;
use crate::player::events::PlayerDid;

/// Plays the sounds other areas ask for and applies the volume setting.
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        // Bevy's audio plugin registers the sound store too; registering it
        // twice would replace the store and add its systems again.
        if !app.world().contains_resource::<Assets<AudioSource>>() {
            app.init_asset::<AudioSource>();
        }
        app.init_resource::<GlobalVolume>()
            .init_resource::<play::Variety>()
            .add_message::<play::BlockSound>()
            .add_message::<play::UseSoundAt>()
            .add_message::<play::ToldSound>()
            .add_message::<PlayerDid>()
            .add_message::<CreatureDid>()
            .add_systems(Startup, play::load_bank)
            .add_systems(
                Update,
                (
                    play::apply_volume,
                    play::add_ears,
                    // While the game is paused no new sound starts.
                    play::play_sounds.run_if(moves_on),
                )
                    .chain(),
            );
    }
}

//! What the player hears (`specification/SOUND.md`): the sounds of blocks,
//! played where they happen, the player's own sounds, and the volume setting.

pub mod blocks;
pub mod material;
pub mod play;

use bevy::audio::{AudioSource, GlobalVolume};
use bevy::prelude::*;

pub use blocks::BlockSoundsPlugin;

use crate::app_state::playing;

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
            .add_message::<play::PlayerSound>()
            .add_systems(Startup, play::load_bank)
            .add_systems(
                Update,
                (
                    play::apply_volume,
                    play::add_ears,
                    // While the game is paused no new sound starts in the
                    // world.
                    play::play_block_sounds.run_if(playing),
                    play::play_use_sounds.run_if(playing),
                    play::play_player_sounds.run_if(playing),
                )
                    .chain(),
            );
    }
}

//! The behaviour scripts start anew for each world: one that failed in a world is off until the
//! player leaves it, and nothing a script kept reaches the next world
//! (`specification/MULTIPLAYER.md`, The same world plays by the same rules).

use bevy::prelude::*;

use crate::app_state::AppState;

/// Adds behaviour scripts to a game.
pub trait ScriptsOfEachWorld {
    /// Adds the script `S`, unless it is there already, and loads it again whenever the player
    /// leaves a world.
    fn init_script<S: Default + 'static>(&mut self) -> &mut Self;
}

impl ScriptsOfEachWorld for App {
    fn init_script<S: Default + 'static>(&mut self) -> &mut Self {
        if self.world().get_non_send::<S>().is_none() {
            self.init_non_send::<S>()
                .add_systems(OnExit(AppState::InGame), start_anew::<S>);
        }
        self
    }
}

fn start_anew<S: Default + 'static>(mut script: NonSendMut<S>) {
    *script = S::default();
}

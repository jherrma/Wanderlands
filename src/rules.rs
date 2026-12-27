//! The rules of the game as one group of plugins: the time of day, the player,
//! what they carry, the creatures and the world with everything that happens in
//! it. They need no window, no graphics chip, no sound device and no picture or
//! sound: what shows the game, plays it on a computer or stores it is added
//! beside them. The game with a window starts with them (`crate::app`), and
//! whatever runs a world without one does too, so both play by the same rules.

use std::marker::PhantomData;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::app_state::{AppState, InGameOverlay, PauseState};
use crate::creatures::CreaturesPlugin;
use crate::day_night::DayNightPlugin;
use crate::inventory::InventoryPlugin;
use crate::player::PlayerPlugin;
use crate::world::WorldPlugin;
use crate::world::streaming::KeepsChunks;

/// The rules of the game, with `K` keeping the chunks that are unloaded. The
/// app needs the engine's time, tasks and states beside them.
pub struct RulesPlugins<K>(PhantomData<fn() -> K>);

impl<K> Default for RulesPlugins<K> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<K: KeepsChunks> PluginGroup for RulesPlugins<K> {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(PlayStatesPlugin)
            .add(DayNightPlugin)
            .add(InventoryPlugin)
            .add(PlayerPlugin)
            .add(CreaturesPlugin)
            .add(WorldPlugin::<K>::default())
    }
}

/// The states the rules ask for: whether a world is played, whether it is
/// paused and which screen of the player is open over it. A state that is there
/// already stays as it is.
struct PlayStatesPlugin;

impl Plugin for PlayStatesPlugin {
    fn build(&self, app: &mut App) {
        // Adding one a second time would only log a warning.
        if !app.world().contains_resource::<NextState<AppState>>() {
            app.init_state::<AppState>();
        }
        if !app.world().contains_resource::<NextState<PauseState>>() {
            app.add_sub_state::<PauseState>();
        }
        if !app.world().contains_resource::<NextState<InGameOverlay>>() {
            app.add_sub_state::<InGameOverlay>();
        }
    }
}

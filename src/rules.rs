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

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::scripting::crops::{CropScript, SoilScript};
    use crate::scripting::leaf_decay::DecayScript;
    use crate::scripting::returning::ReturningScript;
    use crate::world::streaming::KeepsNothing;

    fn go_to(app: &mut App, state: AppState) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        app.update();
    }

    /// Which of the scripts of returning, crops, tilled dirt and leaves answer.
    fn answer(app: &mut App) -> [bool; 4] {
        let world = app.world_mut();
        [
            matches!(world.non_send_mut::<ReturningScript>().dies(), Ok(Some(_))),
            matches!(world.resource_mut::<CropScript>().ready(), Ok(Some(_))),
            matches!(world.resource_mut::<SoilScript>().ready(), Ok(Some(_))),
            matches!(world.resource_mut::<DecayScript>().ready(), Ok(Some(_))),
        ]
    }

    #[test]
    fn a_script_that_failed_in_one_world_works_again_in_the_next() {
        // specification/MULTIPLAYER.md, Ways to play: the same world plays by
        // the same rules, whatever happened in a world before it.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .add_plugins(RulesPlugins::<KeepsNothing>::default());
        app.update();
        go_to(&mut app, AppState::InGame);
        assert_eq!(answer(&mut app), [true; 4], "the scripts of the game work");

        const BROKEN: &str = "this is not lua";
        app.world_mut().insert_non_send(ReturningScript::of(BROKEN));
        app.insert_resource(CropScript::of(("test", BROKEN)))
            .insert_resource(SoilScript::of(("test", BROKEN)))
            .insert_resource(DecayScript::of(("test", BROKEN)));
        assert_eq!(answer(&mut app), [false; 4]);
        assert_eq!(answer(&mut app), [false; 4], "they stay off in this world");

        go_to(&mut app, AppState::MainMenu);
        go_to(&mut app, AppState::InGame);
        assert_eq!(answer(&mut app), [true; 4], "in the next world");
    }
}

//! The window and the plugin list, and those of the server: the one file that names every
//! area.

use std::time::Duration;

use bevy::app::{PluginGroupBuilder, ScheduleRunnerPlugin};
use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;

use crate::app_state::{AppState, WINDOW_TITLE};
use crate::rules::RulesPlugins;
use crate::world::streaming::MadeWorld;
use crate::{
    assets, controls, frame_rate, glass, hud, menu, mods, multiplayer, player, render, save,
    server, settings, sound, storage, text, theme,
};

/// Starts the game: opens the window and adds one plugin per area.
pub fn run() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(primary_window()),
                    // The main menu answers it (`menu::main_menu`).
                    close_when_requested: false,
                    ..default()
                })
                .set(log_plugin()),
        )
        .init_state::<AppState>()
        .add_plugins(GamePlugins)
        .run();
}

fn log_plugin() -> LogPlugin {
    LogPlugin {
        // It writes the addresses of other players (AGENTS.md rule 34).
        filter: format!("{DEFAULT_FILTER}quinn_udp=off"),
        ..default()
    }
}

/// How often the server looks for what players have sent. The rules run in ticks of their own.
const SERVER_FRAME: Duration = Duration::from_millis(10);

/// Starts the dedicated server (`specification/SERVER.md`), which needs no window, graphics
/// chip or sound device. Gives how it ended.
pub fn run_server() -> AppExit {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(SERVER_FRAME)))
        .add_plugins((log_plugin(), StatesPlugin, ServerPlugins));
    if let Err(problem) = server::start(&mut app) {
        error!("the server does not start. {problem}");
        return AppExit::error();
    }
    server::stop_when_asked(&app);
    app.run()
}

/// What a server has of the game: the rules, the mods, saving and joining.
pub struct ServerPlugins;

impl PluginGroup for ServerPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(storage::StoragePlugin)
            .add(mods::ModsPlugin)
            .add(save::SavePlugin)
            .add_group(RulesPlugins::<save::ChunkStore>::default())
            .add(multiplayer::MultiplayerPlugin)
    }
}

/// One plugin per area, in the order the game adds them. It is a group so a
/// test can look at what the game starts with, without opening a window.
struct GamePlugins;

impl PluginGroup for GamePlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>()
            .add(storage::StoragePlugin)
            // After the storage: the settings are read from its data folder.
            .add(settings::SettingsPlugin)
            .add(frame_rate::FrameRatePlugin)
            // After the storage and the settings: the mods of a world are read from the data
            // folder and held to the script memory of the settings.
            .add(mods::ModsPlugin)
            .add(hud::messages::MessagesPlugin)
            .add(save::SavePlugin)
            .add(assets::AssetLookupPlugin)
            .add(text::InterfaceFontPlugin)
            // After the settings, which hold the colour scheme.
            .add(theme::ThemePlugin)
            .add(glass::GlassPlugin)
            .add(controls::ControllerPlugin)
            .add(menu::MenuPlugin)
            .add(render::RenderPlugin)
            .add(hud::HudPlugin)
            .add_group(player::local::LocalPlayerPlugins)
            // The save keeps the chunks that are unloaded.
            .add_group(RulesPlugins::<save::ChunkStore>::default())
            .add(multiplayer::MultiplayerPlugin)
            .add(multiplayer::discovery::DiscoveryPlugin)
            .add(sound::SoundPlugin)
            .add(sound::MusicPlugin)
            .add(ShownWorldPlugin);
        with_debug_tools(group)
    }
}

/// The made world is what the player sees and hears: its blocks, the cracks of
/// a break, what lies in it, its clouds, the outline of the pointed block, the
/// debug overlay, and the sounds of its blocks and creatures.
struct ShownWorldPlugin;

impl Plugin for ShownWorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            render::flat_world::FlatWorldPlugin::<MadeWorld>::default(),
            hud::block_highlight::BlockHighlightPlugin::<MadeWorld>::default(),
            render::cracks::CracksPlugin::<MadeWorld>::default(),
            sound::BlockSoundsPlugin::<MadeWorld>::default(),
            render::dropped::DroppedLooksPlugin::<MadeWorld>::default(),
            render::clouds::CloudsPlugin::<MadeWorld>::default(),
            sound::CreatureSoundsPlugin::<MadeWorld>::default(),
            hud::debug_overlay::DebugOverlayPlugin::<MadeWorld>::default(),
        ));
    }
}

/// The debug world generation tool, in debug builds only.
#[cfg(debug_assertions)]
fn with_debug_tools(group: PluginGroupBuilder) -> PluginGroupBuilder {
    group.add(crate::debug_worldgen::DebugWorldGenPlugin)
}

/// A release build has no debug tools.
#[cfg(not(debug_assertions))]
fn with_debug_tools(group: PluginGroupBuilder) -> PluginGroupBuilder {
    group
}

/// The smallest size of the window, in logical pixels (`game-mechanics/MISC.md`, Window).
pub const SMALLEST_WINDOW: Vec2 = Vec2::new(854.0, 600.0);

/// The primary window.
fn primary_window() -> Window {
    Window {
        title: WINDOW_TITLE.into(),
        resize_constraints: bevy::window::WindowResizeConstraints {
            min_width: SMALLEST_WINDOW.x,
            min_height: SMALLEST_WINDOW.y,
            ..default()
        },
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_reads_the_players_settings() {
        assert!(GamePlugins.build().contains::<settings::SettingsPlugin>());
    }

    #[test]
    fn the_game_loads_its_mods() {
        assert!(GamePlugins.build().contains::<mods::ModsPlugin>());
    }

    #[test]
    fn the_window_cannot_be_made_smaller_than_854_by_600() {
        // game-mechanics/MISC.md, Window.
        let limits = primary_window().resize_constraints.check_constraints();
        assert_eq!((limits.min_width, limits.min_height), (854.0, 600.0));
    }

    #[test]
    fn the_game_starts_with_the_players_readers_of_the_pointer() {
        assert!(
            player::local::has_the_local_player(&GamePlugins.build()),
            "the game must add `player::local::LocalPlayerPlugins`: without it, macOS reads no mouse counts"
        );
    }

    /// The game as it starts, but without a window, a graphics chip, a sound
    /// device, the local network, the player's own folder and mods: a program
    /// has one content for all its worlds, and the other tests here use it too.
    fn whole_game() -> App {
        use bevy::render::RenderPlugin;
        use bevy::render::settings::{RenderCreation, WgpuSettings};
        use bevy::time::TimeUpdateStrategy;
        use bevy::winit::WinitPlugin;

        let no_chip = WgpuSettings {
            backends: None,
            ..default()
        };
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(primary_window()),
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(no_chip)),
                    ..default()
                })
                .disable::<WinitPlugin>()
                .disable::<LogPlugin>()
                .disable::<bevy::audio::AudioPlugin>(),
        )
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(50),
        ))
        .insert_resource(storage::DataFolder::Unusable {
            folder: None,
            reason: "a test keeps nothing".into(),
        })
        .init_asset::<bevy::audio::AudioSource>()
        .init_state::<AppState>()
        .add_plugins(
            GamePlugins
                .build()
                .disable::<mods::ModsPlugin>()
                .disable::<multiplayer::discovery::DiscoveryPlugin>(),
        );
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    /// Goes to `state`, and on until what it brings is there.
    fn go_to(app: &mut App, state: AppState) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        (0..3).for_each(|_| app.update());
    }

    // Issue #1418: the camera of play came into the world after what gave it
    // its sky had looked for it, and every test of the sky made its own camera.
    #[test]
    fn the_game_shows_the_sky_in_every_world_that_is_entered() {
        use crate::player::local::LocalPlayer;
        use crate::render::sky::sky_colour;
        use crate::render::sky_bodies::SkyBody;
        use crate::render::view_fog::SkyDome;

        let mut app = whole_game();
        for entered in ["a first world", "a world after the main menu"] {
            app.insert_resource(crate::world::new_world::NewWorldSettings {
                seed: Some(crate::worldgen::WorldSeed::chosen(1418)),
                ..default()
            });
            go_to(&mut app, AppState::InGame);
            let world = app.world_mut();
            let tick = world.resource::<crate::day_night::PlayTime>().time_of_day();
            let mut cameras =
                world.query_filtered::<(Entity, &Camera, &DistanceFog), With<LocalPlayer>>();
            let Ok((player, camera, fog)) = cameras.single(world) else {
                unreachable!("{entered}: the player's camera has no sky");
            };
            // specification/WORLD.md, Sky and clouds: the sky has the colour of
            // the time of day, and the fog that of the sky.
            let sky = sky_colour(tick);
            assert!(
                matches!(camera.clear_color, ClearColorConfig::Custom(clear) if clear == sky),
                "{entered}: {:?}",
                camera.clear_color
            );
            assert_eq!(fog.color, sky, "{entered}: the fog");
            let mut domes = world.query_filtered::<&ChildOf, With<SkyDome>>();
            let around: Vec<_> = domes.iter(world).map(ChildOf::parent).collect();
            assert_eq!(around, [player], "{entered}: the sky around the player");
            let bodies = world.query::<&SkyBody>().iter(world).count();
            assert_eq!(bodies, 2, "{entered}: the sun and the moon");
            let clouds = world.query::<&crate::render::clouds::CloudLayer>();
            assert!(
                { clouds }.iter(world).count() > 0,
                "{entered}: there are no clouds"
            );
            go_to(&mut app, AppState::MainMenu);
        }
    }
}

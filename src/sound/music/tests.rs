use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use super::*;
use crate::app_state::PauseState;

/// An app on the main menu that plays music without a sound device. A track
/// there plays until [`end`] ends it. Each update takes `step`.
fn app(step: Duration) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
        .init_state::<AppState>()
        .add_sub_state::<PauseState>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(step))
        .init_resource::<AssetLookup>()
        .insert_resource(Settings::default())
        .add_plugins(MusicPlugin);
    app.update();
    app
}

fn go<S: bevy::state::state::FreelyMutableState>(app: &mut App, state: S) {
    app.world_mut().resource_mut::<NextState<S>>().set(state);
    app.update();
}

fn app_in_a_world(step: Duration) -> App {
    let mut app = app(step);
    go(&mut app, AppState::InGame);
    app
}

fn playing(app: &mut App) -> Vec<Track> {
    let mut playing = app
        .world_mut()
        .query_filtered::<&Plays, With<AudioPlayer<MusicTrack>>>();
    playing.iter(app.world()).map(|plays| plays.0).collect()
}

/// Ends the track that plays, as the engine does when all of it was heard.
fn end(app: &mut App) {
    let mut playing = app.world_mut().query_filtered::<Entity, With<Plays>>();
    let ended: Vec<Entity> = playing.iter(app.world()).collect();
    for entity in ended {
        app.world_mut().despawn(entity);
    }
}

const THEME: Track = AssetLookup::MENU_THEME;
const SECOND: Duration = Duration::from_secs(1);

#[test]
fn the_theme_plays_in_the_main_menu_and_only_there() {
    // specification/SOUND.md, The game's music.
    let mut app = app(SECOND);
    assert_eq!(playing(&mut app), [THEME]);
    go(&mut app, AppState::InGame);
    let heard = playing(&mut app);
    assert!(heard.len() == 1 && heard != [THEME], "{heard:?}");
    go(&mut app, AppState::MainMenu);
    assert_eq!(playing(&mut app), [THEME]);
}

#[test]
fn between_two_tracks_in_the_world_is_a_silence_of_one_to_five_minutes() {
    // game-mechanics/SOUND.md, Music.
    let mut app = app_in_a_world(SECOND);
    let mut lengths = HashSet::new();
    for _ in 0..5 {
        end(&mut app);
        let mut seconds = 0;
        app.update();
        while playing(&mut app).is_empty() && seconds < 1000 {
            app.update();
            seconds += 1;
        }
        assert!((60..=300).contains(&seconds), "{seconds} s");
        lengths.insert(seconds);
    }
    assert!(lengths.len() > 1, "picked by chance: {lengths:?}");
}

#[test]
fn in_the_world_all_nine_tracks_play_before_any_repeats() {
    // specification/SOUND.md, Shuffle; game-mechanics/SOUND.md, Music: 9
    // tracks. An update is longer than any silence.
    let mut app = app_in_a_world(Duration::from_secs(400));
    let mut heard = HashSet::new();
    for _ in 0..9 {
        heard.extend(playing(&mut app));
        end(&mut app);
        app.update();
        app.update();
    }
    assert!(heard.len() == 9 && !heard.contains(THEME), "{heard:?}");
}

#[test]
fn music_goes_on_while_the_game_is_paused() {
    // specification/SOUND.md, The game's music.
    let mut app = app_in_a_world(Duration::from_secs(400));
    let before = playing(&mut app);
    go(&mut app, PauseState::Paused);
    assert_eq!(playing(&mut app), before);
    end(&mut app);
    app.update();
    app.update();
    assert_eq!(playing(&mut app).len(), 1, "the next track starts too");
}

#[test]
fn switching_the_games_music_off_stops_it_at_once_and_on_starts_it() {
    // specification/SOUND.md, Music, Settings.
    for state in [AppState::MainMenu, AppState::InGame] {
        let mut app = app(SECOND);
        go(&mut app, state);
        for (on, count) in [(false, 0), (true, 1)] {
            app.world_mut().resource_mut::<Settings>().game_music = on;
            app.update();
            assert_eq!(playing(&mut app).len(), count, "{state:?}, on: {on}");
        }
    }
}

#[test]
fn the_loudness_of_music_is_its_own_and_a_change_applies_at_once() {
    // specification/SOUND.md, Music, Settings.
    let mut app = app(SECOND);
    let mut query = app.world_mut().query_filtered::<Entity, With<Plays>>();
    let track = query.iter(app.world()).next();
    assert!(track.is_some(), "the theme plays");
    let Some(track) = track else { return };
    let (player, _queue) = rodio::Player::new();
    player.pause();
    app.world_mut()
        .entity_mut(track)
        .insert(AudioSink::new(player));
    let heard = |app: &App| {
        let sink = app.world().get::<AudioSink>(track);
        sink.map(|sink| (sink.volume().to_linear(), sink.is_paused()))
    };
    app.world_mut().resource_mut::<Settings>().volume = 0;
    app.update();
    assert_eq!(heard(&app), Some((0.5, false)), "50% for a new player");
    app.world_mut().resource_mut::<Settings>().music_volume = 100;
    app.update();
    assert_eq!(heard(&app), Some((1.0, false)));
}

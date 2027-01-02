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

/// In a world, with the theme of the menu faded out.
fn app_in_a_world(step: Duration) -> App {
    let mut app = app(step);
    go(&mut app, AppState::InGame);
    for _ in 0..4 {
        app.update();
    }
    app
}

/// What is still to be heard of the track that plays, once it was told to
/// stop: for how long, and the loudest sample of its last tenth of a second.
/// `None` when it goes on, or when no track plays.
fn rest(app: &mut App) -> Option<(Duration, f32)> {
    use bevy::audio::{Decodable, Source};
    let mut playing = app.world_mut().query::<&AudioPlayer<MusicTrack>>();
    let handle = playing.iter(app.world()).next()?.0.clone();
    let tracks = app.world().resource::<Assets<MusicTrack>>();
    let decoder = tracks.get(&handle)?.decoder();
    let second = decoder.sample_rate().get() * u32::from(decoder.channels().get());
    let rest: Vec<f32> = decoder.take(5 * second as usize).collect();
    if rest.len() == 5 * second as usize {
        return None;
    }
    let last = &rest[rest.len().saturating_sub(second as usize / 10)..];
    let last = last.iter().fold(0.0, |most: f32, s| most.max(s.abs()));
    Some((
        Duration::from_secs_f32(rest.len() as f32 / second as f32),
        last,
    ))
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
    let mut app = app_in_a_world(SECOND);
    let heard = playing(&mut app);
    assert!(heard.len() == 1 && heard != [THEME], "{heard:?}");
    go(&mut app, AppState::MainMenu);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(playing(&mut app), [THEME]);
}

#[test]
fn music_that_stops_early_fades_out_before_other_music_begins() {
    // specification/SOUND.md, The game's music; game-mechanics/SOUND.md,
    // Music: 3 seconds on entering or leaving a world, 1 when switched off.
    type Stop = fn(&mut App);
    let switch: Stop = |app| {
        app.world_mut().resource_mut::<Settings>().game_music = false;
        app.update();
    };
    let enter: Stop = |app| go(app, AppState::InGame);
    let leave: Stop = |app| go(app, AppState::MainMenu);
    let stops = [
        ("entering", AppState::MainMenu, enter, 3),
        ("leaving", AppState::InGame, leave, 3),
        ("switching off", AppState::InGame, switch, 1),
    ];
    for (what, from, stop, seconds) in stops {
        let mut app = match from {
            AppState::MainMenu => app(SECOND),
            AppState::InGame => app_in_a_world(SECOND),
        };
        let before = playing(&mut app);
        assert_eq!(before.len(), 1, "{what}");
        assert_eq!(rest(&mut app), None, "{what}: it plays on until then");
        stop(&mut app);
        let heard = rest(&mut app);
        assert!(heard.is_some(), "{what}: it ends");
        let Some((length, last)) = heard else { return };
        assert!(
            length.abs_diff(Duration::from_secs(seconds)) < Duration::from_millis(1),
            "{what}: {length:?}"
        );
        assert!(last < 0.05, "{what}: it ends in silence, not at {last}");
        for _ in 1..seconds {
            app.update();
            assert_eq!(playing(&mut app), before, "{what}: nothing else yet");
        }
        app.update();
        assert_ne!(playing(&mut app), before, "{what}: then it is over");
    }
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
fn switching_the_games_music_off_stops_it_and_on_starts_it() {
    // specification/SOUND.md, Music, Settings.
    for state in [AppState::MainMenu, AppState::InGame] {
        let mut app = match state {
            AppState::MainMenu => app(SECOND),
            AppState::InGame => app_in_a_world(SECOND),
        };
        for (on, count) in [(false, 0), (true, 1)] {
            app.world_mut().resource_mut::<Settings>().game_music = on;
            app.update();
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

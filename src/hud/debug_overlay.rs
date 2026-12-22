//! The debug overlay: during play, F3 shows and hides two small glass sheets
//! (`specification/CONTROLS.md`, Debug overlay). Which lines they hold, and
//! in which order, is in `specification/INTERFACE.md` (Debug overlay); how
//! each line is written follows the approved mockup (`assets-src/ui-mockups/`).
//!
//! The game does not work out light from the sky yet (issue #189), so the
//! light level of a place is not known and its line shows [`UNKNOWN`].
//!
//! The spec leaves open (`specification/CONTROLS.md`, Open questions) whether
//! a controller button toggles the overlay, whether it keeps its last state,
//! how often the frame rate changes and how it is rounded. Until the spec
//! answers, the overlay is shown and hidden with F3 only, is hidden whenever
//! a world starts, and shows the frame rate and the game ticks measured over
//! about one second, rounded to the nearest whole number.
//!
//! The overlay is interface only. It lies over the view, never pauses the
//! game, takes no pointer input, and showing or hiding it changes nothing in
//! the world. While it is hidden, only the frames and ticks are counted.

use std::marker::PhantomData;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::HudPart;
use crate::app_state::{AppState, InGameOverlay, WINDOW_TITLE, playing};
use crate::blocks::kinds::stairs::Facing;
use crate::controls::{Action, Controls};
use crate::glass::{GLASS_EDGE, glass_sheet};
use crate::player::movement::Body;
use crate::render::flat_world::{CHUNK_SIDE, DrawnChunks, DrawnWorld};
use crate::scripting::ScriptMemory;
use crate::scripting::mods::ScriptMemoryInUse;
use crate::settings::{MIB, Settings};
use crate::text::font::debug_text;
use crate::worldgen::terrain::Terrain;
use crate::worldgen::{Biome, Tuning, WorldSeed};

/// The key that shows and hides the overlay (`specification/CONTROLS.md`).
pub const TOGGLE_KEY: KeyCode = KeyCode::F3;

/// How long frames and ticks are counted before the shown rate changes, in
/// seconds of real time. Template value: the spec leaves it open.
const MEASURE_SECONDS: f32 = 1.0;
/// The width of a sheet, and its distance from the corner of the screen
/// (`game-mechanics/INTERFACE.md`, Interface: HUD).
const SHEET_WIDTH: f32 = 250.0;
const MARGIN: f32 = 16.0;
/// The space around the text of a sheet, the glass's edge included, as the
/// approved mockup draws it (`assets-src/ui-mockups/`); no spec gives it.
const PADDING: Vec2 = Vec2::new(12.0, 10.0);
/// How many characters of a line come before its value on the left and on
/// the right sheet, as the approved mockup draws them.
const LEFT_LABELS: usize = 11;
const RIGHT_LABELS: usize = 16;
/// How many characters fit in a line of a sheet of [`SHEET_WIDTH`].
const LINE_LENGTH: usize = 34;
/// What stands in place of a value the game does not know.
const UNKNOWN: &str = "-";

/// What the overlay needs of the world the player is in, beside its drawn
/// chunks. The world area implements it for the world it shows.
pub trait SurveyedWorld: DrawnWorld {
    /// The world's seed.
    fn seed(&self) -> WorldSeed;
    /// The inputs of world generation the world is made with.
    fn tuning(&self) -> Tuning;
}

/// The root of the overlay, which holds its two sheets. It is spawned hidden
/// with every world.
#[derive(Component, Debug)]
pub struct DebugOverlay;

/// The text of one of the overlay's sheets.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugOverlayText {
    /// The left sheet: the frame rate and what is known of the player's place.
    Left,
    /// The right sheet: the world and what the game does for it.
    Right,
}

/// Counts events over real time and gives how many come per second, once per
/// measurement period.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RateMeter {
    events: u32,
    seconds: f32,
    shown: Option<u32>,
}

impl RateMeter {
    /// Counts `events` that came in the last `seconds`. When the time counted
    /// covers at least the measurement period, the shown rate becomes the
    /// events divided by the time, rounded to the nearest whole number, and
    /// counting starts again. A period ends only with an event, so that
    /// events that come evenly show a steady rate.
    pub fn count(&mut self, events: u32, seconds: f32) {
        if !seconds.is_finite() || seconds < 0.0 {
            return;
        }
        self.events = self.events.saturating_add(events);
        self.seconds += seconds;
        if events > 0 && self.seconds >= MEASURE_SECONDS {
            let rate = (self.events as f32 / self.seconds).round();
            self.shown = Some(rate as u32);
            self.events = 0;
            self.seconds = 0.0;
        }
    }

    /// The rate to show; [`UNKNOWN`] until the first measurement period has
    /// passed.
    fn text(&self) -> String {
        self.shown
            .map_or_else(|| UNKNOWN.to_owned(), |rate| rate.to_string())
    }
}

/// The rates the overlay shows.
#[derive(Resource, Debug, Default)]
struct Rates {
    frames: RateMeter,
    ticks: RateMeter,
    /// The game ticks since the last frame.
    new_ticks: u32,
}

/// The block that feet at `feet` are in.
pub fn block_of(feet: Vec3) -> IVec3 {
    feet.floor().as_ivec3()
}

/// The nearest of the four directions for a player whose view turns by `yaw`
/// ([`Body::yaw`]).
pub fn shown_direction(yaw: f32) -> &'static str {
    // A stair faces the player who places it, so against the view.
    Facing::toward_player(yaw).opposite().state_value()
}

/// A coordinate to one decimal place, zero always without a sign.
fn one_decimal(value: f32) -> String {
    let text = format!("{value:.1}");
    if text == "-0.0" {
        "0.0".to_owned()
    } else {
        text
    }
}

/// A line of a sheet: the label, and the value from the character `column`
/// on, or as much nearer to the label as a long value needs to fit.
fn line(column: usize, label: &str, value: &str) -> String {
    let column = column
        .min(LINE_LENGTH.saturating_sub(value.chars().count()))
        .max(label.chars().count() + 1);
    format!("{label:<column$}{value}")
}

/// The lines of the left sheet.
fn left_text(rates: &Rates, feet: Vec3, yaw: f32, biome: Biome) -> String {
    let block = block_of(feet);
    let chunk = block.xz().div_euclid(IVec2::splat(CHUNK_SIDE));
    let [x, y, z] = feet.to_array().map(one_decimal);
    let line = |label, value: &str| line(LEFT_LABELS, label, value);
    [
        format!("{WINDOW_TITLE} {}", env!("CARGO_PKG_VERSION")),
        format!("{} frames per second", rates.frames.text()),
        line("Position", &format!("{x} / {y} / {z}")),
        line("Block", &format!("{} / {} / {}", block.x, block.y, block.z)),
        line("Chunk", &format!("{} / {}", chunk.x, chunk.y)),
        line("Facing", shown_direction(yaw)),
        line("Biome", biome.label()),
        line("Light", UNKNOWN),
    ]
    .join("\n")
}

/// The lines of the right sheet.
fn right_text(
    rates: &Rates,
    seed: WorldSeed,
    view_distance: u32,
    chunks_drawn: usize,
    memory: &ScriptMemory,
) -> String {
    let line = |label, value: String| line(RIGHT_LABELS, label, &value);
    let mib = |bytes: usize| (bytes as f64 / MIB as f64).round();
    [
        line("Seed", seed.value().to_string()),
        line("View distance", format!("{view_distance} chunks")),
        line("Chunks drawn", chunks_drawn.to_string()),
        line("Game tick", format!("{} per second", rates.ticks.text())),
        line(
            "Script memory",
            format!("{} of {} MiB", mib(memory.used()), mib(memory.limit())),
        ),
    ]
    .join("\n")
}

/// The overlay over the world `W`. The world area adds it for the world it
/// shows.
pub struct DebugOverlayPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for DebugOverlayPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: SurveyedWorld> Plugin for DebugOverlayPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rates>()
            .init_resource::<ScriptMemoryInUse>()
            .add_systems(OnEnter(AppState::InGame), spawn_overlay)
            .add_systems(FixedUpdate, count_tick.run_if(playing))
            .add_systems(
                Update,
                (
                    toggle_overlay.run_if(playing),
                    count_frame,
                    // Ticks stop while the game is paused; that time does
                    // not count.
                    measure_ticks.run_if(playing),
                    update_text::<W>.run_if(overlay_shown),
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Spawns the overlay hidden, with nothing measured yet, so every world
/// starts with it hidden. Its lines are written when it is shown.
fn spawn_overlay(mut commands: Commands) {
    commands.insert_resource(Rates::default());
    commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            HudPart,
            DebugOverlay,
            Visibility::Hidden,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: px(MARGIN),
                right: px(MARGIN),
                top: px(MARGIN),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Start,
                ..default()
            },
        ))
        .with_children(|overlay| {
            overlay.spawn(sheet(DebugOverlayText::Left));
            overlay.spawn(sheet(DebugOverlayText::Right));
        });
}

/// One of the overlay's sheets, still without its lines. It grows wider
/// rather than break a line, such as the position of a player very far out.
fn sheet(which: DebugOverlayText) -> impl Bundle {
    (
        Pickable::IGNORE,
        glass_sheet(Node {
            min_width: px(SHEET_WIDTH),
            padding: UiRect::axes(px(PADDING.x - GLASS_EDGE), px(PADDING.y - GLASS_EDGE)),
            ..default()
        }),
        children![(
            which,
            Text::default(),
            debug_text(),
            TextLayout::no_wrap(),
            Pickable::IGNORE
        )],
    )
}

/// F3 during play switches the overlay between shown and hidden.
fn toggle_overlay(
    controls: Controls,
    overlay: Option<Res<State<InGameOverlay>>>,
    mut overlays: Query<&mut Visibility, With<DebugOverlay>>,
) {
    if !controls.just_pressed_behind(Action::DebugOverlay, overlay.as_deref()) {
        return;
    }
    for mut visibility in &mut overlays {
        *visibility = match *visibility {
            Visibility::Hidden => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
    }
}

fn overlay_shown(overlays: Query<&Visibility, With<DebugOverlay>>) -> bool {
    overlays
        .iter()
        .any(|visibility| *visibility != Visibility::Hidden)
}

/// Counts every frame in real time, which runs on while the game is paused.
fn count_frame(time: Res<Time<Real>>, mut rates: ResMut<Rates>) {
    rates.frames.count(1, time.delta_secs());
}

fn count_tick(mut rates: ResMut<Rates>) {
    rates.new_ticks = rates.new_ticks.saturating_add(1);
}

fn measure_ticks(time: Res<Time<Real>>, mut rates: ResMut<Rates>) {
    let ticks = std::mem::take(&mut rates.new_ticks);
    rates.ticks.count(ticks, time.delta_secs());
}

/// What the lines of the overlay are read from.
#[derive(SystemParam)]
struct Sources<'w, 's, W: SurveyedWorld> {
    rates: Res<'w, Rates>,
    players: Query<'w, 's, &'static Body>,
    world: Option<Res<'w, W>>,
    drawn: Res<'w, DrawnChunks<W>>,
    settings: Res<'w, Settings>,
    memory: Res<'w, ScriptMemoryInUse>,
}

/// A column of a world, and what decides its biome.
type Place = (WorldSeed, Tuning, IVec2);

/// Writes the lines into the sheets. The biome is worked out again only when
/// the player comes into another column.
fn update_text<W: SurveyedWorld>(
    sources: Sources<W>,
    mut known: Local<Option<(Place, Biome)>>,
    mut texts: Query<(&DebugOverlayText, &mut Text)>,
) {
    let (Some(body), Some(world)) = (sources.players.iter().next(), &sources.world) else {
        return;
    };
    let place = (world.seed(), world.tuning(), block_of(body.feet).xz());
    let biome = match *known {
        Some((at, biome)) if at == place => biome,
        _ => {
            let (seed, tuning, column) = place;
            let biome = Terrain::tuned(seed, tuning).biome(column);
            *known = Some((place, biome));
            biome
        }
    };
    for (which, mut text) in &mut texts {
        let wanted = match which {
            DebugOverlayText::Left => left_text(&sources.rates, body.feet, body.yaw, biome),
            DebugOverlayText::Right => right_text(
                &sources.rates,
                world.seed(),
                sources.settings.view_distance,
                sources.drawn.count(),
                &sources.memory.0,
            ),
        };
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use crate::assets::lookup::AssetLookup;
    use crate::render::block_light::BlockMaterial;
    use crate::render::flat_world::{FlatWorldPlugin, OutOfDepthMaterial};
    use crate::tick::TICKS_PER_SECOND;
    use crate::world::streaming::MadeWorld;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
    use std::time::Duration;

    /// One frame at 50 frames per second.
    const FRAME: Duration = Duration::from_millis(20);
    const SEED: WorldSeed = WorldSeed::chosen(31);

    /// A test app in a world of [`SEED`] with no chunk made, with a player
    /// standing at `feet` and the overlay shown.
    fn app_in_the_world(feet: Vec3) -> App {
        app_in(MadeWorld::new(SEED), feet)
    }

    /// The same in the world `world`, whose chunks are drawn.
    fn app_in(world: MadeWorld, feet: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<BlockMaterial>()
            .init_asset::<OutOfDepthMaterial>()
            .init_asset::<Image>()
            .init_resource::<AssetLookup>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Settings>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .insert_resource(world)
            .add_plugins(FlatWorldPlugin::<MadeWorld>::default())
            .add_plugins(DebugOverlayPlugin::<MadeWorld>::default());
        app.world_mut().spawn(Body::at(feet, 0.0));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        tap(&mut app, TOGGLE_KEY);
        app
    }

    /// Presses a key for one update, as a player tapping it.
    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    /// Whether the overlay is shown: it exists and is not hidden.
    fn is_shown(app: &mut App) -> bool {
        let mut overlays = app
            .world_mut()
            .query_filtered::<&Visibility, With<DebugOverlay>>();
        let overlays: Vec<_> = overlays.iter(app.world()).collect();
        assert!(overlays.len() <= 1, "at most one overlay");
        overlays
            .first()
            .is_some_and(|visibility| **visibility != Visibility::Hidden)
    }

    /// Changes the player's body and runs a frame.
    fn change_body(app: &mut App, change: impl Fn(&mut Body)) {
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            change(&mut body);
        }
        app.update();
    }

    /// The text of the sheet `which`.
    fn shown_text(app: &mut App, which: DebugOverlayText) -> String {
        let mut texts = app.world_mut().query::<(&DebugOverlayText, &Text)>();
        let texts: Vec<String> = texts
            .iter(app.world())
            .filter(|(sheet, _)| **sheet == which)
            .map(|(_, text)| text.0.clone())
            .collect();
        assert_eq!(texts.len(), 1, "one {which:?} sheet");
        texts.concat()
    }

    /// The value of the line of either sheet that starts with `label`.
    fn value(app: &mut App, label: &str) -> String {
        let text = [DebugOverlayText::Left, DebugOverlayText::Right]
            .map(|sheet| shown_text(app, sheet))
            .join("\n");
        let values: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix(label))
            .map(str::trim)
            .collect();
        assert_eq!(values.len(), 1, "one line {label:?} in {text:?}");
        values.concat()
    }

    #[test]
    fn f3_hides_the_shown_overlay_and_f3_again_shows_it() {
        // specification/CONTROLS.md, Debug overlay: each press switches it.
        let mut app = app_in_the_world(Vec3::ZERO);
        assert!(is_shown(&mut app), "the first press shows it");
        tap(&mut app, TOGGLE_KEY);
        assert!(!is_shown(&mut app), "the second press hides it");
        tap(&mut app, TOGGLE_KEY);
        assert!(is_shown(&mut app), "the third press shows it again");
    }

    #[test]
    fn each_sheet_holds_its_lines_in_the_order_of_the_specification() {
        // specification/INTERFACE.md, Debug overlay.
        let mut app = app_in_the_world(Vec3::ZERO);
        for (sheet, wanted) in [
            (
                DebugOverlayText::Left,
                &[
                    "Wanderlands",
                    "frames per second",
                    "Position",
                    "Block",
                    "Chunk",
                    "Facing",
                    "Biome",
                    "Light",
                ][..],
            ),
            (
                DebugOverlayText::Right,
                &[
                    "Seed",
                    "View distance",
                    "Chunks drawn",
                    "Game tick",
                    "Script memory",
                ][..],
            ),
        ] {
            let text = shown_text(&mut app, sheet);
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), wanted.len(), "{text:?}");
            for (line, wanted) in lines.iter().zip(wanted) {
                assert!(line.contains(wanted), "{line:?} is the line {wanted:?}");
            }
        }
    }

    #[test]
    fn the_position_the_block_and_the_chunk_follow_the_player() {
        // specification/INTERFACE.md, Debug overlay: the position to one
        // decimal place, the block and the chunk as whole numbers. A chunk is
        // 16 blocks wide (game-mechanics/WORLD.md, Chunks).
        let mut app = app_in_the_world(Vec3::ZERO);
        for (feet, position, block, chunk) in [
            (
                Vec3::new(124.5, 71.0, -308.25),
                "124.5 / 71.0 / -308.2",
                "124 / 71 / -309",
                "7 / -20",
            ),
            (
                Vec3::new(-0.01, 65.0, 16.0),
                "0.0 / 65.0 / 16.0",
                "-1 / 65 / 16",
                "-1 / 1",
            ),
        ] {
            change_body(&mut app, |body| body.feet = feet);
            assert_eq!(value(&mut app, "Position"), position);
            assert_eq!(value(&mut app, "Block"), block);
            assert_eq!(value(&mut app, "Chunk "), chunk);
        }
    }

    #[test]
    fn the_overlay_shows_the_direction_the_player_looks_in() {
        // specification/INTERFACE.md, Debug overlay. North is towards negative
        // z, where a player who has not turned looks, and a positive turn is
        // to the left (`Body::yaw`).
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut app = app_in_the_world(Vec3::ZERO);
        for (yaw, direction) in [
            (0.0, "north"),
            (FRAC_PI_2, "west"),
            (PI, "south"),
            (-FRAC_PI_2, "east"),
        ] {
            change_body(&mut app, |body| body.yaw = yaw);
            assert_eq!(value(&mut app, "Facing"), direction);
        }
    }

    #[test]
    fn the_overlay_shows_the_biome_the_player_walks_into() {
        // specification/INTERFACE.md, Debug overlay: the biome at the player.
        let terrain = Terrain::new(SEED);
        let mut app = app_in_the_world(Vec3::ZERO);
        let mut seen = std::collections::BTreeSet::new();
        for step in 0..40 {
            let column = IVec2::new(step * 200, 0);
            change_body(&mut app, |body| {
                body.feet = Vec3::new(column.x as f32 + 0.5, 70.0, 0.5);
            });
            let biome = terrain.biome(column);
            assert_eq!(value(&mut app, "Biome"), biome.label(), "at {column}");
            seen.insert(biome);
        }
        assert!(seen.len() > 1, "the walk crosses more than one biome");
    }

    #[test]
    fn the_overlay_shows_the_frames_and_the_game_ticks_per_second() {
        // 20 ms frames are 50 frames per second; the game runs 20 ticks per
        // second (game-mechanics/BREAKING-TIMES.md, Time).
        let mut app = app_in_the_world(Vec3::ZERO);
        for _ in 0..120 {
            app.update();
        }
        let left = shown_text(&mut app, DebugOverlayText::Left);
        assert!(left.contains("\n50 frames per second\n"), "{left:?}");
        assert_eq!(value(&mut app, "Game tick"), "20 per second");
    }

    #[test]
    fn the_overlay_shows_the_seed_and_the_chosen_view_distance() {
        // The longest seed keeps a space after its label.
        let mut app = app_in(MadeWorld::new(WorldSeed::chosen(u64::MAX)), Vec3::ZERO);
        app.world_mut()
            .resource_mut::<Settings>()
            .set_view_distance(49);
        app.update();
        assert_eq!(value(&mut app, "Seed "), u64::MAX.to_string());
        assert_eq!(value(&mut app, "View distance"), "49 chunks");
    }

    #[test]
    fn the_overlay_shows_the_script_memory_that_loaded_scripts_hold() {
        use crate::scripting::Script;
        use crate::scripting::tests::{keeping, memory_of};

        let mut app = app_in_the_world(Vec3::ZERO);
        let memory = memory_of(64);
        app.insert_resource(ScriptMemoryInUse(memory.clone()));
        app.update();
        assert_eq!(value(&mut app, "Script memory"), "0 of 64 MiB");
        let script = Script::load_within(&memory, "keeps", &keeping(20), |_| Ok(()));
        assert!(script.is_ok(), "{:?}", script.err());
        app.update();
        let shown = value(&mut app, "Script memory");
        // The script keeps 20 MiB and a little of its own.
        assert!(
            ["20 of 64 MiB", "21 of 64 MiB"].contains(&shown.as_str()),
            "{shown:?}"
        );
    }

    #[test]
    fn the_overlay_counts_the_chunks_that_are_drawn() {
        // A chunk is drawn once its eight neighbours are made
        // (`MadeWorld::drawable_chunks`): one of 3 by 3, two of 4 by 3.
        let mut world = MadeWorld::new(SEED);
        for x in 0..3 {
            for z in 0..3 {
                world.make_chunk(IVec2::new(x, z));
            }
        }
        let mut app = app_in(world, Vec3::new(24.0, 100.0, 24.0));
        // Faces may be worked out on other cores: frames run until the count
        // is there, up to a bound far above what it takes.
        let wait_for = |app: &mut App, wanted: &str| {
            for _ in 0..100_000 {
                if value(app, "Chunks drawn") == wanted {
                    return;
                }
                app.update();
            }
            assert_eq!(value(app, "Chunks drawn"), wanted);
        };
        wait_for(&mut app, "1");
        for z in 0..3 {
            app.world_mut()
                .resource_mut::<MadeWorld>()
                .make_chunk(IVec2::new(3, z));
        }
        wait_for(&mut app, "2");
    }

    #[test]
    fn the_shown_block_is_the_one_the_feet_are_in() {
        // Property against a simple reference: each shown coordinate c is the
        // whole number with c <= x < c + 1, for positive and negative values.
        let mut x = -300.0_f32;
        while x < 300.0 {
            let feet = Vec3::new(x, x * 0.5 + 0.25, -x);
            let shown = block_of(feet).as_vec3();
            for axis in 0..3 {
                assert!(
                    shown[axis] <= feet[axis] && feet[axis] < shown[axis] + 1.0,
                    "{feet} shows {shown}"
                );
            }
            x += 0.37;
        }
    }
}

//! The debug overlay: during play, F3 shows and hides lines of large text in
//! the top left and top right corners, directly over the world
//! (`specification/CONTROLS.md`, Debug overlay). Which lines they are, in
//! which order, and how they look is in `specification/INTERFACE.md` (Debug
//! overlay).
//!
//! The spec does not say which place "the light level at the player" is that
//! of. It is that of the block the feet are in, or of the block above it where
//! the feet are in a block that neither lets light through nor gives any, as
//! on a chest, which is not quite a full block high.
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
use crate::app_state::{AppState, InGameOverlay, WINDOW_TITLE, menu_closed, playing};
use crate::blocks::kinds::stairs::Facing;
use crate::controls::{Action, Controls};
use crate::day_night::PlayTime;
use crate::light::in_hand::TorchInHand;
use crate::light::place::{PlaceLight, standing_place};
use crate::light::{open_sky_level, torch_light};
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::render::flat_world::{CHUNK_SIDE, DrawnChunks, DrawnWorld};
use crate::scripting::ScriptMemory;
use crate::scripting::{MIB, ScriptMemoryInUse};
use crate::settings::Settings;
use crate::text::font::debug_text;
use crate::world::streaming::MadeWorld;
use crate::worldgen::terrain::Terrain;
use crate::worldgen::{Biome, Tuning, WorldSeed};

/// How long frames and ticks are counted before the shown rate changes, in
/// seconds of real time. Template value: the spec leaves it open.
const MEASURE_SECONDS: f32 = 1.0;
/// The distance of the text from the corner of the screen, and how thick the
/// dark edge around its letters is (`game-mechanics/INTERFACE.md`, Interface:
/// HUD).
const MARGIN: f32 = 16.0;
const EDGE: f32 = 2.0;
/// The white of the letters and the dark of their edge, the same in both
/// colour schemes. The spec does not say how dark the edge is.
const TEXT_COLOUR: Color = Color::WHITE;
const EDGE_COLOUR: Color = Color::BLACK;
/// Where the dark copies of the text stand that make its edge: one in each
/// of eight directions, as parts of the edge's thickness.
const EDGE_DIRECTIONS: [Vec2; 8] = {
    use std::f32::consts::FRAC_1_SQRT_2 as D;
    [
        Vec2::new(1.0, 0.0),
        Vec2::new(D, D),
        Vec2::new(0.0, 1.0),
        Vec2::new(-D, D),
        Vec2::new(-1.0, 0.0),
        Vec2::new(-D, -D),
        Vec2::new(0.0, -1.0),
        Vec2::new(D, -D),
    ]
};
/// How many characters of a line in the left corner come before its value.
const LEFT_LABELS: usize = 11;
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

/// The root of the overlay, which holds the text of both corners. It is spawned hidden
/// with every world.
#[derive(Component, Debug)]
pub struct DebugOverlay;

/// The text in one of the overlay's corners, and each dark copy of it
/// ([`TextEdge`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugOverlayText {
    /// The left corner: the frame rate and what is known of the player's place.
    Left,
    /// The right corner: the world and what the game does for it.
    Right,
}

/// Marks a dark copy of a corner's text, a part of the edge around its letters.
#[derive(Component, Debug)]
struct TextEdge;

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

/// The lines of the left corner, their values one below the other.
fn left_text(rates: &Rates, feet: Vec3, yaw: f32, biome: Biome, light: Option<u8>) -> String {
    let block = block_of(feet);
    let chunk = block.xz().div_euclid(IVec2::splat(CHUNK_SIDE));
    let [x, y, z] = feet.to_array().map(one_decimal);
    let line = |label: &str, value: &str| format!("{label:<LEFT_LABELS$}{value}");
    [
        format!("{WINDOW_TITLE} {}", env!("CARGO_PKG_VERSION")),
        format!("{} frames per second", rates.frames.text()),
        line("Position", &format!("{x} / {y} / {z}")),
        line("Block", &format!("{} / {} / {}", block.x, block.y, block.z)),
        line("Chunk", &format!("{} / {}", chunk.x, chunk.y)),
        line("Facing", shown_direction(yaw)),
        line("Biome", biome.label()),
        line(
            "Light",
            &light.map_or_else(|| UNKNOWN.to_owned(), |level| level.to_string()),
        ),
    ]
    .join("\n")
}

/// The lines of the right corner. Each is as short as it can be, since each
/// ends at the edge of the screen and leaves the rest to the left corner.
fn right_text(
    rates: &Rates,
    seed: WorldSeed,
    view_distance: u32,
    chunks_drawn: usize,
    memory: &ScriptMemory,
) -> String {
    let line = |label: &str, value: String| format!("{label} {value}");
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

/// The overlay over the world `W`. The start adds it for the world it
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
            .init_resource::<PlayTime>()
            .add_systems(OnEnter(AppState::InGame), spawn_overlay)
            .add_systems(FixedUpdate, count_tick.run_if(playing))
            .add_systems(
                Update,
                (
                    toggle_overlay.run_if(menu_closed),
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
                ..default()
            },
        ))
        .with_children(|overlay| {
            for which in [DebugOverlayText::Left, DebugOverlayText::Right] {
                // The later a text is spawned, the further in front it is.
                for direction in EDGE_DIRECTIONS {
                    overlay.spawn((
                        corner_text(which, direction * EDGE),
                        TextColor(EDGE_COLOUR),
                        TextEdge,
                    ));
                }
                overlay.spawn((corner_text(which, Vec2::ZERO), TextColor(TEXT_COLOUR)));
            }
        });
}

/// The text of a corner, still without its lines, moved by `offset` from its
/// place. A line is never broken. The lines in the right corner end at the
/// right, so a long line there leaves the other rows free.
fn corner_text(which: DebugOverlayText, offset: Vec2) -> impl Bundle {
    let (left, right, justify) = match which {
        DebugOverlayText::Left => (px(offset.x), auto(), Justify::Left),
        DebugOverlayText::Right => (auto(), px(-offset.x), Justify::Right),
    };
    (
        which,
        Text::default(),
        debug_text(),
        TextLayout::new(justify, LineBreak::NoWrap),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            top: px(offset.y),
            ..default()
        },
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
    players: Query<'w, 's, &'static Body, With<LocalPlayer>>,
    torch: TorchInHand<'w, 's>,
    world: Option<Res<'w, W>>,
    drawn: Res<'w, DrawnChunks<W>>,
    settings: Res<'w, Settings>,
    memory: Res<'w, ScriptMemoryInUse>,
    time: Res<'w, PlayTime>,
}

/// A column of a world, and what decides its biome.
type Place = (WorldSeed, Tuning, IVec2);

/// Writes the lines into the corners. The biome is worked out again only when
/// the player comes into another column, and the light around the player only
/// when they come to another block or the world changed.
fn update_text<W: SurveyedWorld>(
    sources: Sources<W>,
    mut known: Local<Option<(Place, Biome)>>,
    mut lit: Local<Option<(IVec3, Option<PlaceLight>)>>,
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
    let at = standing_place(&**world, body.feet);
    let light = match *lit {
        Some((known, light)) if known == at && !world.is_changed() => light,
        _ => PlaceLight::of(&**world, at),
    };
    *lit = Some((at, light));
    let open_sky = open_sky_level(sources.time.time_of_day());
    // A torch in hand gives its light at the player's own place.
    let from_torch = sources
        .torch
        .own_place(&**world)
        .map_or(0, |_| torch_light());
    let light = light.map(|light| light.level(open_sky).max(from_torch));
    for (which, mut text) in &mut texts {
        let wanted = match which {
            DebugOverlayText::Left => left_text(&sources.rates, body.feet, body.yaw, biome, light),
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

/// The debug overlay tells about the made world.
impl SurveyedWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }

    fn tuning(&self) -> Tuning {
        MadeWorld::tuning(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use crate::assets::lookup::AssetLookup;
    use crate::controls::bindings::DEBUG_OVERLAY_KEY;
    use crate::player::testing::OwnPlayer;
    use crate::render::block_light::{BlockMaterial, WaterMaterial};
    use crate::render::flat_world::{FlatWorldPlugin, OutOfDepthMaterial};
    use crate::tick::TICKS_PER_SECOND;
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
            .init_asset::<WaterMaterial>()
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
        app.give(Body::at(feet, 0.0));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        tap(&mut app, DEBUG_OVERLAY_KEY);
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

    /// The text of the corner `which`.
    fn shown_text(app: &mut App, which: DebugOverlayText) -> String {
        let mut texts = app
            .world_mut()
            .query_filtered::<(&DebugOverlayText, &Text), Without<TextEdge>>();
        let texts: Vec<String> = texts
            .iter(app.world())
            .filter(|(corner, _)| **corner == which)
            .map(|(_, text)| text.0.clone())
            .collect();
        assert_eq!(texts.len(), 1, "one {which:?} text");
        texts.concat()
    }

    /// The value of the line of either corner that starts with `label`.
    fn value(app: &mut App, label: &str) -> String {
        let text = [DebugOverlayText::Left, DebugOverlayText::Right]
            .map(|corner| shown_text(app, corner))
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
        tap(&mut app, DEBUG_OVERLAY_KEY);
        assert!(!is_shown(&mut app), "the second press hides it");
        tap(&mut app, DEBUG_OVERLAY_KEY);
        assert!(is_shown(&mut app), "the third press shows it again");
    }

    #[test]
    fn each_corner_holds_its_lines_in_the_order_of_the_specification() {
        // specification/INTERFACE.md, Debug overlay.
        let mut app = app_in_the_world(Vec3::ZERO);
        for (corner, wanted) in [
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
            let text = shown_text(&mut app, corner);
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
    fn the_overlay_shows_the_light_level_at_the_player() {
        // specification/INTERFACE.md, Debug overlay: the light level at the
        // player. game-mechanics/LIGHT.md: in the open 15 by day and 4 at
        // midnight (tick 18,000); a torch gives 14, one less a block away;
        // the higher of the two is shown.
        use crate::blocks::breaking::LAVA_ID;
        use crate::blocks::kinds::snow::{SNOW_ID, layer_states};
        use crate::blocks::kinds::{chest::CHEST_ID, torch};

        let feet = IVec3::new(24, 100, 24);
        let mut world = MadeWorld::new(SEED);
        for x in 0..3 {
            for z in 0..3 {
                world.make_chunk(IVec2::new(x, z));
            }
        }
        let mut app = app_in(world, feet.as_vec3() + Vec3::new(0.5, 0.0, 0.5));
        let at_tick = |app: &mut App, start: u32| {
            app.insert_resource(PlayTime {
                start,
                ticks: 0,
                ..default()
            });
            app.update();
            value(app, "Light")
        };
        let put = |app: &mut App, at: IVec3, id: &str| {
            let mut world = app.world_mut().resource_mut::<MadeWorld>();
            assert_eq!(world.set_block(at, id), Ok(()));
        };
        assert_eq!(at_tick(&mut app, 6_000), "15", "in the open at noon");
        assert_eq!(at_tick(&mut app, 18_000), "4", "in the open at midnight");
        put(&mut app, feet + IVec3::X, torch::ID);
        assert_eq!(at_tick(&mut app, 18_000), "13", "beside a torch");
        assert_eq!(at_tick(&mut app, 6_000), "15", "by day the sky is brighter");
        // On a chest the feet are in its place, which light does not pass:
        // the place above it is 2 blocks from the torch.
        put(&mut app, feet, CHEST_ID);
        assert_eq!(at_tick(&mut app, 18_000), "12", "on a chest");
        // Lava passes no light either, but has level 15 itself.
        put(&mut app, feet, LAVA_ID);
        assert_eq!(at_tick(&mut app, 18_000), "15", "in lava");
        // Light passes snow of up to 7 layers, beside the torch, and not snow
        // of 8: then the place above it counts, as on a chest.
        for (layers, level) in [(7, "13"), (8, "12")] {
            let mut world = app.world_mut().resource_mut::<MadeWorld>();
            let states = layer_states(layers);
            assert_eq!(world.set_block_with_states(feet, SNOW_ID, &states), Ok(()));
            assert_eq!(at_tick(&mut app, 18_000), level, "in {layers} layers");
        }
    }

    #[test]
    fn a_torch_in_hand_counts_for_the_light_level_shown() {
        // specification/PLAYER.md, Light in hand; game-mechanics/LIGHT.md: a
        // torch gives 14 in its own place, the open sky 4 at midnight.
        use crate::blocks::breaking::WATER_ID;
        use crate::blocks::kinds::torch;
        use crate::inventory::Inventory;
        use crate::items::stack::ItemStack;

        let feet = IVec3::new(24, 100, 24);
        let mut world = MadeWorld::new(SEED);
        world.make_chunk(IVec2::ONE);
        let mut app = app_in(world, feet.as_vec3() + Vec3::new(0.5, 0.0, 0.5));
        let mut hotbar = std::array::from_fn(|_| None);
        hotbar[0] = Some(ItemStack::new(torch::ITEM_ID, 1));
        app.give(Inventory::from_slots(
            hotbar,
            std::array::from_fn(|_| None),
            0,
        ));
        for (slot, start, level) in [
            (0, 18_000, "14"),
            (0, 6_000, "15"),
            (1, 18_000, "4"),
            (0, 18_000, "14"),
        ] {
            app.own_mut::<Inventory>().select(slot);
            app.insert_resource(PlayTime {
                start,
                ticks: 0,
                ..default()
            });
            app.update();
            assert_eq!(value(&mut app, "Light"), level, "slot {slot} at {start}");
        }
        // Under water it gives no light: with the head in water, one block
        // above the feet, the sky's 4 lose 1 in it.
        let mut world = app.world_mut().resource_mut::<MadeWorld>();
        assert_eq!(world.set_block(feet + IVec3::Y, WATER_ID), Ok(()));
        app.update();
        assert_eq!(value(&mut app, "Light"), "3", "the head under water");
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

    /// Every line of the overlay as the engine lays it out in a window of
    /// `size` logical pixels, for a player far out in a world with a long
    /// seed: the text it belongs to, its number, and the rectangle its letters
    /// fill.
    fn laid_out_lines(size: Vec2) -> Vec<(DebugOverlayText, bool, u32, Rect)> {
        use bevy::text::TextLayoutInfo;
        let folder = std::env::temp_dir().join("wanderlands-no-worlds");
        let folder = crate::storage::DataFolder::Ready(folder);
        let mut app = crate::menu::laid_out_menu(1.0, size, folder);
        app.add_sub_state::<PauseState>()
            .insert_resource(MadeWorld::new(WorldSeed::chosen(u64::MAX)))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<BlockMaterial>()
            .init_asset::<WaterMaterial>()
            .init_asset::<OutOfDepthMaterial>()
            .add_plugins(FlatWorldPlugin::<MadeWorld>::default())
            .add_plugins(DebugOverlayPlugin::<MadeWorld>::default());
        let feet = Vec3::new(-1_234_567.0, 100.0, -1_234_567.0);
        app.give(Body::at(feet, 0.0));
        app.insert_resource(NextState::Pending(AppState::InGame));
        app.update();
        // The engine's own key handling is in this app, so no key is tapped.
        let mut overlays = app
            .world_mut()
            .query_filtered::<&mut Visibility, With<DebugOverlay>>();
        for mut visibility in overlays.iter_mut(app.world_mut()) {
            *visibility = Visibility::Inherited;
        }
        for _ in 0..3 {
            app.update();
        }
        let mut texts = app.world_mut().query::<(
            &DebugOverlayText,
            Has<TextEdge>,
            &TextLayoutInfo,
            &ComputedNode,
            &UiGlobalTransform,
        )>();
        let mut lines = Vec::new();
        for (which, edge, layout, node, at) in texts.iter(app.world()) {
            let corner = at.translation - node.size / 2.0;
            let mut rows = std::collections::BTreeMap::<u32, Rect>::new();
            for glyph in &layout.glyphs {
                let size = glyph.atlas_info.rect.size();
                let letter = Rect::from_center_size(corner + glyph.position, size);
                rows.entry(glyph.line_index)
                    .and_modify(|row| *row = row.union(letter))
                    .or_insert(letter);
            }
            lines.extend(rows.into_iter().map(|(row, at)| (*which, edge, row, at)));
        }
        let texts = 1 + EDGE_DIRECTIONS.len();
        assert_eq!(lines.len(), (8 + 5) * texts, "every line is laid out");
        lines
    }

    #[test]
    fn no_line_overlaps_another_or_leaves_the_smallest_window() {
        // Issue #1047; game-mechanics/MISC.md, Window.
        let size = crate::app::SMALLEST_WINDOW;
        let lines = laid_out_lines(size);
        let window = Rect::from_corners(Vec2::ZERO, size);
        for (i, (which, _, row, place)) in lines.iter().enumerate() {
            assert!(
                crate::menu::inside(*place, window),
                "{which:?} {row} at {place:?} is inside the window"
            );
            for (other, _, other_row, other_place) in &lines[..i] {
                assert!(
                    (which, row) == (other, other_row) || place.intersect(*other_place).is_empty(),
                    "{which:?} {row} at {place:?} covers {other:?} {other_row} at {other_place:?}"
                );
            }
        }
    }

    #[test]
    fn a_dark_edge_2_thick_surrounds_the_light_letters() {
        // game-mechanics/INTERFACE.md, Interface: HUD.
        let lines = laid_out_lines(Vec2::new(1280.0, 720.0));
        for (which, _, row, letters) in lines.iter().filter(|(_, edge, ..)| !edge) {
            let edge = lines
                .iter()
                .filter(|(other, edge, at, _)| *edge && (other, at) == (which, row))
                .fold(Rect::EMPTY, |all, (.., place)| all.union(*place));
            let around = letters.inflate(2.0);
            // Letters are drawn at whole pixels.
            assert!(
                (edge.min - around.min).abs().max_element() <= 0.5
                    && (edge.max - around.max).abs().max_element() <= 0.5,
                "{which:?} {row}: the edge fills {edge:?} around {letters:?}"
            );
        }
        let mut app = app_in_the_world(Vec3::ZERO);
        let mut colours = app
            .world_mut()
            .query::<(&DebugOverlayText, Has<TextEdge>, &TextColor)>();
        let mut last = None;
        for (which, edge, colour) in colours.iter(app.world()) {
            let light = colour.0.luminance();
            assert!(if edge { light < 0.1 } else { light > 0.9 }, "{colour:?}");
            if edge {
                assert_ne!(
                    last,
                    Some((*which, false)),
                    "the edge is behind the letters"
                );
            }
            last = Some((*which, edge));
        }
    }

    #[test]
    fn nothing_is_drawn_behind_the_text() {
        // specification/INTERFACE.md, Debug overlay: no sheet or other
        // background.
        let mut app = app_in_the_world(Vec3::ZERO);
        let mut roots = app
            .world_mut()
            .query_filtered::<Entity, With<DebugOverlay>>();
        let mut parts: Vec<Entity> = roots.iter(app.world()).collect();
        assert_eq!(parts.len(), 1, "one overlay");
        while let Some(part) = parts.pop() {
            let part = app.world().entity(part);
            assert!(!part.contains::<crate::glass::Glass>(), "no glass");
            assert!(!part.contains::<ImageNode>(), "no picture");
            assert!(!part.contains::<crate::theme::Fill>(), "no filled sheet");
            let background = part.get::<BackgroundColor>();
            assert!(
                background.is_none_or(|colour| colour.0.is_fully_transparent()),
                "{background:?}"
            );
            parts.extend(part.get::<Children>().into_iter().flatten());
        }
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

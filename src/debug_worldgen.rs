//! The debug world generation tool (`specification/MENUS.md`, Debug world
//! generation; issue #525), in debug builds only.
//!
//! The main menu's **Debug Worldgeneration** button makes a world in
//! creative mode that is never saved, and marks it with [`DebugWorldGen`].
//! In that world the player flies from the first moment, and [`PANEL_KEY`]
//! opens a side panel with one slider for each input of world generation
//! ([`Knob`]). When a value changes, the whole world is made again with the
//! new values ([`MadeWorld::retune`]). While a slider is dragged the world
//! waits; it is made again once the mouse button is let go, so a drag across
//! the slider makes the world once, not once per frame.

use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use crate::app_state::{AppState, InGameOverlay, OpensOverlay, playing};
use crate::menu::buttons::button_colour;
use crate::player::cursor::{hold_cursor_in_play, release_cursor};
use crate::player::movement::Body;
use crate::save::ChunkStore;
use crate::text::font::interface_text;
use crate::theme::{
    ACCENT_EDGE, BACKGROUND, EDGE, EDGE_WIDTH, SPACE_INSIDE, SPACE_SMALL, SPACE_TINY, SURFACE,
    TEXT, TEXT_QUIET, corners, framed,
};
use crate::world::block_world::HIGHEST_LEVEL;
use crate::world::streaming::MadeWorld;
use crate::worldgen::{Knob, Tuning};

/// The key that opens and closes the panel.
pub const PANEL_KEY: KeyCode = KeyCode::KeyG;
/// The panel's name, and the label of the button that sets every slider
/// back to the game spec's value. Both are recorded in `FEATURE-NAMES.md`.
pub const PANEL_TITLE: &str = "World generation";
pub const RESET_LABEL: &str = "Reset";

/// The panel's width, a slider's track height and the size of its handle,
/// in logical pixels. Defaults chosen.
const PANEL_WIDTH: f32 = 360.0;
const TRACK_HEIGHT: f32 = 8.0;
const THUMB_SIZE: f32 = 16.0;
/// The colour of a slider's filled part: the one the settings page's
/// sliders use, which stands out from the highlight of the selected row
/// (issue #543).
const FILL: Color = ACCENT_EDGE;

/// Marks the world the player is in as the debug world generation world.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DebugWorldGen;

/// The values the panel shows. The world is made again with them once no
/// slider is being dragged.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PanelTuning(pub Tuning);

/// The selected row of the panel: one of [`Knob::ALL`] by its place, or
/// the Reset button after the last slider.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PanelRow(pub usize);

/// The slider the mouse is dragging, if one is.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dragging(pub Option<Knob>);

/// The root of the panel.
#[derive(Component)]
pub struct WorldGenPanel;
/// A slider's track, which the mouse clicks and drags.
#[derive(Component, Debug, Clone, Copy)]
struct KnobTrack(Knob);
/// The filled part of a slider's track, as wide as its value.
#[derive(Component, Debug, Clone, Copy)]
struct KnobFill(Knob);
/// The handle of a slider, which sits at its value.
#[derive(Component, Debug, Clone, Copy)]
struct KnobThumb(Knob);
/// The text that shows a slider's value.
#[derive(Component, Debug, Clone, Copy)]
struct KnobValue(Knob);
/// A row of the panel, by its place.
#[derive(Component, Debug, Clone, Copy)]
struct PanelRowNode(usize);
/// The Reset button.
#[derive(Component)]
struct ResetButton;

/// The place of the Reset button among the rows.
const RESET_ROW: usize = Knob::ALL.len();

pub struct DebugWorldGenPlugin;

impl Plugin for DebugWorldGenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PanelTuning>()
            .init_resource::<PanelRow>()
            .init_resource::<Dragging>()
            .add_systems(
                Update,
                (
                    keep_flying,
                    toggle_panel.in_set(OpensOverlay).run_if(playing),
                )
                    .run_if(resource_exists::<DebugWorldGen>)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                OnEnter(InGameOverlay::WorldGenPanel),
                (open_panel, release_cursor),
            )
            .add_systems(OnExit(InGameOverlay::WorldGenPanel), hold_cursor_in_play)
            .add_systems(
                Update,
                (
                    keys_move_sliders,
                    mouse_moves_sliders,
                    remake_the_world,
                    show_panel,
                )
                    .chain()
                    .run_if(in_state(InGameOverlay::WorldGenPanel)),
            )
            .add_systems(OnExit(AppState::InGame), forget_debug_world);
    }
}

/// The player of the debug world flies from the first moment, and keeps
/// flying.
fn keep_flying(mut bodies: Query<&mut Body>) {
    for mut body in &mut bodies {
        if !body.flying {
            body.flying = true;
        }
    }
}

/// The panel key opens the panel during play and closes it again. It does
/// not open over another overlay such as the inventory.
fn toggle_panel(
    keys: Res<ButtonInput<KeyCode>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    next: Option<ResMut<NextState<InGameOverlay>>>,
) {
    if !keys.just_pressed(PANEL_KEY) {
        return;
    }
    let (Some(overlay), Some(mut next)) = (overlay, next) else {
        return;
    };
    match overlay.get() {
        InGameOverlay::None => next.set(InGameOverlay::WorldGenPanel),
        InGameOverlay::WorldGenPanel => next.set(InGameOverlay::None),
        InGameOverlay::Inventory
        | InGameOverlay::Workbench
        | InGameOverlay::Furnace
        | InGameOverlay::Death => {}
    }
}

/// Opens the panel on the values the world is made with.
fn open_panel(
    mut commands: Commands,
    world: Option<Res<MadeWorld>>,
    mut panel: ResMut<PanelTuning>,
    mut dragging: ResMut<Dragging>,
) {
    if let Some(world) = world {
        panel.0 = world.tuning();
    }
    dragging.0 = None;
    let root = commands
        .spawn((
            WorldGenPanel,
            DespawnOnExit(InGameOverlay::WorldGenPanel),
            Node {
                position_type: PositionType::Absolute,
                right: px(0),
                top: px(0),
                width: px(PANEL_WIDTH),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(SPACE_INSIDE)),
                row_gap: px(SPACE_SMALL),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75)),
            GlobalZIndex(5),
        ))
        .id();
    commands
        .entity(root)
        .with_child((Text::new(PANEL_TITLE), interface_text(2.0)));
    for (row, knob) in Knob::ALL.into_iter().enumerate() {
        commands
            .entity(root)
            .with_child(slider_row(row, knob, &panel.0));
    }
    commands.entity(root).with_child((
        ResetButton,
        PanelRowNode(RESET_ROW),
        RelativeCursorPosition::default(),
        Node {
            padding: UiRect::axes(px(SPACE_INSIDE), px(SPACE_SMALL)),
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: corners(),
            justify_content: JustifyContent::Center,
            margin: UiRect::top(px(SPACE_SMALL)),
            ..default()
        },
        framed(),
        BackgroundColor(SURFACE),
        children![(Text::new(RESET_LABEL), interface_text(1.0))],
    ));
}

/// One slider: its name and value over a track whose filled part is as
/// wide as the value, with a handle at the value. The handle travels the
/// track less its own width, so it never hangs over either end; a press on
/// the track is read along the same travel ([`along_travel`]).
fn slider_row(row: usize, knob: Knob, tuning: &Tuning) -> impl Bundle {
    (
        PanelRowNode(row),
        Node {
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(SPACE_SMALL)),
            row_gap: px(SPACE_TINY),
            border_radius: corners(),
            ..default()
        },
        BackgroundColor(SURFACE),
        children![
            (
                Node {
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                children![
                    (Text::new(knob.label()), interface_text(1.0)),
                    (
                        KnobValue(knob),
                        Text::new(knob.shown(tuning)),
                        interface_text(1.0),
                        TextColor(TEXT_QUIET),
                    ),
                ],
            ),
            (
                KnobTrack(knob),
                RelativeCursorPosition::default(),
                Node {
                    height: px(THUMB_SIZE),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        Node {
                            width: percent(100),
                            height: px(TRACK_HEIGHT),
                            border: UiRect::all(px(1)),
                            border_radius: corners(),
                            ..default()
                        },
                        BorderColor::all(EDGE),
                        BackgroundColor(BACKGROUND),
                    ),
                    (
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            right: px(THUMB_SIZE),
                            height: percent(100),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        children![
                            (
                                KnobFill(knob),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: px(0),
                                    width: percent(knob.fraction(tuning) * 100.0),
                                    height: px(TRACK_HEIGHT),
                                    border_radius: corners(),
                                    ..default()
                                },
                                BackgroundColor(FILL),
                            ),
                            (
                                KnobThumb(knob),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: percent(knob.fraction(tuning) * 100.0),
                                    width: px(THUMB_SIZE),
                                    height: px(THUMB_SIZE),
                                    border: UiRect::all(px(EDGE_WIDTH)),
                                    border_radius: corners(),
                                    ..default()
                                },
                                BorderColor::all(ACCENT_EDGE),
                                BackgroundColor(TEXT),
                            ),
                        ],
                    ),
                ],
            ),
        ],
    )
}

/// The up and down keys choose a row; the left and right keys move the
/// selected slider one step; Enter or Space on Reset sets every slider back
/// to the game spec's value.
fn keys_move_sliders(
    keys: Res<ButtonInput<KeyCode>>,
    mut row: ResMut<PanelRow>,
    mut panel: ResMut<PanelTuning>,
) {
    let rows = RESET_ROW + 1;
    if keys.just_pressed(KeyCode::ArrowDown) {
        row.0 = (row.0 + 1) % rows;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        row.0 = (row.0 + rows - 1) % rows;
    }
    let step = i32::from(keys.just_pressed(KeyCode::ArrowRight))
        - i32::from(keys.just_pressed(KeyCode::ArrowLeft));
    if let Some(&knob) = Knob::ALL.get(row.0)
        && step != 0
    {
        let value = knob.get(&panel.0) + step;
        knob.set(&mut panel.0, value);
    }
    if row.0 == RESET_ROW
        && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space])
    {
        panel.0 = Tuning::default();
    }
}

/// A press on a slider's track sets its value where the pointer is, and
/// dragging moves it on; a press on Reset sets every slider back to the
/// game spec's value.
fn mouse_moves_sliders(
    mouse: Res<ButtonInput<MouseButton>>,
    tracks: Query<(&KnobTrack, &RelativeCursorPosition, &ComputedNode)>,
    resets: Query<&RelativeCursorPosition, With<ResetButton>>,
    mut dragging: ResMut<Dragging>,
    mut row: ResMut<PanelRow>,
    mut panel: ResMut<PanelTuning>,
) {
    if mouse.just_pressed(MouseButton::Left) {
        if let Some((track, _, _)) = tracks.iter().find(|(_, at, _)| at.cursor_over()) {
            dragging.0 = Some(track.0);
            row.0 = Knob::ALL.iter().position(|k| *k == track.0).unwrap_or(0);
        }
        if resets.iter().any(RelativeCursorPosition::cursor_over) {
            row.0 = RESET_ROW;
            panel.0 = Tuning::default();
        }
    }
    if !mouse.pressed(MouseButton::Left) {
        dragging.0 = None;
        return;
    }
    let Some(knob) = dragging.0 else {
        return;
    };
    let along = tracks
        .iter()
        .find(|(track, _, _)| track.0 == knob)
        .and_then(|(_, at, node)| {
            let width = node.size().x * node.inverse_scale_factor();
            at.normalized.map(|at| along_travel(at.x, width))
        });
    if let Some(fraction) = along {
        knob.set(&mut panel.0, knob.value_at(fraction));
    }
}

/// How far along a slider's handle travel the pointer is, from 0 to 1,
/// given its place across the track (from -0.5 at the left edge to 0.5 at
/// the right edge) and the track's width in logical pixels. The handle's
/// centre travels from half its width in from the left edge to half its
/// width in from the right edge. A track too narrow for its handle is read
/// edge to edge.
fn along_travel(normalized: f32, width: f32) -> f32 {
    let travel = width - THUMB_SIZE;
    let fraction = if travel > 0.0 {
        ((normalized + 0.5) * width - THUMB_SIZE / 2.0) / travel
    } else {
        normalized + 0.5
    };
    fraction.clamp(0.0, 1.0)
}

/// Once no slider is dragged, a changed value makes the whole world again
/// with the new values. The chunk store forgets the chunks it kept, which
/// were made with the old values, and a player who would be inside the new
/// land is lifted on top of it.
fn remake_the_world(
    panel: Res<PanelTuning>,
    dragging: Res<Dragging>,
    world: Option<ResMut<MadeWorld>>,
    store: Option<ResMut<ChunkStore>>,
    mut bodies: Query<&mut Body>,
) {
    let Some(mut world) = world else {
        return;
    };
    if dragging.0.is_some() || world.tuning() == panel.0 {
        return;
    }
    if let Some(mut store) = store {
        *store = ChunkStore::default();
    }
    world.retune(panel.0);
    for mut body in &mut bodies {
        if let Some(top) = lifted_feet(&world, &body) {
            body.feet.y = top;
        }
    }
}

/// Whether a block is one the player cannot stand inside: anything but air
/// and fluids.
fn is_solid(id: Option<&str>) -> bool {
    id.is_some_and(|id| !id.starts_with("wanderlands:fluid_"))
}

/// Where the feet of `body` go if the body is inside solid blocks: on top of
/// the highest solid block of its column. `None` if it is not inside any.
fn lifted_feet(world: &MadeWorld, body: &Body) -> Option<f32> {
    let feet = body.feet.floor().as_ivec3();
    let inside = (0..=body.height().ceil() as i32)
        .map(|dy| feet + IVec3::Y * dy)
        .filter(|pos| (pos.y as f32) < body.feet.y + body.height())
        .any(|pos| is_solid(world.block_id(pos)));
    if !inside {
        return None;
    }
    let top = (0..=HIGHEST_LEVEL)
        .rev()
        .find(|&y| is_solid(world.block_id(IVec3::new(feet.x, y, feet.z))))?;
    Some((top + 1) as f32)
}

/// Each slider shows its value in its text, in its filled part and by the
/// place of its handle; the selected row has the strongest colour.
fn show_panel(
    panel: Res<PanelTuning>,
    row: Res<PanelRow>,
    mut values: Query<(&KnobValue, &mut Text)>,
    mut fills: Query<(&KnobFill, &mut Node), Without<KnobThumb>>,
    mut thumbs: Query<(&KnobThumb, &mut Node), Without<KnobFill>>,
    mut rows: Query<(&PanelRowNode, &mut BackgroundColor)>,
) {
    for (value, mut text) in &mut values {
        let wanted = value.0.shown(&panel.0);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
    for (fill, mut node) in &mut fills {
        let wanted = percent(fill.0.fraction(&panel.0) * 100.0);
        if node.width != wanted {
            node.width = wanted;
        }
    }
    for (thumb, mut node) in &mut thumbs {
        let wanted = percent(thumb.0.fraction(&panel.0) * 100.0);
        if node.left != wanted {
            node.left = wanted;
        }
    }
    for (place, mut colour) in &mut rows {
        let wanted = button_colour(place.0 == row.0, false, false);
        colour.set_if_neq(BackgroundColor(wanted));
    }
}

/// The marks of the debug world do not outlast it.
fn forget_debug_world(
    mut commands: Commands,
    mut panel: ResMut<PanelTuning>,
    mut row: ResMut<PanelRow>,
    mut dragging: ResMut<Dragging>,
) {
    commands.remove_resource::<DebugWorldGen>();
    *panel = PanelTuning::default();
    *row = PanelRow::default();
    *dragging = Dragging::default();
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    use bevy::ui_widgets::Activate;

    use super::*;
    use crate::app_state::PauseState;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction};
    use crate::modes::GameMode;
    use crate::save::{OpenWorld, SavePlugin};
    use crate::worldgen::{SEA_LEVEL, WorldSeed};

    /// A scratch folder, removed when the test app that holds it ends.
    #[derive(Resource)]
    struct Scratch(std::path::PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Gives `app` a data folder that can be written, so that a world that
    /// is saved would get an id. The web build has the browser's storage.
    fn give_writable_folder(app: &mut App) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let folder = std::env::temp_dir().join(format!(
                "wanderlands-debug-worldgen-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&folder);
            app.insert_resource(crate::storage::DataFolder::open_folder(folder.clone()))
                .insert_resource(Scratch(folder));
        }
        #[cfg(target_arch = "wasm32")]
        app.insert_resource(crate::storage::DataFolder::BrowserStorage);
    }

    /// A test app on the main menu, with the save area and the tool.
    fn menu_app() -> App {
        let mut app = App::new();
        give_writable_folder(&mut app);
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((MainMenuPlugin, SavePlugin, DebugWorldGenPlugin));
        app.update();
        app.update();
        app
    }

    fn press_debug_button(app: &mut App) {
        let mut buttons = app.world_mut().query::<(Entity, &MenuAction)>();
        let button = buttons
            .iter(app.world())
            .find(|(_, action)| **action == MenuAction::DebugWorldGen)
            .map(|(entity, _)| entity);
        assert!(button.is_some(), "a debug build shows the button");
        if let Some(entity) = button {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
        app.update();
    }

    /// A test app in the debug world, with a made chunk and a player in it.
    fn debug_world_app() -> App {
        let mut app = menu_app();
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(7)));
        press_debug_button(&mut app);
        app.world_mut()
            .resource_mut::<MadeWorld>()
            .make_chunk(IVec2::ZERO);
        app.world_mut()
            .spawn(Body::at(Vec3::new(8.5, 250.0, 8.5), 0.0));
        app.update();
        app
    }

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

    fn overlay(app: &App) -> InGameOverlay {
        *app.world().resource::<State<InGameOverlay>>().get()
    }

    fn tuning(app: &App) -> Tuning {
        app.world().resource::<MadeWorld>().tuning()
    }

    // specification/MENUS.md, Debug world generation: the button makes a
    // world in creative mode at once, which is never saved.
    #[test]
    fn the_debug_button_starts_a_creative_world_that_is_never_saved() {
        let mut app = menu_app();
        press_debug_button(&mut app);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InGame
        );
        assert_eq!(
            app.world().get_resource::<GameMode>(),
            Some(&GameMode::Creative)
        );
        assert_eq!(
            app.world().get_resource::<OpenWorld>().map(|o| o.id),
            Some(None),
            "the world has no id, so it is never saved"
        );
        assert!(app.world().get_resource::<DebugWorldGen>().is_some());
    }

    // specification/MENUS.md, Debug world generation: the player flies.
    #[test]
    fn the_player_of_the_debug_world_flies() {
        let mut app = debug_world_app();
        let mut bodies = app.world_mut().query::<&Body>();
        let flying: Vec<bool> = bodies.iter(app.world()).map(|b| b.flying).collect();
        assert_eq!(flying, vec![true]);
    }

    // A world that is not the debug world does not make its player fly.
    #[test]
    fn a_player_of_another_world_does_not_fly() {
        let mut app = menu_app();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.world_mut().spawn(Body::at(Vec3::ZERO, 0.0));
        app.update();
        let mut bodies = app.world_mut().query::<&Body>();
        assert!(bodies.iter(app.world()).all(|b| !b.flying));
    }

    #[test]
    fn the_panel_key_opens_and_closes_the_panel() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        assert_eq!(overlay(&app), InGameOverlay::WorldGenPanel);
        let mut panels = app.world_mut().query_filtered::<(), With<WorldGenPanel>>();
        assert_eq!(panels.iter(app.world()).count(), 1, "the panel is shown");
        tap(&mut app, PANEL_KEY);
        assert_eq!(overlay(&app), InGameOverlay::None);
    }

    // specification/MENUS.md, Debug world generation: a changed value
    // makes the world again with it.
    #[test]
    fn moving_a_slider_makes_the_world_again_with_its_value() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        assert_eq!(tuning(&app), Tuning::default());
        // The first slider is the sea level.
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(tuning(&app).sea_level, SEA_LEVEL + 1);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(tuning(&app).land_height, -1, "the next slider");
        assert!(
            app.world()
                .resource::<MadeWorld>()
                .made_chunks()
                .contains(&IVec2::ZERO),
            "the made chunk is made again"
        );
    }

    #[test]
    fn reset_sets_every_slider_back_to_the_spec() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        tap(&mut app, KeyCode::ArrowRight);
        assert_ne!(tuning(&app), Tuning::default());
        tap(&mut app, KeyCode::ArrowUp);
        assert_eq!(app.world().resource::<PanelRow>().0, RESET_ROW);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(tuning(&app), Tuning::default());
    }

    // specification/MENUS.md, Debug world generation: while a slider is
    // dragged the world waits, and it is made again once the drag ends.
    #[test]
    fn the_world_waits_for_the_end_of_a_drag() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        app.insert_resource(Dragging(Some(Knob::Hills)));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.world_mut().resource_mut::<PanelTuning>().0.hills = 0;
        app.update();
        assert_eq!(tuning(&app), Tuning::default(), "not during the drag");
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.update();
        assert_eq!(tuning(&app).hills, 0, "made again after it");
    }

    // specification/MENUS.md, Debug world generation: a player who would be
    // inside the new land is lifted on top of it.
    #[test]
    fn a_player_inside_the_new_land_is_lifted_on_top_of_it() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        let deep = Vec3::new(8.5, 20.0, 8.5);
        {
            let mut bodies = app.world_mut().query::<&mut Body>();
            for mut body in bodies.iter_mut(app.world_mut()) {
                body.feet = deep;
            }
        }
        tap(&mut app, KeyCode::ArrowRight);
        let mut bodies = app.world_mut().query::<&Body>();
        let feet: Vec<Vec3> = bodies.iter(app.world()).map(|b| b.feet).collect();
        assert!(
            feet.iter().all(|f| f.y > deep.y),
            "lifted out of the ground: {feet:?}"
        );
    }

    /// The colour of the row of `place` and of the filled part of `knob`.
    fn row_and_fill(app: &mut App, place: usize, knob: Knob) -> (Option<Color>, Option<Color>) {
        let mut rows = app.world_mut().query::<(&PanelRowNode, &BackgroundColor)>();
        let row = rows
            .iter(app.world())
            .find(|(row, _)| row.0 == place)
            .map(|(_, colour)| colour.0);
        let mut fills = app.world_mut().query::<(&KnobFill, &BackgroundColor)>();
        let fill = fills
            .iter(app.world())
            .find(|(fill, _)| fill.0 == knob)
            .map(|(_, colour)| colour.0);
        (row, fill)
    }

    // Issue #543: the filled part of the selected slider does not vanish
    // into the highlight of its row.
    #[test]
    fn the_selected_slider_keeps_its_filled_part_visible() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        assert_eq!(app.world().resource::<PanelRow>().0, 0, "the first row");
        let (row, fill) = row_and_fill(&mut app, 0, Knob::ALL[0]);
        assert!(
            row.is_some() && fill.is_some(),
            "the row and its fill are shown"
        );
        assert_ne!(row, fill, "the fill differs from the selected row");
        tap(&mut app, KeyCode::ArrowDown);
        let (row, fill) = row_and_fill(&mut app, 1, Knob::ALL[1]);
        assert!(row.is_some() && fill.is_some(), "the next row and its fill");
        assert_ne!(row, fill, "and so does the next one once selected");
    }

    /// Where the handle of `knob` sits along its track.
    fn thumb_at(app: &mut App, knob: Knob) -> Vec<Val> {
        let mut thumbs = app.world_mut().query::<(&KnobThumb, &Node)>();
        thumbs
            .iter(app.world())
            .filter(|(thumb, _)| thumb.0 == knob)
            .map(|(_, node)| node.left)
            .collect()
    }

    // Issue #543: each slider shows a handle at its value, which moves with
    // the value.
    #[test]
    fn each_slider_has_a_handle_that_follows_its_value() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        for knob in Knob::ALL {
            assert_eq!(thumb_at(&mut app, knob).len(), 1, "{knob:?} has a handle");
        }
        let before = thumb_at(&mut app, Knob::SeaLevel);
        tap(&mut app, KeyCode::ArrowRight);
        let after = thumb_at(&mut app, Knob::SeaLevel);
        let percent = |at: &[Val]| match at.first() {
            Some(Val::Percent(p)) => Some(*p),
            _ => None,
        };
        assert!(
            percent(&after).is_some() && percent(&before).is_some(),
            "the handle is placed along the track: {before:?}, {after:?}"
        );
        assert!(
            percent(&after) > percent(&before),
            "a higher value moves the handle right: {before:?} to {after:?}"
        );
    }

    /// Puts the pointer over the track of `knob` at `fraction` of the way
    /// along it, or off every track when `knob` is `None`.
    fn point_at_track(app: &mut App, knob: Option<Knob>, fraction: f32) {
        let mut tracks = app
            .world_mut()
            .query::<(&KnobTrack, &mut RelativeCursorPosition)>();
        for (track, mut cursor) in tracks.iter_mut(app.world_mut()) {
            cursor.cursor_over = Some(track.0) == knob;
            cursor.normalized = Some(Vec2::new(fraction - 0.5, 0.0));
        }
    }

    fn mouse(app: &mut App, down: bool) {
        let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        if down {
            buttons.press(MouseButton::Left);
        } else {
            buttons.release(MouseButton::Left);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
    }

    // specification/MENUS.md, Debug world generation: a slider can be
    // clicked with the mouse.
    #[test]
    fn a_click_on_a_track_sets_the_value_under_the_pointer() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        point_at_track(&mut app, Some(Knob::Trees), 1.0);
        mouse(&mut app, true);
        mouse(&mut app, false);
        let (_, high) = Knob::Trees.range();
        assert_eq!(Knob::Trees.get(&tuning(&app)), high, "the right end");
        point_at_track(&mut app, Some(Knob::Trees), 0.0);
        mouse(&mut app, true);
        mouse(&mut app, false);
        let (low, _) = Knob::Trees.range();
        assert_eq!(Knob::Trees.get(&tuning(&app)), low, "the left end");
    }

    // specification/MENUS.md, Debug world generation: a slider can be
    // dragged, and the world is made again once the drag ends.
    #[test]
    fn dragging_a_track_moves_its_value_and_the_world_follows_on_release() {
        let mut app = debug_world_app();
        tap(&mut app, PANEL_KEY);
        point_at_track(&mut app, Some(Knob::Caves), 0.0);
        mouse(&mut app, true);
        // The pointer leaves the track while the button is held: the drag
        // goes on.
        point_at_track(&mut app, None, 1.0);
        app.update();
        let (_, high) = Knob::Caves.range();
        let shown = Knob::Caves.get(&app.world().resource::<PanelTuning>().0);
        assert_eq!(shown, high, "the slider follows the pointer");
        assert_eq!(tuning(&app), Tuning::default(), "the world waits");
        mouse(&mut app, false);
        assert_eq!(Knob::Caves.get(&tuning(&app)), high, "made again");
    }

    // A press on a track reads the value under the centre of the handle:
    // the pointer at the handle's centre for a value gives that value back,
    // and the pointer beyond either end of the travel gives that end.
    #[test]
    fn the_pointer_is_read_along_the_handle_travel() {
        for width in [THUMB_SIZE + 1.0, 100.0, 320.0] {
            for step in 0..=10 {
                let fraction = step as f32 / 10.0;
                let centre = THUMB_SIZE / 2.0 + fraction * (width - THUMB_SIZE);
                let read = along_travel(centre / width - 0.5, width);
                assert!(
                    (read - fraction).abs() < 1e-4,
                    "width {width}: {fraction} read as {read}"
                );
            }
            assert_eq!(along_travel(-0.5, width), 0.0, "the left edge");
            assert_eq!(along_travel(0.5, width), 1.0, "the right edge");
        }
        assert_eq!(along_travel(0.0, 0.0), 0.5, "a track not laid out yet");
    }

    #[test]
    fn leaving_the_debug_world_ends_its_mark() {
        let mut app = debug_world_app();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert!(app.world().get_resource::<DebugWorldGen>().is_none());
    }
}

//! What the player sees while eating: the food being eaten at the bottom of
//! the view, moving up and down, with crumbs flying from it, and a progress
//! ring that shows how far the eating has come
//! (`specification/FOOD-AND-HUNGER.md`, Eating). The food moves up and down
//! once for every bite, so it follows the bites that sound
//! ([`crate::player::eating::BITE_TICKS`]).
//!
//! Every size, count, speed and colour here is our own: no spec gives them.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::ops;
use bevy::prelude::*;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::items::stack::ItemStack;
use crate::player::eating::{BITE_TICKS, EATING_TICKS, Eating};
use crate::sound::play::PlayerSound;
use crate::theme::ACCENT_EDGE;

use super::hotbar::HOTBAR_TOP;
use super::slots::{ICON_SIZE, ItemIcons};

/// The edge of the food's picture, in logical pixels: twice the edge of an
/// item's picture in a slot, so each of its pixels stays whole on screen.
/// Placeholder: no spec gives it.
const FOOD_SIZE: f32 = 2.0 * ICON_SIZE;
/// How far the food rises above its lowest place during a bite, in logical
/// pixels. Placeholder: no spec gives it.
const BOB_HEIGHT: f32 = 8.0;
/// How far the bottom of the view is above the top of the hotbar, in logical
/// pixels: the health and hunger bars sit between them (`vitals`), and the
/// row of air bubbles above the hunger bar (`specification/PLAYER.md`), so
/// this is a little more than two rows of icons and their gaps. Placeholder:
/// no spec gives it.
const ABOVE_BARS: f32 = 48.0;
/// The distance from the middle of the view to the middle of a segment of the
/// progress ring, in logical pixels. Placeholder: no spec gives it.
const RING_RADIUS: f32 = 52.0;
/// The edge of a segment of the progress ring, in logical pixels.
/// Placeholder: no spec gives it.
const SEGMENT_SIZE: f32 = 4.0;
/// The edge of the square the ring, the food and the crumbs are placed in.
const STAGE_SIZE: f32 = 2.0 * (RING_RADIUS + SEGMENT_SIZE);
/// How many segments the ring has: one for every tick of eating, so a
/// segment lights with each tick. Placeholder: no spec gives it.
const RING_SEGMENTS: usize = EATING_TICKS as usize;
/// A ring segment that eating has reached. Placeholder: no spec gives it.
const RING_LIT: Color = ACCENT_EDGE;
/// A ring segment that eating has not reached yet. Placeholder: no spec
/// gives it.
const RING_DIM: Color = Color::srgba(0.35, 0.35, 0.4, 0.5);

/// How many crumbs one bite sends flying. Placeholder: no spec gives it.
const CRUMBS_PER_BITE: usize = 4;
/// The edge of a crumb, in logical pixels. Placeholder: no spec gives it.
const CRUMB_SIZE: f32 = 4.0;
/// How long a crumb lives, in seconds: it fades out over this time.
/// Placeholder: no spec gives it.
const CRUMB_LIFETIME: f32 = 0.5;
/// How fast a crumb falls back down, in logical pixels per second squared.
/// Placeholder: no spec gives it.
const CRUMB_GRAVITY: f32 = 900.0;
/// How fast a crumb flies sideways at most, in logical pixels per second.
/// Placeholder: no spec gives it.
const CRUMB_SIDE_SPEED: f32 = 90.0;
/// How fast a crumb flies up, in logical pixels per second: at least the
/// first and less than the sum of both. Placeholder: no spec gives it.
const CRUMB_UP_SPEED: (f32, f32) = (120.0, 80.0);
/// The colour of a crumb when the food's picture gives none. Placeholder: no
/// spec gives it.
const CRUMB_COLOR: Color = Color::srgb(0.75, 0.55, 0.3);
/// The seed of the crumbs' random numbers, so that they fly the same way in
/// every run.
const CRUMB_SEED: u64 = 0xc7_0000_4eb5;

/// The whole view of eating: shown only while the player eats.
#[derive(Component, Debug)]
pub struct EatingView;

/// The square in which the ring, the food and the crumbs are placed.
#[derive(Component, Debug)]
pub struct EatingStage;

/// The picture of the food being eaten.
#[derive(Component, Debug)]
pub struct EatingFood;

/// A segment of the progress ring, and which tick of eating lights it.
#[derive(Component, Debug)]
pub struct RingSegment(pub u32);

/// A crumb in flight: where its middle is in the stage and how fast it goes,
/// both in logical pixels, how long it has lived and what colour it has.
#[derive(Component, Debug)]
pub struct Crumb {
    centre: Vec2,
    velocity: Vec2,
    age: f32,
    color: Color,
}

/// The random numbers of the crumbs (splitmix64).
#[derive(Resource, Debug)]
struct CrumbLuck(u64);

impl Default for CrumbLuck {
    fn default() -> Self {
        Self(CRUMB_SEED)
    }
}

impl CrumbLuck {
    /// A number from 0 up to, but not including, 1.
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        // The top 24 bits give every f32 step from 0 to 1.
        (z >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A number from `-1` up to, but not including, 1.
    fn signed_unit(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// The view of eating on the heads-up display.
pub struct EatingViewPlugin;

impl Plugin for EatingViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ItemIcons>()
            .init_resource::<CrumbLuck>()
            .add_message::<PlayerSound>()
            .add_systems(OnEnter(AppState::InGame), spawn_eating_view)
            .add_systems(
                Update,
                (show_view, show_food, light_ring, spawn_crumbs, fly_crumbs)
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Where the top of the food is in the stage when it is at its lowest.
const FOOD_REST_TOP: f32 = (STAGE_SIZE - FOOD_SIZE) / 2.0;

/// Spawns the view, hidden: the ring, the food and, later, the crumbs sit in
/// a square at the bottom middle of the screen, just above the bars. It goes
/// when the player leaves the world.
fn spawn_eating_view(mut commands: Commands) {
    commands
        .spawn((
            EatingView,
            DespawnOnExit(AppState::InGame),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(HOTBAR_TOP + ABOVE_BARS),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|view| {
            view.spawn((
                EatingStage,
                Node {
                    width: px(STAGE_SIZE),
                    height: px(STAGE_SIZE),
                    ..default()
                },
            ))
            .with_children(|stage| {
                for index in 0..RING_SEGMENTS {
                    stage.spawn(ring_segment(index));
                }
                stage.spawn((
                    EatingFood,
                    ImageNode::default(),
                    Visibility::Hidden,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(FOOD_REST_TOP),
                        top: px(FOOD_REST_TOP),
                        width: px(FOOD_SIZE),
                        height: px(FOOD_SIZE),
                        ..default()
                    },
                ));
            });
        });
}

/// The segment `index` of the ring: on a circle around the middle of the
/// stage, the first at the top, going on clockwise.
fn ring_segment(index: usize) -> impl Bundle {
    let angle = TAU * index as f32 / RING_SEGMENTS as f32 - FRAC_PI_2;
    let middle = STAGE_SIZE / 2.0 - SEGMENT_SIZE / 2.0;
    (
        RingSegment(index as u32),
        BackgroundColor(RING_DIM),
        Node {
            position_type: PositionType::Absolute,
            left: px(middle + RING_RADIUS * ops::cos(angle)),
            top: px(middle + RING_RADIUS * ops::sin(angle)),
            width: px(SEGMENT_SIZE),
            height: px(SEGMENT_SIZE),
            ..default()
        },
    )
}

/// Shows the view while a player eats, and hides it otherwise.
fn show_view(eating: Query<(), With<Eating>>, mut view: Query<&mut Visibility, With<EatingView>>) {
    let shown = if eating.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut visibility in &mut view {
        visibility.set_if_neq(shown);
    }
}

/// How far above its lowest place the food is, in logical pixels, `ticks`
/// ticks into the eating and `overstep` of a tick after that: it rises and
/// comes back once in every `BITE_TICKS` ticks, smoothly between the ticks.
fn bob(ticks: u32, overstep: f32) -> f32 {
    let phase = ((ticks % BITE_TICKS) as f32 + overstep) / BITE_TICKS as f32;
    BOB_HEIGHT * (1.0 - ops::cos(TAU * phase)) / 2.0
}

/// Shows the picture of the food being eaten, if it has one, at the height
/// that the time since the start of the bite gives.
fn show_food(
    eating: Query<&Eating>,
    fixed: Res<Time<Fixed>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    mut food: Query<(&mut ImageNode, &mut Visibility, &mut Node), With<EatingFood>>,
) {
    let Some(eating) = eating.iter().next() else {
        return;
    };
    let icon = icons.icon(
        &ItemStack::new(&eating.id, 1),
        images.as_deref_mut(),
        lookup.as_deref(),
    );
    for (mut picture, mut visibility, mut node) in &mut food {
        let (image, shown) = match &icon {
            Some(icon) => (icon.clone(), Visibility::Inherited),
            None => (Handle::default(), Visibility::Hidden),
        };
        if picture.image != image {
            picture.image = image;
        }
        visibility.set_if_neq(shown);
        node.top = px(FOOD_REST_TOP - bob(eating.ticks, fixed.overstep_fraction()));
    }
}

/// Lights the ring segments that eating has reached: segment `i` is lit
/// when `i` is less than the ticks eaten.
fn light_ring(eating: Query<&Eating>, mut segments: Query<(&RingSegment, &mut BackgroundColor)>) {
    let Some(eating) = eating.iter().next() else {
        return;
    };
    for (segment, mut background) in &mut segments {
        let color = if segment.0 < eating.ticks {
            RING_LIT
        } else {
            RING_DIM
        };
        background.set_if_neq(BackgroundColor(color));
    }
}

/// Sends crumbs flying from the top of the food, where it is at that moment,
/// for every bite that sounded:
/// up and to the sides, in colours of the food's picture, or in a fixed
/// colour when the picture is not there.
fn spawn_crumbs(
    mut bites: MessageReader<PlayerSound>,
    eating: Query<&Eating>,
    icons: Res<ItemIcons>,
    fixed: Res<Time<Fixed>>,
    mut luck: ResMut<CrumbLuck>,
    stage: Query<Entity, With<EatingStage>>,
    mut commands: Commands,
) {
    let bites = bites
        .read()
        .filter(|sound| **sound == PlayerSound::Bite)
        .count();
    let Some(eating) = eating.iter().next() else {
        return;
    };
    if bites == 0 {
        return;
    }
    let Ok(stage) = stage.single() else {
        return;
    };
    let colors = icons.colors(&ItemStack::new(&eating.id, 1));
    let origin = Vec2::new(
        STAGE_SIZE / 2.0,
        FOOD_REST_TOP - bob(eating.ticks, fixed.overstep_fraction()),
    );
    for _ in 0..bites * CRUMBS_PER_BITE {
        let pick = (luck.unit() * colors.len() as f32) as usize;
        let color = colors.get(pick).copied().unwrap_or(CRUMB_COLOR);
        let velocity = Vec2::new(
            luck.signed_unit() * CRUMB_SIDE_SPEED,
            -(CRUMB_UP_SPEED.0 + luck.unit() * CRUMB_UP_SPEED.1),
        );
        commands.entity(stage).with_child((
            Crumb {
                centre: origin,
                velocity,
                age: 0.0,
                color,
            },
            BackgroundColor(color),
            crumb_node(origin),
        ));
    }
}

/// The place of a crumb whose middle is at `centre` in the stage.
fn crumb_node(centre: Vec2) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(centre.x - CRUMB_SIZE / 2.0),
        top: px(centre.y - CRUMB_SIZE / 2.0),
        width: px(CRUMB_SIZE),
        height: px(CRUMB_SIZE),
        ..default()
    }
}

/// Moves the crumbs on: they fall under gravity, fade and go when they are
/// old. This follows the frame's time, not the tick: it is only a look.
fn fly_crumbs(
    time: Res<Time>,
    mut crumbs: Query<(Entity, &mut Crumb, &mut Node, &mut BackgroundColor)>,
    mut commands: Commands,
) {
    let seconds = time.delta_secs();
    for (entity, mut crumb, mut node, mut background) in &mut crumbs {
        crumb.age += seconds;
        if crumb.age >= CRUMB_LIFETIME {
            commands.entity(entity).despawn();
            continue;
        }
        crumb.velocity.y += CRUMB_GRAVITY * seconds;
        let step = crumb.velocity * seconds;
        crumb.centre += step;
        *node = crumb_node(crumb.centre);
        let fade = 1.0 - crumb.age / CRUMB_LIFETIME;
        background.0 = crumb.color.with_alpha(crumb.color.alpha() * fade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use super::super::vitals::{ABOVE_HOTBAR, ICON_GAP, ICON_SIZE as BAR_ICON_SIZE};
    use crate::food::{BREAD_ID, CARROT_ID};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The note for the tests of what the spec states.
    const SPEC: &str = "specification/FOOD-AND-HUNGER.md, Eating";
    /// The note for the tests of what no spec gives.
    const NO_SPEC: &str = "no source of truth gives this value (placeholder)";
    /// One frame of the tests that follow the frame's time.
    const FRAME: Duration = Duration::from_millis(16);

    /// An app in the world whose clock moves `step` with every update, with
    /// no one eating.
    fn app_in_the_world(step: Duration) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(step))
            .insert_resource(Assets::<Image>::default())
            .init_resource::<AssetLookup>()
            .add_plugins(EatingViewPlugin);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    /// A player eating `id`, `ticks` ticks in.
    fn eat(app: &mut App, id: &str, ticks: u32) -> Entity {
        let player = app
            .world_mut()
            .spawn(Eating {
                slot: 0,
                id: id.to_owned(),
                ticks,
            })
            .id();
        app.update();
        player
    }

    fn set_ticks(app: &mut App, ticks: u32) {
        let mut eating = app.world_mut().query::<&mut Eating>();
        for mut eating in eating.iter_mut(app.world_mut()) {
            eating.ticks = ticks;
        }
        app.update();
    }

    fn bite(app: &mut App) {
        app.world_mut().write_message(PlayerSound::Bite);
        app.update();
    }

    /// The pixels of `val`, or NaN (which fails every comparison) when it is
    /// not in pixels.
    fn pixels(val: Val) -> f32 {
        if let Val::Px(value) = val {
            value
        } else {
            f32::NAN
        }
    }

    fn view_visibility(app: &mut App) -> Vec<Visibility> {
        let mut views = app
            .world_mut()
            .query_filtered::<&Visibility, With<EatingView>>();
        views.iter(app.world()).copied().collect()
    }

    /// The top of the food, in logical pixels.
    fn food_top(app: &mut App) -> f32 {
        let mut food = app.world_mut().query_filtered::<&Node, With<EatingFood>>();
        let tops: Vec<f32> = food.iter(app.world()).map(|n| pixels(n.top)).collect();
        assert_eq!(tops.len(), 1, "one food");
        tops[0]
    }

    /// The middle of every crumb in flight, in logical pixels.
    fn crumb_middles(app: &mut App) -> Vec<Vec2> {
        let mut crumbs = app.world_mut().query::<(&Crumb, &Node)>();
        crumbs
            .iter(app.world())
            .map(|(_, node)| {
                Vec2::new(
                    pixels(node.left) + CRUMB_SIZE / 2.0,
                    pixels(node.top) + CRUMB_SIZE / 2.0,
                )
            })
            .collect()
    }

    fn crumb_colors(app: &mut App) -> Vec<Color> {
        let mut crumbs = app.world_mut().query::<(&Crumb, &BackgroundColor)>();
        crumbs.iter(app.world()).map(|(_, bg)| bg.0).collect()
    }

    /// The ring segments that are lit, by index, from the first.
    fn lit_segments(app: &mut App) -> Vec<u32> {
        let mut segments = app.world_mut().query::<(&RingSegment, &BackgroundColor)>();
        let mut lit: Vec<u32> = segments
            .iter(app.world())
            .filter(|(_, bg)| bg.0 == RING_LIT)
            .map(|(segment, _)| segment.0)
            .collect();
        lit.sort_unstable();
        lit
    }

    /// The picture that the item `id` shows in a slot.
    fn picture_of(app: &mut App, id: &str) -> Option<Handle<Image>> {
        app.world_mut()
            .resource_scope(|world, mut icons: Mut<ItemIcons>| {
                let mut images = world.resource_mut::<Assets<Image>>();
                icons.icon(
                    &ItemStack::new(id, 1),
                    Some(&mut images),
                    Some(&AssetLookup::default()),
                )
            })
    }

    #[test]
    fn nothing_is_shown_while_the_player_is_not_eating() {
        let mut app = app_in_the_world(Duration::ZERO);
        app.update();
        assert_eq!(
            view_visibility(&mut app),
            vec![Visibility::Hidden],
            "{SPEC}: the view is for the player who eats"
        );
        let mut crumbs = app.world_mut().query::<&Crumb>();
        assert_eq!(crumbs.iter(app.world()).count(), 0, "no crumbs either");
    }

    #[test]
    fn the_view_is_shown_while_the_player_eats() {
        let mut app = app_in_the_world(Duration::ZERO);
        eat(&mut app, BREAD_ID, 0);
        assert_eq!(
            view_visibility(&mut app),
            vec![Visibility::Inherited],
            "{SPEC}: while the player eats, the food is shown"
        );
    }

    #[test]
    fn the_view_goes_when_eating_stops() {
        let mut app = app_in_the_world(Duration::ZERO);
        let player = eat(&mut app, BREAD_ID, 5);
        app.world_mut().entity_mut(player).remove::<Eating>();
        app.update();
        assert_eq!(
            view_visibility(&mut app),
            vec![Visibility::Hidden],
            "{SPEC}: the food is shown only while the player eats"
        );
    }

    #[test]
    fn the_view_goes_when_the_player_leaves_the_world() {
        let mut app = app_in_the_world(Duration::ZERO);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let mut nodes = app.world_mut().query::<&EatingView>();
        assert_eq!(nodes.iter(app.world()).count(), 0);
    }

    #[test]
    fn the_food_shows_the_picture_of_the_item_being_eaten() {
        let mut app = app_in_the_world(Duration::ZERO);
        let bread = picture_of(&mut app, BREAD_ID);
        let carrot = picture_of(&mut app, CARROT_ID);
        assert!(bread.is_some() && carrot.is_some(), "both have a picture");
        assert_ne!(bread, carrot);
        eat(&mut app, BREAD_ID, 0);
        let mut food = app
            .world_mut()
            .query_filtered::<(&ImageNode, &Visibility), With<EatingFood>>();
        let (picture, visibility) = food
            .single(app.world())
            .map(|(p, v)| (p.image.clone(), *v))
            .unwrap_or_default();
        assert_eq!(
            Some(picture),
            bread,
            "{SPEC}: the food being eaten is shown"
        );
        assert_eq!(visibility, Visibility::Inherited);
    }

    #[test]
    fn the_food_shows_the_next_items_picture() {
        let mut app = app_in_the_world(Duration::ZERO);
        let bread = picture_of(&mut app, BREAD_ID);
        let carrot = picture_of(&mut app, CARROT_ID);
        assert!(bread.is_some() && carrot.is_some(), "both have a picture");
        assert_ne!(bread, carrot);
        let player = eat(&mut app, BREAD_ID, 0);
        app.world_mut().entity_mut(player).insert(Eating {
            slot: 0,
            id: CARROT_ID.to_owned(),
            ticks: 0,
        });
        app.update();
        let mut food = app
            .world_mut()
            .query_filtered::<&ImageNode, With<EatingFood>>();
        let picture = food
            .single(app.world())
            .map(|p| p.image.clone())
            .unwrap_or_default();
        assert_eq!(
            Some(picture),
            carrot,
            "{SPEC}: the food being eaten is shown, also when the player goes on to the next item"
        );
    }

    #[test]
    fn food_without_a_picture_shows_no_picture() {
        let mut app = app_in_the_world(Duration::ZERO);
        eat(&mut app, "wanderlands:no_such_food", 0);
        let mut food = app
            .world_mut()
            .query_filtered::<&Visibility, With<EatingFood>>();
        let shown: Vec<Visibility> = food.iter(app.world()).copied().collect();
        assert_eq!(
            shown,
            vec![Visibility::Hidden],
            "no spec says what an item without a picture shows here; ours shows nothing"
        );
    }

    #[test]
    fn the_view_sits_at_the_bottom_middle_above_the_bars_and_the_bubbles() {
        let mut app = app_in_the_world(Duration::ZERO);
        let mut views = app.world_mut().query_filtered::<&Node, With<EatingView>>();
        let view: Vec<Node> = views.iter(app.world()).cloned().collect();
        assert_eq!(view.len(), 1, "one view");
        assert_eq!(view[0].position_type, PositionType::Absolute);
        // The health and hunger bars sit above the hotbar, and the row of air
        // bubbles sits above the hunger bar; the view covers neither.
        let bars_and_bubbles = HOTBAR_TOP + ABOVE_HOTBAR + 2.0 * (BAR_ICON_SIZE + ICON_GAP);
        assert!(
            pixels(view[0].bottom) >= bars_and_bubbles,
            "{SPEC}: at the bottom of the view; specification/PLAYER.md: the bubbles sit just above the hunger bar, and the view leaves them and the bars free"
        );
        assert_eq!(view[0].width, percent(100));
        assert_eq!(view[0].justify_content, JustifyContent::Center);
    }

    #[test]
    fn the_food_rises_and_comes_back_within_one_bite() {
        let mut app = app_in_the_world(Duration::ZERO);
        eat(&mut app, BREAD_ID, 0);
        let mut tops = Vec::new();
        for ticks in 0..=BITE_TICKS {
            set_ticks(&mut app, ticks);
            tops.push(food_top(&mut app));
        }
        let last = tops.len() - 1;
        assert!(
            tops[1..last].iter().all(|top| *top < tops[0]),
            "{SPEC}: the food moves up and down; it is above where the bite began in between: {tops:?}"
        );
        assert_eq!(
            tops[last], tops[0],
            "back where it began when the next bite begins: {tops:?}"
        );
    }

    #[test]
    fn the_food_keeps_moving_between_two_ticks() {
        let mut app = app_in_the_world(Duration::ZERO);
        eat(&mut app, BREAD_ID, 0);
        let before = food_top(&mut app);
        let tick = app.world().resource::<Time<Fixed>>().timestep();
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .accumulate_overstep(tick / 2);
        app.update();
        assert!(
            food_top(&mut app) < before,
            "{SPEC}: the food moves up and down; {NO_SPEC} for how it moves between ticks"
        );
    }

    #[test]
    fn a_bite_sends_crumbs_flying_from_the_food() {
        let mut app = app_in_the_world(FRAME);
        eat(&mut app, BREAD_ID, 0);
        bite(&mut app);
        let first = crumb_middles(&mut app);
        assert!(!first.is_empty(), "{SPEC}: crumbs fly from the food");
        for _ in 0..3 {
            app.update();
        }
        let later = crumb_middles(&mut app);
        assert_eq!(later.len(), first.len(), "none is gone yet");
        for (before, after) in first.iter().zip(&later) {
            assert!(
                before.distance(*after) > 1.0,
                "{SPEC}: crumbs fly from the food; {NO_SPEC} for how far: {before} {after}"
            );
        }
    }

    #[test]
    fn crumbs_start_at_the_top_of_the_food_where_it_is() {
        let mut app = app_in_the_world(Duration::ZERO);
        // Half a bite in, the food is at its highest.
        eat(&mut app, BREAD_ID, BITE_TICKS / 2);
        let top = food_top(&mut app);
        bite(&mut app);
        let middles = crumb_middles(&mut app);
        assert!(!middles.is_empty(), "there are crumbs");
        assert!(
            middles.iter().all(|m| m.y == top),
            "{SPEC}: crumbs fly from the food; they start at its top: {top} {middles:?}"
        );
    }

    #[test]
    fn crumbs_fly_up_from_the_food() {
        let mut app = app_in_the_world(FRAME);
        eat(&mut app, BREAD_ID, 0);
        bite(&mut app);
        let start = crumb_middles(&mut app);
        app.update();
        let next = crumb_middles(&mut app);
        assert!(
            start.iter().zip(&next).all(|(a, b)| b.y < a.y),
            "{SPEC}: crumbs fly from the food; {NO_SPEC} for up: {start:?} {next:?}"
        );
    }

    #[test]
    fn crumbs_are_gone_after_a_while() {
        let mut app = app_in_the_world(FRAME);
        eat(&mut app, BREAD_ID, 0);
        bite(&mut app);
        assert!(!crumb_middles(&mut app).is_empty(), "there are crumbs");
        // One second of frames.
        for _ in 0..(1.0 / FRAME.as_secs_f32()).ceil() as usize {
            app.update();
        }
        assert!(
            crumb_middles(&mut app).is_empty(),
            "{SPEC}: crumbs fly from the food; {NO_SPEC} for how long they last"
        );
    }

    #[test]
    fn no_crumbs_appear_without_a_bite() {
        let mut app = app_in_the_world(FRAME);
        eat(&mut app, BREAD_ID, 0);
        for ticks in 1..10 {
            set_ticks(&mut app, ticks);
        }
        assert!(
            crumb_middles(&mut app).is_empty(),
            "{SPEC}: the crumbs come from the bites, which sound while the player eats"
        );
    }

    #[test]
    fn crumbs_of_food_without_a_picture_have_a_fixed_colour() {
        let mut app = app_in_the_world(FRAME);
        eat(&mut app, "wanderlands:no_such_food", 0);
        bite(&mut app);
        let colors = crumb_colors(&mut app);
        assert!(!colors.is_empty(), "there are crumbs");
        assert!(
            colors.iter().all(|c| c.with_alpha(1.0) == CRUMB_COLOR),
            "{NO_SPEC}: a fixed crumb colour when the picture gives none"
        );
    }

    #[test]
    fn crumbs_take_the_colours_of_the_food_picture() {
        let mut app = app_in_the_world(FRAME);
        eat(&mut app, BREAD_ID, 0);
        let picture = picture_of(&mut app, BREAD_ID).unwrap_or_default();
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let mut allowed = Vec::new();
        if let Some(mut image) = images.get_mut(&picture) {
            for y in 0..image.height() {
                for x in 0..image.width() {
                    if let Ok(color) = image.get_color_at(x, y)
                        && color.alpha() > 0.0
                    {
                        allowed.push(color.to_srgba().with_alpha(1.0));
                    }
                }
            }
            // Once the picture is on the graphics card, the main world's copy
            // has no pixels any more.
            image.data = None;
        }
        assert!(!allowed.is_empty(), "the picture has pixels to take");
        bite(&mut app);
        let colors = crumb_colors(&mut app);
        assert!(!colors.is_empty(), "there are crumbs");
        assert!(
            colors
                .iter()
                .all(|c| allowed.contains(&c.to_srgba().with_alpha(1.0))),
            "{NO_SPEC}: the colours of crumbs come from the picture's visible pixels"
        );
    }

    #[test]
    fn the_ring_is_empty_when_eating_starts() {
        let mut app = app_in_the_world(Duration::ZERO);
        eat(&mut app, BREAD_ID, 0);
        assert!(
            lit_segments(&mut app).is_empty(),
            "{SPEC}: the ring shows how far the eating has come; none at 0 ticks"
        );
    }

    #[test]
    fn the_ring_is_empty_again_for_the_next_item() {
        let mut app = app_in_the_world(Duration::ZERO);
        eat(&mut app, BREAD_ID, 0);
        set_ticks(&mut app, EATING_TICKS - 1);
        set_ticks(&mut app, 0);
        assert!(
            lit_segments(&mut app).is_empty(),
            "{SPEC}: eating starts again with the next item, the ring empty again"
        );
    }

    #[test]
    fn the_ring_shows_how_far_the_eating_has_come() {
        // Relation: segment i is lit when i is less than the ticks eaten, so
        // the lit ones are the first ones and their number is the ticks.
        let mut app = app_in_the_world(Duration::ZERO);
        eat(&mut app, BREAD_ID, 0);
        for ticks in [1, EATING_TICKS / 2, EATING_TICKS - 1] {
            set_ticks(&mut app, ticks);
            assert_eq!(
                lit_segments(&mut app),
                (0..ticks).collect::<Vec<u32>>(),
                "{SPEC}: the ring shows how far the eating has come, at {ticks} ticks"
            );
        }
    }

    #[test]
    fn the_ring_has_a_segment_for_every_tick_of_eating() {
        let mut app = app_in_the_world(Duration::ZERO);
        let mut segments = app.world_mut().query::<&RingSegment>();
        assert_eq!(
            segments.iter(app.world()).count(),
            EATING_TICKS as usize,
            "{SPEC}: a ring that shows how far the eating has come, one step for each tick"
        );
    }
}

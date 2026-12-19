//! The row of air bubbles of the heads-up display: 10 bubbles just above the
//! hunger bar that show the player's air (`specification/PLAYER.md`, Air;
//! `specification/FLUIDS.md`, Air under water; `game-mechanics/PLAYER.md`,
//! Player: falls, air and drowning).
//!
//! Each bubble stands for a tenth of full air and is shown while any part of
//! its tenth is left, so the count rounds up and there are no half bubbles.
//! The row fills from the left, so the rightmost bubble that is left goes
//! first. A bubble that is used up shows the burst picture for 0.25 seconds
//! and is then gone, leaving a gap; a bubble that comes back grows from small
//! to full size over 0.25 seconds. A bubble that comes back during its burst
//! grows at once, and one used up while it grows bursts at once. The row is
//! shown while air is not full, and once air is full again until the last
//! bubble has finished growing.
//!
//! The burst and the growth are counted in game ticks, so they hold while
//! the game is paused, as the spec asks of the burst.

use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::assets::lookup::AssetLookup;
use crate::player::air::{FULL_AIR, PlayerAir};
use crate::player::movement::Body;
use crate::tick::TICKS_PER_SECOND;

use super::hotbar::{HOTBAR_TOP, HOTBAR_WIDTH};
use super::vitals::{ABOVE_HOTBAR, ICON_GAP, ICON_SIZE};

/// How many bubbles the row has (`game-mechanics/PLAYER.md`).
const BUBBLES: u32 = 10;
/// How long a used-up bubble shows the burst, and how long a returning
/// bubble takes to grow: 0.25 seconds each (`game-mechanics/PLAYER.md`).
const BURST_TICKS: u32 = TICKS_PER_SECOND as u32 / 4;
const GROW_TICKS: u32 = TICKS_PER_SECOND as u32 / 4;
const _: () = assert!(4 * BURST_TICKS == TICKS_PER_SECOND as u32);
/// The gap between the row and the hunger bar below it, in logical pixels.
/// Placeholder: no spec gives it.
const ABOVE_HUNGER: f32 = ICON_GAP;

const BUBBLE_PICTURE: &str = "wanderlands:ui/air_bubble";
const BURST_PICTURE: &str = "wanderlands:ui/air_bubble_burst";

/// How many bubbles `units` of air give: one for each tenth of full air that
/// any part of is left, so the count rounds up.
fn bubbles_left(units: u32) -> u32 {
    (units.min(FULL_AIR) * BUBBLES).div_ceil(FULL_AIR)
}

/// What one bubble of the row is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bubble {
    /// Its share of air is there, and it is shown at full size.
    Full,
    /// It was used up and shows the burst: the tick of its burst, from 1 to
    /// [`BURST_TICKS`].
    Burst(u32),
    /// It was used up and its burst is over: a gap.
    Gone,
    /// It came back and grows: the tick of its growth, from 1 to
    /// [`GROW_TICKS`].
    Growing(u32),
}

impl Bubble {
    /// A bubble with nothing to show of a change: full when its share is
    /// there, gone when it is not.
    fn settled(there: bool) -> Self {
        if there { Self::Full } else { Self::Gone }
    }

    /// The bubble one tick later, when its share of air is `there` or not at
    /// that tick.
    fn next(self, there: bool) -> Self {
        match (self, there) {
            (Self::Full, true) => Self::Full,
            (Self::Growing(tick), true) if tick < GROW_TICKS => Self::Growing(tick + 1),
            (Self::Growing(_), true) => Self::Full,
            (Self::Burst(_) | Self::Gone, true) => Self::Growing(1),
            (Self::Gone, false) => Self::Gone,
            (Self::Burst(tick), false) if tick < BURST_TICKS => Self::Burst(tick + 1),
            (Self::Burst(_), false) => Self::Gone,
            (Self::Full | Self::Growing(_), false) => Self::Burst(1),
        }
    }

    /// The edge of the bubble as a share of a full bubble's edge. A growing
    /// bubble gets bigger with every tick and reaches full size the tick
    /// after its growth: 0.25 seconds after it came back.
    fn size(self) -> f32 {
        match self {
            Self::Growing(tick) => tick as f32 / (GROW_TICKS + 1) as f32,
            Self::Full | Self::Burst(_) | Self::Gone => 1.0,
        }
    }
}

/// The row of bubbles: shown or hidden as a whole.
#[derive(Component, Debug)]
pub struct AirRow;

/// One bubble of the row: its place, counted from the left, what it is doing
/// (`None` until the first tick in the world) and what its picture shows.
#[derive(Component, Debug)]
pub struct AirBubble {
    pub index: u32,
    pub state: Option<Bubble>,
    shown: Option<Bubble>,
}

/// The two pictures of a bubble, made when the row is spawned.
#[derive(Resource, Default)]
struct BubblePictures {
    bubble: Handle<Image>,
    burst: Handle<Image>,
}

/// The row of air bubbles above the hunger bar.
pub struct AirBubblesPlugin;

impl Plugin for AirBubblesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BubblePictures>()
            .add_systems(OnEnter(AppState::InGame), spawn_row)
            // After `FixedUpdate`, where the air runs down and refills
            // (`player::air::breathe`): the bubbles show this tick's air.
            .add_systems(FixedPostUpdate, step_bubbles.run_if(playing))
            .add_systems(
                Update,
                (show_bubbles, show_row).run_if(in_state(AppState::InGame)),
            );
    }
}

/// Spawns the row just above the hunger bar: as wide as the hotbar, with
/// the bubbles at its right end, so that each bubble sits over the hunger
/// icon of the same place. It goes when the player leaves the world.
fn spawn_row(
    mut commands: Commands,
    mut pictures: ResMut<BubblePictures>,
    images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
) {
    if let (Some(mut images), Some(lookup)) = (images, lookup) {
        pictures.bubble = images.add(lookup.texture(BUBBLE_PICTURE));
        pictures.burst = images.add(lookup.texture(BURST_PICTURE));
    }
    commands
        .spawn((
            AirRow,
            DespawnOnExit(AppState::InGame),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(HOTBAR_TOP + ABOVE_HOTBAR + ICON_SIZE + ABOVE_HUNGER),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: px(HOTBAR_WIDTH),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    column_gap: px(ICON_GAP),
                    ..default()
                })
                .with_children(|bubbles| {
                    for index in 0..BUBBLES {
                        // The slot keeps its place when its bubble is
                        // gone, and holds a growing bubble in its middle.
                        bubbles
                            .spawn(Node {
                                width: px(ICON_SIZE),
                                height: px(ICON_SIZE),
                                flex_shrink: 0.0,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|slot| {
                                slot.spawn((
                                    AirBubble {
                                        index,
                                        state: None,
                                        shown: None,
                                    },
                                    ImageNode::default(),
                                    Visibility::Hidden,
                                    Node {
                                        width: percent(100),
                                        height: percent(100),
                                        ..default()
                                    },
                                ));
                            });
                    }
                });
            });
        });
}

/// Moves every bubble on by one tick of the player's air. On the first tick
/// in the world the bubbles take the air as it is, with no burst or growth.
fn step_bubbles(players: Query<&PlayerAir, With<Body>>, mut bubbles: Query<&mut AirBubble>) {
    let Some(air) = players.iter().next() else {
        return;
    };
    let left = bubbles_left(air.units);
    for mut bubble in &mut bubbles {
        let there = bubble.index < left;
        bubble.state = Some(match bubble.state {
            None => Bubble::settled(there),
            Some(state) => state.next(there),
        });
    }
}

/// Gives each bubble the picture and the size of what it is doing. A
/// bubble changes only when what it does changes.
fn show_bubbles(
    pictures: Res<BubblePictures>,
    mut bubbles: Query<(&mut AirBubble, &mut ImageNode, &mut Node, &mut Visibility)>,
) {
    for (mut bubble, mut image, mut node, mut visibility) in &mut bubbles {
        if bubble.shown == bubble.state {
            continue;
        }
        bubble.shown = bubble.state;
        let Some(state) = bubble.state else {
            continue;
        };
        *visibility = if state == Bubble::Gone {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        image.image = match state {
            Bubble::Burst(_) => pictures.burst.clone(),
            Bubble::Full | Bubble::Growing(_) | Bubble::Gone => pictures.bubble.clone(),
        };
        node.width = percent(100.0 * state.size());
        node.height = percent(100.0 * state.size());
    }
}

/// Shows the row while air is not full or a bubble is not yet shown full
/// (it bursts, grows, or is a gap whose share of air is back and has not
/// started to grow), and hides it otherwise.
fn show_row(
    players: Query<&PlayerAir, With<Body>>,
    bubbles: Query<&AirBubble>,
    mut rows: Query<&mut Visibility, With<AirRow>>,
) {
    let air_not_full = players
        .iter()
        .next()
        .is_some_and(|air| air.units < FULL_AIR);
    let unsettled = bubbles
        .iter()
        .any(|bubble| bubble.state.is_some_and(|state| state != Bubble::Full));
    let wanted = if air_not_full || unsettled {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut rows {
        visibility.set_if_neq(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use bevy::app::FixedMain;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A tenth of full air: what one bubble stands for.
    const TENTH: u32 = FULL_AIR / BUBBLES;

    /// An app in a world whose player has `units` of air. Time never moves
    /// on by itself: [`tick`] runs each tick.
    fn app_with_air(units: u32) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .insert_resource(Assets::<Image>::default())
            .init_resource::<AssetLookup>()
            .add_plugins(AirBubblesPlugin);
        app.world_mut()
            .spawn((Body::at(Vec3::ZERO, 0.0), PlayerAir { units, ..default() }));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        tick(&mut app);
        app
    }

    /// One game tick, then a frame that shows it.
    fn tick(app: &mut App) {
        app.world_mut().run_schedule(FixedMain);
        app.update();
    }

    fn set_air(app: &mut App, units: u32) {
        let mut air = app.world_mut().query::<&mut PlayerAir>();
        for mut air in air.iter_mut(app.world_mut()) {
            air.units = units;
        }
    }

    fn set_paused(app: &mut App, paused: bool) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(if paused {
                PauseState::Paused
            } else {
                PauseState::Playing
            });
        app.update();
    }

    /// What each bubble is doing, from the left.
    fn states(app: &mut App) -> Vec<Option<Bubble>> {
        let mut bubbles = app.world_mut().query::<&AirBubble>();
        let mut found: Vec<(u32, Option<Bubble>)> = bubbles
            .iter(app.world())
            .map(|bubble| (bubble.index, bubble.state))
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, state)| state).collect()
    }

    /// The picture, the visibility and the width of the bubble at `index`.
    fn bubble_at(app: &mut App, index: u32) -> (Handle<Image>, Visibility, Val) {
        let mut bubbles = app
            .world_mut()
            .query::<(&AirBubble, &ImageNode, &Visibility, &Node)>();
        bubbles
            .iter(app.world())
            .find(|(bubble, ..)| bubble.index == index)
            .map(|(_, image, visibility, node)| (image.image.clone(), *visibility, node.width))
            .unwrap_or_default()
    }

    fn row_visibility(app: &mut App) -> Vec<Visibility> {
        let mut rows = app
            .world_mut()
            .query_filtered::<&Visibility, With<AirRow>>();
        rows.iter(app.world()).copied().collect()
    }

    /// `full` bubbles from the left that are full, then the rest as `rest`.
    fn row(full: u32, rest: Bubble) -> Vec<Option<Bubble>> {
        (0..BUBBLES)
            .map(|index| Some(if index < full { Bubble::Full } else { rest }))
            .collect()
    }

    #[test]
    fn a_bubble_goes_in_the_tick_the_air_runs_out() {
        // specification/PLAYER.md: the last bubble goes at the moment air is
        // empty. The air runs down in `FixedUpdate` (`player::air::breathe`),
        // with no order to the bubbles, so they must read it after every
        // system of that schedule: here the air runs out as late as it can.
        fn run_out(mut players: Query<&mut PlayerAir>) {
            for mut air in &mut players {
                air.units = 0;
            }
        }
        let mut app = app_with_air(1);
        app.add_systems(FixedUpdate, run_out.after(step_bubbles));
        tick(&mut app);
        assert_eq!(states(&mut app)[0], Some(Bubble::Burst(1)));
    }

    #[test]
    fn the_count_of_bubbles_rounds_up_to_whole_tenths_of_full_air() {
        // game-mechanics/PLAYER.md: each bubble stands for a tenth of full
        // air, counted rounding up. Checked against a plain reference for
        // every amount of air.
        for units in 0..=FULL_AIR {
            let reference = (units as f64 * BUBBLES as f64 / FULL_AIR as f64).ceil() as u32;
            assert_eq!(bubbles_left(units), reference, "{units} units of air");
        }
    }

    #[test]
    fn the_last_bubble_goes_at_the_moment_air_is_empty() {
        // game-mechanics/PLAYER.md: a bubble is shown while any part of its
        // tenth is left.
        assert_eq!(bubbles_left(1), 1, "the last unit of air keeps a bubble");
        assert_eq!(bubbles_left(0), 0, "empty air keeps none");
    }

    #[test]
    fn the_rightmost_bubble_that_is_left_goes_first() {
        // game-mechanics/PLAYER.md: bubbles fill from the left, the rightmost
        // bubble that is left goes first.
        let mut app = app_with_air(FULL_AIR);
        set_air(&mut app, FULL_AIR - 1);
        tick(&mut app);
        assert_eq!(
            states(&mut app),
            row(10, Bubble::Full),
            "a part of the tenth is left"
        );
        set_air(&mut app, 9 * TENTH);
        tick(&mut app);
        let mut expected = row(9, Bubble::Full);
        expected[9] = Some(Bubble::Burst(1));
        assert_eq!(states(&mut app), expected);
    }

    #[test]
    fn a_used_up_bubble_shows_the_burst_for_a_quarter_second_then_is_gone() {
        // game-mechanics/PLAYER.md: the burst shows for 0.25 seconds, 5 ticks
        // of 0.05 seconds, and the bubble is then gone.
        let mut bubble = Bubble::Full;
        for tick in 1..=5 {
            bubble = bubble.next(false);
            assert!(
                matches!(bubble, Bubble::Burst(_)),
                "tick {tick}: {bubble:?}"
            );
        }
        assert_eq!(bubble.next(false), Bubble::Gone, "the burst is over");
    }

    #[test]
    fn a_bursting_bubble_shows_the_burst_picture() {
        // game-mechanics/PLAYER.md: a used-up bubble shows a burst picture.
        let mut app = app_with_air(FULL_AIR);
        set_air(&mut app, 9 * TENTH);
        tick(&mut app);
        let pictures = app.world().resource::<BubblePictures>();
        let (burst, full) = (pictures.burst.clone(), pictures.bubble.clone());
        assert_ne!(burst, full, "the two pictures differ");
        assert_eq!(bubble_at(&mut app, 9).0, burst, "the used-up bubble");
        assert_eq!(bubble_at(&mut app, 8).0, full, "a bubble that is left");
    }

    #[test]
    fn a_gone_bubble_leaves_a_gap_and_the_others_keep_their_places() {
        // game-mechanics/PLAYER.md: the bubble is gone, leaving a gap; the
        // bubbles that are left keep their places.
        let mut app = app_with_air(9 * TENTH);
        assert_eq!(bubble_at(&mut app, 9).1, Visibility::Hidden, "the gap");
        let mut slots = app
            .world_mut()
            .query_filtered::<&ChildOf, With<AirBubble>>();
        let slots: Vec<Entity> = slots.iter(app.world()).map(ChildOf::parent).collect();
        assert_eq!(slots.len(), 10, "every place keeps its slot");
        for slot in slots {
            let node = app.world().get::<Node>(slot);
            assert_eq!(node.map(|node| node.width), Some(px(ICON_SIZE)));
            assert_eq!(node.map(|node| node.display), Some(Display::Flex));
        }
    }

    #[test]
    fn the_burst_holds_while_the_game_is_paused() {
        // game-mechanics/PLAYER.md: the 0.25 seconds pass with the game;
        // while the game is paused, the burst holds.
        let mut app = app_with_air(FULL_AIR);
        set_air(&mut app, 9 * TENTH);
        tick(&mut app);
        set_paused(&mut app, true);
        for _ in 0..2 * BURST_TICKS {
            tick(&mut app);
        }
        assert_eq!(states(&mut app)[9], Some(Bubble::Burst(1)), "paused");
        set_paused(&mut app, false);
        tick(&mut app);
        assert_eq!(states(&mut app)[9], Some(Bubble::Burst(2)), "playing again");
    }

    #[test]
    fn a_returning_bubble_grows_from_small_to_full_size_over_a_quarter_second() {
        // game-mechanics/PLAYER.md: a returning bubble grows from small to
        // full size over 0.25 seconds, 5 ticks of 0.05 seconds.
        let mut bubble = Bubble::Gone;
        let mut last = 0.0;
        for tick in 1..=5 {
            bubble = bubble.next(true);
            assert!(bubble.size() > last, "tick {tick}: it grows");
            assert!(bubble.size() < 1.0, "tick {tick}: smaller than full size");
            last = bubble.size();
        }
        bubble = bubble.next(true);
        assert_eq!(
            bubble,
            Bubble::Full,
            "full size 0.25 seconds after it came back"
        );
        assert_eq!(bubble.size(), 1.0);
    }

    #[test]
    fn a_growing_bubble_is_drawn_smaller_than_a_full_one() {
        // game-mechanics/PLAYER.md: a returning bubble grows from small to
        // full size.
        let mut app = app_with_air(9 * TENTH);
        set_air(&mut app, FULL_AIR);
        tick(&mut app);
        let (_, visibility, width) = bubble_at(&mut app, 9);
        assert_eq!(visibility, Visibility::Inherited, "it is shown");
        assert!(
            matches!(width, Val::Percent(growing) if growing > 0.0 && growing < 100.0),
            "growing: {width:?}"
        );
        assert_eq!(bubble_at(&mut app, 8).2, percent(100), "a full bubble");
    }

    #[test]
    fn a_bubble_that_comes_back_during_its_burst_ends_the_burst_and_grows() {
        // game-mechanics/PLAYER.md: it ends the burst at once and grows like
        // any returning bubble.
        for tick in 1..=BURST_TICKS {
            assert_eq!(
                Bubble::Burst(tick).next(true),
                Bubble::Growing(1),
                "burst tick {tick}"
            );
        }
    }

    #[test]
    fn a_bubble_used_up_while_it_grows_bursts_at_once() {
        // game-mechanics/PLAYER.md: it stops growing and bursts at once.
        for tick in 1..=GROW_TICKS {
            assert_eq!(
                Bubble::Growing(tick).next(false),
                Bubble::Burst(1),
                "growth tick {tick}"
            );
        }
    }

    #[test]
    fn every_bubble_settles_within_a_quarter_second_of_a_change() {
        // game-mechanics/PLAYER.md: a burst and a growth each last 0.25
        // seconds, so from any state a bubble whose share stays as it is
        // ends full or gone within 5 more ticks.
        let states = (1..=BURST_TICKS)
            .map(Bubble::Burst)
            .chain((1..=GROW_TICKS).map(Bubble::Growing))
            .chain([Bubble::Full, Bubble::Gone]);
        for start in states {
            for there in [true, false] {
                let mut bubble = start;
                for _ in 0..=BURST_TICKS.max(GROW_TICKS) {
                    bubble = bubble.next(there);
                }
                assert_eq!(
                    bubble,
                    Bubble::settled(there),
                    "from {start:?}, there: {there}"
                );
            }
        }
    }

    #[test]
    fn full_air_hides_the_row() {
        // specification/PLAYER.md: the row is shown only while air is not
        // full.
        let mut app = app_with_air(FULL_AIR);
        assert_eq!(row_visibility(&mut app), [Visibility::Hidden]);
    }

    #[test]
    fn air_that_is_not_full_shows_the_row() {
        // specification/PLAYER.md: the row is shown while air is not full,
        // also when every bubble is still there.
        let mut app = app_with_air(FULL_AIR - 1);
        assert_eq!(row_visibility(&mut app), [Visibility::Inherited]);
    }

    #[test]
    fn once_air_is_full_the_row_hides_when_the_last_bubble_has_grown() {
        // game-mechanics/PLAYER.md: when air is full again, the row hides
        // once the last bubble has finished growing.
        let mut app = app_with_air(9 * TENTH);
        set_air(&mut app, FULL_AIR);
        for tick_of_growth in 1..=GROW_TICKS {
            tick(&mut app);
            assert_eq!(
                row_visibility(&mut app),
                [Visibility::Inherited],
                "growth tick {tick_of_growth}"
            );
        }
        tick(&mut app);
        assert_eq!(row_visibility(&mut app), [Visibility::Hidden], "grown");
    }

    #[test]
    fn the_row_stays_while_the_returning_bubbles_have_not_grown() {
        // specification/PLAYER.md: once air is full again, the row hides
        // only when the last returning bubble has finished growing. Air that
        // is set full between two ticks (the return from the death screen)
        // leaves every bubble gone until the next tick.
        let mut app = app_with_air(0);
        set_air(&mut app, FULL_AIR);
        app.update();
        assert_eq!(row_visibility(&mut app), [Visibility::Inherited]);
    }

    #[test]
    fn a_world_entered_with_air_shows_it_without_bursts() {
        // No spec covers the first look of the row. Our choice: a world
        // entered with part of its air shows the bubbles it has and gaps,
        // since no bubble was used up in front of the player.
        let mut app = app_with_air(5 * TENTH);
        assert_eq!(states(&mut app), row(5, Bubble::Gone));
    }

    #[test]
    fn the_row_sits_just_above_the_hunger_bar() {
        // specification/PLAYER.md: just above the hunger bar, which is one
        // row of icons above the hotbar, at the right end of a row as wide
        // as the hotbar (crate::hud::vitals).
        let mut app = app_with_air(FULL_AIR);
        let mut roots = app.world_mut().query_filtered::<&Node, With<AirRow>>();
        let bottoms: Vec<Val> = roots.iter(app.world()).map(|node| node.bottom).collect();
        let hunger_top = HOTBAR_TOP + ABOVE_HOTBAR + ICON_SIZE;
        assert!(
            matches!(bottoms[..], [Val::Px(_)]),
            "one row, placed in pixels: {bottoms:?}"
        );
        let [Val::Px(bottom)] = bottoms[..] else {
            return;
        };
        assert!(bottom >= hunger_top, "above the hunger bar");
        assert!(
            bottom < hunger_top + ICON_SIZE,
            "less than an icon's height away"
        );
        let mut rows = app.world_mut().query::<&Node>();
        let right_ends = rows
            .iter(app.world())
            .filter(|node| {
                node.width == px(HOTBAR_WIDTH) && node.justify_content == JustifyContent::FlexEnd
            })
            .count();
        assert_eq!(
            right_ends, 1,
            "the bubbles sit at the right end, over the hunger bar"
        );
    }

    #[test]
    fn the_row_goes_when_the_player_leaves_the_world() {
        let mut app = app_with_air(FULL_AIR);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let mut bubbles = app.world_mut().query::<&AirBubble>();
        assert_eq!(bubbles.iter(app.world()).count(), 0);
        let mut rows = app.world_mut().query::<&AirRow>();
        assert_eq!(rows.iter(app.world()).count(), 0);
    }
}

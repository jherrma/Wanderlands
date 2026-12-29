//! The air bar of the heads-up display: a status bar ([`super::status_bar`])
//! of 10 segments just above the hunger bar that shows the player's air
//! (`specification/PLAYER.md`, Air; `specification/FLUIDS.md`, Air under
//! water; `game-mechanics/PLAYER.md`, Player: falls, air and drowning). It
//! shows no number.
//!
//! Each segment stands for a tenth of full air and is filled while any part of
//! its tenth is left, so the count rounds up and there are no half-filled
//! segments. The bar fills from the left, so the rightmost filled segment
//! empties first. A segment that is used up shows a burst for 0.25 seconds and
//! is then empty; one that comes back grows from small to full size over 0.25
//! seconds. A segment that comes back during its burst grows at once, and one
//! used up while it grows bursts at once. The bar is shown while air is not
//! full, and once air is full again until the last segment has finished
//! filling.
//!
//! The burst and the growth are counted in game ticks, so they hold while
//! the game is paused, as the spec asks of the burst.

use bevy::prelude::*;

use crate::app_state::{AppState, moves_on};
use crate::assets::lookup::AssetLookup;
use crate::player::air::{FULL_AIR, PlayerAir};
use crate::player::local::LocalPlayer;
use crate::tick::TICKS_PER_SECOND;

use crate::theme::{Paint, Tint, visible_if};

use super::HudPart;
use super::hotbar::HotbarGroup;
use super::status_bar::{
    ABOVE_HOTBAR, ABOVE_HUNGER, SEGMENTS, STATUS_HEIGHT, STATUS_ICON, SegmentFill,
    row_above_hotbar, spawn_status_bar, status_picture,
};

/// How long a used-up segment shows the burst, and how long a returning one
/// takes to grow: 0.25 seconds each (`game-mechanics/PLAYER.md`).
const BURST_TICKS: u32 = TICKS_PER_SECOND as u32 / 4;
const GROW_TICKS: u32 = TICKS_PER_SECOND as u32 / 4;
const _: () = assert!(4 * BURST_TICKS == TICKS_PER_SECOND as u32);

const AIR_ICON: &str = "wanderlands:ui/air";
const BURST_PICTURE: &str = "wanderlands:ui/air_burst";

/// How many segments `units` of air give: one for each tenth of full air that
/// any part of is left, so the count rounds up.
fn segments_left(units: u32) -> u32 {
    (units.min(FULL_AIR) * SEGMENTS).div_ceil(FULL_AIR)
}

/// What one segment of the row is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Share {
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

impl Share {
    /// A segment with nothing to show of a change: full when its share is
    /// there, gone when it is not.
    fn settled(there: bool) -> Self {
        if there { Self::Full } else { Self::Gone }
    }

    /// The segment one tick later, when its share of air is `there` or not at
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

    /// The size of the filled part as a share of the whole segment. A growing
    /// segment gets bigger with every tick and reaches full size the tick
    /// after its growth: 0.25 seconds after it came back.
    fn size(self) -> f32 {
        match self {
            Self::Growing(tick) => tick as f32 / (GROW_TICKS + 1) as f32,
            Self::Full => 1.0,
            Self::Burst(_) | Self::Gone => 0.0,
        }
    }
}

/// The air bar: shown or hidden as a whole.
#[derive(Component, Debug)]
pub struct AirBar;

/// One segment of the bar: its place, counted from the left, what it is doing
/// (`None` until the first tick in the world) and what it shows.
#[derive(Component, Debug)]
pub struct AirSegment {
    pub index: u32,
    pub state: Option<Share>,
    shown: Option<Share>,
}

/// The picture of the burst over a segment, its child.
#[derive(Component, Debug)]
struct AirBurst;

/// The air bar above the hunger bar.
pub struct AirBarPlugin;

impl Plugin for AirBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_row)
            // After `FixedUpdate`, where the air runs down and refills
            // (`player::air::breathe`): the bar shows this tick's air.
            .add_systems(FixedPostUpdate, step_segments.run_if(moves_on))
            .add_systems(
                Update,
                (show_segments, show_row).run_if(in_state(AppState::InGame)),
            );
    }
}

/// Spawns the bar just above the hunger bar, over the right half of the
/// hotbar. It goes when the player leaves the world.
fn spawn_row(
    mut commands: Commands,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
) {
    let mut picture = |name| status_picture(name, images.as_deref_mut(), lookup.as_deref());
    let (icon, burst) = (picture(AIR_ICON), picture(BURST_PICTURE));
    commands
        .spawn((
            HudPart,
            HotbarGroup,
            AirBar,
            DespawnOnExit(AppState::InGame),
            Visibility::Hidden,
            // Below the hunger bar, so that its shadow does not lie on it.
            ZIndex(-2),
            Node {
                justify_content: JustifyContent::FlexEnd,
                ..row_above_hotbar(ABOVE_HOTBAR + STATUS_HEIGHT + ABOVE_HUNGER)
            },
        ))
        .with_children(|row| {
            spawn_status_bar(row, (), icon, Paint::Air, |segment, index| {
                segment
                    .insert(AirSegment {
                        index,
                        state: None,
                        shown: None,
                    })
                    .with_child(burst_picture(burst.clone()));
            });
        });
}

/// The burst, over the middle of its segment and hidden until it bursts.
fn burst_picture(picture: Handle<Image>) -> impl Bundle {
    (
        AirBurst,
        ImageNode::new(picture),
        Tint(Paint::Air),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(STATUS_ICON),
            height: px(STATUS_ICON),
            margin: UiRect {
                left: px(-STATUS_ICON / 2.0),
                top: px(-STATUS_ICON / 2.0),
                ..default()
            },
            ..default()
        },
    )
}

/// Moves every segment on by one tick of the player's air. On the first tick
/// in the world the segments take the air as it is, with no burst or growth.
fn step_segments(
    players: Query<&PlayerAir, With<LocalPlayer>>,
    mut segments: Query<&mut AirSegment>,
) {
    let Some(air) = players.iter().next() else {
        return;
    };
    let left = segments_left(air.units);
    for mut segment in &mut segments {
        let there = segment.index < left;
        segment.state = Some(match segment.state {
            None => Share::settled(there),
            Some(state) => state.next(there),
        });
    }
}

/// Shows on each segment what it is doing. A segment changes only when what
/// it does changes.
fn show_segments(
    mut segments: Query<(&mut AirSegment, &Children)>,
    mut fills: Query<&mut Node, With<SegmentFill>>,
    mut bursts: Query<&mut Visibility, With<AirBurst>>,
) {
    for (mut segment, children) in &mut segments {
        if segment.shown == segment.state {
            continue;
        }
        segment.shown = segment.state;
        let Some(state) = segment.state else {
            continue;
        };
        for child in children {
            if let Ok(mut fill) = fills.get_mut(*child) {
                fill.width = percent(100.0 * state.size());
                fill.height = percent(100.0 * state.size());
                // It grows from the middle of the segment.
                fill.margin = UiRect::horizontal(auto());
            }
            if let Ok(mut burst) = bursts.get_mut(*child) {
                *burst = visible_if(matches!(state, Share::Burst(_)));
            }
        }
    }
}

/// Shows the row while air is not full or a segment is not yet shown full
/// (it bursts, grows, or is a gap whose share of air is back and has not
/// started to grow), and hides it otherwise.
fn show_row(
    players: Query<&PlayerAir, With<LocalPlayer>>,
    segments: Query<&AirSegment>,
    mut rows: Query<&mut Visibility, With<AirBar>>,
) {
    let air_not_full = players
        .iter()
        .next()
        .is_some_and(|air| air.units < FULL_AIR);
    let unsettled = segments
        .iter()
        .any(|segment| segment.state.is_some_and(|state| state != Share::Full));
    let wanted = visible_if(air_not_full || unsettled);
    for mut visibility in &mut rows {
        visibility.set_if_neq(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{PauseState, SharedWorld};
    use crate::player::movement::Body;
    use bevy::app::FixedMain;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    /// A tenth of full air: what one segment stands for.
    const TENTH: u32 = FULL_AIR / SEGMENTS;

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
            .add_plugins(AirBarPlugin);
        app.world_mut().spawn((
            LocalPlayer,
            Body::at(Vec3::ZERO, 0.0),
            PlayerAir { units, ..default() },
        ));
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

    /// What each segment is doing, from the left.
    fn states(app: &mut App) -> Vec<Option<Share>> {
        let mut segments = app.world_mut().query::<&AirSegment>();
        let mut found: Vec<(u32, Option<Share>)> = segments
            .iter(app.world())
            .map(|segment| (segment.index, segment.state))
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, state)| state).collect()
    }

    fn row_visibility(app: &mut App) -> Vec<Visibility> {
        let mut rows = app
            .world_mut()
            .query_filtered::<&Visibility, With<AirBar>>();
        rows.iter(app.world()).copied().collect()
    }

    /// `full` segments from the left that are full, then the rest as `rest`.
    fn row(full: u32, rest: Share) -> Vec<Option<Share>> {
        (0..SEGMENTS)
            .map(|index| Some(if index < full { Share::Full } else { rest }))
            .collect()
    }

    // specification/MULTIPLAYER.md, Playing together: each player has their own air,
    // also in the world of another.
    #[test]
    fn the_bar_follows_the_air_of_a_guest() {
        let mut app = app_with_air(FULL_AIR);
        app.insert_resource(SharedWorld::Visited);
        set_air(&mut app, FULL_AIR - 2 * TENTH);
        (0..40).for_each(|_| tick(&mut app));
        assert_eq!(states(&mut app), row(SEGMENTS - 2, Share::Gone));
    }

    #[test]
    fn the_count_of_segments_rounds_up_to_whole_tenths_of_full_air() {
        // game-mechanics/PLAYER.md: each segment stands for a tenth of full
        // air, counted rounding up. Checked against a plain reference for
        // every amount of air.
        for units in 0..=FULL_AIR {
            let reference = (units as f64 * SEGMENTS as f64 / FULL_AIR as f64).ceil() as u32;
            assert_eq!(segments_left(units), reference, "{units} units of air");
        }
    }

    #[test]
    fn the_rightmost_segment_that_is_left_goes_first() {
        // game-mechanics/PLAYER.md: segments fill from the left, the rightmost
        // segment that is left goes first.
        let mut app = app_with_air(FULL_AIR);
        set_air(&mut app, FULL_AIR - 1);
        tick(&mut app);
        assert_eq!(
            states(&mut app),
            row(10, Share::Full),
            "a part of the tenth is left"
        );
        set_air(&mut app, 9 * TENTH);
        tick(&mut app);
        let mut expected = row(9, Share::Full);
        expected[9] = Some(Share::Burst(1));
        assert_eq!(states(&mut app), expected);
    }

    #[test]
    fn a_used_up_segment_shows_the_burst_for_a_quarter_second_then_is_gone() {
        // game-mechanics/PLAYER.md: the burst shows for 0.25 seconds, 5 ticks
        // of 0.05 seconds, and the segment is then gone.
        let mut segment = Share::Full;
        for tick in 1..=5 {
            segment = segment.next(false);
            assert!(
                matches!(segment, Share::Burst(_)),
                "tick {tick}: {segment:?}"
            );
        }
        assert_eq!(segment.next(false), Share::Gone, "the burst is over");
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
        assert_eq!(states(&mut app)[9], Some(Share::Burst(1)), "paused");
        set_paused(&mut app, false);
        tick(&mut app);
        assert_eq!(states(&mut app)[9], Some(Share::Burst(2)), "playing again");
    }

    #[test]
    fn a_returning_segment_grows_from_small_to_full_size_over_a_quarter_second() {
        // game-mechanics/PLAYER.md: a returning segment grows from small to
        // full size over 0.25 seconds, 5 ticks of 0.05 seconds.
        let mut segment = Share::Gone;
        let mut last = 0.0;
        for tick in 1..=5 {
            segment = segment.next(true);
            assert!(segment.size() > last, "tick {tick}: it grows");
            assert!(segment.size() < 1.0, "tick {tick}: smaller than full size");
            last = segment.size();
        }
        segment = segment.next(true);
        assert_eq!(
            segment,
            Share::Full,
            "full size 0.25 seconds after it came back"
        );
        assert_eq!(segment.size(), 1.0);
    }

    #[test]
    fn every_segment_settles_within_a_quarter_second_of_a_change() {
        // game-mechanics/PLAYER.md: a burst and a growth each last 0.25
        // seconds, so from any state a segment whose share stays as it is
        // ends full or gone within 5 more ticks.
        let states = (1..=BURST_TICKS)
            .map(Share::Burst)
            .chain((1..=GROW_TICKS).map(Share::Growing))
            .chain([Share::Full, Share::Gone]);
        for start in states {
            for there in [true, false] {
                let mut segment = start;
                for _ in 0..=BURST_TICKS.max(GROW_TICKS) {
                    segment = segment.next(there);
                }
                assert_eq!(
                    segment,
                    Share::settled(there),
                    "from {start:?}, there: {there}"
                );
            }
        }
    }

    #[test]
    fn air_that_is_not_full_shows_the_row() {
        // specification/PLAYER.md: the row is shown while air is not full,
        // also when every segment is still there.
        let mut app = app_with_air(FULL_AIR - 1);
        assert_eq!(row_visibility(&mut app), [Visibility::Inherited]);
    }

    #[test]
    fn once_air_is_full_the_row_hides_when_the_last_segment_has_grown() {
        // game-mechanics/PLAYER.md: when air is full again, the row hides
        // once the last segment has finished growing.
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
    fn the_air_bar_shows_no_number() {
        // specification/INTERFACE.md, Hotbar and status bars.
        let mut app = app_with_air(4 * TENTH);
        let mut texts = app.world_mut().query::<&Text>();
        assert_eq!(texts.iter(app.world()).count(), 0);
    }
}

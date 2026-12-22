//! The health bar and the hunger bar of the heads-up display: two status bars
//! ([`super::status_bar`]) just above the hotbar, health over its left half
//! and hunger over its right half. A segment stands for 2 points and is full,
//! half (1 point) or empty, and the points stand as a number at the right. A
//! hunger segment that has saturation on it gets a thicker yellow-brown border
//! and a soft warm-yellow glow; saturation is counted like hunger, 2 points to
//! a segment from the same end, and 1 point is enough for the border and the
//! glow. Both bars are shown in every game mode, creative included
//! (`specification/PLAYER.md`, Health and Hunger;
//! `specification/GAME-MODES.md`; `game-mechanics/PLAYER.md` and
//! `game-mechanics/FOOD.md` for the 20 points of each bar).
//!
//! Our own choice, which no spec states: health is rounded up to the next
//! whole point before it is shown, so a living player never sees an empty
//! bar.

use bevy::prelude::*;
use bevy::ui::BoxShadow;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::combat::damage::Health;
use crate::player::hunger::PlayerHunger;
use crate::player::movement::Body;

use crate::theme::Paint;

use super::HudPart;
use super::status_bar::{
    ABOVE_HOTBAR, SEGMENT_CORNER, SegmentFill, fill_corners, row_above_hotbar, spawn_status_bar,
    status_picture,
};

/// How many points one segment stands for.
const POINTS_PER_SEGMENT: u32 = 2;
/// The border of a segment with saturation on it, half of it over the segment
/// and half around it, and the glow: its colour, how far it reaches
/// past the segment and how soft its edge is. Our choice within the spec's
/// "thicker yellow-brown border and a soft warm-yellow glow"; no spec gives
/// them.
const BORDER_COLOR: Color = Color::srgb(0.55, 0.36, 0.04);
const BORDER: f32 = 2.0;
const GLOW_COLOR: Color = Color::srgba(1.0, 0.8, 0.2, 0.9);
const GLOW_SPREAD: f32 = 1.0;
const GLOW_BLUR: f32 = 3.0;

/// Which bar a segment belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vital {
    Health,
    Hunger,
}

/// How much of a segment is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    Full,
    Half,
    Empty,
}

impl Fill {
    /// How much of the segment at `index` (counted from the left) is filled
    /// when the bar holds `points`.
    fn of_segment(index: usize, points: u32) -> Self {
        let left = points.saturating_sub(index as u32 * POINTS_PER_SEGMENT);
        match left {
            0 => Self::Empty,
            1 => Self::Half,
            _ => Self::Full,
        }
    }
}

/// What a segment shows: how much of it is filled, and whether it has the
/// saturation border and glow (only hunger segments ever have them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fill: Fill,
    pub saturated: bool,
}

/// One of the two bars.
#[derive(Component, Debug)]
pub struct VitalBar(pub Vital);

/// One segment of a bar: the place it has in its row, and what it shows now
/// (`None` until the first time).
#[derive(Component, Debug)]
pub struct VitalSegment {
    pub vital: Vital,
    pub index: usize,
    pub shown: Option<Look>,
}

/// The border of a segment with saturation on it, a child of the segment.
#[derive(Component, Debug)]
struct SaturationBorder;

/// The border of a segment, hidden until there is saturation on it.
fn saturation_border() -> impl Bundle {
    let around = px(-BORDER / 2.0);
    (
        SaturationBorder,
        Visibility::Hidden,
        BorderColor::all(BORDER_COLOR),
        Node {
            position_type: PositionType::Absolute,
            left: around,
            right: around,
            top: around,
            bottom: around,
            border: UiRect::all(px(BORDER)),
            border_radius: BorderRadius::all(px(SEGMENT_CORNER + BORDER / 2.0)),
            ..default()
        },
    )
}

/// The points at the right end of a bar, as a number.
#[derive(Component, Debug)]
pub struct VitalNumber(pub Vital);

/// The health bar and the hunger bar of the heads-up display.
pub struct VitalsPlugin;

impl Plugin for VitalsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_vitals)
            .add_systems(Update, show_vitals.run_if(in_state(AppState::InGame)));
    }
}

/// Spawns the two bars above the hotbar: a row as wide as the hotbar with
/// the health bar at its left end and the hunger bar at its right end. They
/// go when the player leaves the world.
fn spawn_vitals(
    mut commands: Commands,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
) {
    commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            HudPart,
            // Below the hotbar, so that the bars' shadows do not lie on it.
            ZIndex(-1),
            Node {
                justify_content: JustifyContent::SpaceBetween,
                ..row_above_hotbar(ABOVE_HOTBAR)
            },
        ))
        .with_children(|row| {
            for (vital, icon, colour) in [
                (Vital::Health, "wanderlands:ui/health", Paint::Danger),
                (Vital::Hunger, "wanderlands:ui/hunger", Paint::Warning),
            ] {
                spawn_status_bar(
                    row,
                    VitalBar(vital),
                    status_picture(icon, images.as_deref_mut(), lookup.as_deref()),
                    colour,
                    |segment, index| {
                        segment
                            .insert(VitalSegment {
                                vital,
                                index: index as usize,
                                shown: None,
                            })
                            .with_child(saturation_border());
                    },
                    Some(VitalNumber(vital)),
                );
            }
        });
}

/// Shows the player's health, hunger and saturation on the two bars. A
/// segment changes only when what it shows changes.
fn show_vitals(
    players: Query<(&Health, Option<&PlayerHunger>), With<Body>>,
    mut segments: Query<(Entity, &mut VitalSegment, &Children)>,
    mut fills: Query<&mut Node, With<SegmentFill>>,
    mut borders: Query<&mut Visibility, With<SaturationBorder>>,
    mut numbers: Query<(&VitalNumber, &mut Text)>,
    mut commands: Commands,
) {
    let Some((health, hunger)) = players.iter().next() else {
        return;
    };
    // Health can be part of a point. Our choice: round it up to the next
    // whole point, so that the bar is empty only when health is gone.
    let health_points = health.points.ceil().max(0.0) as u32;
    let saturation = hunger.map_or(0, |hunger| hunger.saturation);
    let points_of = |vital: Vital| match vital {
        Vital::Health => Some(health_points),
        Vital::Hunger => hunger.map(|hunger| hunger.points),
    };
    for (number, mut text) in &mut numbers {
        let points = points_of(number.0).map_or_else(String::new, |points| points.to_string());
        if text.0 != points {
            text.0 = points;
        }
    }
    for (entity, mut segment, children) in &mut segments {
        let Some(points) = points_of(segment.vital) else {
            continue;
        };
        let look = Look {
            fill: Fill::of_segment(segment.index, points),
            // Saturation is counted like hunger, so a segment that would be
            // at least half full of saturation has it on it.
            saturated: segment.vital == Vital::Hunger
                && Fill::of_segment(segment.index, saturation) != Fill::Empty,
        };
        if segment.shown == Some(look) {
            continue;
        }
        segment.shown = Some(look);
        for child in children {
            if let Ok(mut fill) = fills.get_mut(*child) {
                fill.width = percent(match look.fill {
                    Fill::Full => 100,
                    Fill::Half => 50,
                    Fill::Empty => 0,
                });
                fill.border_radius = fill_corners(look.fill != Fill::Half);
            }
            if let Ok(mut border) = borders.get_mut(*child) {
                *border = if look.saturated {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
        let mut segment = commands.entity(entity);
        if look.saturated {
            segment.insert(BoxShadow::new(
                GLOW_COLOR,
                Val::ZERO,
                Val::ZERO,
                px(GLOW_SPREAD),
                px(GLOW_BLUR),
            ));
        } else {
            segment.remove::<BoxShadow>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::GameMode;
    use crate::player::health::MAX_HEALTH;
    use bevy::state::app::StatesPlugin;

    /// The note for every hunger test: where the spec states how the hunger
    /// bar shows its points.
    const HUNGER_LAYOUT: &str = "specification/PLAYER.md, Hunger: each segment stands for 2 points of hunger, a half-filled segment for 1 point";

    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(Assets::<Image>::default())
            .init_resource::<AssetLookup>()
            .add_plugins(VitalsPlugin);
        app.world_mut().spawn((
            Body::at(Vec3::ZERO, 0.0),
            Health { points: MAX_HEALTH },
            PlayerHunger::default(),
        ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    fn set_health(app: &mut App, points: f32) {
        let mut health = app.world_mut().query::<&mut Health>();
        for mut health in health.iter_mut(app.world_mut()) {
            health.points = points;
        }
        app.update();
    }

    fn set_hunger(app: &mut App, points: u32) {
        let mut hunger = app.world_mut().query::<&mut PlayerHunger>();
        for mut hunger in hunger.iter_mut(app.world_mut()) {
            hunger.points = points;
        }
        app.update();
    }

    fn set_mode(app: &mut App, mode: GameMode) {
        app.insert_resource(mode);
        app.update();
    }

    /// What the segments of a bar show, from the left.
    fn shown(app: &mut App, vital: Vital) -> Vec<Option<Fill>> {
        let mut segments = app.world_mut().query::<&VitalSegment>();
        let mut found: Vec<(usize, Option<Fill>)> = segments
            .iter(app.world())
            .filter(|segment| segment.vital == vital)
            .map(|segment| (segment.index, segment.shown.map(|look| look.fill)))
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, fill)| fill).collect()
    }

    fn set_saturation(app: &mut App, saturation: u32) {
        let mut hunger = app.world_mut().query::<&mut PlayerHunger>();
        for mut hunger in hunger.iter_mut(app.world_mut()) {
            hunger.saturation = saturation;
        }
        app.update();
    }

    /// Which segments of a bar have the saturation border, from the left.
    fn bordered(app: &mut App, vital: Vital) -> Vec<bool> {
        let mut borders = app
            .world_mut()
            .query_filtered::<(&ChildOf, &Visibility), With<SaturationBorder>>();
        let mut found: Vec<(usize, bool)> = borders
            .iter(app.world())
            .filter_map(|(segment, visibility)| {
                let segment = app.world().get::<VitalSegment>(segment.parent())?;
                (segment.vital == vital)
                    .then_some((segment.index, *visibility != Visibility::Hidden))
            })
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, bordered)| bordered).collect()
    }

    /// Which segments of a bar glow, from the left.
    fn glowing(app: &mut App, vital: Vital) -> Vec<bool> {
        let mut segments = app
            .world_mut()
            .query::<(&VitalSegment, Option<&BoxShadow>)>();
        let mut found: Vec<(usize, bool)> = segments
            .iter(app.world())
            .filter(|(segment, _)| segment.vital == vital)
            .map(|(segment, glow)| (segment.index, glow.is_some()))
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, glows)| glows).collect()
    }

    /// The first `bordered` segments of 10 have the border, the rest not.
    fn border(bordered: usize) -> Vec<bool> {
        (0..10).map(|index| index < bordered).collect()
    }

    /// A bar of 10 segments with `full` full ones, then `half` half ones (0 or
    /// 1), then empty ones.
    fn bar(full: usize, half: usize) -> Vec<Option<Fill>> {
        (0..10)
            .map(|index| {
                Some(if index < full {
                    Fill::Full
                } else if index < full + half {
                    Fill::Half
                } else {
                    Fill::Empty
                })
            })
            .collect()
    }

    fn visibility_of(app: &mut App, vital: Vital) -> Vec<Visibility> {
        let mut bars = app.world_mut().query::<(&VitalBar, &Visibility)>();
        bars.iter(app.world())
            .filter(|(bar, _)| bar.0 == vital)
            .map(|(_, visibility)| *visibility)
            .collect()
    }

    #[test]
    fn the_hud_of_play_shows_health_hunger_and_the_hotbar_for_a_player_in_a_world() {
        // The smoke test of the whole heads-up display, with every part of
        // it added as the game adds it. specification/PLAYER.md, Health and
        // Hunger: both bars are on screen during play, a segment
        // stands for 2 points and a half-filled one for 1 point.
        // specification/ITEMS.md and game-mechanics/MISC.md: the hotbar is
        // always on screen during play and has 9 slots.
        use crate::app_state::{InGameOverlay, PauseState};
        use crate::hud::slots::SlotView;
        use crate::inventory::{Inventory, Slot};
        use crate::player::air::PlayerAir;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(Assets::<Image>::default())
            .init_resource::<AssetLookup>()
            .insert_resource(Inventory::default())
            .add_plugins(crate::hud::HudPlugin);
        app.world_mut().spawn((
            Body::at(Vec3::ZERO, 0.0),
            Health { points: 14.0 },
            PlayerHunger {
                points: 9,
                ..default()
            },
            PlayerAir::default(),
        ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        assert_eq!(
            shown(&mut app, Vital::Health),
            bar(7, 0),
            "14 points of health are 7 segments"
        );
        assert_eq!(shown(&mut app, Vital::Hunger), bar(4, 1), "{HUNGER_LAYOUT}");
        for vital in [Vital::Health, Vital::Hunger] {
            assert_eq!(
                visibility_of(&mut app, vital),
                [Visibility::Inherited],
                "the {vital:?} bar is on screen"
            );
        }
        let mut views = app.world_mut().query::<&SlotView>();
        let hotbar = views
            .iter(app.world())
            .filter(|view| matches!(view.0, Slot::Hotbar(_)))
            .count();
        assert_eq!(hotbar, 9, "the hotbar shows its 9 slots");
    }

    #[test]
    fn an_odd_health_shows_one_half_segment() {
        // specification/PLAYER.md: a half-filled segment is 1 point.
        // 7 points: 3 segments and a half.
        let mut app = app_in_the_world();
        set_health(&mut app, 7.0);
        assert_eq!(shown(&mut app, Vital::Health), bar(3, 1));
    }

    #[test]
    fn an_odd_hunger_shows_one_half_segment() {
        let mut app = app_in_the_world();
        set_hunger(&mut app, 9);
        assert_eq!(shown(&mut app, Vital::Hunger), bar(4, 1), "{HUNGER_LAYOUT}");
    }

    /// The note for every saturation test: where the spec states how
    /// saturation is shown.
    const SATURATION_LAYOUT: &str = "specification/PLAYER.md, Hunger: a segment with saturation on it gets a thicker yellow-brown border, 2 points of saturation to a segment, counted from the same end as hunger, and 1 point is enough";

    #[test]
    fn a_segment_with_1_point_of_saturation_has_the_border_too() {
        let mut app = app_in_the_world();
        set_saturation(&mut app, 7);
        assert_eq!(
            bordered(&mut app, Vital::Hunger),
            border(4),
            "{SATURATION_LAYOUT}"
        );
    }

    /// The note for every glow test: where the spec states the glow.
    const GLOW: &str = "specification/PLAYER.md, Hunger: a segment with saturation on it gets a soft warm-yellow glow, on exactly the segments that have the border, 1 point of saturation included";

    #[test]
    fn the_glow_follows_a_change_of_saturation_at_once() {
        // specification/PLAYER.md: the bars show the current values, so a
        // segment that loses its saturation loses its glow too.
        let mut app = app_in_the_world();
        set_saturation(&mut app, 10);
        set_saturation(&mut app, 2);
        assert_eq!(glowing(&mut app, Vital::Hunger), border(1), "{GLOW}");
    }

    #[test]
    fn both_bars_are_shown_in_survival() {
        let mut app = app_in_the_world();
        set_mode(&mut app, GameMode::Survival);
        assert_eq!(
            visibility_of(&mut app, Vital::Health),
            [Visibility::Inherited]
        );
        assert_eq!(
            visibility_of(&mut app, Vital::Hunger),
            [Visibility::Inherited]
        );
    }

    #[test]
    fn in_creative_the_hunger_bar_is_shown_as_in_survival() {
        // specification/GAME-MODES.md: the hunger bar and the health bar are
        // both shown, as in survival.
        let mut app = app_in_the_world();
        set_mode(&mut app, GameMode::Creative);
        assert_eq!(
            visibility_of(&mut app, Vital::Hunger),
            [Visibility::Inherited]
        );
        assert_eq!(
            shown(&mut app, Vital::Hunger),
            bar(10, 0),
            "{HUNGER_LAYOUT}"
        );
    }

    #[test]
    fn each_bar_shows_its_points_as_a_number() {
        // specification/PLAYER.md, Health and Hunger: the bar shows the points
        // as a number at its right end.
        let mut app = app_in_the_world();
        set_health(&mut app, 7.0);
        set_hunger(&mut app, 13);
        let mut numbers = app.world_mut().query::<(&VitalNumber, &Text)>();
        for (number, text) in numbers.iter(app.world()) {
            let points = match number.0 {
                Vital::Health => "7",
                Vital::Hunger => "13",
            };
            assert_eq!(text.0, points, "{:?}", number.0);
        }
        assert_eq!(numbers.iter(app.world()).count(), 2);
    }
}

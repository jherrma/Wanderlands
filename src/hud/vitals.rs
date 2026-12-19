//! The health bar and the hunger bar of the heads-up display: two rows of
//! 10 icons just above the hotbar, health over its left half and hunger over
//! its right half. An icon stands for 2 points and is full, half (1 point)
//! or empty. A hunger icon that has saturation on it gets a thicker
//! yellow-brown border and a soft warm-yellow glow; saturation is counted
//! like hunger, 2 points to an icon from the same end, and 1 point is enough
//! for the border and the glow. Both bars
//! are shown in every game mode, creative included
//! (`specification/PLAYER.md`, Health and Hunger;
//! `specification/GAME-MODES.md`; `game-mechanics/PLAYER.md` and
//! `game-mechanics/FOOD.md` for the 20 points of each bar).
//!
//! Our own choice, which no spec states: health is rounded up to the next
//! whole point before it is shown, so a living player never sees an empty
//! bar.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::ui::BoxShadow;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::combat::damage::Health;
use crate::player::health::MAX_HEALTH;
use crate::player::hunger::PlayerHunger;
use crate::player::movement::Body;

use super::hotbar::{HOTBAR_TOP, HOTBAR_WIDTH};

/// How many points one icon stands for, and how many icons a bar has.
const POINTS_PER_ICON: u32 = 2;
const ICONS: usize = (MAX_HEALTH as u32 / POINTS_PER_ICON) as usize;
/// The edge of an icon on screen, in logical pixels: one logical pixel for
/// each of its 16 pixels.
pub(super) const ICON_SIZE: f32 = 16.0;
/// The gap between two icons, and the gap between the bars and the hotbar.
/// Placeholders: no spec gives them.
pub(super) const ICON_GAP: f32 = 1.0;
pub(super) const ABOVE_HOTBAR: f32 = 4.0;
/// The glow around a hunger icon with saturation on it: its colour, how far
/// it reaches past the icon and how soft its edge is, in logical pixels.
/// Our choice within the spec's "soft warm-yellow glow"; no spec gives them.
const GLOW_COLOR: Color = Color::srgba(1.0, 0.8, 0.2, 0.9);
const GLOW_SPREAD: f32 = 1.0;
const GLOW_BLUR: f32 = 6.0;

/// Which bar an icon belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vital {
    Health,
    Hunger,
}

/// How much of an icon is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    Full,
    Half,
    Empty,
}

impl Fill {
    /// How much of the icon at `index` (counted from the left) is filled
    /// when the bar holds `points`.
    fn of_icon(index: usize, points: u32) -> Self {
        let left = points.saturating_sub(index as u32 * POINTS_PER_ICON);
        match left {
            0 => Self::Empty,
            1 => Self::Half,
            _ => Self::Full,
        }
    }
}

/// What an icon shows: how much of it is filled, and whether it has the
/// saturation border (only hunger icons ever have it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fill: Fill,
    pub saturated: bool,
}

impl Vital {
    /// The logical name of the picture of an icon of this bar.
    fn texture(self, look: Look) -> &'static str {
        match (self, look.fill, look.saturated) {
            (Self::Health, Fill::Full, _) => "wanderlands:ui/heart_full",
            (Self::Health, Fill::Half, _) => "wanderlands:ui/heart_half",
            (Self::Health, Fill::Empty, _) => "wanderlands:ui/heart_empty",
            (Self::Hunger, Fill::Full, false) => "wanderlands:ui/hunger_full",
            (Self::Hunger, Fill::Half, false) => "wanderlands:ui/hunger_half",
            (Self::Hunger, Fill::Empty, false) => "wanderlands:ui/hunger_empty",
            (Self::Hunger, Fill::Full, true) => "wanderlands:ui/hunger_full_saturated",
            (Self::Hunger, Fill::Half, true) => "wanderlands:ui/hunger_half_saturated",
            (Self::Hunger, Fill::Empty, true) => "wanderlands:ui/hunger_empty_saturated",
        }
    }
}

/// The row of icons of one bar.
#[derive(Component, Debug)]
pub struct VitalBar(pub Vital);

/// One icon of a bar: the place it has in its row, and what it shows now
/// (`None` until the first time).
#[derive(Component, Debug)]
pub struct VitalIcon {
    pub vital: Vital,
    pub index: usize,
    pub shown: Option<Look>,
}

/// The pictures of the icons, each made once.
#[derive(Resource, Default)]
struct VitalPictures(HashMap<&'static str, Handle<Image>>);

impl VitalPictures {
    fn picture(
        &mut self,
        name: &'static str,
        images: Option<&mut Assets<Image>>,
        lookup: Option<&AssetLookup>,
    ) -> Option<Handle<Image>> {
        if let Some(known) = self.0.get(name) {
            return Some(known.clone());
        }
        let (images, lookup) = (images?, lookup?);
        let picture = images.add(lookup.texture(name));
        self.0.insert(name, picture.clone());
        Some(picture)
    }
}

/// The health bar and the hunger bar of the heads-up display.
pub struct VitalsPlugin;

impl Plugin for VitalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VitalPictures>()
            .add_systems(OnEnter(AppState::InGame), spawn_vitals)
            .add_systems(Update, show_vitals.run_if(in_state(AppState::InGame)));
    }
}

/// Spawns the two bars above the hotbar: a row as wide as the hotbar with
/// the health bar at its left end and the hunger bar at its right end. They
/// go when the player leaves the world.
fn spawn_vitals(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(HOTBAR_TOP + ABOVE_HOTBAR),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: px(HOTBAR_WIDTH),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|row| {
                for vital in [Vital::Health, Vital::Hunger] {
                    row.spawn((
                        VitalBar(vital),
                        Node {
                            column_gap: px(ICON_GAP),
                            ..default()
                        },
                    ))
                    .with_children(|bar| {
                        for index in 0..ICONS {
                            // The slot has the round edge that the glow
                            // follows and holds the picture, which stays
                            // square: a radius on the picture's own node
                            // would clip its corners.
                            bar.spawn(Node {
                                width: px(ICON_SIZE),
                                height: px(ICON_SIZE),
                                flex_shrink: 0.0,
                                border_radius: BorderRadius::MAX,
                                ..default()
                            })
                            .with_children(|slot| {
                                slot.spawn((
                                    VitalIcon {
                                        vital,
                                        index,
                                        shown: None,
                                    },
                                    ImageNode::default(),
                                    Node {
                                        width: percent(100),
                                        height: percent(100),
                                        ..default()
                                    },
                                ));
                            });
                        }
                    });
                }
            });
        });
}

/// Shows the player's health, hunger and saturation on the two bars. A
/// picture and its glow change only when what its icon shows changes.
fn show_vitals(
    players: Query<(&Health, Option<&PlayerHunger>), With<Body>>,
    mut pictures: ResMut<VitalPictures>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    mut icons: Query<(&ChildOf, &mut VitalIcon, &mut ImageNode)>,
    mut commands: Commands,
) {
    let Some((health, hunger)) = players.iter().next() else {
        return;
    };
    // Health can be part of a point. Our choice: round it up to the next
    // whole point, so that the bar is empty only when health is gone.
    let health_points = health.points.ceil().max(0.0) as u32;
    let hunger_points = hunger.map(|hunger| hunger.points);
    let saturation = hunger.map_or(0, |hunger| hunger.saturation);
    for (slot, mut icon, mut node) in &mut icons {
        let (points, saturated) = match icon.vital {
            Vital::Health => (Some(health_points), false),
            // Saturation is counted like hunger, so an icon that would be
            // at least half full of saturation has it on it.
            Vital::Hunger => (
                hunger_points,
                Fill::of_icon(icon.index, saturation) != Fill::Empty,
            ),
        };
        let Some(points) = points else {
            continue;
        };
        let look = Look {
            fill: Fill::of_icon(icon.index, points),
            saturated,
        };
        if icon.shown == Some(look) {
            continue;
        }
        icon.shown = Some(look);
        if look.saturated {
            commands.entity(slot.parent()).insert(BoxShadow::new(
                GLOW_COLOR,
                Val::ZERO,
                Val::ZERO,
                px(GLOW_SPREAD),
                px(GLOW_BLUR),
            ));
        } else {
            commands.entity(slot.parent()).remove::<BoxShadow>();
        }
        if let Some(picture) = pictures.picture(
            icon.vital.texture(look),
            images.as_deref_mut(),
            lookup.as_deref(),
        ) {
            node.image = picture;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::GameMode;
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The note for every hunger test: where the spec states how the hunger
    /// bar shows its points.
    const HUNGER_LAYOUT: &str = "specification/PLAYER.md, Hunger: each icon stands for 2 points of hunger, half an icon for 1 point";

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

    /// What the icons of a bar show, from the left.
    fn shown(app: &mut App, vital: Vital) -> Vec<Option<Fill>> {
        let mut icons = app.world_mut().query::<&VitalIcon>();
        let mut found: Vec<(usize, Option<Fill>)> = icons
            .iter(app.world())
            .filter(|icon| icon.vital == vital)
            .map(|icon| (icon.index, icon.shown.map(|look| look.fill)))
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

    /// Which icons of a bar have the saturation border, from the left.
    fn bordered(app: &mut App, vital: Vital) -> Vec<bool> {
        let mut icons = app.world_mut().query::<&VitalIcon>();
        let mut found: Vec<(usize, bool)> = icons
            .iter(app.world())
            .filter(|icon| icon.vital == vital)
            .map(|icon| (icon.index, icon.shown.is_some_and(|look| look.saturated)))
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, saturated)| saturated).collect()
    }

    /// Which icons of a bar glow, from the left.
    fn glowing(app: &mut App, vital: Vital) -> Vec<bool> {
        let mut icons = app.world_mut().query::<(&VitalIcon, &ChildOf)>();
        let mut found: Vec<(usize, bool)> = icons
            .iter(app.world())
            .filter(|(icon, _)| icon.vital == vital)
            .map(|(icon, slot)| {
                (
                    icon.index,
                    app.world().get::<BoxShadow>(slot.parent()).is_some(),
                )
            })
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, glows)| glows).collect()
    }

    /// The picture each icon of a bar shows, from the left.
    fn pictures_of(app: &mut App, vital: Vital) -> Vec<Handle<Image>> {
        let mut icons = app.world_mut().query::<(&VitalIcon, &ImageNode)>();
        let mut found: Vec<(usize, Handle<Image>)> = icons
            .iter(app.world())
            .filter(|(icon, _)| icon.vital == vital)
            .map(|(icon, node)| (icon.index, node.image.clone()))
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, image)| image).collect()
    }

    /// The first `bordered` icons of 10 have the border, the rest not.
    fn border(bordered: usize) -> Vec<bool> {
        (0..10).map(|index| index < bordered).collect()
    }

    /// A bar of 10 icons with `full` full ones, then `half` half ones (0 or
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
    fn full_health_shows_10_full_hearts() {
        // game-mechanics/PLAYER.md: the maximum is 20 points (10 hearts);
        // specification/PLAYER.md: a heart is 2 points.
        let mut app = app_in_the_world();
        assert_eq!(shown(&mut app, Vital::Health), bar(10, 0));
    }

    #[test]
    fn an_odd_health_shows_one_half_heart() {
        // specification/PLAYER.md: half a heart is 1 point. 7 points: 3
        // hearts and a half.
        let mut app = app_in_the_world();
        set_health(&mut app, 7.0);
        assert_eq!(shown(&mut app, Vital::Health), bar(3, 1));
    }

    #[test]
    fn lost_health_shows_empty_hearts() {
        // specification/PLAYER.md: a heart is 2 points. 6 points: 3 hearts.
        let mut app = app_in_the_world();
        set_health(&mut app, 6.0);
        assert_eq!(shown(&mut app, Vital::Health), bar(3, 0));
    }

    #[test]
    fn a_part_of_a_point_of_health_counts_as_the_whole_point() {
        // Our choice, no spec covers it: health is rounded up, so a living
        // player never sees an empty bar. 6.5 points shows as 7.
        let mut app = app_in_the_world();
        set_health(&mut app, 6.5);
        assert_eq!(shown(&mut app, Vital::Health), bar(3, 1));
    }

    #[test]
    fn health_of_zero_shows_only_empty_hearts() {
        // specification/PLAYER.md: when health runs out, the player dies;
        // an empty bar is health 0.
        let mut app = app_in_the_world();
        set_health(&mut app, 0.0);
        assert_eq!(shown(&mut app, Vital::Health), bar(0, 0));
    }

    #[test]
    fn a_full_hunger_bar_shows_10_full_icons() {
        // game-mechanics/FOOD.md: the hunger bar holds 20 points.
        let mut app = app_in_the_world();
        assert_eq!(
            shown(&mut app, Vital::Hunger),
            bar(10, 0),
            "{HUNGER_LAYOUT}"
        );
    }

    #[test]
    fn an_odd_hunger_shows_one_half_icon() {
        let mut app = app_in_the_world();
        set_hunger(&mut app, 9);
        assert_eq!(shown(&mut app, Vital::Hunger), bar(4, 1), "{HUNGER_LAYOUT}");
    }

    #[test]
    fn lost_hunger_shows_empty_icons() {
        let mut app = app_in_the_world();
        set_hunger(&mut app, 8);
        assert_eq!(shown(&mut app, Vital::Hunger), bar(4, 0), "{HUNGER_LAYOUT}");
    }

    #[test]
    fn the_health_bar_follows_a_change_of_health_at_once() {
        // specification/PLAYER.md: the bars are on screen during play and
        // show the current values.
        let mut app = app_in_the_world();
        set_health(&mut app, 20.0);
        set_health(&mut app, 5.0);
        assert_eq!(shown(&mut app, Vital::Health), bar(2, 1));
        set_health(&mut app, 12.0);
        assert_eq!(shown(&mut app, Vital::Health), bar(6, 0));
    }

    #[test]
    fn the_hunger_bar_follows_a_change_of_hunger_at_once() {
        let mut app = app_in_the_world();
        set_hunger(&mut app, 5);
        assert_eq!(shown(&mut app, Vital::Hunger), bar(2, 1), "{HUNGER_LAYOUT}");
        set_hunger(&mut app, 12);
        assert_eq!(shown(&mut app, Vital::Hunger), bar(6, 0), "{HUNGER_LAYOUT}");
    }

    #[test]
    fn a_change_of_health_leaves_the_hunger_bar_as_it_was() {
        let mut app = app_in_the_world();
        set_hunger(&mut app, 9);
        set_health(&mut app, 4.0);
        assert_eq!(shown(&mut app, Vital::Hunger), bar(4, 1), "{HUNGER_LAYOUT}");
    }

    #[test]
    fn icons_with_the_same_fill_share_a_picture_and_others_differ() {
        let mut app = app_in_the_world();
        set_health(&mut app, 7.0);
        let mut icons = app.world_mut().query::<(&VitalIcon, &ImageNode)>();
        let hearts: Vec<(Option<Fill>, Handle<Image>)> = icons
            .iter(app.world())
            .filter(|(icon, _)| icon.vital == Vital::Health)
            .map(|(icon, node)| (icon.shown.map(|look| look.fill), node.image.clone()))
            .collect();
        let picture_of = |fill: Fill| {
            hearts
                .iter()
                .filter(|(shown, _)| *shown == Some(fill))
                .map(|(_, image)| image.clone())
                .collect::<Vec<_>>()
        };
        let (full, half, empty) = (
            picture_of(Fill::Full),
            picture_of(Fill::Half),
            picture_of(Fill::Empty),
        );
        assert!(full.windows(2).all(|pair| pair[0] == pair[1]));
        assert!(full[0] != half[0], "a half heart looks unlike a full one");
        assert!(
            half[0] != empty[0],
            "an empty heart looks unlike a half one"
        );
        assert!(full[0] != empty[0]);
    }

    /// The note for every saturation test: where the spec states how
    /// saturation is shown.
    const SATURATION_LAYOUT: &str = "specification/PLAYER.md, Hunger: an icon with saturation on it gets a thicker yellow-brown border, 2 points of saturation to an icon, counted from the same end as hunger, and 1 point is enough";

    #[test]
    fn without_saturation_no_hunger_icon_has_the_border() {
        // game-mechanics/FOOD.md, Food: saturation: a new player starts with
        // saturation 0.
        let mut app = app_in_the_world();
        assert_eq!(
            bordered(&mut app, Vital::Hunger),
            border(0),
            "{SATURATION_LAYOUT}"
        );
    }

    #[test]
    fn each_2_points_of_saturation_give_one_hunger_icon_the_border() {
        let mut app = app_in_the_world();
        set_saturation(&mut app, 6);
        assert_eq!(
            bordered(&mut app, Vital::Hunger),
            border(3),
            "{SATURATION_LAYOUT}"
        );
    }

    #[test]
    fn an_icon_with_1_point_of_saturation_has_the_border_too() {
        let mut app = app_in_the_world();
        set_saturation(&mut app, 7);
        assert_eq!(
            bordered(&mut app, Vital::Hunger),
            border(4),
            "{SATURATION_LAYOUT}"
        );
    }

    #[test]
    fn full_saturation_gives_half_the_hunger_icons_the_border() {
        // game-mechanics/FOOD.md, Food: saturation: at most 10 points, half
        // the hunger bar.
        let mut app = app_in_the_world();
        set_saturation(&mut app, 10);
        assert_eq!(
            bordered(&mut app, Vital::Hunger),
            border(5),
            "{SATURATION_LAYOUT}"
        );
    }

    #[test]
    fn the_border_follows_a_change_of_saturation_at_once() {
        // specification/PLAYER.md: the bars show the current values.
        let mut app = app_in_the_world();
        set_saturation(&mut app, 10);
        set_saturation(&mut app, 2);
        assert_eq!(
            bordered(&mut app, Vital::Hunger),
            border(1),
            "{SATURATION_LAYOUT}"
        );
    }

    #[test]
    fn a_bordered_hunger_icon_looks_unlike_one_without_the_border() {
        // Full hunger, saturation 2: the first icon is full with the border,
        // the second full without it.
        let mut app = app_in_the_world();
        set_saturation(&mut app, 2);
        let pictures = pictures_of(&mut app, Vital::Hunger);
        assert!(
            pictures[0] != pictures[1],
            "{SATURATION_LAYOUT}: the border must show"
        );
    }

    /// The note for every glow test: where the spec states the glow.
    const GLOW: &str = "specification/PLAYER.md, Hunger: an icon with saturation on it gets a soft warm-yellow glow, on exactly the icons that have the border, 1 point of saturation included";

    #[test]
    fn exactly_the_bordered_hunger_icons_glow() {
        let mut app = app_in_the_world();
        set_saturation(&mut app, 7);
        assert_eq!(glowing(&mut app, Vital::Hunger), border(4), "{GLOW}");
    }

    #[test]
    fn without_saturation_no_hunger_icon_glows() {
        // game-mechanics/FOOD.md, Food: saturation: a new player starts with
        // saturation 0.
        let mut app = app_in_the_world();
        assert_eq!(glowing(&mut app, Vital::Hunger), border(0), "{GLOW}");
    }

    #[test]
    fn the_glow_follows_a_change_of_saturation_at_once() {
        // specification/PLAYER.md: the bars show the current values, so an
        // icon that loses its saturation loses its glow too.
        let mut app = app_in_the_world();
        set_saturation(&mut app, 10);
        set_saturation(&mut app, 2);
        assert_eq!(glowing(&mut app, Vital::Hunger), border(1), "{GLOW}");
    }

    #[test]
    fn the_glow_leaves_the_icon_pictures_square() {
        // specification/PLAYER.md, Hunger: the glow goes around the icon, and
        // the icon still shows its whole picture, the thicker border in its
        // corners included; a round edge on the picture would cut them off.
        let mut app = app_in_the_world();
        set_saturation(&mut app, 10);
        let mut icons = app.world_mut().query::<(&VitalIcon, &Node)>();
        let rounded: Vec<(Vital, usize)> = icons
            .iter(app.world())
            .filter(|(_, node)| node.border_radius != BorderRadius::DEFAULT)
            .map(|(icon, _)| (icon.vital, icon.index))
            .collect();
        assert_eq!(icons.iter(app.world()).count(), 2 * ICONS);
        assert_eq!(rounded, Vec::new(), "{GLOW}: these pictures are rounded");
    }

    #[test]
    fn saturation_makes_no_heart_glow() {
        let mut app = app_in_the_world();
        set_saturation(&mut app, 10);
        assert_eq!(glowing(&mut app, Vital::Health), border(0), "{GLOW}");
    }

    #[test]
    fn saturation_gives_no_heart_the_border() {
        let mut app = app_in_the_world();
        set_saturation(&mut app, 10);
        assert_eq!(
            bordered(&mut app, Vital::Health),
            border(0),
            "{SATURATION_LAYOUT}"
        );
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
    fn in_creative_the_health_bar_is_shown_as_in_survival() {
        // specification/GAME-MODES.md: the health bar is shown, as in
        // survival.
        let mut app = app_in_the_world();
        set_mode(&mut app, GameMode::Creative);
        assert_eq!(
            visibility_of(&mut app, Vital::Health),
            [Visibility::Inherited]
        );
        assert_eq!(shown(&mut app, Vital::Health), bar(10, 0));
    }

    #[test]
    fn the_bars_sit_above_the_hotbar() {
        // specification/PLAYER.md: just above the hotbar.
        let mut app = app_in_the_world();
        let mut roots = app
            .world_mut()
            .query_filtered::<&Node, (With<Children>, Without<ChildOf>)>();
        let bottoms: Vec<Val> = roots.iter(app.world()).map(|node| node.bottom).collect();
        assert_eq!(bottoms.len(), 1, "one root for the bars");
        let Val::Px(bottom) = bottoms[0] else {
            return;
        };
        assert!(bottom >= HOTBAR_TOP, "the bars start above the hotbar");
        assert!(
            bottom < HOTBAR_TOP + ICON_SIZE,
            "just above it, less than an icon's height away"
        );
    }

    #[test]
    fn health_is_over_the_left_half_of_the_hotbar_and_hunger_over_the_right_half() {
        // specification/PLAYER.md: health over the left half, hunger over
        // the right half, next to each other.
        let mut app = app_in_the_world();
        let mut rows = app
            .world_mut()
            .query_filtered::<(&Node, &Children), Without<VitalBar>>();
        let ends: Vec<(Val, Vec<Entity>)> = rows
            .iter(app.world())
            .filter(|(node, _)| node.justify_content == JustifyContent::SpaceBetween)
            .map(|(node, children)| (node.width, children.iter().collect()))
            .collect();
        assert_eq!(ends.len(), 1, "one row holds the two bars");
        assert_eq!(ends[0].0, px(HOTBAR_WIDTH), "as wide as the hotbar");
        let order: Vec<Vital> = ends[0]
            .1
            .iter()
            .filter_map(|bar| app.world().get::<VitalBar>(*bar).map(|bar| bar.0))
            .collect();
        assert_eq!(
            order,
            [Vital::Health, Vital::Hunger],
            "health left of hunger"
        );
        assert!(
            2.0 * (ICONS as f32 * ICON_SIZE + (ICONS - 1) as f32 * ICON_GAP) <= HOTBAR_WIDTH,
            "each bar fits in its half of the hotbar"
        );
    }

    #[test]
    fn the_bars_go_when_the_player_leaves_the_world() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let mut icons = app.world_mut().query::<&VitalIcon>();
        assert_eq!(icons.iter(app.world()).count(), 0);
        let mut bars = app.world_mut().query::<&VitalBar>();
        assert_eq!(bars.iter(app.world()).count(), 0);
    }
}

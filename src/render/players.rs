//! The look of the other players: each is drawn as the figure of the player,
//! between the last two ticks, turned the way they look. Arms and legs swing as
//! they walk, the head looks up and down, and the right hand holds the picture of
//! the item in hand. How far the limbs swing and how an item is held is in no spec
//! yet.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::ops;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::assets::lookup::AssetLookup;
use crate::creatures::health::Dying;
use crate::inventory::Inventory;
use crate::items::icons::icon_texture;
use crate::player::health::ShowsHurt;
use crate::player::local::LocalPlayer;
use crate::player::movement::{Body, HEIGHT, WALK_SPEED, WIDTH};
use crate::player::pointing::eye_and_view;
use crate::player::username::Username;
use crate::player::view::PreviousFeet;
use crate::tick::TICKS_PER_SECOND;

use super::block_light::CreatureMaterial;
use super::creatures::{Painted, ReadyModel, State, matte, put_on, ready, show, tipped};
use super::loose_light::LooseBlock;

const MODEL: &str = "wanderlands:model/creature/player";
/// How far arms and legs swing at a walk, in radians.
const SWING: f32 = 0.6;
/// How far the player gets while each leg goes once forwards and once back.
const STRIDE: f32 = 2.4;
/// Where the middle of the held picture is, from the shoulder of the right arm,
/// and how large it is, in blocks.
const HELD: Vec3 = Vec3::new(0.0, -0.45, -0.25);
const HELD_SIZE: f32 = 0.5;

/// A player who has their look.
#[derive(Component)]
pub(super) struct Figure {
    /// Where the feet were drawn last.
    feet: Vec3,
    /// How far they have walked, in blocks.
    walked: f32,
    /// How far the limbs swing now.
    swing: f32,
    /// What shows the item in hand, and the name of its picture there.
    held: Entity,
    shows: Option<String>,
}

/// A part of the figure of `player` that moves.
#[derive(Component)]
pub(super) struct Limb {
    player: Entity,
    /// Which way it swings, 0 for the head.
    swings: f32,
}

type Unseen = (With<Username>, Without<LocalPlayer>, Without<Figure>);

/// Gives every other player who has none their look.
pub(super) fn dress_players(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut model: Local<Option<ReadyModel>>,
    lookup: Res<AssetLookup>,
    players: Query<(Entity, &Body), Unseen>,
) {
    for (player, body) in &players {
        if model.is_none() {
            // Without a model there is nothing to see of a player but their name.
            let found = lookup.model(MODEL);
            *model = found.map(|it| ready(it, &mut meshes, &mut materials, &mut images));
        }
        // The picture is seen from the sides of the player, its right ahead.
        let place =
            Transform::from_translation(HELD).with_rotation(Quat::from_rotation_y(FRAC_PI_2));
        let held = commands
            .spawn((place, Visibility::default(), ChildOf(player)))
            .id();
        commands.entity(player).insert((
            Figure {
                feet: body.feet,
                walked: 0.0,
                swing: 0.0,
                held,
                shows: None,
            },
            stands(body, body.feet),
            Visibility::default(),
            lit(),
        ));
        for model in model.iter() {
            put_on(&mut commands, player, model, |part, name, _| {
                let swings = match name {
                    "arm_left" | "leg_right" => 1.0,
                    "arm_right" | "leg_left" => -1.0,
                    "head" => 0.0,
                    _ => return,
                };
                part.insert(Limb { player, swings });
                if name == "arm_right" {
                    part.add_child(held);
                }
            });
        }
    }
}

/// How the figure with `body` stands, or swims, with its feet drawn at `feet`: as
/// high as the body is.
fn stands(body: &Body, feet: Vec3) -> Transform {
    let place = Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(body.yaw));
    if body.swimming_pose {
        // It lies on its belly, its middle over its feet.
        let lies = Transform::from_xyz(0.0, body.height() / 2.0, 0.0)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
        return place * lies * Transform::from_xyz(0.0, -HEIGHT / 2.0, 0.0);
    }
    place.with_scale(Vec3::new(1.0, body.height() / HEIGHT, 1.0))
}

type Moving = (
    &'static Body,
    &'static PreviousFeet,
    Option<&'static Dying>,
    &'static mut Figure,
    &'static mut Transform,
);

/// Moves every figure to where the body is, and its limbs as it walks.
pub(super) fn move_players(
    time: Res<Time>,
    ticks: Res<Time<Fixed>>,
    mut players: Query<Moving, Without<Limb>>,
    mut limbs: Query<(&Limb, &mut Transform)>,
) {
    let fraction = ticks.overstep_fraction();
    for (body, previous, dying, mut figure, mut place) in &mut players {
        let feet = previous.0.lerp_monotonic(body.feet, fraction);
        figure.walked += feet.xz().distance(figure.feet.xz());
        figure.feet = feet;
        let pace = body.feet.xz().distance(previous.0.xz()) * TICKS_PER_SECOND as f32;
        let swing = SWING * (pace / WALK_SPEED).min(1.0);
        figure.swing += (swing - figure.swing) * (10.0 * time.delta_secs()).min(1.0);
        let stands = stands(body, feet);
        place.set_if_neq(match dying {
            Some(dying) => tipped(stands, WIDTH, dying, fraction),
            None => stands,
        });
    }
    for (limb, mut place) in &mut limbs {
        let Ok((body, _, _, figure, _)) = players.get(limb.player) else {
            continue;
        };
        let turned = if limb.swings == 0.0 {
            body.pitch
        } else {
            limb.swings * figure.swing * ops::sin(figure.walked / STRIDE * TAU)
        };
        let moved = place.with_rotation(Quat::from_rotation_x(turned));
        place.set_if_neq(moved);
    }
}

/// How far from another player's body somebody's eyes are still within their figure,
/// whose limbs swing out of it, in blocks.
const WITHIN: f32 = 0.2;

/// Whether `eyes` are within the figure of the player with `body`.
fn is_within(eyes: Vec3, body: &Body) -> bool {
    let from = eyes - body.feet;
    let beside = WIDTH / 2.0 + WITHIN;
    from.xz().abs().max_element() < beside && (0.0..body.height() + WITHIN).contains(&from.y)
}

type Shown = (
    Entity,
    &'static Body,
    &'static Figure,
    &'static ShowsHurt,
    Option<&'static Dying>,
    Option<&'static State>,
    &'static mut Visibility,
);

/// Tints the figure of each player who was hurt, as a creature is, but for what they
/// hold, and lets that of one who died fade away. Whoever stands in the same place, as
/// all do who come into a new world, does not see it from within.
pub(super) fn show_states(
    mut commands: Commands,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut players: Query<Shown>,
    children: Query<&Children>,
    mut parts: Query<Painted>,
    own: Query<&Body, With<LocalPlayer>>,
) {
    let eyes = own.iter().next().map(|own| eye_and_view(own).0);
    for (player, body, figure, hurt, dying, drawn, mut visibility) in &mut players {
        let gone = dying.is_some_and(|dying| dying.shows() == 0.0);
        let within = eyes.is_some_and(|eyes| is_within(eyes, body));
        visibility.set_if_neq(if gone || within {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        let state = (State::of(hurt.is_hurt(), dying), drawn);
        let all = children.iter_descendants(player);
        let parts = (&mut parts, all.filter(|part| *part != figure.held));
        show(&mut commands, &mut materials, player, state, parts);
    }
}

type Picture = (Mesh3d, MeshMaterial3d<CreatureMaterial>);

/// Shows what each player has in hand in the hand of their figure.
pub(super) fn show_held(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut pictures: Local<HashMap<String, Picture>>,
    lookup: Res<AssetLookup>,
    mut players: Query<(Entity, &Inventory, &mut Figure)>,
) {
    for (player, inventory, mut figure) in &mut players {
        let item = inventory.item_in_hand();
        let picture = item.and_then(|item| icon_texture(&item.id, &item.states));
        if picture == figure.shows {
            continue;
        }
        let mut held = commands.entity(figure.held);
        if let Some(name) = &picture {
            let picture = pictures.entry(name.clone()).or_insert_with(|| {
                let material = matte(StandardMaterial {
                    base_color_texture: Some(images.add(lookup.icon(name))),
                    alpha_mode: AlphaMode::Mask(0.5),
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                });
                let square = Rectangle::from_length(HELD_SIZE);
                (
                    Mesh3d(meshes.add(square)),
                    MeshMaterial3d(materials.add(material)),
                )
            });
            held.insert(picture.clone());
        } else {
            held.remove::<Picture>();
        }
        figure.shows = picture;
        // It gets the light of the place too.
        commands.entity(player).insert(lit());
    }
}

/// The figure shows the light of the place of its middle.
fn lit() -> LooseBlock {
    LooseBlock::with_middle(Vec3::Y * HEIGHT / 2.0)
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::assets::lookup::AssetSource;
    use crate::assets::model::tests::body_and_head;
    use crate::items::stack::ItemStack;
    use crate::tick::TICK;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<CreatureMaterial>()
            .init_resource::<AssetLookup>()
            .add_systems(
                Update,
                (dress_players, move_players, show_held, show_states).chain(),
            );
        app
    }

    /// Another player with the body `body`.
    fn other(app: &mut App, body: Body) -> Entity {
        let Some(name) = Username::new("Anna") else {
            unreachable!("it is a username");
        };
        let player = (name, body, PreviousFeet(body.feet));
        app.world_mut().spawn(player).id()
    }

    /// How the part `name` of the figure is turned.
    fn turn(app: &mut App, name: &str) -> Quat {
        let world = app.world_mut();
        let mut parts = world.query_filtered::<(&Name, &Transform), With<Limb>>();
        let part = parts.iter(world).find(|(part, _)| part.as_str() == name);
        part.map_or(Quat::NAN, |(_, place)| place.rotation)
    }

    /// The material of the picture in the hand of the figure of `player`.
    fn in_hand(app: &App, player: Entity) -> Option<AssetId<CreatureMaterial>> {
        let held = app.world().get::<Figure>(player)?.held;
        let picture = app.world().get::<MeshMaterial3d<CreatureMaterial>>(held)?;
        Some(picture.id())
    }

    // specification/MULTIPLAYER.md, Playing together: players see each other's
    // figure, movement and held item.
    #[test]
    fn another_player_is_seen_where_they_are_and_how_they_move() {
        let mut app = app();
        let feet = Vec3::new(3.0, 64.0, -2.0);
        let mut body = Body::at(feet, 1.0);
        body.pitch = 0.5;
        let player = other(&mut app, body);
        app.update();
        let place = app.world().get::<Transform>(player).copied();
        let facing = Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(1.0));
        assert_eq!(place, Some(facing));
        assert_eq!(turn(&mut app, "head"), Quat::from_rotation_x(0.5));
        assert_eq!(turn(&mut app, "leg_left"), Quat::IDENTITY, "it stands");

        app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK));
        for _ in 0..5 {
            let before = PreviousFeet(body.feet);
            body.feet.x += WALK_SPEED / TICKS_PER_SECOND as f32;
            app.world_mut().entity_mut(player).insert((before, body));
            app.update();
        }
        let (left, right) = (turn(&mut app, "leg_left"), turn(&mut app, "leg_right"));
        assert!(left.angle_between(Quat::IDENTITY) > 0.0, "it walks");
        assert!(
            left.dot(right.inverse()).abs() > 0.999_9,
            "one leg after the other"
        );

        body.swimming_pose = true;
        app.world_mut().entity_mut(player).insert(body);
        app.update();
        let head = app
            .world()
            .get::<Transform>(player)
            .map(|place| *place.up());
        assert!(head.is_some_and(|head| head.y.abs() < 0.001), "it lies");
    }

    // specification/MULTIPLAYER.md, Playing together: players see signs of others
    // being hurt.
    #[test]
    fn a_player_who_was_hurt_is_tinted_for_a_while() {
        let mut app = app();
        let player = other(&mut app, Body::at(Vec3::ZERO, 0.0));
        let colours = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            let mut parts = world.query::<&MeshMaterial3d<CreatureMaterial>>();
            let materials = world.resource::<Assets<CreatureMaterial>>();
            let looks = parts.iter(world).filter_map(|part| materials.get(&part.0));
            let colours = looks.map(|look| look.base.base_color.to_linear().to_f32_array());
            let mut colours: Vec<_> = colours.collect();
            colours.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            colours
        };
        let usual = colours(&mut app);
        assert!(!usual.is_empty());
        let mut told = |hurt| {
            app.world_mut()
                .entity_mut(player)
                .insert(ShowsHurt::told(hurt));
            colours(&mut app)
        };
        assert_ne!(told(true), usual);
        assert_eq!(told(false), usual);
    }

    // specification/MULTIPLAYER.md, Playing together: players see signs of others dying.
    #[test]
    fn a_player_who_died_falls_over_fades_away_and_stands_again_once_back() {
        let mut app = app();
        let player = other(&mut app, Body::at(Vec3::ZERO, 0.0));
        let look = |app: &mut App| {
            app.update();
            let (up, visibility) = (
                app.world().get::<Transform>(player).map(|it| it.up().y),
                app.world().get::<Visibility>(player).copied(),
            );
            (up.unwrap_or(f32::NAN), visibility)
        };
        let usual = look(&mut app);
        assert_eq!(usual, (1.0, Some(Visibility::Inherited)));
        let mut dying = Dying::half_gone();
        app.world_mut().entity_mut(player).insert(dying);
        let (up, visibility) = look(&mut app);
        assert!(up.abs() < 0.001, "they lie");
        assert_eq!(visibility, Some(Visibility::Inherited));
        (0..40).for_each(|_| dying.tick());
        app.world_mut().entity_mut(player).insert(dying);
        assert_eq!(look(&mut app).1, Some(Visibility::Hidden));
        app.world_mut().entity_mut(player).remove::<Dying>();
        assert_eq!(look(&mut app), usual);
    }

    // Issue #1402: a player who joins a new world stands where the others do.
    #[test]
    fn a_player_does_not_see_the_figure_they_stand_in() {
        let mut app = app();
        let player = other(&mut app, Body::at(Vec3::ZERO, 0.0));
        let own = app.world_mut().spawn(LocalPlayer).id();
        for (beside, seen) in [(0.0, false), (0.4, false), (1.0, true)] {
            let body = Body::at(Vec3::X * beside, 0.0);
            app.world_mut().entity_mut(own).insert(body);
            app.update();
            let visibility = app.world().get::<Visibility>(player);
            assert_eq!(visibility != Some(&Visibility::Hidden), seen, "{beside}");
        }
    }

    // It is the player who was hurt, not what they hold.
    #[test]
    fn what_a_hurt_player_holds_keeps_its_colours() {
        let mut app = app();
        let player = other(&mut app, Body::at(Vec3::ZERO, 0.0));
        let mut inventory = Inventory::default();
        inventory.add(&ItemStack::new("wanderlands:item:dirt", 1));
        app.world_mut().entity_mut(player).insert(inventory);
        app.update();
        let before = in_hand(&app, player);
        assert!(before.is_some());
        let hurt = ShowsHurt::told(true);
        app.world_mut().entity_mut(player).insert(hurt);
        app.update();
        app.update();
        assert!(app.world().get::<State>(player).is_some(), "it is tinted");
        assert_eq!(in_hand(&app, player), before);
    }

    /// A source whose figure of the player has no arms.
    struct NoArms;

    impl AssetSource for NoArms {
        fn label(&self) -> &str {
            "pack"
        }

        fn bytes(&self, name: &str) -> Option<&[u8]> {
            static MODEL_BYTES: LazyLock<Vec<u8>> = LazyLock::new(body_and_head);
            (name == MODEL).then_some(MODEL_BYTES.as_slice())
        }
    }

    #[test]
    fn an_item_goes_with_its_player_though_the_figure_has_no_arm() {
        let mut app = app();
        app.insert_resource(AssetLookup::new(vec![Box::new(NoArms)]));
        let player = other(&mut app, Body::at(Vec3::ZERO, 0.0));
        app.update();
        let held = app.world().get::<Figure>(player).map(|figure| figure.held);
        let Some(held) = held else {
            unreachable!("they have their figure");
        };
        app.world_mut().despawn(player);
        assert!(app.world().get_entity(held).is_err(), "gone with them");
    }

    #[test]
    fn another_player_has_in_hand_what_they_hold() {
        let mut app = app();
        let player = other(&mut app, Body::at(Vec3::ZERO, 0.0));
        app.update();
        assert_eq!(in_hand(&app, player), None);
        let mut shows = |item: Option<&str>| {
            let mut inventory = Inventory::default();
            if let Some(item) = item {
                inventory.add(&ItemStack::new(item, 1));
            }
            app.world_mut().entity_mut(player).insert(inventory);
            app.update();
            in_hand(&app, player)
        };
        let sand = shows(Some("wanderlands:item:sand"));
        let stick = shows(Some("wanderlands:item:stick"));
        assert!(sand.is_some() && stick.is_some() && sand != stick);
        assert_eq!(shows(None), None);
    }
}

//! The look of the other players: each is drawn as the figure of the player,
//! between the last two ticks, turned the way they look. Arms and legs swing as
//! they walk, the head looks up and down, and the right hand has the item in hand.
//! How far the limbs swing and how an item is held is in no spec yet.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::ops;
use bevy::prelude::*;

use crate::assets::lookup::AssetLookup;
use crate::inventory::Inventory;
use crate::inventory::drops::ITEM_SIZE;
use crate::items::stack::ItemStack;
use crate::player::local::LocalPlayer;
use crate::player::movement::{Body, HEIGHT, WALK_SPEED};
use crate::player::username::Username;
use crate::player::view::PreviousFeet;
use crate::tick::TICKS_PER_SECOND;

use super::block_light::CreatureMaterial;
use super::creatures::{ReadyModel, put_on, ready};
use super::dropped::put_item;
use super::flat_world::{BlockLooks, DrawStores};
use super::loose_light::LooseBlock;

const MODEL: &str = "wanderlands:model/creature/player";
/// How far arms and legs swing at a walk, in radians.
const SWING: f32 = 0.6;
/// How far the player gets while each leg goes once forwards and once back.
const STRIDE: f32 = 2.4;
/// Where the item is, from the shoulder of the right arm, in blocks.
const HAND: Vec3 = Vec3::new(0.0, -0.6, -0.15);

/// A player who has their look.
#[derive(Component)]
pub(super) struct Figure {
    /// Where the feet were drawn last.
    feet: Vec3,
    /// How far they have walked, in blocks.
    walked: f32,
    /// How far the limbs swing now.
    swing: f32,
    /// What holds the item, and the item that is drawn there.
    hand: Entity,
    holds: Option<ItemStack>,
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
        let hand = commands
            .spawn((Transform::from_translation(HAND), Visibility::default()))
            .id();
        commands.entity(player).insert((
            Figure {
                feet: body.feet,
                walked: 0.0,
                swing: 0.0,
                hand,
                holds: None,
            },
            stands(body, body.feet),
            Visibility::default(),
            LooseBlock::with_middle(Vec3::Y * HEIGHT / 2.0),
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
                    part.add_child(hand);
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

/// Moves every figure to where the body is, and its limbs as it walks.
pub(super) fn move_players(
    time: Res<Time>,
    ticks: Res<Time<Fixed>>,
    mut players: Query<(&Body, &PreviousFeet, &mut Figure, &mut Transform), Without<Limb>>,
    mut limbs: Query<(&Limb, &mut Transform)>,
) {
    let fraction = ticks.overstep_fraction();
    for (body, previous, mut figure, mut place) in &mut players {
        let feet = previous.0.lerp_monotonic(body.feet, fraction);
        figure.walked += feet.xz().distance(figure.feet.xz());
        figure.feet = feet;
        let pace = body.feet.xz().distance(previous.0.xz()) * TICKS_PER_SECOND as f32;
        let swing = SWING * (pace / WALK_SPEED).min(1.0);
        figure.swing += (swing - figure.swing) * (10.0 * time.delta_secs()).min(1.0);
        place.set_if_neq(stands(body, feet));
    }
    for (limb, mut place) in &mut limbs {
        let Ok((body, _, figure, _)) = players.get(limb.player) else {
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

/// Puts what a player has in hand into the hand of their figure.
pub(super) fn show_held(
    mut commands: Commands,
    mut stores: DrawStores,
    mut looks: ResMut<BlockLooks>,
    lookup: Res<AssetLookup>,
    mut players: Query<(Entity, &Inventory, &mut Figure)>,
) {
    for (player, inventory, mut figure) in &mut players {
        // How many there are and how worn it is does not show.
        let holds = inventory.item_in_hand();
        let holds = holds.map(|item| ItemStack::new(&item.id, 1).with_states(item.states.clone()));
        if holds == figure.holds {
            continue;
        }
        commands.entity(figure.hand).despawn_related::<Children>();
        if let Some(item) = &holds {
            let mut held = commands.spawn((
                Transform::from_scale(Vec3::splat(ITEM_SIZE)),
                Visibility::default(),
                ChildOf(figure.hand),
            ));
            put_item(&mut held, item, &mut stores, &mut looks, &lookup);
        }
        figure.holds = holds;
        // Its new parts are lit too.
        let light = LooseBlock::with_middle(Vec3::Y * HEIGHT / 2.0);
        commands.entity(player).insert(light);
    }
}

#[cfg(test)]
mod tests {
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::render::block_light::{BlockMaterial, WaterMaterial};
    use crate::render::flat_world::OutOfDepthMaterial;
    use crate::tick::TICK;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<CreatureMaterial>()
            .init_asset::<BlockMaterial>()
            .init_asset::<OutOfDepthMaterial>()
            .init_asset::<WaterMaterial>()
            .init_resource::<BlockLooks>()
            .init_resource::<AssetLookup>()
            .add_systems(Update, (dress_players, move_players, show_held).chain());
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

    /// The meshes in the hand of the figure of `player`.
    fn in_hand(app: &App, player: Entity) -> usize {
        let world = app.world();
        let hand = world.get::<Figure>(player).map(|figure| figure.hand);
        let children = |of| world.get::<Children>(of).map_or(&[][..], |it| it);
        let items = hand.map_or(&[][..], children).iter();
        items.map(|item| children(*item).len()).sum()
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

    #[test]
    fn another_player_has_in_hand_what_they_hold() {
        let mut app = app();
        let player = other(&mut app, Body::at(Vec3::ZERO, 0.0));
        app.update();
        assert_eq!(in_hand(&app, player), 0);
        let mut inventory = Inventory::default();
        inventory.add(&ItemStack::new("wanderlands:item:sand", 5));
        app.world_mut().entity_mut(player).insert(inventory);
        app.update();
        assert!(in_hand(&app, player) > 0);
        app.world_mut()
            .entity_mut(player)
            .insert(Inventory::default());
        app.update();
        assert_eq!(in_hand(&app, player), 0);
    }
}

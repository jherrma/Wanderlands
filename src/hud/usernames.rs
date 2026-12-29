//! The username above the figure of each other player
//! (`specification/MULTIPLAYER.md`, Username and Playing together). It is drawn
//! over the picture, so it is always as large and can be read from afar and through
//! blocks, but not while that player ducks or keeps from walking off an edge, nor once
//! their figure has faded away after they died.

use bevy::prelude::*;

use super::HudPart;
use crate::app_state::AppState;
use crate::creatures::health::Dying;
use crate::glass::{GLASS_EDGE, Glass, GlassKind};
use crate::player::KeepsFooting;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::username::Username;
use crate::text::font::interface_text;
use crate::theme::{SHEET_CORNER, TextStyle};

/// How far above the head the name is, in blocks. No spec gives it.
const ABOVE: f32 = 0.3;

/// Shows the names of the other players.
pub struct UsernamesPlugin;

impl Plugin for UsernamesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            show_names
                .before(bevy::ui::UiSystems::Layout)
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// The name of this player.
#[derive(Component)]
struct NameOf(Entity);

type OwnCamera<'w, 's> = Single<'w, 's, (&'static Camera, &'static Transform), With<LocalPlayer>>;

type Named = (
    Entity,
    &'static Username,
    &'static Body,
    &'static KeepsFooting,
    Option<&'static Dying>,
    &'static Transform,
);

/// Keeps a name over each other player, where the picture has them.
fn show_names(
    mut commands: Commands,
    camera: Option<OwnCamera>,
    players: Query<Named, Without<LocalPlayer>>,
    mut names: Query<(Entity, &NameOf, &mut Node, &mut Visibility)>,
) {
    let mut named = Vec::new();
    for (name, of, mut node, mut visibility) in &mut names {
        let Ok((player, _, body, keeps_footing, dying, place)) = players.get(of.0) else {
            commands.entity(name).despawn();
            continue;
        };
        named.push(player);
        let above = place.translation + Vec3::Y * (body.height() + ABOVE);
        let seen = camera.as_ref().and_then(|camera| {
            let (camera, eyes) = **camera;
            camera.world_to_ndc(&GlobalTransform::from(*eyes), above)
        });
        // What is behind the player lies beyond the picture's depth.
        let gone = dying.is_some_and(|dying| dying.shows() == 0.0);
        let hides = body.ducking || keeps_footing.0 || gone;
        let seen = seen.filter(|at| !hides && (0.0..=1.0).contains(&at.z));
        visibility.set_if_neq(match seen {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
        if let Some(at) = seen {
            node.left = percent((at.x + 1.0) * 50.0);
            node.top = percent((1.0 - at.y) * 50.0);
        }
    }
    for (player, username, ..) in &players {
        if !named.contains(&player) {
            commands.spawn((
                HudPart,
                NameOf(player),
                DespawnOnExit(AppState::InGame),
                Node {
                    position_type: PositionType::Absolute,
                    padding: UiRect::axes(px(6), px(2)),
                    border: UiRect::all(px(GLASS_EDGE)),
                    border_radius: BorderRadius::all(px(SHEET_CORNER)),
                    ..default()
                },
                // The names are to be read before any land.
                Glass::new(GlassKind::Sheet),
                TextLayout::no_wrap(),
                // The middle of its lower edge is at that place.
                UiTransform::from_translation(Val2::new(percent(-50), percent(-100))),
                Visibility::Hidden,
                Text::new(username.as_str()),
                interface_text(TextStyle::Label),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::CameraProjection;
    use bevy::state::app::StatesPlugin;

    use super::*;

    /// A test app in play with the player at this computer, who looks along -Z.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(UsernamesPlugin);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let camera = Camera {
            computed: bevy::camera::ComputedCameraValues {
                clip_from_view: PerspectiveProjection::default().get_clip_from_view(),
                ..default()
            },
            ..default()
        };
        let eyes = Transform::from_xyz(0.0, 1.62, 0.0);
        app.world_mut().spawn((LocalPlayer, camera, eyes));
        app
    }

    /// The names that are shown, each with how far it is from the left and the top,
    /// in percent.
    fn shown(app: &mut App) -> Vec<(String, Val, Val)> {
        (0..2).for_each(|_| app.update());
        let world = app.world_mut();
        let mut names = world.query::<(&Text, &Node, &Visibility)>();
        let names = names.iter(world);
        names
            .filter(|(.., visibility)| **visibility != Visibility::Hidden)
            .map(|(text, node, _)| (text.0.clone(), node.left, node.top))
            .collect()
    }

    // specification/MULTIPLAYER.md, Username: other players see it above the figure.
    #[test]
    fn the_name_of_another_player_is_above_their_figure() {
        let mut app = app();
        let feet = Vec3::new(0.0, 0.0, -5.0);
        let Some(anna) = Username::new("Anna") else {
            unreachable!("it is a username");
        };
        let place = (Body::at(feet, 0.0), Transform::from_translation(feet));
        let player = app.world_mut().spawn((anna, place)).id();
        let names = shown(&mut app);
        let [(name, left, Val::Percent(top))] = &names[..] else {
            unreachable!("one name is shown: {names:?}");
        };
        assert_eq!((name.as_str(), *left), ("Anna", percent(50)));
        // The eyes are 0.18 blocks below the top of the head.
        assert!((0.0..50.0).contains(top), "{top}");

        // Playing together: two different keys hide it.
        let ducks = Body {
            ducking: true,
            ..Body::at(feet, 0.0)
        };
        app.world_mut().entity_mut(player).insert(ducks);
        assert_eq!(shown(&mut app), [], "ducking");
        let stands = (Body::at(feet, 0.0), KeepsFooting(true));
        app.world_mut().entity_mut(player).insert(stands);
        assert_eq!(shown(&mut app), [], "keeping from walking off an edge");
        app.world_mut()
            .entity_mut(player)
            .insert(KeepsFooting(false));
        assert_eq!(shown(&mut app).len(), 1, "again");
        let mut dead = Dying::default();
        (0..50).for_each(|_| dead.tick());
        app.world_mut().entity_mut(player).insert(dead);
        assert_eq!(shown(&mut app), [], "faded away after death");
        app.world_mut().entity_mut(player).remove::<Dying>();

        let behind = Transform::from_translation(-feet);
        app.world_mut().entity_mut(player).insert(behind);
        assert_eq!(shown(&mut app), [], "behind the player");

        app.world_mut().despawn(player);
        shown(&mut app);
        let world = app.world_mut();
        assert_eq!(world.query::<&NameOf>().iter(world).count(), 0);
    }
}

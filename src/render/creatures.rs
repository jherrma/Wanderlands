//! The look of creatures: each is drawn as the model of its kind, grown or
//! young, standing where it stands and facing the way it faces, lit and shaded
//! as the blocks around it are. The model comes from the asset lookup by its logical
//! name; where no source has a usable one, a plain box of the creature's size
//! is shown. The model's parts move as the creature walks and as it strikes
//! ([`crate::creatures::gait`]), and its head as it stands and grazes or looks
//! about ([`crate::creatures::idle`]). A hostile creature that fades away in daylight
//! is seen through more and more, and so is one that has died, after it has
//! fallen over. A hurt creature is tinted for a moment.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

use bevy::math::ops;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::assets::lookup::AssetLookup;
use crate::assets::model::Model;
use crate::creatures::body::CreatureBody;
use crate::creatures::gait::{Motion, Pull, Stride, blow_turned};
use crate::creatures::health::{Dying, Vitals};
use crate::creatures::idle::Poise;
use crate::creatures::kinds::{Form, Hit};
use crate::creatures::shooting::Shooting;
use crate::creatures::strikes::Striking;
use crate::creatures::vanishing::Fading;
use crate::creatures::{Asleep, Creature};

use super::block_light::{CreatureLight, CreatureMaterial};
use super::loose_light::LooseBlock;

/// The logical name of the texture of the box shown for a creature with no
/// usable model.
const BOX_TEXTURE: &str = "wanderlands:creature/placeholder_cube";

/// Marks a creature that has its look, that of the model with this name: the model's parts are its children,
/// each with the part's name.
#[derive(Component)]
pub(super) struct Dressed(&'static str);

/// A part of a creature's model that moves as the creature walks, stands or
/// strikes.
#[derive(Component)]
pub(super) struct MovingPart {
    creature: Entity,
    /// How it turns when the creature stands still.
    rest: Quat,
    motions: Vec<&'static Motion>,
    /// Whether the creature turns it as it stands.
    poised: bool,
    /// How far it is drawn back for a strike, in radians.
    blow: f32,
    /// How it moves as the bow is drawn.
    pull: Option<Pull>,
}

/// A model ready to be drawn, whose meshes and materials every creature with
/// this look shares.
pub(super) struct ReadyModel(Vec<ReadyPart>);

struct ReadyPart {
    name: Option<Name>,
    /// The part it hangs on, one of those before it.
    parent: Option<usize>,
    place: Transform,
    faces: Vec<(Mesh3d, MeshMaterial3d<CreatureMaterial>)>,
}

/// The models made ready so far, by their logical names, each made the first
/// time a creature with it is drawn.
#[derive(Resource, Default)]
pub(super) struct CreatureModels(HashMap<&'static str, Arc<ReadyModel>>);

/// A matte material, which keeps the look of the blocks around it.
pub(super) fn matte(base: StandardMaterial) -> CreatureMaterial {
    CreatureMaterial {
        base: StandardMaterial {
            perceptual_roughness: 1.0,
            ..base
        },
        extension: CreatureLight {},
    }
}

pub(super) fn ready(
    model: Model,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<CreatureMaterial>,
    images: &mut Assets<Image>,
) -> ReadyModel {
    let looks: Vec<_> = model
        .looks
        .into_iter()
        .map(|look| {
            materials.add(matte(StandardMaterial {
                base_color: look.colour.into(),
                base_color_texture: look.texture.map(|texture| images.add(texture)),
                emissive: look.glow,
                emissive_texture: look.glow_texture.map(|texture| images.add(texture)),
                alpha_mode: look.alpha,
                double_sided: look.both_sides,
                cull_mode: (!look.both_sides).then_some(bevy::render::render_resource::Face::Back),
                ..default()
            }))
        })
        .collect();
    let parts = model.parts.into_iter().map(|part| ReadyPart {
        name: part.name.map(Name::new),
        parent: part.parent,
        place: part.place,
        faces: part
            .faces
            .into_iter()
            .filter_map(|(mesh, look)| {
                let look = looks.get(look)?.clone();
                Some((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look)))
            })
            .collect(),
    });
    ReadyModel(parts.collect())
}

/// Puts the parts of `model` on `root`, and hands each part with a name to `each`, with
/// how it is turned at rest.
pub(super) fn put_on(
    commands: &mut Commands,
    root: Entity,
    model: &ReadyModel,
    mut each: impl FnMut(&mut EntityCommands, &str, Quat),
) {
    let mut drawn: Vec<Entity> = Vec::new();
    for part in &model.0 {
        let hangs_on = part.parent.and_then(|parent| drawn.get(parent)).copied();
        let hangs_on = ChildOf(hangs_on.unwrap_or(root));
        let mut entity = commands.spawn((part.place, Visibility::default(), hangs_on));
        for (mesh, material) in &part.faces {
            entity.with_child((mesh.clone(), material.clone()));
        }
        if let Some(name) = &part.name {
            entity.insert(name.clone());
            each(&mut entity, name, part.place.rotation);
        }
        drawn.push(entity.id());
    }
}

/// The box shown for a creature of the sizes `form` with no usable model: as
/// large as the box that takes in its body.
fn plain_box(
    form: Form,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<CreatureMaterial>,
    texture: Handle<Image>,
) -> ReadyModel {
    let Hit {
        width,
        length,
        height,
    } = form.hit;
    let material = materials.add(matte(StandardMaterial {
        base_color_texture: Some(texture),
        ..default()
    }));
    ReadyModel(vec![ReadyPart {
        name: None,
        parent: None,
        place: Transform::from_xyz(0.0, height / 2.0, 0.0),
        faces: vec![(
            Mesh3d(meshes.add(Cuboid::new(width, height, length))),
            MeshMaterial3d(material),
        )],
    }])
}

/// Where a creature is drawn, `fraction` of the way from the last tick to
/// this one.
fn drawn_place(body: &CreatureBody, fraction: f32) -> Transform {
    // Mixing two equal places would make one at rest tremble by a rounding.
    let feet = if body.before == body.feet {
        body.feet
    } else {
        body.before.lerp(body.feet, fraction)
    };
    // It turns the shorter way round.
    let turned = body.yaw - body.yaw_before;
    let turned = turned - (turned / TAU).round() * TAU;
    let yaw = if turned == 0.0 {
        body.yaw
    } else {
        body.yaw_before + turned * fraction
    };
    Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw))
        * raised(body, fraction)
}

/// How a creature that climbs is drawn from where it stands: raised against the
/// wall before it, upright with its belly to it, its tail where its feet were.
fn raised(body: &CreatureBody, fraction: f32) -> Transform {
    let share = body.raised.0.lerp(body.raised.1, fraction);
    if share == 0.0 {
        return Transform::IDENTITY;
    }
    let angle = share * FRAC_PI_2;
    let hit = body.form.hit;
    // It turns about its tail, which stays on the ground, and leans on the wall.
    let to = Vec3::new(0.0, hit.length / 2.0, -hit.height / 2.0) * ops::sin(angle);
    Transform::from_translation(to).with_rotation(Quat::from_rotation_x(angle))
}

/// Where somebody `width` wide whose body is drawn at `place` is drawn as they die,
/// `fraction` of the way from the last tick to this one: they tip over the lower
/// edge of their side, faster and faster, until they lie on that side.
pub(super) fn tipped(place: Transform, width: f32, dying: &Dying, fraction: f32) -> Transform {
    let fallen = dying.fallen(fraction);
    let over = Quat::from_rotation_z(-FRAC_PI_2 * fallen * fallen);
    let edge = Vec3::X * width / 2.0;
    place * Transform::from_translation(edge - over * edge).with_rotation(over)
}

type Undressed = (Without<Dressed>, Without<Asleep>);

/// What a creature's look is made from.
type Bare = (
    Entity,
    &'static CreatureBody,
    &'static Stride,
    &'static Poise,
);

/// Gives every creature that has none its look.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn dress_creatures(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut models: ResMut<CreatureModels>,
    lookup: Res<AssetLookup>,
    time: Res<Time<Fixed>>,
    creatures: Query<Bare, (With<Creature>, Undressed)>,
) {
    for (creature, body, stride, poise) in &creatures {
        let form = body.form;
        let model = models
            .0
            .entry(form.model)
            .or_insert_with(|| {
                Arc::new(match lookup.model(form.model) {
                    Some(model) => ready(model, &mut meshes, &mut materials, &mut images),
                    None => {
                        let texture = images.add(lookup.texture(BOX_TEXTURE));
                        plain_box(form, &mut meshes, &mut materials, texture)
                    }
                })
            })
            .clone();
        commands.entity(creature).insert((
            Dressed(form.model),
            LooseBlock::with_middle(Vec3::Y * form.height / 2.0),
            drawn_place(body, time.overstep_fraction()),
            Visibility::default(),
        ));
        put_on(&mut commands, creature, &model, |entity, name, rest| {
            let moves = stride.motions().iter();
            let motions: Vec<_> = moves.filter(|it| it.part == name).collect();
            let poised = poise.part() == Some(name);
            let mut blows = stride.blow().iter();
            let blow = blows.find(|blow| blow.part == name);
            let blow = blow.map_or(0.0, |blow| blow.by);
            let pull = stride.draw().iter().find(|pull| pull.part == name).copied();
            if poised || !motions.is_empty() || blow != 0.0 || pull.is_some() {
                entity.insert(MovingPart {
                    creature,
                    rest,
                    motions,
                    poised,
                    blow,
                    pull,
                });
            }
        });
    }
}

/// How a creature looks other than usual: marks one that is drawn so.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct State {
    /// How much of it still shows, from 1 to 0.
    shows: f32,
    /// Whether it shows that it was hurt.
    hurt: bool,
}

/// The usual look of a creature.
const USUAL: State = State {
    shows: 1.0,
    hurt: false,
};

/// What the colours of a hurt creature are multiplied by, and the light it
/// gives off besides, so that a hurt shows on every kind and in the dark: it
/// turns orange. No spec names the look.
const HURT_TINT: Vec3 = Vec3::new(1.0, 0.5, 0.12);
const HURT_GLOW: LinearRgba = LinearRgba::rgb(0.5, 0.2, 0.02);

impl State {
    /// That of somebody who is `hurt`, or not, and may have died.
    pub(super) fn of(hurt: bool, dying: Option<&Dying>) -> Self {
        let shows = dying.map_or(1.0, Dying::shows);
        Self { shows, hurt }
    }

    /// `material` as it looks on a creature in this state.
    fn on(self, mut material: CreatureMaterial) -> CreatureMaterial {
        let base = &mut material.base;
        if self.hurt {
            let colour = base.base_color.to_linear();
            let tinted = colour.to_vec3() * HURT_TINT;
            base.base_color = LinearRgba::from_vec3(tinted)
                .with_alpha(colour.alpha)
                .into();
            base.emissive = HURT_GLOW;
            base.emissive_texture = None;
        }
        if self.shows < 1.0 {
            base.alpha_mode = AlphaMode::Blend;
            base.base_color.set_alpha(self.shows);
        }
        material
    }
}

/// The usual material of a part that has one of its own now, as its creature
/// is hurt or fades.
#[derive(Component)]
pub(super) struct UsualMaterial(Handle<CreatureMaterial>);

type Shown = (
    Entity,
    &'static Vitals,
    Option<&'static Fading>,
    Option<&'static Dying>,
    Option<&'static State>,
);

/// Draws each creature that is hurt tinted, and each that fades away, in
/// daylight or after its death, as far gone as it is.
pub(super) fn show_states(
    mut commands: Commands,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    creatures: Query<Shown, With<Dressed>>,
    children: Query<&Children>,
    mut parts: Query<Painted>,
) {
    for (creature, vitals, fading, dying, drawn) in &creatures {
        let mut state = State::of(vitals.is_hurt(), dying);
        state.shows = state.shows.min(fading.map_or(1.0, Fading::shows));
        let all = children.iter_descendants(creature);
        let parts = (&mut parts, all);
        show(
            &mut commands,
            &mut materials,
            creature,
            (state, drawn),
            parts,
        );
    }
}

/// What is painted of a part.
pub(super) type Painted = (
    &'static mut MeshMaterial3d<CreatureMaterial>,
    Option<&'static UsualMaterial>,
);

/// Draws `all` parts of `root` as they are in `state`, which were `drawn` in another.
pub(super) fn show(
    commands: &mut Commands,
    materials: &mut Assets<CreatureMaterial>,
    root: Entity,
    (state, drawn): (State, Option<&State>),
    (parts, all): (&mut Query<Painted>, impl Iterator<Item = Entity>),
) {
    if state == *drawn.unwrap_or(&USUAL) {
        return;
    }
    if state == USUAL {
        commands.entity(root).remove::<State>();
    } else {
        commands.entity(root).insert(state);
    }
    for part in all {
        let Ok((mut look, usual)) = parts.get_mut(part) else {
            continue;
        };
        let shared = usual.map_or_else(|| look.0.clone(), |usual| usual.0.clone());
        if state == USUAL {
            look.0 = shared;
            commands.entity(part).remove::<UsualMaterial>();
        } else if let Some(material) = materials.get(&shared).cloned() {
            look.0 = materials.add(state.on(material));
            commands.entity(part).insert(UsualMaterial(shared));
        }
    }
}

/// Takes the look from every creature that fell asleep, as nothing of the
/// part of the world it is in is drawn, and from every one that changed its form,
/// as a bird that takes off, which then gets that of its new one.
pub(super) fn undress(
    mut commands: Commands,
    creatures: Query<(Entity, &CreatureBody, &Dressed, Has<Asleep>)>,
) {
    for (creature, body, dressed, asleep) in &creatures {
        if !asleep && dressed.0 == body.form.model {
            continue;
        }
        commands
            .entity(creature)
            .despawn_related::<Children>()
            .remove::<(Dressed, State, LooseBlock)>();
    }
}

/// Moves the look of every creature to where its body is between the last two
/// ticks, turned the way it faces, and tips over one that dies.
pub(super) fn follow_bodies(
    time: Res<Time<Fixed>>,
    mut creatures: Query<(&CreatureBody, Option<&Dying>, &mut Transform), With<Dressed>>,
) {
    let fraction = time.overstep_fraction();
    for (body, dying, mut look) in &mut creatures {
        let place = drawn_place(body, fraction);
        look.set_if_neq(match dying {
            Some(dying) => tipped(place, body.form.hit.width, dying, fraction),
            None => place,
        });
    }
}

/// What moves the parts of a creature.
type Moving = (
    &'static Stride,
    &'static Poise,
    Option<&'static Striking>,
    Option<&'static Shooting>,
    Has<Dying>,
);

/// Turns the moving parts of every creature to where they are in its stride
/// and its strike or shot, or as it stands, between the last two ticks. A dying one
/// strikes no more.
pub(super) fn move_parts(
    time: Res<Time<Fixed>>,
    creatures: Query<Moving>,
    mut parts: Query<(&MovingPart, &mut Transform)>,
) {
    let fraction = time.overstep_fraction();
    for (part, mut place) in &mut parts {
        let Ok((stride, poise, striking, shooting, dying)) = creatures.get(part.creature) else {
            continue;
        };
        let rest = if part.poised {
            part.rest * poise.turned(fraction)
        } else {
            part.rest
        };
        let turned =
            (part.motions.iter()).fold(rest, |turned, it| turned * stride.turned(it, fraction));
        let turned = match striking.filter(|_| part.blow != 0.0 && !dying) {
            Some(striking) => turned * blow_turned(part.blow, striking.since(fraction)),
            None => turned,
        };
        let turned = match (part.pull, shooting.filter(|_| !dying)) {
            (Some(pull), Some(shooting)) => turned * pull.turned(shooting.since(fraction)),
            _ => turned,
        };
        let moved = place.with_rotation(turned);
        place.set_if_neq(moved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::lookup::AssetSource;
    use crate::assets::model::tests::body_and_head;
    use crate::creatures::body::{Climb, Steering};
    use crate::creatures::creature;
    use crate::creatures::kinds::{COW, MURKLING, WOLF};
    use crate::player::ground::Collision;

    /// The name of a model that only [`Pack`] has, and that is broken.
    const BROKEN: &str = "test:model/creature/broken";

    /// A source with a model for the cow and a broken one.
    struct Pack(Vec<u8>);

    impl AssetSource for Pack {
        fn label(&self) -> &str {
            "pack"
        }

        fn bytes(&self, name: &str) -> Option<&[u8]> {
            match name {
                "wanderlands:model/creature/cow" => Some(&self.0),
                BROKEN => Some(b"no model"),
                _ => None,
            }
        }
    }

    /// An app that draws creatures with the models of [`Pack`].
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<CreatureMaterial>()
            .init_asset::<Image>()
            .init_resource::<CreatureModels>()
            .insert_resource(AssetLookup::new(vec![Box::new(Pack(body_and_head()))]))
            .add_systems(
                Update,
                (
                    undress,
                    follow_bodies,
                    dress_creatures,
                    move_parts,
                    show_states,
                )
                    .chain(),
            );
        app
    }

    /// The names of the drawn parts, and how many meshes there are.
    fn drawn(app: &mut App) -> (Vec<String>, usize) {
        let mut names = app.world_mut().query::<&Name>();
        let mut names: Vec<_> = names
            .iter(app.world())
            .map(|name| name.as_str().to_owned())
            .filter(|name| ["body", "head"].contains(&name.as_str()))
            .collect();
        names.sort();
        let meshes = app.world_mut().query::<&Mesh3d>().iter(app.world()).count();
        (names, meshes)
    }

    #[test]
    fn a_creature_shows_the_model_a_pack_gives_for_it() {
        // AGENTS.md, Packs: every asset is found by its logical name.
        let mut app = app();
        app.world_mut()
            .spawn(creature(&COW, false, Vec3::ZERO, 0.0));
        app.update();
        let parts = vec!["body".to_owned(), "head".to_owned()];
        assert_eq!(drawn(&mut app), (parts, 2));
    }

    #[test]
    fn a_creature_with_a_broken_model_shows_a_box_of_its_size_on_its_feet() {
        let mut app = app();
        let mut wolf = creature(&WOLF, false, Vec3::new(4.5, 65.0, 0.5), 0.0);
        wolf.1.form.model = BROKEN;
        app.world_mut().spawn(wolf);
        app.update();
        app.update();
        let mut meshes = app.world_mut().query::<(&Mesh3d, &ChildOf)>();
        let found: Vec<_> = meshes
            .iter(app.world())
            .map(|(mesh, part)| (mesh.0.clone(), part.parent()))
            .collect();
        assert_eq!(found.len(), 1, "one box");
        let (mesh, part) = &found[0];
        let lifted = app.world().get::<Transform>(*part).map(|at| at.translation);
        assert_eq!(lifted, Some(Vec3::Y * 0.85 / 2.0));
        let size = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(mesh)
            .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3())
            .map(|corners| {
                corners
                    .iter()
                    .fold(Vec3::ZERO, |most, corner| most.max(Vec3::from(*corner)))
                    * 2.0
            });
        assert_eq!(size, Some(Vec3::new(0.55, 0.85, 1.79)));
    }

    #[test]
    fn a_sleeping_creature_is_not_drawn_until_it_wakes() {
        let mut app = app();
        let cow = app
            .world_mut()
            .spawn(creature(&COW, false, Vec3::ZERO, 0.0))
            .id();
        app.update();
        app.world_mut().entity_mut(cow).insert(Asleep);
        app.update();
        assert_eq!(drawn(&mut app).1, 0);
        app.world_mut().entity_mut(cow).remove::<Asleep>();
        app.update();
        assert_eq!(drawn(&mut app).1, 2);
    }

    /// How much each drawn face of the creatures shows: 1 is all of it.
    fn shown(app: &mut App) -> Vec<f32> {
        let mut looks = app.world_mut().query::<&MeshMaterial3d<CreatureMaterial>>();
        let materials = app.world().resource::<Assets<CreatureMaterial>>();
        looks
            .iter(app.world())
            .filter_map(|look| materials.get(&look.0))
            .map(|material| match material.base.alpha_mode {
                AlphaMode::Opaque => 1.0,
                _ => material.base.base_color.alpha(),
            })
            .collect()
    }

    #[test]
    fn only_the_creature_that_fades_is_seen_through_until_it_stops() {
        // specification/MOBS.md, Where creatures vanish, Daylight.
        let mut app = app();
        let spawn = |app: &mut App| {
            let cow = creature(&COW, false, Vec3::ZERO, 0.0);
            app.world_mut().spawn(cow).id()
        };
        let fading = spawn(&mut app);
        spawn(&mut app);
        app.update();
        app.world_mut()
            .entity_mut(fading)
            .insert(Fading::half_gone());
        app.update();
        let mut half = shown(&mut app);
        half.sort_by(f32::total_cmp);
        assert_eq!(half, [0.5, 0.5, 1.0, 1.0], "two faces of each");
        app.world_mut().entity_mut(fading).remove::<Fading>();
        app.update();
        app.update();
        assert_eq!(shown(&mut app), [1.0; 4], "it has its whole look again");
    }

    #[test]
    fn a_hurt_creature_of_every_kind_looks_other_than_usual_until_it_is_over() {
        // specification/MOBS.md, Health and death: it shows it at once, by
        // sight. Young ones too.
        let mut app = app();
        for kind in crate::creatures::kinds::all() {
            for young in [false, true] {
                let cow = creature(kind, young, Vec3::ZERO, 0.0);
                let cow = app.world_mut().spawn(cow).id();
                app.update();
                let look = |app: &mut App| {
                    let mut looks = app.world_mut().query::<&MeshMaterial3d<CreatureMaterial>>();
                    let materials = app.world().resource::<Assets<CreatureMaterial>>();
                    looks
                        .iter(app.world())
                        .filter_map(|look| materials.get(&look.0))
                        .map(|look| look.base.base_color.to_linear())
                        .collect::<Vec<_>>()
                };
                let usual = look(&mut app);
                app.world_mut()
                    .entity_mut(cow)
                    .insert(Vitals::just_hurt(kind));
                app.update();
                let hurt = look(&mut app);
                assert!(!hurt.is_empty(), "{} is drawn", kind.id);
                assert!(
                    usual.iter().zip(&hurt).all(|(usual, hurt)| usual != hurt),
                    "{}: every face of it",
                    kind.id
                );
                app.world_mut().entity_mut(cow).insert(Vitals::of(kind));
                app.update();
                assert_eq!(look(&mut app), usual, "{}", kind.id);
                app.world_mut().entity_mut(cow).despawn();
            }
        }
    }

    #[test]
    fn a_dead_creature_lies_on_the_ground_and_is_seen_through() {
        // specification/MOBS.md, Health and death: it falls and fades away.
        let mut app = app();
        let feet = Vec3::new(4.5, 65.0, 0.5);
        let cow = app.world_mut().spawn(creature(&COW, false, feet, 0.7)).id();
        app.update();
        app.world_mut().entity_mut(cow).insert(Dying::half_gone());
        app.update();
        assert_eq!(shown(&mut app), [0.5, 0.5]);
        let place = app.world().get::<Transform>(cow).copied();
        let corner = |x: f32, y: f32| {
            let corner = Vec3::new(x * COW.grown.hit.width / 2.0, y * COW.grown.hit.height, 0.0);
            place
                .map_or(Vec3::NAN, |place| place.transform_point(corner))
                .y
                - feet.y
        };
        assert!(corner(1.0, 0.0).abs() < 1.0e-4, "its side is on the ground");
        assert!(corner(1.0, 1.0).abs() < 1.0e-4, "from its feet to its back");
        assert!(corner(-1.0, 1.0) > 0.5, "the other side is up");
    }

    #[test]
    fn a_climbing_murkling_is_seen_upright_against_the_wall_in_its_hit_box() {
        // specification/MOBS.md, Climbing: the player can see that it climbs;
        // game-mechanics/CREATURES.md, Creatures: hit boxes: the box takes in the
        // body as it is seen.
        let mut body = CreatureBody::at(MURKLING.grown, Vec3::new(4.5, 70.0, 0.5), 0.7);
        for _ in 0..20 {
            let steering = Steering {
                climb: Some(Climb {
                    rise: 0.1,
                    wall: Vec2::X,
                }),
                ..default()
            };
            body.tick(steering, false, false, |_| Collision::Passable);
        }
        let place = drawn_place(&body, 1.0);
        let head = place.transform_point(Vec3::new(0.0, 0.4, -0.9));
        let tail = place.transform_point(Vec3::new(0.0, 0.4, 0.9));
        assert!(head.y - tail.y > 1.7, "{head} above {tail}");
        let belly = place.transform_point(Vec3::ZERO);
        let back = place.transform_point(Vec3::Y * 0.8);
        assert!(
            belly.x - back.x > 0.7,
            "its belly is to the wall: {belly} {back}"
        );
        let around = body.hit_box().around();
        let (low, high) = (around.min - 1.0e-3, around.max + 1.0e-3);
        for corner in [Vec3::new(-0.4, 0.0, -0.9), Vec3::new(0.4, 0.8, 0.9)] {
            let seen = place.transform_point(corner);
            assert!(seen.cmpge(low).all() && seen.cmple(high).all(), "{seen}");
        }
    }

    #[test]
    fn a_creature_that_is_pushed_is_seen_where_its_body_stands() {
        let mut app = app();
        let cow = app
            .world_mut()
            .spawn(creature(&COW, false, Vec3::ZERO, 0.0))
            .id();
        app.update();
        let pushed = Vec3::new(4.5, 65.0, 0.5);
        if let Some(mut body) = app.world_mut().get_mut::<CreatureBody>(cow) {
            body.feet = pushed;
            body.before = pushed;
        }
        app.update();
        let look = app
            .world()
            .get::<Transform>(cow)
            .map(|look| look.translation);
        assert_eq!(look, Some(pushed));
    }

    #[test]
    fn the_head_of_a_walking_cow_moves_and_is_at_rest_when_it_stands() {
        // specification/MOBS.md, Kinds of creature: its own way of moving.
        let mut app = app();
        let mut cow = creature(&COW, false, Vec3::ZERO, 0.0);
        for _ in 0..10 {
            cow.3.tick(0.05);
        }
        let cow = app.world_mut().spawn(cow).id();
        let head = |app: &mut App| {
            let mut parts = app.world_mut().query::<(&Name, &Transform)>();
            (parts.iter(app.world()))
                .find(|(name, _)| name.as_str() == "head")
                .map(|(_, place)| place.rotation)
        };
        app.update();
        assert_ne!(head(&mut app), Some(Quat::IDENTITY), "it walks");
        if let Some(mut stride) = app.world_mut().get_mut::<Stride>(cow) {
            *stride = Stride::of(&COW, false);
        }
        app.update();
        assert_eq!(head(&mut app), Some(Quat::IDENTITY), "it stands");
    }

    #[test]
    fn a_cow_that_grazes_lowers_its_head() {
        // specification/MOBS.md, Wandering and fleeing.
        let mut app = app();
        let mut cow = creature(&COW, false, Vec3::ZERO, 0.0);
        for tick in 0..10 {
            cow.9.tick(crate::creatures::idle::Doing::Grazing(tick));
        }
        app.world_mut().spawn(cow);
        app.update();
        app.update();
        let mut parts = app.world_mut().query::<(&Name, &Transform)>();
        let face = (parts.iter(app.world()))
            .find(|(name, _)| name.as_str() == "head")
            .map(|(_, place)| place.rotation * Vec3::NEG_Z);
        assert!(face.is_some_and(|face| face.y < -0.5), "{face:?}");
    }

    /// The lowest and the highest corner of the faces of `model`.
    fn extent(model: &Model) -> (Vec3, Vec3) {
        let mut places: Vec<Transform> = Vec::new();
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for part in &model.parts {
            let on = part.parent.map_or(Transform::IDENTITY, |at| places[at]);
            let place = on * part.place;
            places.push(place);
            for (mesh, _) in &part.faces {
                let corners = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .and_then(|corners| corners.as_float3())
                    .unwrap_or_default();
                for corner in corners {
                    let corner = place.transform_point(Vec3::from(*corner));
                    low = low.min(corner);
                    high = high.max(corner);
                }
            }
        }
        (low, high)
    }

    #[test]
    fn every_creature_has_a_model_that_its_hit_box_takes_in() {
        // game-mechanics/CREATURES.md, Creatures: hit boxes: the box takes in
        // the body as it is seen. The sizes are given to a hundredth.
        let lookup = AssetLookup::default();
        for kind in crate::creatures::kinds::all() {
            let flying = kind.flies.map(|flier| flier.flying);
            for form in [Some(kind.grown), kind.young, flying].into_iter().flatten() {
                let model = lookup.model(form.model);
                assert!(model.is_some(), "{} has a model", form.model);
                let Some(model) = model else { continue };
                let (low, high) = extent(&model);
                let most = Vec3::new(form.hit.width / 2.0, form.hit.height, form.hit.length / 2.0);
                let least = Vec3::new(-most.x, 0.0, -most.z);
                assert!(
                    (low - least).min_element() > -0.011 && (most - high).min_element() > -0.011,
                    "{}: from {low} to {high}",
                    form.model
                );
            }
        }
    }

    #[test]
    fn a_striking_gloomer_is_seen_to_raise_its_arms_before_the_hit_lands() {
        // specification/MOBS.md, Attacking: the player can see the strike.
        use crate::creatures::kinds::GLOOMER;
        let mut app = app();
        app.insert_resource(AssetLookup::default());
        let gloomer = app
            .world_mut()
            .spawn(creature(&GLOOMER, false, Vec3::ZERO, 0.0))
            .id();
        app.update();
        let arm = |app: &mut App| {
            let mut parts = app.world_mut().query::<(&Name, &Transform)>();
            let mut arms = parts.iter(app.world());
            let arm = arms.find(|(name, _)| name.as_str() == "arm_left");
            arm.map_or(Quat::IDENTITY, |(_, place)| place.rotation)
        };
        let rest = arm(&mut app);
        let mut raised: f32 = 0.0;
        for ticks in 1..=crate::creatures::strikes::lands_after() {
            app.world_mut()
                .entity_mut(gloomer)
                .insert(Striking::begun(ticks));
            app.update();
            raised = raised.max(arm(&mut app).angle_between(rest));
        }
        assert!(raised > 1.5, "it raised its arm by {raised}");
        app.world_mut().entity_mut(gloomer).remove::<Striking>();
        app.update();
        assert_eq!(arm(&mut app), rest, "and lets it hang again");
    }

    #[test]
    fn an_archer_is_seen_to_raise_its_bow_and_to_draw_the_string() {
        // specification/MOBS.md, Hostile creatures: the player can see it draw.
        use crate::creatures::kinds::ARCHER;
        let mut app = app();
        app.insert_resource(AssetLookup::default());
        let archer = app
            .world_mut()
            .spawn(creature(&ARCHER, false, Vec3::ZERO, 0.0))
            .id();
        app.update();
        let turned = |app: &mut App, name: &str| {
            let mut parts = app.world_mut().query::<(&Name, &Transform)>();
            let mut parts = parts.iter(app.world());
            let part = parts.find(|(part, _)| part.as_str() == name);
            part.map_or(f32::NAN, |(_, place)| {
                place.rotation.angle_between(Quat::IDENTITY)
            })
        };
        let mut at = |ticks: u32| {
            app.world_mut()
                .entity_mut(archer)
                .insert(Shooting::begun(ticks));
            app.update();
            (
                turned(&mut app, "arm_left"),
                turned(&mut app, "bow_string_upper"),
            )
        };
        let (arm, string) = at(1);
        assert!(arm < 0.2 && string == 0.0, "it hangs: {arm} {string}");
        let (arm, string) = at(8);
        assert!(arm > 0.5 && string < 0.1, "raised: {arm} {string}");
        let (arm, string) = at(20);
        assert!(arm > 0.5 && string > 0.3, "drawn: {arm} {string}");
        assert_eq!(at(35), (0.0, 0.0), "and lowered");
    }

    #[test]
    fn a_bird_that_takes_off_is_drawn_with_its_wings_spread() {
        // specification/BIRDS.md: its look is that of a sitting or a flying one.
        use crate::creatures::kinds::BLACKBIRD;
        let mut app = app();
        app.insert_resource(AssetLookup::default());
        let bird = creature(&BLACKBIRD, false, Vec3::ZERO, 0.0);
        let bird = app.world_mut().spawn(bird).id();
        app.update();
        let look = |app: &mut App| {
            let (_, meshes) = drawn(app);
            let dressed = app.world().get::<Dressed>(bird).map(|dressed| dressed.0);
            (dressed, meshes)
        };
        let (sitting, parts) = look(&mut app);
        assert_eq!(sitting, Some(BLACKBIRD.grown.model));
        let flying = BLACKBIRD.flies.map(|flier| flier.flying);
        if let (Some(flying), Some(mut body)) =
            (flying, app.world_mut().get_mut::<CreatureBody>(bird))
        {
            body.form = flying;
        }
        app.update();
        let model = flying.map(|form| form.model);
        assert_eq!(look(&mut app), (model, parts), "and nothing else is left");
    }
}

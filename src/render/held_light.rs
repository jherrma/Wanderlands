//! The light of a torch in the player's hand (`specification/PLAYER.md`,
//! Light in hand): it lights the blocks around the player as a torch placed
//! where the player is would (`game-mechanics/LIGHT.md`, Light sources), and
//! goes with the player.
//!
//! The light of placed torches is laid on the faces of the land as they are
//! drawn. A torch in hand moves with every block the player walks, and up to
//! nine chunks would be drawn again each time. So its light is kept apart from
//! the land: worked out for the few blocks around the player on their own, and
//! handed to the lighting steps of blocks and of water (`super::block_light`)
//! as a small picture in three dimensions, one texel for each block, which
//! they look up as they light a face. The land itself stays as it is drawn.
//! What belongs to no chunk gets it with its own light (`super::loose_light`).
//!
//! It is only how the blocks around the player look: the light levels of the
//! world, which crops and creatures follow, stay as they are.

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};

use crate::blocks::kinds::plants::Plant;
use crate::blocks::kinds::torch;
use crate::inventory::Inventory;
use crate::light::TORCH_LIGHT;
use crate::light::place::{REACH, standing_place};
use crate::player::movement::Body;

use super::chunk_light::{ChunkLight, Lit};
use super::flat_world::{CHUNK_SIDE, DrawnWorld, eye_in_water};

/// How many blocks from the player the light is kept, along each axis: a face
/// one block beyond the reach of light may still show it.
pub(super) const AROUND: i32 = REACH + 1;

/// How many blocks the picture of the light holds along each axis.
pub(super) const SIDE: i32 = 2 * AROUND + 1;

/// The directions a face looks towards, in the order a texel keeps the light
/// on them: four bits each, the first in the lowest.
const SIDES: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

/// The handle of the picture that hands the light to the lighting steps. There
/// is one, for the one player.
pub(super) const HELD_LIGHT: Handle<Image> = uuid_handle!("3d9a7e15-64c8-4b0f-a2d6-f1836b5c07ea");

/// The light of the torch in the player's hand, while it gives any.
#[derive(Resource, Default)]
pub(super) struct HeldLight {
    carried: Option<Carried>,
}

/// The light of a torch in hand, and what it was worked out from.
struct Carried {
    from: CarriedFrom,
    /// `None` where it cannot be worked out ([`ChunkLight::of_one`]).
    light: Option<ChunkLight>,
}

/// Where a torch in hand gives its light, and the stamps of the chunks its
/// light can reach.
type CarriedFrom = (IVec3, Vec<u64>);

impl HeldLight {
    /// The light the torch in hand gives at the place `pos`.
    pub(super) fn at(&self, pos: IVec3) -> Lit {
        self.carried
            .as_ref()
            .and_then(|carried| carried.light.as_ref())
            .map_or(Lit::DARK, |light| light.at(pos))
    }
}

/// Takes the light of the torch in the player's hand along: worked out anew
/// when the player comes to another block or a block near them changes, and
/// gone as soon as no torch is in hand or the eyes are under water.
pub(super) fn carry_light<W: DrawnWorld>(
    world: Res<W>,
    players: Query<&Body>,
    inventory: Option<Res<Inventory>>,
    mut held: ResMut<HeldLight>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let in_hand = inventory
        .as_ref()
        .and_then(|inventory| inventory.item_in_hand())
        .is_some_and(|item| item.id == torch::ITEM_ID);
    let place = players
        .iter()
        .next()
        .filter(|_| in_hand)
        .filter(|body| !eye_in_water(&*world, body.feet + Vec3::Y * body.eye_height()))
        .map(|body| standing_place(&*world, body.feet));
    let from = place.map(|place| (place, stamps_around(&*world, place)));
    if held.carried.as_ref().map(|carried| &carried.from) == from.as_ref() {
        return;
    }
    held.carried = from.map(|from| Carried {
        light: ChunkLight::of_one(&*world, from.0, TORCH_LIGHT),
        from,
    });
    let texels = held.carried.as_ref().and_then(|carried| {
        let light = carried.light.as_ref()?;
        Some(texels(&*world, light, carried.from.0))
    });
    show(images, texels);
}

/// Puts the light out when the state its world is shown in ends.
pub(super) fn put_out(mut held: ResMut<HeldLight>, images: Option<ResMut<Assets<Image>>>) {
    if held.carried.take().is_some() {
        show(images, None);
    }
}

/// The stamps of the chunks light from `place` can reach
/// ([`DrawnWorld::chunk_stamp`]).
fn stamps_around(world: &impl DrawnWorld, place: IVec3) -> Vec<u64> {
    let chunk = |side: i32| {
        let edge = place.xz().saturating_add(IVec2::splat(side));
        edge.div_euclid(IVec2::splat(CHUNK_SIDE))
    };
    let (first, last) = (chunk(-AROUND), chunk(AROUND));
    (first.y..=last.y)
        .flat_map(|z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
        .map(|chunk| world.chunk_stamp(chunk))
        .collect()
}

/// The picture without any light, as the lighting steps look it up from the
/// start.
pub(super) fn dark_picture() -> Image {
    let size = Extent3d {
        width: SIDE as u32,
        height: SIDE as u32,
        // The last layer tells where the light is ([`texels`]).
        depth_or_array_layers: SIDE as u32 + 1,
    };
    let mut image = Image::new_fill(
        size,
        TextureDimension::D3,
        &[0; 4],
        TextureFormat::R32Uint,
        RenderAssetUsages::default(),
    );
    // The materials keep the texture they were given, so a new picture is
    // written into it.
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image
}

/// Shows `texels` in the picture of the light, or none for `None`.
fn show(images: Option<ResMut<Assets<Image>>>, texels: Option<Vec<u32>>) {
    let Some(mut images) = images else {
        return;
    };
    let Some(mut image) = images.get_mut(&HELD_LIGHT) else {
        return;
    };
    let Some(data) = image.data.as_mut() else {
        return;
    };
    match texels {
        Some(texels) => {
            let bytes = texels.iter().flat_map(|texel| texel.to_le_bytes());
            data.iter_mut().zip(bytes).for_each(|(to, byte)| *to = byte);
        }
        None => data.fill(0),
    }
}

/// Where the picture holds the texel `at`, counted from its lowest corner: x
/// fastest, then y, then z. `None` outside it.
fn index(at: IVec3) -> Option<usize> {
    let within = at.min_element() >= 0 && at.x < SIDE && at.y < SIDE && at.z <= SIDE;
    within.then_some(((at.z * SIDE + at.y) * SIDE + at.x) as usize)
}

/// What the picture shows of `light`, the light of a torch in hand at
/// `place`: for each block around, the light level on its faces towards each
/// of the [`SIDES`]. The last layer begins with the block of the first texel,
/// as x, y and z, and a 1 that tells there is light.
///
/// A pixel at the edge of a face can be looked up just beside the face, at a
/// block that shows none there. So such a block has the brightest light of the
/// blocks beside it that do.
fn texels(world: &impl DrawnWorld, light: &ChunkLight, place: IVec3) -> Vec<u32> {
    let corner = place.saturating_sub(IVec3::splat(AROUND));
    let count = (SIDE * SIDE * (SIDE + 1)) as usize;
    let mut shown: Vec<[Option<u8>; 6]> = vec![[None; 6]; count];
    // Light loses a level with each block, so it reaches no farther than this,
    // counted along the axes and added up.
    let near = || {
        (-AROUND..=AROUND).flat_map(|y| {
            let left = AROUND - y.abs();
            (-left..=left).flat_map(move |z| {
                let left = left - z.abs();
                (-left..=left).map(move |x| IVec3::new(x, y, z) + IVec3::splat(AROUND))
            })
        })
    };
    for at in near() {
        if let Some(sides) = index(at).and_then(|index| shown.get_mut(index)) {
            *sides = levels_on(world, light, corner.saturating_add(at));
        }
    }
    let level = |at: IVec3, side: usize| {
        let sides = index(at).and_then(|index| shown.get(index))?;
        sides[side]
    };
    let mut texels = vec![0; count];
    for at in near() {
        let sides = (0..SIDES.len()).map(|side| {
            let beside = || {
                SIDES
                    .iter()
                    .filter_map(|step| level(at + *step, side))
                    .max()
            };
            u32::from(level(at, side).or_else(beside).unwrap_or(0)) << (4 * side)
        });
        let texel = sides.sum();
        if let Some(kept) = index(at).and_then(|index| texels.get_mut(index)) {
            *kept = texel;
        }
    }
    let head = [corner.x as u32, corner.y as u32, corner.z as u32, 1];
    for (x, number) in (0..).zip(head) {
        if let Some(kept) = index(IVec3::new(x, 0, SIDE)).and_then(|index| texels.get_mut(index)) {
            *kept = number;
        }
    }
    texels
}

/// The light level of `light` on the faces of the block at `pos` towards each
/// of the [`SIDES`], as the drawn land lights them (`super::flat_world`);
/// `None` for a side with no face.
fn levels_on(world: &impl DrawnWorld, light: &ChunkLight, pos: IVec3) -> [Option<u8>; 6] {
    let Some(id) = world.block_id(pos).filter(|_| world.is_solid(pos)) else {
        return [None; 6];
    };
    // A plant and a torch are lit by the light in their own place.
    if id == torch::ID || Plant::from_id(id).is_some() {
        return [Some(light.at(pos).blocks); 6];
    }
    // The faces of a block that does not fill its place, such as a door, can
    // be seen beside a full block too.
    let full = !world.see_through(pos);
    SIDES.map(|side| {
        let beside = pos.saturating_add(side);
        let covered = full && world.is_solid(beside) && !world.see_through(beside);
        (!covered).then(|| Lit::on_face(world, pos, side, Some(light)).blocks)
    })
}

#[cfg(test)]
mod tests {
    use bevy::mesh::MeshTag;

    use super::super::block_light::{BlockMaterial, WaterMaterial};
    use super::super::flat_world::{
        FlatWorldPlugin, OutOfDepthMaterial, block_material, chunk_faces, pack_light,
    };
    use super::super::loose_light::LooseBlock;
    use super::super::test_cave::{Cave, IN_ROOM, TORCH};
    use super::*;
    use crate::app_state::AppState;
    use crate::assets::lookup::AssetLookup;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::chest::CHEST_ID;
    use crate::blocks::kinds::door;
    use crate::blocks::kinds::fence::FENCE_ID;
    use crate::blocks::kinds::snow::SNOW_ID;
    use crate::blocks::kinds::stairs::Stairs;
    use crate::items::stack::ItemStack;
    use crate::light::BRIGHTEST;

    const DIRT: &str = "wanderlands:block:dirt";

    /// The level that `texels` gives a face towards `normal` at `point`,
    /// looked up as the lighting step does it.
    fn level_at(texels: &[u32], point: Vec3, normal: IVec3) -> u8 {
        let head = |x: i32| texels[index(IVec3::new(x, 0, SIDE)).unwrap_or_default()] as i32;
        assert_eq!(head(3), 1, "there is light");
        let first = IVec3::new(head(0), head(1), head(2));
        let block = (point - normal.as_vec3() * 0.03).floor().as_ivec3();
        let side = SIDES.iter().position(|side| *side == normal);
        // A plant's faces stand across its place; all its levels are alike.
        let side = side.unwrap_or_default();
        index(block - first).map_or(0, |at| (texels[at] >> (4 * side) & 15) as u8)
    }

    #[test]
    fn a_torch_in_hand_lights_the_blocks_as_one_placed_where_the_player_is() {
        // specification/PLAYER.md, Light in hand: the light is that of a torch
        // set at the player's place. So every face of the land is as bright as
        // in the same cave with a torch there.
        let mut cave = Cave::default();
        for (pos, id) in [
            (IN_ROOM, DIRT),
            (IVec3::new(6, 1, 5), Stairs::STONE_ID),
            (IVec3::new(5, 1, 8), CHEST_ID),
            (IVec3::new(6, 1, 8), FENCE_ID),
            (IVec3::new(7, 1, 4), door::ID),
            (IVec3::new(9, 1, 8), BED.id),
            (IVec3::new(8, 1, 9), SNOW_ID),
            (IVec3::new(9, 1, 5), Plant::ALL[0].id()),
            (IVec3::new(5, 1, 4), WATER_ID),
            // Water in the floor, with open air two blocks above it.
            (IVec3::new(7, 0, 7), WATER_ID),
        ] {
            cave.set(pos, id);
        }
        let light = ChunkLight::of_one(&cave, TORCH, TORCH_LIGHT);
        let in_hand = light.map(|light| texels(&cave, &light, TORCH));
        let in_hand = in_hand.unwrap_or_default();
        cave.set(TORCH, torch::ID);
        let mut lit = 0;
        for (look, faces) in chunk_faces(&cave, IVec2::ZERO) {
            if look.id == torch::ID {
                continue;
            }
            // As the lighting step of water: the surface, its only face drawn
            // for one side alone, is looked up as from above.
            let surface =
                look.id == WATER_ID && !block_material(&look, |_| Handle::default()).double_sided;
            let corners: Vec<Vec3> = faces.positions.iter().map(|at| Vec3::from(*at)).collect();
            for (quad, corners) in corners.chunks(4).enumerate() {
                let normal = faces.normal_at(quad * 4);
                let middle = corners.iter().sum::<Vec3>() / 4.0;
                for (corner, at) in corners.iter().enumerate() {
                    let within = at.lerp(middle, 0.02);
                    let towards = if surface { normal.abs() } else { normal };
                    let blocks = level_at(&in_hand, within, towards);
                    let [shown, _] = pack_light(Lit { blocks, lost: 0 });
                    let [placed, _] = faces.light_of(quad * 4 + corner);
                    assert_eq!(shown, placed, "{} at {within} to {normal}", look.id);
                    lit += usize::from(placed > 0);
                }
            }
        }
        assert!(lit > 400, "the room is lit: {lit} corners");
    }

    #[test]
    fn the_edge_of_a_face_is_not_dark_where_it_is_looked_up_beside_it() {
        let mut cave = Cave::default();
        cave.set(IN_ROOM, DIRT);
        let light = ChunkLight::of_one(&cave, TORCH, TORCH_LIGHT);
        let texels = light.map(|light| texels(&cave, &light, TORCH));
        let texels = texels.unwrap_or_default();
        // The side of the dirt towards the torch, and just past its edge
        // towards +z, where air is.
        let (inside, outside) = (Vec3::new(5.0, 1.5, 6.5), Vec3::new(5.0, 1.5, 7.0));
        let level = level_at(&texels, inside, IVec3::X);
        assert_eq!(level, TORCH_LIGHT - 3);
        assert_eq!(level_at(&texels, outside, IVec3::X), level);
    }

    /// An app that draws `cave`, with a player at the torch's place who has
    /// torches in the first slot and dirt in the second.
    fn app_in(cave: Cave) -> App {
        let mut hotbar = std::array::from_fn(|_| None);
        hotbar[0] = Some(ItemStack::new(torch::ITEM_ID, 1));
        hotbar[1] = Some(ItemStack::new("wanderlands:item:dirt", 1));
        let inventory = Inventory::from_slots(hotbar, std::array::from_fn(|_| None), 0);
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            AssetPlugin::default(),
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<BlockMaterial>()
        .init_asset::<WaterMaterial>()
        .init_asset::<OutOfDepthMaterial>()
        .init_asset::<Image>()
        .init_resource::<AssetLookup>()
        .init_state::<AppState>()
        .insert_resource(cave)
        .insert_resource(inventory)
        .add_plugins(FlatWorldPlugin::<Cave>::shown_in(AppState::MainMenu));
        if let Some(mut images) = app.world_mut().get_resource_mut::<Assets<Image>>() {
            let kept = images.insert(&HELD_LIGHT, dark_picture());
            assert!(kept.is_ok());
        }
        app.world_mut().spawn(Body::at(middle_of(TORCH), 0.0));
        app.update();
        app.update();
        app
    }

    /// The middle of the bottom of the place `pos`.
    fn middle_of(pos: IVec3) -> Vec3 {
        pos.as_vec3() + Vec3::new(0.5, 0.0, 0.5)
    }

    /// The light level that the torch in hand gives at `pos`, once a frame has
    /// passed. The picture the lighting steps look up tells of light just when
    /// there is some.
    fn level_after_a_frame(app: &mut App, pos: IVec3) -> u8 {
        app.update();
        let held = app.world().resource::<HeldLight>();
        let picture = app.world().resource::<Assets<Image>>().get(&HELD_LIGHT);
        let data = picture.and_then(|picture| picture.data.as_deref());
        let shown = data.is_some_and(|data| data.iter().any(|byte| *byte != 0));
        assert_eq!(shown, held.carried.is_some(), "the picture is up to date");
        held.at(pos).blocks
    }

    fn walk_to(app: &mut App, place: IVec3) {
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet = middle_of(place);
        }
    }

    #[test]
    fn the_light_goes_with_the_player_and_ends_when_no_torch_is_in_hand() {
        // specification/PLAYER.md, Light in hand.
        let mut app = app_in(Cave::default());
        let from_torch = TORCH_LIGHT - 4;
        assert_eq!(level_after_a_frame(&mut app, IN_ROOM), from_torch);
        // It moves with the player, and what lies behind goes dark: from the
        // ground above the room no light comes into it.
        walk_to(&mut app, TORCH + IVec3::X);
        assert_eq!(level_after_a_frame(&mut app, IN_ROOM), from_torch - 1);
        let above = IVec3::new(6, 5, 6);
        walk_to(&mut app, above);
        assert_eq!(level_after_a_frame(&mut app, IN_ROOM), 0);
        assert_eq!(level_after_a_frame(&mut app, above), TORCH_LIGHT);
        walk_to(&mut app, TORCH);
        assert_eq!(level_after_a_frame(&mut app, IN_ROOM), from_torch);
        // Another slot, and back.
        app.world_mut().resource_mut::<Inventory>().select(1);
        assert_eq!(level_after_a_frame(&mut app, TORCH), 0);
        app.world_mut().resource_mut::<Inventory>().select(0);
        assert_eq!(level_after_a_frame(&mut app, IN_ROOM), from_torch);
        // The torch is dropped.
        let dropped = app
            .world_mut()
            .resource_mut::<Inventory>()
            .take_selected(true);
        assert!(dropped.is_some());
        assert_eq!(level_after_a_frame(&mut app, TORCH), 0);
    }

    #[test]
    fn a_torch_in_hand_gives_no_light_while_the_head_is_under_water() {
        // specification/PLAYER.md, Light in hand: with only the feet in water
        // it still does.
        let mut cave = Cave::default();
        cave.set(TORCH, WATER_ID);
        let mut app = app_in(cave);
        assert!(level_after_a_frame(&mut app, IN_ROOM) > 0);
        let head = TORCH + IVec3::Y;
        app.world_mut().resource_mut::<Cave>().set(head, WATER_ID);
        assert_eq!(level_after_a_frame(&mut app, IN_ROOM), 0);
    }

    #[test]
    fn the_light_changes_with_the_blocks_around_the_player() {
        let mut app = app_in(Cave::default());
        assert!(level_after_a_frame(&mut app, IN_ROOM) > 0);
        // A wall between the player and the place shuts the light out.
        for z in 4..10 {
            for y in 1..3 {
                let wall = IVec3::new(6, y, z);
                app.world_mut().resource_mut::<Cave>().set(wall, DIRT);
            }
        }
        assert_eq!(level_after_a_frame(&mut app, IN_ROOM), 0);
    }

    #[test]
    fn a_creature_stands_in_the_light_of_the_torch_in_hand() {
        // Creatures and lying items belong to no chunk: they show the light of
        // their place.
        let mut app = app_in(Cave::default());
        let child = app.world_mut().spawn_empty().id();
        app.world_mut()
            .spawn((
                Transform::from_translation(middle_of(IN_ROOM)),
                LooseBlock::with_middle(Vec3::Y * 0.5),
            ))
            .add_child(child);
        let tag = |app: &mut App| {
            app.update();
            app.update();
            app.world().get::<MeshTag>(child).map(|tag| tag.value)
        };
        let packed = |blocks: u8| {
            let [blocks, lost] = pack_light(Lit {
                blocks,
                lost: BRIGHTEST,
            });
            Some(u32::from(blocks) | u32::from(lost) << 16)
        };
        assert_eq!(tag(&mut app), packed(TORCH_LIGHT - 4));
        app.world_mut().resource_mut::<Inventory>().select(1);
        assert_eq!(tag(&mut app), packed(0));
    }

    #[test]
    fn the_light_ends_with_the_game() {
        let mut app = app_in(Cave::default());
        assert!(level_after_a_frame(&mut app, TORCH) > 0);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        assert_eq!(level_after_a_frame(&mut app, TORCH), 0);
    }
}

//! The look of items lying in the world: each lying item is an entity of its
//! own, drawn as a small block with the look its kind has when placed, at
//! the place the item lies (`specification/ITEMS.md`, Inventory and
//! stacking). Items of one kind lying in one place are each drawn, and may
//! overlap (`game-mechanics/MISC.md`, Picking up).

use std::collections::HashSet;
use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::inventory::drops::{ItemWorld, LyingItem};

use super::falling::falling_faces;
use super::flat_world::{BlockLooks, DrawStores};

/// The edge of the small block a lying item is drawn as, in blocks.
/// Placeholder: no spec gives the size of a lying item.
pub const ITEM_SIZE: f32 = 0.25;

/// The drawn entity of the lying item with this key.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DroppedItem(pub u64);

/// Draws the items lying in the world `W`. The world area adds it for the
/// world it shows.
pub struct DroppedLooksPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for DroppedLooksPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: ItemWorld> Plugin for DroppedLooksPlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, draw_dropped::<W>.run_if(in_state(AppState::InGame)));
    }
}

/// Where the drawn block of `item` has its bottom corner: centred on the
/// item's place, standing on its bottom.
fn drawn_corner(item: &LyingItem) -> Vec3 {
    item.position - Vec3::new(ITEM_SIZE / 2.0, 0.0, ITEM_SIZE / 2.0)
}

/// Moves the entity of each lying item to where it lies, gives each new item
/// an entity of its own and takes away the entity of each item that is gone.
fn draw_dropped<W: ItemWorld>(
    mut commands: Commands,
    stores: Option<DrawStores>,
    block_looks: Option<ResMut<BlockLooks>>,
    lookup: Option<Res<AssetLookup>>,
    world: Option<Res<W>>,
    mut drawn: Query<(Entity, &DroppedItem, &mut Transform)>,
) {
    let items = world
        .as_deref()
        .map_or(&[][..], |world| world.lying_items());
    let mut seen = HashSet::new();
    for (entity, dropped, mut transform) in &mut drawn {
        match items.iter().find(|item| item.key == dropped.0) {
            Some(item) => {
                let corner = drawn_corner(item);
                if transform.translation != corner {
                    transform.translation = corner;
                }
                seen.insert(dropped.0);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    let new: Vec<&LyingItem> = items
        .iter()
        .filter(|item| !seen.contains(&item.key))
        .collect();
    if new.is_empty() {
        return;
    }
    // Without the renderer's stores (a test app), the entities are still
    // made, with no mesh.
    let mut looks = stores.zip(block_looks).zip(lookup);
    for item in new {
        let mut entity = commands.spawn((
            DroppedItem(item.key),
            DespawnOnExit(AppState::InGame),
            Transform::from_translation(drawn_corner(item)).with_scale(Vec3::splat(ITEM_SIZE)),
            Visibility::default(),
        ));
        let Some(((stores, block_looks), lookup)) = looks.as_mut() else {
            continue;
        };
        for (look, faces) in falling_faces(&item.stack.id) {
            match faces.mesh() {
                Ok(mesh) => {
                    let material = block_looks.material(&look, stores, lookup);
                    let mesh = stores.meshes.add(mesh);
                    entity.with_child((Mesh3d(mesh), MeshMaterial3d(material)));
                }
                Err(error) => error!("the mesh of lying {} could not be built: {error}", look.id),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::stack::ItemStack;
    use crate::player::ground::Ground;
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[derive(Resource, Default)]
    struct Items(Vec<LyingItem>);

    impl Ground for Items {
        fn is_solid(&self, _pos: IVec3) -> bool {
            false
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::ZERO
        }
    }

    impl ItemWorld for Items {
        fn lying_items(&self) -> &[LyingItem] {
            &self.0
        }

        fn lying_items_mut(&mut self) -> &mut Vec<LyingItem> {
            &mut self.0
        }

        fn put_item(&mut self, position: Vec3, stack: ItemStack, can_pick_up: bool) {
            let key = self.0.len() as u64 + 1;
            self.0.push(LyingItem {
                key,
                chunk: IVec2::ZERO,
                stack,
                position,
                velocity: Vec3::ZERO,
                ticks_lying: 0,
                can_pick_up,
            });
        }

        fn holds(&self, _pos: IVec3) -> bool {
            true
        }
    }

    fn drawn(app: &mut App) -> Vec<u64> {
        let mut query = app.world_mut().query::<&DroppedItem>();
        let mut keys: Vec<u64> = query.iter(app.world()).map(|d| d.0).collect();
        keys.sort_unstable();
        keys
    }

    #[test]
    fn each_lying_item_is_an_entity_of_its_own() {
        // The user's decision: dropped items do not join on the ground, even
        // two of one kind in one place.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .init_resource::<Items>()
            .add_plugins(DroppedLooksPlugin::<Items>::default());
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        for _ in 0..2 {
            app.world_mut().resource_mut::<Items>().put_item(
                Vec3::new(1.5, 65.0, 1.5),
                ItemStack::new("wanderlands:dirt", 1),
                true,
            );
        }
        app.update();
        assert_eq!(drawn(&mut app), vec![1, 2]);
        app.world_mut().resource_mut::<Items>().0.remove(0);
        app.update();
        assert_eq!(drawn(&mut app), vec![2], "a picked-up item is not drawn");
    }
}

//! The look of items lying in the world: each lying item is an entity of its
//! own, drawn as a small block with the look its kind has when placed, at
//! the place the item lies (`specification/ITEMS.md`, Inventory and
//! stacking). Items of one kind lying in one place are each drawn, and may
//! overlap (`game-mechanics/MISC.md`, Picking up).
//!
//! A lying item is drawn hovering above the block below, bobbing up and down
//! and spinning about its upright axis, each item at phases of its own. Only
//! the drawing moves: the item's place for falling and pickup stays where it
//! lies. Items lying in one spot are drawn inside one another, never side by
//! side.

use std::collections::HashSet;
use std::f32::consts::{PI, TAU};
use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::inventory::drops::{ItemWorld, LyingItem};

use super::falling::item_faces;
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

/// The time of one full bob, up and down, in seconds
/// (`specification/ITEMS.md`, Inventory and stacking).
pub const BOB_PERIOD: f32 = PI;

/// The lowest the drawn item's bottom bobs above the block below, in blocks.
pub const BOB_LOW: f32 = 0.0625;

/// The highest the drawn item's bottom bobs above the block below, in blocks.
pub const BOB_HIGH: f32 = 0.2625;

/// The height the drawn item hovers at above the block below, in blocks: the
/// middle of the bob, around which it moves up and down.
pub const HOVER_HEIGHT: f32 = (BOB_LOW + BOB_HIGH) / 2.0;

/// How fast the drawn item spins about its upright axis, in radians per
/// second.
pub const SPIN_SPEED: f32 = 1.0;

/// How far above its place the drawn item's bottom is `seconds` into the
/// game, for an item whose bob starts at `phase` radians.
pub fn bob_offset(seconds: f32, phase: f32) -> f32 {
    let amplitude = (BOB_HIGH - BOB_LOW) / 2.0;
    HOVER_HEIGHT + amplitude * (TAU / BOB_PERIOD * seconds + phase).sin()
}

/// The angle the drawn item is turned by about its upright axis `seconds`
/// into the game, for an item whose spin starts at `phase` radians.
pub fn spin_angle(seconds: f32, phase: f32) -> f32 {
    (phase + SPIN_SPEED * seconds).rem_euclid(TAU)
}

/// The phases, in radians from 0 to a full turn, at which the item with
/// `key` starts its bob and its spin. They are drawn at random from the key,
/// so each item has its own and keeps it without being saved.
pub fn phases(key: u64) -> (f32, f32) {
    let bits = mix(key);
    let turn = |part: u64| (part & 0xFF_FFFF) as f32 / (1u32 << 24) as f32 * TAU;
    (turn(bits >> 32), turn(bits))
}

/// Scatters the bits of `key` so neighbouring keys give unrelated numbers.
fn mix(key: u64) -> u64 {
    let mut z = key.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Where and how the drawn block of `item` is placed `seconds` into the
/// game: its bottom centre above the item's place by the bob, turned by the
/// spin, at the size of a lying item. The item's place itself stays as it is.
fn drawn_transform(item: &LyingItem, seconds: f32) -> Transform {
    let (bob_phase, spin_phase) = phases(item.key);
    Transform::from_translation(item.position + Vec3::Y * bob_offset(seconds, bob_phase))
        .with_rotation(Quat::from_rotation_y(spin_angle(seconds, spin_phase)))
        .with_scale(Vec3::splat(ITEM_SIZE))
}

/// Where the faces of a lying item sit in its drawn entity: the block's
/// faces run from its bottom corner, so they are moved to have the bottom
/// centre at the entity's place, which the item spins about.
fn faces_offset() -> Transform {
    Transform::from_xyz(-0.5, 0.0, -0.5)
}

/// Moves the entity of each lying item to where it lies, gives each new item
/// an entity of its own and takes away the entity of each item that is gone.
fn draw_dropped<W: ItemWorld>(
    mut commands: Commands,
    stores: Option<DrawStores>,
    block_looks: Option<ResMut<BlockLooks>>,
    lookup: Option<Res<AssetLookup>>,
    world: Option<Res<W>>,
    time: Res<Time>,
    mut drawn: Query<(Entity, &DroppedItem, &mut Transform)>,
) {
    let seconds = time.elapsed_secs();
    let items = world
        .as_deref()
        .map_or(&[][..], |world| world.lying_items());
    let mut seen = HashSet::new();
    for (entity, dropped, mut transform) in &mut drawn {
        match items.iter().find(|item| item.key == dropped.0) {
            Some(item) => {
                let placed = drawn_transform(item, seconds);
                if *transform != placed {
                    *transform = placed;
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
            drawn_transform(item, seconds),
            Visibility::default(),
        ));
        let Some(((stores, block_looks), lookup)) = looks.as_mut() else {
            continue;
        };
        for (look, faces) in item_faces(&item.stack) {
            match faces.mesh() {
                Ok(mesh) => {
                    let material = block_looks.material(&look, stores, lookup);
                    let mesh = stores.meshes.add(mesh);
                    let parent = entity.id();
                    let mut child = entity.commands();
                    let mut child = child.spawn((Mesh3d(mesh), faces_offset(), ChildOf(parent)));
                    material.put_on(&mut child, false);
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

    fn in_game_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .init_resource::<Items>()
            .add_plugins(DroppedLooksPlugin::<Items>::default());
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// Seconds from 0 to 20, in steps of a hundredth of a second.
    fn moments() -> impl Iterator<Item = f32> {
        (0..2000).map(|step| step as f32 * 0.01)
    }

    #[test]
    fn the_hover_height_lies_inside_the_bob() {
        const { assert!(BOB_LOW < HOVER_HEIGHT && HOVER_HEIGHT < BOB_HIGH) };
        // With no phase, the bob starts at its middle: the hover height.
        assert!((bob_offset(0.0, 0.0) - 0.1625).abs() < 1.0e-6);
    }

    #[test]
    fn the_bob_stays_between_its_lowest_and_highest() {
        for phase in [0.0, 1.0, 2.5, 4.0, TAU] {
            let offsets: Vec<f32> = moments().map(|s| bob_offset(s, phase)).collect();
            let low = offsets.iter().copied().fold(f32::MAX, f32::min);
            let high = offsets.iter().copied().fold(f32::MIN, f32::max);
            assert!(low >= BOB_LOW - 1.0e-5, "below the bob: {low}");
            assert!(high <= BOB_HIGH + 1.0e-5, "above the bob: {high}");
            assert!(low < BOB_LOW + 1.0e-3, "never near the bottom: {low}");
            assert!(high > BOB_HIGH - 1.0e-3, "never near the top: {high}");
        }
    }

    #[test]
    fn the_bob_moves_over_time_and_repeats_every_pi_seconds() {
        let phase = 0.7;
        assert!((bob_offset(0.0, phase) - bob_offset(0.5, phase)).abs() > 1.0e-3);
        for seconds in [0.0, 0.3, 1.0, 2.2] {
            let now = bob_offset(seconds, phase);
            let later = bob_offset(seconds + PI, phase);
            assert!((now - later).abs() < 1.0e-4, "{now} then {later}");
        }
    }

    #[test]
    fn the_spin_turns_one_radian_per_second() {
        let phase = 0.25;
        assert!((spin_angle(0.0, phase) - 0.25).abs() < 1.0e-6);
        assert!((spin_angle(1.0, phase) - 1.25).abs() < 1.0e-5);
        assert!((spin_angle(3.0, phase) - 3.25).abs() < 1.0e-5);
        let after_a_turn = spin_angle(TAU, phase);
        assert!((after_a_turn - phase).abs() < 1.0e-4, "{after_a_turn}");
    }

    #[test]
    fn each_item_has_phases_of_its_own_that_it_keeps() {
        let all: Vec<(f32, f32)> = (1..=50).map(phases).collect();
        for &(bob, spin) in &all {
            assert!((0.0..=TAU).contains(&bob) && (0.0..=TAU).contains(&spin));
        }
        let mut bobs: Vec<f32> = all.iter().map(|p| p.0).collect();
        bobs.sort_by(f32::total_cmp);
        bobs.dedup();
        assert!(bobs.len() > 45, "too many items bob in step");
        assert_eq!(phases(7), phases(7), "an item keeps its phases");
        assert_ne!(phases(7).0, phases(7).1, "bob and spin start apart");
    }

    #[test]
    fn items_in_one_spot_are_drawn_overlapping_at_their_own_place() {
        // The user's decision: items lying in one spot are drawn inside one
        // another, not side by side and not as one, and only the drawing
        // hovers: the items' places do not move.
        let mut app = in_game_app();
        let spot = Vec3::new(1.5, 65.0, 1.5);
        for _ in 0..3 {
            app.world_mut().resource_mut::<Items>().put_item(
                spot,
                ItemStack::new("wanderlands:dirt", 1),
                true,
            );
        }
        app.update();
        app.update();
        let mut query = app.world_mut().query::<(&DroppedItem, &Transform)>();
        let placed: Vec<(u64, Transform)> =
            query.iter(app.world()).map(|(d, t)| (d.0, *t)).collect();
        assert_eq!(placed.len(), 3, "each item is drawn, none merged");
        for (_, transform) in &placed {
            let at = transform.translation;
            assert_eq!((at.x, at.z), (spot.x, spot.z), "not side by side");
            let above = at.y - spot.y;
            assert!(
                (BOB_LOW - 1.0e-4..=BOB_HIGH + 1.0e-4).contains(&above),
                "hovers {above} above its place"
            );
        }
        let rotations: HashSet<u32> = placed
            .iter()
            .map(|(_, t)| t.rotation.to_axis_angle().1.to_bits())
            .collect();
        assert!(rotations.len() > 1, "the items spin at phases of their own");
        let items = &app.world().resource::<Items>().0;
        assert_eq!(items.len(), 3, "the lying items stay separate");
        assert!(items.iter().all(|item| item.position == spot));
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

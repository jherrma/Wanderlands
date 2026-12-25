//! How the made world is drawn: which look each of its blocks has, which of its
//! chunks are drawn and when one is drawn again.

use bevy::prelude::*;

use super::clouds::CloudWorld;
use super::flat_world::{DrawnWorld, face_of};
use crate::blocks::breaking::block_face_texture;
use crate::blocks::kinds::bed;
use crate::blocks::kinds::chest::{self, Joined};
use crate::blocks::kinds::crops::{self, Crop, TILLED_DIRT_ID};
use crate::blocks::kinds::door::{self, Door, Half};
use crate::blocks::kinds::fence;
use crate::blocks::kinds::furnace;
use crate::blocks::kinds::leaves::{self, Leaves};
use crate::blocks::kinds::sapling::SAPLING_ID;
use crate::blocks::kinds::stairs::{Facing, Stairs};
use crate::blocks::kinds::torch::Mount;
use crate::blocks::kinds::wood::{Log, LogAxis, WoodBlock, WoodKind};
use crate::blocks::shape::boxes_at;
use crate::blocks::state::{FACING, ORIENTATION, TREE_TYPE};
use crate::blocks::tree_type::{TreeType, tree_of};
use crate::world::streaming::{MadeWorld, nearness};
use crate::worldgen::WorldSeed;

/// The clouds over the made world take their shapes from its seed.
impl CloudWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }
}

/// How many rings of chunks around the chunk a player stands in keep their
/// faces once drawn (issue #676): five by five chunks, the reach of a
/// player's hands and more.
const KEPT_FACES_RING: i64 = 2;

/// The made world is drawn chunk by chunk: every made chunk, each drawn
/// again when its stamp changes.
impl DrawnWorld for MadeWorld {
    /// The made world has no square of its own; its chunks are drawn.
    fn width(&self) -> i32 {
        0
    }

    /// A torch set on a side of a block, a state of the torch, leans towards
    /// that block.
    fn support_side(&self, pos: IVec3) -> IVec3 {
        self.block_states(pos)
            .get(FACING)
            .and_then(Mount::from_state_value)
            .filter(|mount| matches!(mount, Mount::Side(_)))
            .map_or(IVec3::ZERO, |mount| -mount.face())
    }

    /// A door's panel follows its facing, its hinge and whether it is open,
    /// states of the block.
    fn door(&self, pos: IVec3) -> Option<Door> {
        door::door_at(self, pos)
    }

    /// The near and the far square of a bed are states of the block.
    fn other_half_of_bed(&self, pos: IVec3) -> Option<IVec3> {
        bed::other_half(self, pos)
    }

    /// A fence follows the blocks beside it, stairs their facing, a gate
    /// whether it is open and a chest which half of a large chest it is.
    fn block_boxes(&self, pos: IVec3) -> Vec<(Vec3, Vec3)> {
        boxes_at(self, pos)
    }

    /// Logs, planks, wooden stairs, leaves and saplings show the texture of
    /// their tree type, a state of the block, oak where they are given none; a log shows its rings at
    /// its ends and its bark along it. A furnace shows its front on the side
    /// its facing names, lit while it burns, and a chest its front likewise.
    fn face_look(&self, pos: IVec3, normal: IVec3) -> (Option<String>, Option<IVec3>) {
        let id = self.block_id(pos);
        let states = self.block_states(pos);
        if id == Some(furnace::FURNACE_ID) {
            return (Some(furnace::face_texture(states, normal).to_owned()), None);
        }
        if id == Some(chest::CHEST_ID) {
            return (Some(chest::face_texture(states, normal).to_owned()), None);
        }
        if id == Some(door::ID) {
            let texture = match Door::from_states(states).half {
                Half::Lower => door::LOWER_TEXTURE,
                Half::Upper => door::UPPER_TEXTURE,
            };
            return (Some(texture.to_owned()), None);
        }
        if id.is_some_and(|id| fence::fence(id).is_some()) {
            return (Some(fence::WOOD_TEXTURE.to_owned()), None);
        }
        let tree = tree_of(states);
        match (id, tree) {
            (Some(Stairs::WOODEN_ID), Some(tree)) => {
                let texture = Stairs::Wooden(tree).texture();
                (texture.map(str::to_owned), None)
            }
            (Some(id), Some(tree)) if id == WoodKind::Log.id() => {
                let axis = states
                    .get(ORIENTATION)
                    .and_then(LogAxis::from_state_value)
                    .unwrap_or(LogAxis::Y);
                let log = Log { tree, axis };
                (Some(log.face_texture(normal).to_owned()), log.grain(normal))
            }
            (Some(id), Some(tree)) if id == WoodKind::Planks.id() => {
                let planks = WoodBlock {
                    kind: WoodKind::Planks,
                    tree,
                };
                (Some(planks.texture().to_owned()), None)
            }
            (Some(leaves::ID), Some(tree)) => (Some(Leaves { tree }.texture().to_owned()), None),
            (Some(id), _) if Crop::from_id(id).is_some() => {
                let look = Crop::from_id(id).map(|crop| crop.texture(crops::stage(states)));
                (look.map(str::to_owned), None)
            }
            (Some(id @ (TILLED_DIRT_ID | SAPLING_ID)), _) => {
                let face = face_of(normal);
                (block_face_texture(id, states, face), None)
            }
            _ => (self.texture(pos, face_of(normal)), None),
        }
    }

    fn look_follows_states(&self, id: &str) -> bool {
        id == WoodKind::Log.id()
            || id == WoodKind::Planks.id()
            || id == Stairs::WOODEN_ID
            || id == leaves::ID
            || id == furnace::FURNACE_ID
            || id == chest::CHEST_ID
            || id == door::ID
            || id == TILLED_DIRT_ID
            || id == SAPLING_ID
            || Crop::from_id(id).is_some()
    }

    /// The tree type and the orientation of the block, the states its look
    /// follows ([`DrawnWorld::face_look`]), each as its place in the list
    /// of its values, with 0 where the block has none; for a furnace, its
    /// facing and whether it is lit; for a chest, its facing and which half of a
    /// large chest it is; for tilled dirt, whether it is wet.
    fn look_state(&self, pos: IVec3) -> u32 {
        let states = self.block_states(pos);
        let place_of = |facing: Facing| {
            Facing::ALL
                .iter()
                .position(|known| *known == facing)
                .map_or(0, |at| at as u32)
        };
        if self.block_id(pos) == Some(furnace::FURNACE_ID) {
            return place_of(furnace::facing(states)) + 4 * u32::from(furnace::is_lit(states));
        }
        if self.block_id(pos) == Some(chest::CHEST_ID) {
            return place_of(chest::facing(states)) + 4 * Joined::from_states(states) as u32;
        }
        // A door's look follows only its half.
        if self.block_id(pos) == Some(door::ID) {
            return u32::from(Door::from_states(states).half == Half::Upper);
        }
        if self.block_id(pos) == Some(TILLED_DIRT_ID) {
            return u32::from(crops::is_wet(states));
        }
        let place = |found: Option<usize>| found.map_or(0, |at| at as u32 + 1);
        let tree = place(
            states
                .get(TREE_TYPE)
                .and_then(TreeType::from_state_value)
                .and_then(|tree| TreeType::ALL.iter().position(|known| *known == tree)),
        );
        let axis = place(
            states
                .get(ORIENTATION)
                .and_then(LogAxis::from_state_value)
                .and_then(|axis| LogAxis::ALL.iter().position(|known| *known == axis)),
        );
        // A crop's growth stage: its own states, which no tree type or
        // orientation shares.
        let stage = Crop::from_id(self.block_id(pos).unwrap_or_default())
            .map_or(0, |_| u32::from(crops::stage(states)));
        tree * 4 + axis + stage * 64
    }

    /// The chunks whose eight neighbours are made too, nearest to a player
    /// first, so the land around the player is drawn first and each chunk
    /// once (issues #498 and #675).
    fn drawn_chunks(&self) -> Vec<IVec2> {
        self.drawable_chunks()
    }

    fn chunk_stamp(&self, chunk: IVec2) -> u64 {
        MadeWorld::chunk_stamp(self, chunk)
    }

    fn chunk_block_stamp(&self, chunk: IVec2) -> u64 {
        MadeWorld::chunk_block_stamp(self, chunk)
    }

    fn changed_since(&self, chunk: IVec2, stamp: u64) -> Option<Vec<IVec3>> {
        MadeWorld::changed_since(self, chunk, stamp)
    }

    /// The caves under the land are many faces that no eye on the surface
    /// sees (issue #719).
    fn hides_caves(&self) -> bool {
        true
    }

    fn drawn_layout(&self) -> Option<u64> {
        Some(self.layout())
    }

    fn latest_stamp(&self) -> Option<u64> {
        Some(MadeWorld::latest_stamp(self))
    }

    fn restamped_since(&self, stamp: u64) -> Option<Vec<IVec2>> {
        MadeWorld::restamped_since(self, stamp)
    }

    /// Only the chunks near a player keep their faces once drawn (issue
    /// #676): there the player breaks and places blocks and water flows,
    /// and a change draws again only the faces around it. A change farther
    /// out draws its chunk whole.
    fn keeps_faces(&self, chunk: IVec2) -> bool {
        nearness(chunk, self.focus()).0 <= KEPT_FACES_RING
    }

    /// Nothing lies below the lowest level of the world, and no player gets
    /// there (issue #678).
    fn closed_below(&self) -> bool {
        true
    }

    /// The made world draws a face by its block's id alone, apart from logs,
    /// leaves, whose look follows their states
    /// ([`DrawnWorld::look_follows_states`]).
    fn looks_follow_ids(&self) -> bool {
        true
    }

    /// The chunk and the made chunks around it, which hold every block
    /// drawing the chunk reads ([`MadeWorld::copy_around`]): the faces of
    /// the chunks of the view are worked out from it on other cores (issue
    /// #750).
    fn copy_around(&self, chunk: IVec2) -> Option<Self> {
        Some(MadeWorld::copy_around(self, chunk))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::blocks::kinds::plants::Plant;
    use crate::blocks::kinds::sapling::Sapling;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::kinds::torch::ID as TORCH_ID;
    use crate::blocks::shape::Shape;
    use crate::blocks::state::BlockStates;
    use crate::blocks::state::tree_states;
    use crate::light::world::LitWorld;
    use crate::player::ground::{BlockEditor, Ground};

    /// The four sides of an upright block.
    const UPRIGHT: [IVec3; 4] = [IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X];

    fn world() -> MadeWorld {
        MadeWorld::new_world(WorldSeed::chosen(31))
    }

    #[test]
    fn plants_in_the_made_world_hide_nothing_behind_them_and_show_their_picture() {
        // game-mechanics/BLOCKS.md, Blocks: plants: sight passes through
        // grass, high grass and flowers; each shows its own picture.
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for (i, plant) in Plant::ALL.into_iter().enumerate() {
            let pos = at + IVec3::new(i as i32, 0, 0);
            assert!(world.set_block(pos, plant.id()).is_ok(), "{plant:?}");
            assert!(LitWorld::see_through(&world, pos), "{plant:?}");
            assert!(LitWorld::cell(&world, pos).see_through, "{plant:?}");
            let (look, _) = DrawnWorld::face_look(&world, pos, IVec3::X);
            assert_eq!(look.as_deref(), Some(plant.texture()), "{plant:?}");
        }
    }

    #[test]
    fn a_sapling_shows_the_picture_of_its_tree_type_and_its_shape_is_that_picture() {
        // specification/BLOCKS.md, Trees: Tree type rule: each sapling looks
        // like its tree; specification/CONTROLS.md, Block highlight and
        // crosshair: a sapling is outlined by its own shape.
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        assert!(world.look_follows_states(SAPLING_ID));
        let mut looks = std::collections::BTreeSet::new();
        for sapling in Sapling::all() {
            let states = tree_states(sapling.tree.state_value());
            assert!(world.set_block_with_states(at, SAPLING_ID, &states).is_ok());
            let picture = sapling.texture().to_owned();
            let (look, _) = DrawnWorld::face_look(&world, at, IVec3::X);
            assert_eq!(look.as_ref(), Some(&picture), "{sapling:?}");
            assert_eq!(Ground::shape(&world, at), Shape::Crossed(picture));
            assert!(LitWorld::see_through(&world, at), "{sapling:?}");
            looks.insert(DrawnWorld::look_state(&world, at));
        }
        assert_eq!(looks.len(), 4, "drawing tells the four apart");
    }

    #[test]
    fn a_crop_shows_the_picture_of_its_stage_and_its_shape_is_that_picture() {
        // specification/BLOCKS.md, Crops: a crop is seen to grow;
        // specification/CONTROLS.md, Block highlight and crosshair: a plant is
        // outlined by its own shape, so by the picture it is drawn with.
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for crop in Crop::ALL {
            for stage in 0..=crops::GROWN_STAGE {
                let states = crops::stage_states(stage);
                assert!(world.set_block_with_states(at, crop.id(), &states).is_ok());
                let picture = crop.texture(stage).to_owned();
                let (look, _) = DrawnWorld::face_look(&world, at, IVec3::X);
                assert_eq!(look.as_ref(), Some(&picture), "{crop:?} at stage {stage}");
                let shape = Ground::shape(&world, at);
                assert_eq!(shape, Shape::Crossed(picture), "{crop:?} at stage {stage}");
            }
        }
    }

    #[test]
    fn tilled_dirt_looks_wet_once_water_has_soaked_it_and_dry_again_without() {
        // specification/BLOCKS.md, Tilled dirt; game-mechanics/CROPS.md,
        // Crops: water 4 blocks away wets it and water 5 blocks away does
        // not; it turns within 32 seconds, 640 ticks.
        let mut world = world();
        let water = world.start_feet().floor().as_ivec3() + IVec3::new(0, 40, 0);
        let near = water + IVec3::new(4, 0, 0);
        let far = water + IVec3::new(5, 0, 0);
        for soil in [near, far] {
            assert!(world.set_block(soil, TILLED_DIRT_ID).is_ok());
        }
        // The tones as drawn: how bright the top of the block at `at` is.
        let brightness = |world: &MadeWorld, at| {
            let name = DrawnWorld::face_look(world, at, IVec3::Y).0;
            let image =
                crate::assets::lookup::AssetLookup::default().texture(&name.unwrap_or_default());
            let pixels = image.data.unwrap_or_default();
            pixels
                .iter()
                .map(|&channel| u64::from(channel))
                .sum::<u64>()
        };
        let dry = brightness(&world, near);
        let dry_state = DrawnWorld::look_state(&world, near);
        for (fluid, wet) in [(WATER_ID, true), (AIR_ID, false)] {
            assert!(world.set_block(water, fluid).is_ok());
            let mut script = crate::scripting::crops::SoilScript::default();
            for now in 0..640 {
                assert!(crate::blocks::soil_water::tick(&mut world, &mut script, now).is_ok());
            }
            assert_eq!(brightness(&world, near) < dry, wet, "darker when wet");
            assert_eq!(
                DrawnWorld::look_state(&world, near) != dry_state,
                wet,
                "drawing tells wet from dry, so it does not share one look"
            );
            assert_eq!(brightness(&world, far), dry, "5 blocks away stays dry");
        }
        assert!(world.look_follows_states(TILLED_DIRT_ID));
    }

    // Issue #491: what the player breaks and places changes the made world,
    // which the save stores (`specification/WORLD.md`, Saves).
    // specification/BIOMES.md, Tree types: each tree type looks different.
    // A log and leaves in the made world show the texture of their tree type,
    // and the logs of a grown tree stand upright; the faces behind leaves
    // stay visible.
    #[test]
    fn logs_and_leaves_show_the_texture_of_their_tree_type() {
        use crate::blocks::state::BlockStates;

        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for (i, tree) in TreeType::ALL.into_iter().enumerate() {
            let log = at + IVec3::new(i as i32, 0, 0);
            let leaf = log + IVec3::Y;
            let Ok(states) = BlockStates::new().with(TREE_TYPE, tree.state_value()) else {
                return;
            };
            assert!(
                world
                    .set_block_with_states(log, WoodKind::Log.id(), &states)
                    .is_ok()
            );
            assert!(
                world
                    .set_block_with_states(leaf, leaves::ID, &states)
                    .is_ok()
            );
            let (top, _) = DrawnWorld::face_look(&world, log, IVec3::Y);
            let (side, along) = DrawnWorld::face_look(&world, log, IVec3::X);
            assert_eq!(top.as_deref(), Some(Log::top_texture(tree)), "{tree:?}");
            assert_eq!(side.as_deref(), Some(Log::side_texture(tree)), "{tree:?}");
            assert_eq!(along, Some(IVec3::Y), "{tree:?}: the bark runs up");
            let (leaf_look, _) = DrawnWorld::face_look(&world, leaf, IVec3::Y);
            assert_eq!(leaf_look.as_deref(), Some(Leaves { tree }.texture()));
            assert!(LitWorld::see_through(&world, leaf), "{tree:?} leaves");
            assert!(world.look_follows_states(leaves::ID));
        }
    }

    #[test]
    fn a_torch_on_a_side_is_drawn_towards_the_block_it_is_set_against() {
        // game-mechanics/BLOCKS.md, Blocks: the side it is set on is a state
        // of the torch. A torch that faces west is set on the block to its
        // east; one that stands on top of a block leans no way.
        let mut world = world();
        let air = world.start_feet().floor().as_ivec3() + IVec3::Y;
        let put = |world: &mut MadeWorld, facing: &str| {
            let Ok(states) = BlockStates::new().with(FACING, facing) else {
                return;
            };
            assert!(BlockEditor::put_block_with_states(
                world, air, TORCH_ID, &states
            ));
        };
        put(&mut world, "west");
        assert_eq!(DrawnWorld::support_side(&world, air), IVec3::X);
        BlockAccess::remove_block(&mut world, air);
        put(&mut world, "up");
        assert_eq!(DrawnWorld::support_side(&world, air), IVec3::ZERO);
    }

    /// A furnace placed as [`placed_by`] places a block.
    fn furnace_placed_by(world: &mut MadeWorld, toward_player: IVec3, yaw: f32) -> IVec3 {
        placed_by(world, furnace::FURNACE_ID, toward_player, yaw)
    }

    /// A block of the kind `id` placed by a player standing three blocks from
    /// it along `toward_player` and looking at it, with its view turned by
    /// `yaw`, in the air above the start.
    fn placed_by(world: &mut MadeWorld, id: &str, toward_player: IVec3, yaw: f32) -> IVec3 {
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let feet = (at + toward_player * 3).as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        let body = crate::player::movement::Body::at(feet, yaw);
        let states = crate::player::placing::placed_states(
            id,
            &BlockStates::new(),
            &body,
            at,
            at - IVec3::Y,
        );
        assert!(states.is_some(), "{id} can be placed");
        let states = states.unwrap_or_default();
        assert_eq!(world.set_block_with_states(at, id, &states), Ok(()));
        at
    }

    #[test]
    fn a_placed_furnace_shows_its_front_toward_the_player_who_placed_it() {
        // specification/BLOCKS.md, Furnace: a placed furnace has a front, on
        // the side that faces the player who placed it; its other sides, top
        // and bottom are not the front. It does not burn yet, so the opening
        // is dark. Yaw 0 looks along -Z and a positive turn is to the left
        // (player::Body::yaw), so each player looks at the furnace.
        use std::f32::consts::{FRAC_PI_2, PI};
        for (toward_player, yaw) in [
            (IVec3::Z, 0.0),
            (IVec3::X, FRAC_PI_2),
            (IVec3::NEG_Z, PI),
            (IVec3::NEG_X, -FRAC_PI_2),
        ] {
            let mut world = world();
            let at = furnace_placed_by(&mut world, toward_player, yaw);
            let look = |normal| DrawnWorld::face_look(&world, at, normal).0;
            assert_eq!(
                look(toward_player).as_deref(),
                Some(furnace::FRONT_TEXTURE),
                "the face toward the player at {toward_player} is the dark front"
            );
            for normal in UPRIGHT.into_iter().chain([IVec3::Y, IVec3::NEG_Y]) {
                if normal == toward_player {
                    continue;
                }
                let shown = look(normal);
                assert!(
                    shown.is_some()
                        && shown.as_deref() != Some(furnace::FRONT_TEXTURE)
                        && shown.as_deref() != Some(furnace::FRONT_LIT_TEXTURE),
                    "player at {toward_player}: the face {normal} is no front but {shown:?}"
                );
            }
        }
    }

    #[test]
    fn a_placed_chest_shows_its_front_toward_the_player_who_placed_it() {
        // specification/BLOCKS.md, Chest: its front, with the latch, faces the
        // player who places it. The views are those of the furnace test above.
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut looks = Vec::new();
        for (toward_player, yaw) in [
            (IVec3::Z, 0.0),
            (IVec3::X, FRAC_PI_2),
            (IVec3::NEG_Z, PI),
            (IVec3::NEG_X, -FRAC_PI_2),
        ] {
            let mut world = world();
            let at = placed_by(&mut world, chest::CHEST_ID, toward_player, yaw);
            for normal in UPRIGHT.into_iter().chain([IVec3::Y, IVec3::NEG_Y]) {
                let shown = DrawnWorld::face_look(&world, at, normal).0;
                assert!(shown.is_some(), "the face {normal} has a look");
                assert_eq!(
                    shown.as_deref() == Some(chest::FRONT_TEXTURE),
                    normal == toward_player,
                    "player at {toward_player}, the face {normal}: {shown:?}"
                );
            }
            let look = DrawnWorld::look_state(&world, at);
            assert!(
                !looks.contains(&look),
                "drawing tells the four facings apart"
            );
            looks.push(look);
        }
    }

    #[test]
    fn a_large_chest_shows_one_front_over_both_halves() {
        // specification/BLOCKS.md, Chest: a large chest is shown as one long
        // box. The top face shows the east at the left edge of its picture and
        // the south at its upper edge, so its pictures are named by the end.
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut looks = Vec::new();
        for (toward_player, yaw, right, tops) in [
            (
                IVec3::Z,
                0.0,
                IVec3::X,
                [chest::TOP_WEST_TEXTURE, chest::TOP_EAST_TEXTURE],
            ),
            (
                IVec3::X,
                FRAC_PI_2,
                IVec3::NEG_Z,
                [chest::TOP_SOUTH_TEXTURE, chest::TOP_NORTH_TEXTURE],
            ),
            (
                IVec3::NEG_Z,
                PI,
                IVec3::NEG_X,
                [chest::TOP_EAST_TEXTURE, chest::TOP_WEST_TEXTURE],
            ),
            (
                IVec3::NEG_X,
                -FRAC_PI_2,
                IVec3::Z,
                [chest::TOP_NORTH_TEXTURE, chest::TOP_SOUTH_TEXTURE],
            ),
        ] {
            let mut world = world();
            let left = placed_by(&mut world, chest::CHEST_ID, toward_player, yaw);
            let states = BlockAccess::block_states(&world, left);
            let single = DrawnWorld::look_state(&world, left);
            let set = world.set_block_with_states(left + right, chest::CHEST_ID, &states);
            assert_eq!(set, Ok(()));
            chest::join_placed(&mut world, left + right);
            let halves = [
                (left, chest::FRONT_LEFT_TEXTURE, chest::BACK_RIGHT_TEXTURE),
                (
                    left + right,
                    chest::FRONT_RIGHT_TEXTURE,
                    chest::BACK_LEFT_TEXTURE,
                ),
            ];
            looks.push(single);
            for ((at, front, back), top) in halves.into_iter().zip(tops) {
                let look = |normal| DrawnWorld::face_look(&world, at, normal).0;
                for (normal, wanted) in [
                    (toward_player, front),
                    (-toward_player, back),
                    (IVec3::Y, top),
                    (IVec3::NEG_Y, chest::BOTTOM_TEXTURE),
                    (right, chest::SIDE_TEXTURE),
                    (-right, chest::SIDE_TEXTURE),
                ] {
                    assert_eq!(
                        look(normal).as_deref(),
                        Some(wanted),
                        "player at {toward_player}, {at}, the face {normal}"
                    );
                }
                looks.push(DrawnWorld::look_state(&world, at));
            }
        }
        let count = looks.len();
        looks.sort_unstable();
        looks.dedup();
        assert_eq!(looks.len(), count, "drawing tells all of them apart");
    }

    #[test]
    fn a_burning_furnace_shows_its_front_lit_and_a_cold_one_dark() {
        // specification/BLOCKS.md, Furnace: while it burns, its front looks
        // lit; while it does not burn, the opening is dark. Burning is its
        // state lit (game-mechanics/BLOCKS.md, Blocks: ids and states).
        let mut world = world();
        let at = furnace_placed_by(&mut world, IVec3::X, std::f32::consts::FRAC_PI_2);
        let cold = BlockAccess::block_states(&world, at);
        let cold_look = DrawnWorld::look_state(&world, at);
        assert!(BlockEditor::set_block_states(
            &mut world,
            at,
            &furnace::with_lit(&cold, true)
        ));
        assert_eq!(
            DrawnWorld::face_look(&world, at, IVec3::X).0.as_deref(),
            Some(furnace::FRONT_LIT_TEXTURE),
            "lit front"
        );
        assert_ne!(
            DrawnWorld::look_state(&world, at),
            cold_look,
            "drawing tells a lit furnace from a cold one, so it is drawn anew"
        );
        assert!(BlockEditor::set_block_states(
            &mut world,
            at,
            &furnace::with_lit(&cold, false)
        ));
        assert_eq!(
            DrawnWorld::face_look(&world, at, IVec3::X).0.as_deref(),
            Some(furnace::FRONT_TEXTURE),
            "dark front again"
        );
    }

    // The made world is drawn chunk by chunk: every made chunk whose eight
    // neighbours are made too (issue #675).
    #[test]
    fn every_made_chunk_with_its_neighbours_made_is_drawn() {
        let world = world();
        let mut drawn = DrawnWorld::drawn_chunks(&world);
        let mut wanted: Vec<IVec2> = world
            .made_chunks()
            .filter(|chunk| {
                (-1..=1).all(|dz| (-1..=1).all(|dx| world.is_made(*chunk + IVec2::new(dx, dz))))
            })
            .collect();
        drawn.sort_by_key(|c| (c.x, c.y));
        wanted.sort_by_key(|c| (c.x, c.y));
        assert!(!wanted.is_empty(), "a new world shows land");
        assert_eq!(drawn, wanted);
    }

    #[test]
    fn blocks_built_of_boxes_are_drawn_in_their_own_shape_and_look() {
        // game-mechanics/BLOCKS.md, Blocks: shapes; specification/BLOCKS.md,
        // Stairs and Fence: a stair looks like the planks of its tree type,
        // a fence like oak. The faces of a block lie on its shape, and the
        // ground around a fence's post shows.
        use crate::render::flat_world::drawn_corners;
        let oak = "wanderlands:block/oak_planks";
        let birch = "wanderlands:block/birch_planks";
        let mut world = world();
        let ground = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let at = ground + IVec3::Y;
        assert!(BlockAccess::put_block(&mut world, ground, STONE_ID));
        for (id, states, texture) in [
            (fence::FENCE_ID, BlockStates::new(), oak),
            (
                Stairs::WOODEN_ID,
                crate::blocks::state::tree_states("birch"),
                birch,
            ),
        ] {
            BlockAccess::remove_block(&mut world, at);
            assert!(BlockEditor::put_block_with_states(
                &mut world, at, id, &states
            ));
            let drawn = drawn_corners(&world, at);
            assert!(!drawn.is_empty(), "{id} is drawn");
            let boxes = boxes_at(&world, at);
            for (look, corner) in drawn {
                assert_eq!(look.as_deref(), Some(texture), "{id}");
                let inside = corner - at.as_vec3();
                assert!(
                    boxes.iter().any(|(low, high)| {
                        inside.cmpge(*low).all() && inside.cmple(*high).all()
                    }),
                    "{id}: a corner at {inside}, off its shape"
                );
            }
            let top = drawn_corners(&world, ground)
                .into_iter()
                .filter(|(_, corner)| corner.y == at.y as f32);
            assert!(top.count() > 8, "the top of the ground under {id} shows");
        }
    }
}

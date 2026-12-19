//! Placing: a right click puts a block against the side of the pointed block
//! that the player looks at, within the reach for blocks, never where the
//! player or a creature stands (`specification/PLAYER.md`, Breaking and
//! placing blocks; `specification/BLOCKS.md`, Placeable).
//!
//! The block placed is the block in hand: the item in the selected hotbar
//! slot (`specification/ITEMS.md`), in that item's states, so planks keep
//! their tree type; a placed log takes its orientation from where it is
//! placed (`specification/BLOCKS.md`, Log orientation). An empty hand or an
//! item that is not a placeable block places nothing. In survival mode
//! placing uses up one item of the block; in creative mode it uses up none
//! (`specification/GAME-MODES.md`). A flower is placed only on soil
//! (`specification/BLOCKS.md`, Plants). A torch is set on the top or a side
//! of a block that stops the player, never under one, and takes the side it is
//! set on as a state; a torch put into water is destroyed into a torch item
//! (`specification/BLOCKS.md`, Torch).
//!
//! A hoe used on dirt or a grass block tills it, and a potato, a carrot or
//! wheat seeds used on tilled dirt are planted on it ([`farm`]), also when
//! the potato or the carrot could be eaten (`specification/CONTROLS.md`).
//!
//! A right click that uses a block or plants takes the press away, so that
//! it does not also start eating the food in hand ([`super::eating`]).
//!
//! A right click on a usable block uses it instead, in every game mode, and
//! places nothing, whatever is in hand (`specification/CONTROLS.md`). Of the
//! usable blocks, the workbench and the furnace are written yet: each opens
//! its screen, and the place of the used block is kept for the screen
//! ([`UsedBlock`]).

use bevy::prelude::*;

use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::breaking;
use crate::blocks::kinds::crops::{self, Crop, TILLED_DIRT_ID};
use crate::blocks::kinds::plants::Plant;
use crate::blocks::kinds::snow;
use crate::blocks::kinds::torch::{self, Mount};
use crate::blocks::kinds::wood::{LogAxis, WoodKind};
use crate::blocks::kinds::{furnace, workbench};
use crate::blocks::state::{BlockStates, FACING, ORIENTATION};
use crate::creatures::body::{CreatureBody, CreatureBox};
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::items::tools::Tool;
use crate::modes::GameMode;
use crate::player::ground::{BlockEditor, Collision};
use crate::player::movement::{Body, WIDTH};
use crate::player::pointing::{Pointed, PointedAt, entered_face, eye_and_view};

/// The box the player's body fills.
fn body_box(body: &Body) -> CreatureBox {
    let half = Vec3::new(WIDTH / 2.0, 0.0, WIDTH / 2.0);
    CreatureBox {
        min: body.feet - half,
        max: body.feet + half + Vec3::Y * body.height(),
    }
}

/// Whether `area` reaches into the block place `pos`. Touching its side is
/// not reaching into it.
fn fills_part_of(area: CreatureBox, pos: IVec3) -> bool {
    let low = pos.as_vec3();
    let high = low + Vec3::ONE;
    (0..3).all(|axis| area.min[axis] < high[axis] && area.max[axis] > low[axis])
}

/// The place a block goes when the player with `body` places it against
/// `pointed`: the place next to it through the side the player looks at.
/// `None` if no side is looked at, or if the player or one of `others` (the
/// boxes of the creatures) fills part of that place.
pub fn place_target(
    body: &Body,
    pointed: IVec3,
    others: impl IntoIterator<Item = CreatureBox>,
) -> Option<IVec3> {
    let (eye, view) = eye_and_view(body);
    let target = pointed + entered_face(eye, view, pointed)?;
    let free = !fills_part_of(body_box(body), target)
        && others.into_iter().all(|area| !fills_part_of(area, target));
    free.then_some(target)
}

/// The states a block placed at `target` against the block `against` by the
/// player with `body` takes from its item's states `item`: a log also takes
/// its orientation from where it is placed, and a torch the side it is set on.
/// `None` if the states cannot be made, or if the block cannot be placed
/// against that side: a torch is never set under a block.
pub fn placed_states(
    id: &str,
    item: &BlockStates,
    body: &Body,
    target: IVec3,
    against: IVec3,
) -> Option<BlockStates> {
    if id == torch::ID {
        let mount = Mount::from_face(target - against)?;
        return item.clone().with(FACING, mount.state_value()).ok();
    }
    if id == snow::SNOW_ID {
        return Some(snow::layer_states(1));
    }
    if WoodKind::from_id(id) != Some(WoodKind::Log) {
        return Some(item.clone());
    }
    let feet = body.feet.floor().as_ivec3();
    let axis = LogAxis::placed(feet, target);
    item.clone().with(ORIENTATION, axis.state_value()).ok()
}

/// Adds one layer to the snow at `pointed`, when it has fewer than eight
/// (`specification/BLOCKS.md`, Snow: placing snow on snow adds one layer).
/// Returns the place changed, or `None` when the pointed block is not snow
/// or is snow of eight layers, so the click goes on to place a block.
fn add_snow_layer<G: BlockEditor>(world: &mut G, pointed: IVec3) -> Option<IVec3> {
    if world.block_id(pointed) != Some(snow::SNOW_ID) {
        return None;
    }
    let layers = snow::with_one_more_layer(snow::layers(&world.block_states(pointed)))?;
    let thicker = world.remove_block(pointed)
        && world.put_block_with_states(pointed, snow::SNOW_ID, &snow::layer_states(layers));
    thicker.then_some(pointed)
}

/// Uses the item `held` on the pointed block `pointed` to farm
/// (`specification/ITEMS.md`, Hoe; `specification/BLOCKS.md`, Crops): a hoe
/// turns dirt or a grass block into tilled dirt, and a potato, a carrot or
/// wheat seeds used on tilled dirt with air above it are planted there, as
/// the crop at its first growth stage. Returns the place changed, the block
/// put there and whether one item is used up (a planted one is; the hoe is
/// not), or `None` when the item does neither, so the click goes on to
/// place a block.
fn farm<G: BlockEditor>(
    world: &mut G,
    pointed: IVec3,
    held: &ItemStack,
) -> Option<(IVec3, String, bool)> {
    let ground = world.block_id(pointed)?.to_owned();
    if crops::hoe_tills(Tool::from_id(&held.id), &ground) {
        let tilled = world.remove_block(pointed)
            && world.put_block_with_states(pointed, TILLED_DIRT_ID, &BlockStates::new());
        return tilled.then(|| (pointed, TILLED_DIRT_ID.to_owned(), false));
    }
    let crop = Crop::planted_from(&held.id)?;
    let above = pointed + IVec3::Y;
    if !crop.stands_on(&ground) || world.block_id(above).is_some() {
        return None;
    }
    world
        .put_block_with_states(above, crop.id(), &crops::stage_states(0))
        .then(|| (above, crop.id().to_owned(), true))
}

/// A block the player placed: where, and its full id.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct BlockPlaced {
    pub pos: IVec3,
    pub id: String,
}

/// When the right mouse button is pressed, uses the pointed block if it is
/// usable, and otherwise places the block in hand, in the world `G`.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn place_pointed<G: BlockEditor>(
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    pointed: Res<PointedAt>,
    mode: Option<Res<GameMode>>,
    players: Query<&Body>,
    creatures: Query<&CreatureBody>,
    overlay: Option<ResMut<NextState<InGameOverlay>>>,
    inventory: Option<ResMut<Inventory>>,
    mut world: ResMut<G>,
    mut placed: MessageWriter<BlockPlaced>,
    mut commands: Commands,
) {
    if !mouse.just_pressed(MouseButton::Right) {
        return;
    }
    let (Pointed::Block(block), Some(body)) = (pointed.0, players.iter().next()) else {
        return;
    };
    if let Some(screen) = world
        .block_id(block)
        .and_then(|id| workbench::use_block(id).or_else(|| furnace::use_block(id)))
    {
        mouse.clear_just_pressed(MouseButton::Right);
        if let Some(mut overlay) = overlay {
            overlay.set(screen);
            commands.insert_resource(UsedBlock(block));
        }
        return;
    }
    let Some(mut inventory) = inventory else {
        return;
    };
    let Some(held) = inventory.hotbar()[inventory.selected()].clone() else {
        return;
    };
    if held.id == snow::SNOW_ID
        && let Some(pos) = add_snow_layer(&mut *world, block)
    {
        placed.write(BlockPlaced {
            pos,
            id: held.id.clone(),
        });
        if mode.map_or_else(GameMode::default, |mode| *mode) != GameMode::Creative {
            inventory.take_selected(false);
        }
        return;
    }
    if let Some((pos, id, used_up)) = farm(&mut *world, block, &held) {
        mouse.clear_just_pressed(MouseButton::Right);
        placed.write(BlockPlaced { pos, id });
        if used_up && mode.map_or_else(GameMode::default, |mode| *mode) != GameMode::Creative {
            inventory.take_selected(false);
        }
        return;
    }
    if !breaking::is_placeable(&held.id) {
        return;
    }
    let Some(target) = place_target(body, block, creatures.iter().map(|c| c.creature_box())) else {
        return;
    };
    // A plant is placed only on the ground it stands on: a flower on soil
    // (`specification/BLOCKS.md`, Plants).
    if let Some(plant) = Plant::from_id(&held.id)
        && !world
            .block_id(target - IVec3::Y)
            .is_some_and(|ground| plant.stands_on(ground))
    {
        return;
    }
    // Snow lies only on a block that stops the player
    // (`specification/BLOCKS.md`, Snow).
    if held.id == snow::SNOW_ID && world.collision(target - IVec3::Y) == Collision::Passable {
        return;
    }
    // A torch is set only against a block that stops the player
    // (`specification/BLOCKS.md`, Torch).
    if held.id == torch::ID && world.collision(block) == Collision::Passable {
        return;
    }
    let Some(states) = placed_states(&held.id, &held.states, body, target, block) else {
        return;
    };
    if held.id == torch::ID && world.block_id(target) == Some(breaking::WATER_ID) {
        // Water destroys the torch into a torch item
        // (`specification/BLOCKS.md`, Torch); no block is put there.
        world.drop_item(target, ItemStack::new(torch::ID, 1));
    } else if world.put_block_with_states(target, &held.id, &states) {
        placed.write(BlockPlaced {
            pos: target,
            id: held.id.clone(),
        });
    } else {
        return;
    }
    if mode.map_or_else(GameMode::default, |mode| *mode) != GameMode::Creative {
        inventory.take_selected(false);
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A player standing on top of the block below their feet, looking
    /// straight down at it.
    fn looking_down() -> (Body, IVec3) {
        let mut body = Body::at(Vec3::new(0.5, 65.0, 0.5), 0.0);
        body.pitch = -std::f32::consts::FRAC_PI_2;
        (body, IVec3::new(0, 64, 0))
    }

    #[test]
    fn a_block_is_not_placed_where_the_player_stands() {
        // Looking down at the block under the feet, the place above it is
        // where the player stands.
        let (body, below) = looking_down();
        assert_eq!(place_target(&body, below, []), None);
    }

    #[test]
    fn a_block_is_placed_against_the_side_looked_at() {
        // Looking east (yaw -90 degrees turns from -Z to +X) at a block two
        // places away: the block goes on its west side.
        let body = Body::at(Vec3::new(0.5, 65.0, 0.5), -std::f32::consts::FRAC_PI_2);
        let pointed = IVec3::new(3, 66, 0);
        assert_eq!(place_target(&body, pointed, []), Some(IVec3::new(2, 66, 0)));
    }

    #[test]
    fn a_block_is_not_placed_where_a_creature_stands() {
        let body = Body::at(Vec3::new(0.5, 65.0, 0.5), -std::f32::consts::FRAC_PI_2);
        let pointed = IVec3::new(3, 66, 0);
        let creature = CreatureBox {
            min: Vec3::new(2.2, 65.0, 0.2),
            max: Vec3::new(2.8, 66.5, 0.8),
        };
        assert_eq!(place_target(&body, pointed, [creature]), None);
    }
}

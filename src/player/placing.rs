//! Placing: a right click, or the left trigger, puts a block against the side of the pointed block
//! that the player looks at, within the reach for blocks, never where the
//! player or a creature stands (`specification/PLAYER.md`, Breaking and
//! placing blocks; `specification/BLOCKS.md`, Placeable). Where the pointed
//! block is replaceable, such as high grass or a fire, the block goes in its
//! place (`specification/BLOCKS.md`, Replaceable).
//!
//! The block placed is the block in hand: the item in the selected hotbar
//! slot (`specification/ITEMS.md`), in that item's states, so planks keep
//! their tree type; a placed log takes its orientation from where it is
//! placed (`specification/BLOCKS.md`, Log orientation). An empty hand or an
//! item that is not a placeable block places nothing. In survival mode
//! placing uses up one item of the block; in creative mode it uses up none
//! (`specification/GAME-MODES.md`). A flower is placed only on soil
//! and a sapling only on a grass block or dirt (`specification/BLOCKS.md`,
//! Plants; Sapling). A torch is set on the top or a side
//! of a block that stops the player, never under one, and takes the side it is
//! set on as a state; a torch put into water is destroyed into a torch item
//! (`specification/BLOCKS.md`, Torch). A placed furnace shows its front to
//! the player who placed it and does not burn yet (`specification/BLOCKS.md`,
//! Furnace), and a placed chest shows its front to the player too and joins a
//! single chest beside it that faces the same way, unless the player ducks
//! (Chest).
//!
//! Where the place above is empty, a hoe used on dirt or a grass block tills
//! it and wears by one use ([`super::wear`]), and a potato, a carrot or wheat
//! seeds used on tilled dirt are planted on it where there is enough light
//! ([`farm`]), also when the potato or the carrot could be eaten
//! (`specification/CONTROLS.md`).
//!
//! Bonemeal in hand is used on the pointed block and places nothing
//! ([`super::bonemeal`]).
//!
//! A bucket in hand is filled or poured out ([`super::buckets`]), and the
//! lighter starts a fire ([`super::lighter`]).
//!
//! Holding the button places and uses again and again ([`super::using`]), but
//! a usable block and a bucket are used once for each press. A right click that uses a block
//! or plants does not also start eating the food in hand ([`super::eating`]),
//! however long it is held, and one that eats places nothing.
//!
//! A right click on a usable block uses it instead, in every game mode, and
//! places nothing, whatever is in hand (`specification/CONTROLS.md`). Using
//! a bed sets the player's spawn point to it ([`BedSpawn`]). The workbench,
//! the furnace and the chest each open their screen, and the place of the
//! used block is kept for the screen ([`UsedBlock`]; for a chest
//! [`UsedChest`]); a chest under a solid full block stays shut
//! (`specification/BLOCKS.md`, Chest); a door opens or closes, both its
//! halves and the other door of a double door with it.
//!
//! A wooden door is placed on a solid block and fills the place clicked and
//! the place above it, both of which must be free of blocks, the player and
//! creatures; it faces the player, and a door placed alone has its hinge on
//! the side of the face the player aims at (`specification/BLOCKS.md`,
//! Wooden door). A bed fills the place clicked and the next one further away
//! from the player, where both are as free, both stand on a solid block and
//! nothing over them stops the player (Bed). No block that stops the player is
//! placed in the space over a bed (Space over a bed).

use bevy::math::ops;
use bevy::prelude::*;

use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::breaking;
use crate::blocks::kinds::bed::BED;
use crate::blocks::kinds::chest::{self, ChestPlaces, UsedChest};
use crate::blocks::kinds::crops::{self, Crop, TILLED_DIRT_ID};
use crate::blocks::kinds::door;
use crate::blocks::kinds::plants::{Plant, placing_replaces};
use crate::blocks::kinds::snow;
use crate::blocks::kinds::torch::{self, Mount};
use crate::blocks::kinds::wood::{LogAxis, WoodKind};
use crate::blocks::kinds::{bed, furnace, workbench};
use crate::blocks::state::{BlockStates, FACING, ORIENTATION};
use crate::crafting::recipes::BONEMEAL_ID;
use crate::creatures::body::{CreatureBody, CreatureBox};
use crate::day_night::PlayTime;
use crate::ids::block_of_item;
use crate::inventory::Inventory;
use crate::items::buckets::Bucket;
use crate::items::stack::ItemStack;
use crate::items::tools::{Tool, ToolClass};
use crate::light::open_sky_level;
use crate::modes::GameMode;
use crate::player::breaking::drop_roll;
use crate::player::eating::Eating;
use crate::player::ground::{BlockEditor, Collision};
use crate::player::lighter::Lighter;
use crate::player::movement::{Body, WIDTH};
use crate::player::pointing::{Pointed, PointedAt, entered_face, entry_point, eye_and_view};
use crate::player::spawn::BedSpawn;
use crate::player::using::Using;
use crate::player::wear::ToolWear;
use crate::player::{bonemeal, buckets};
use crate::world::block_kinds::stops_player;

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

/// The place next to `pointed` through the side the player with `body` looks
/// at; `None` if no side is looked at.
pub fn place_beside(body: &Body, pointed: IVec3) -> Option<IVec3> {
    let (eye, view) = eye_and_view(body);
    Some(pointed + entered_face(eye, view, pointed)?)
}

/// The place a block goes when the player with `body` places it against
/// `pointed`: the place next to it ([`place_beside`]), or its own place where
/// the block there `gives_way` (`specification/BLOCKS.md`, Replaceable).
/// `None` if no side is looked at, or if the player or one of `others` (the
/// boxes of the creatures) fills part of that place.
pub fn place_target(
    body: &Body,
    pointed: IVec3,
    gives_way: bool,
    others: impl IntoIterator<Item = CreatureBox>,
) -> Option<IVec3> {
    let beside = place_beside(body, pointed)?;
    let target = if gives_way { pointed } else { beside };
    let free = !fills_part_of(body_box(body), target)
        && others.into_iter().all(|area| !fills_part_of(area, target));
    free.then_some(target)
}

/// The half of the face of `pointed` the player with `body` aims at, as the
/// player sees it: the left half or the right half, which gives a door
/// placed alone its hinge (`specification/BLOCKS.md`, Wooden door). A point
/// right in the middle, or no face aimed at, counts as the left half.
pub fn aimed_half(body: &Body, pointed: IVec3) -> door::Hinge {
    let (eye, view) = eye_and_view(body);
    let (Some(point), Some(face)) = (
        entry_point(eye, view, pointed),
        entered_face(eye, view, pointed),
    ) else {
        return door::Hinge::Left;
    };
    let normal = face.as_vec3();
    let centre = pointed.as_vec3() + Vec3::splat(0.5) + normal * 0.5;
    // The player's right, laid into the face.
    let (sin, cos) = ops::sin_cos(body.yaw);
    let right = Vec3::new(cos, 0.0, -sin);
    let across = right - normal * right.dot(normal);
    if (point - centre).dot(across) > 0.0 {
        door::Hinge::Right
    } else {
        door::Hinge::Left
    }
}

/// The states a block placed at `target` against the block `against` by the
/// player with `body` takes from its item's states `item`: a log also takes
/// its orientation from where it is placed, a torch the side it is set on,
/// and a furnace or a chest its front toward the player.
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
    if id == furnace::FURNACE_ID {
        return Some(furnace::placed_states(body.yaw));
    }
    if id == chest::CHEST_ID {
        return Some(chest::placed_states(body.yaw));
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
/// turns dirt or a grass block with nothing above it into tilled dirt, and a
/// potato, a carrot or wheat seeds used on tilled dirt with nothing above it
/// are planted there, as the crop at its first growth stage, where the light
/// level is high enough while the open sky has `open_sky`; the player has the
/// crop in hand then, so no torch there gives light. Returns the
/// place changed, the block put there and whether one item is used up (a
/// planted one is; the hoe wears instead), or `None` when the item does neither, so
/// the click goes on to place a block.
fn farm<G: BlockEditor>(
    world: &mut G,
    pointed: IVec3,
    held: &ItemStack,
    open_sky: u8,
) -> Option<(IVec3, String, bool)> {
    let ground = world.block_id(pointed)?.to_owned();
    let above = pointed + IVec3::Y;
    if world.block_id(above).is_some() {
        return None;
    }
    if crops::hoe_tills(Tool::from_id(&held.id), &ground) {
        let tilled = world.remove_block(pointed)
            && world.put_block_with_states(pointed, TILLED_DIRT_ID, &BlockStates::new());
        return tilled.then(|| (pointed, TILLED_DIRT_ID.to_owned(), false));
    }
    let crop = Crop::planted_from(&held.id)?;
    if !crop.stands_on(&ground) || world.light(above).level(open_sky) < crops::LEAST_LIGHT_TO_PLANT
    {
        return None;
    }
    world
        .put_block_with_states(above, crop.id(), &crops::stage_states(0))
        .then(|| (above, crop.id().to_owned(), true))
}

/// Whether the square `pos` can take a half of a door or of a bed the player
/// with `body` places: free of blocks, of the player and of `others`, the boxes
/// of the creatures, and not in the space over a bed.
fn is_free<G: BlockEditor>(world: &G, body: &Body, others: &[CreatureBox], pos: IVec3) -> bool {
    world.holds(pos)
        && world
            .block_id(pos)
            .is_none_or(|here| here == breaking::WATER_ID || placing_replaces(here))
        && !bed::is_space_over(world, pos)
        && !fills_part_of(body_box(body), pos)
        && others.iter().all(|&area| !fills_part_of(area, pos))
}

/// Whether the block at `pos` is a solid one a door or a bed stands on. A door
/// is not: only its thin panel is solid (`game-mechanics/BLOCKS.md`, Blocks:
/// properties).
fn is_ground<G: BlockEditor>(world: &G, pos: IVec3) -> bool {
    world.collision(pos) != Collision::Passable && world.block_id(pos) != Some(door::ID)
}

/// Places a wooden door with its lower half at `target` for the player with
/// `body`, as [`door::place`] says, where both its squares are free of
/// blocks, of the player and of `others`, the boxes of the creatures, and a
/// solid block that is no door stands under it. Placed alone, its hinge is
/// on the half of the face of `pointed` the player aims at. Returns whether
/// it was placed.
fn place_door<G: BlockEditor>(
    world: &mut G,
    body: &Body,
    others: &[CreatureBox],
    target: IVec3,
    pointed: IVec3,
) -> bool {
    let free = |pos| is_free(world, body, others, pos);
    let solid = |pos| is_ground(world, pos);
    let aimed = aimed_half(body, pointed);
    let Ok(placed) = door::place(&*world, target, body.yaw, aimed, free, solid) else {
        return false;
    };
    for (i, (pos, door)) in placed.into_iter().enumerate() {
        // The first two are the new door's halves; any others are the door
        // beside it, turned to form a double door.
        let done = if i < 2 {
            world.put_block_with_states(pos, door::ID, &door.states())
        } else {
            world.set_block_states(pos, &door.states())
        };
        if !done && i == 0 {
            return false;
        }
    }
    true
}

/// Places a bed with its near square at `target` for the player with `body`,
/// as [`bed::place`] says, where both its squares are free of blocks, of the
/// player and of `others`, the boxes of the creatures, both stand on a solid
/// block and the space over them is in the world and holds nothing that would
/// stop the player. Returns whether it was placed.
fn place_bed<G: BlockEditor>(
    world: &mut G,
    body: &Body,
    others: &[CreatureBox],
    target: IVec3,
) -> bool {
    let free = |pos| is_free(world, body, others, pos);
    let solid = |pos| is_ground(world, pos);
    let open = |pos| world.holds(pos) && !world.block_id(pos).is_some_and(stops_player);
    let Ok(placed) = bed::place(target, body.yaw, free, solid, open) else {
        return false;
    };
    placed
        .into_iter()
        .all(|(pos, bed)| world.put_block_with_states(pos, BED.id, &bed.states()))
}

/// A door the player opened or closed: where the block used is, and whether
/// it opened (`specification/SOUND.md`, Which events make a sound, Blocks).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoorUsed {
    pub pos: IVec3,
    pub opened: bool,
}

/// A block the player placed: where, and its full id.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct BlockPlaced {
    pub pos: IVec3,
    pub id: String,
}

/// When the player uses in this frame ([`Using`]), uses the pointed block if it is
/// usable, and otherwise places the block in hand, in the world `G`.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn place_pointed<G: BlockEditor>(
    mut using: ResMut<Using>,
    pointed: Res<PointedAt>,
    mode: Option<Res<GameMode>>,
    time: Option<Res<PlayTime>>,
    mut players: Query<(&Body, Has<Eating>, Option<&mut BedSpawn>)>,
    creatures: Query<&CreatureBody>,
    overlay: Option<ResMut<NextState<InGameOverlay>>>,
    inventory: Option<ResMut<Inventory>>,
    mut world: ResMut<G>,
    mut placed: MessageWriter<BlockPlaced>,
    mut doors: MessageWriter<DoorUsed>,
    mut wear: ToolWear,
    mut lighter: Lighter,
    mut commands: Commands,
) {
    if !using.now() {
        return;
    }
    let mode = mode.map_or_else(GameMode::default, |mode| *mode);
    let (Pointed::Block(block), Some((body, eating, spawn))) =
        (pointed.0, players.iter_mut().next())
    else {
        return;
    };
    // The button held to eat goes on eating, wherever the player looks.
    if eating && using.repeated() {
        return;
    }
    if let Some(screen) = world.block_id(block).and_then(|id| {
        workbench::use_block(id)
            .or_else(|| furnace::use_block(id))
            .or_else(|| chest::use_block(id))
    }) {
        let chest = (screen == InGameOverlay::Chest).then(|| ChestPlaces::at(&*world, block));
        if using.uses_usable_block()
            && !chest.is_some_and(|places| chest::is_held_shut(&*world, places))
            && let Some(mut overlay) = overlay
        {
            overlay.set(screen);
            match chest {
                Some(places) => commands.insert_resource(UsedChest(places)),
                None => commands.insert_resource(UsedBlock(block)),
            }
        }
        return;
    }
    if world.block_id(block) == Some(door::ID) {
        if !using.uses_usable_block() {
            return;
        }
        let changed = door::used(&*world, block);
        if let Some((_, door)) = changed.first() {
            doors.write(DoorUsed {
                pos: block,
                opened: door.open,
            });
        }
        for (pos, door) in changed {
            world.set_block_states(pos, &door.states());
        }
        return;
    }
    // Using a bed sets the spawn point to it, by day and by night
    // (`specification/PLAYER.md`, Spawn point and Sleeping). Sleeping in it
    // is issue #190.
    if world.block_id(block) == Some(BED.id) {
        if using.uses_usable_block()
            && let Some(mut spawn) = spawn
        {
            spawn.0 = Some(block);
        }
        return;
    }
    let Some(mut inventory) = inventory else {
        return;
    };
    let Some(held) = inventory.hotbar()[inventory.selected()].clone() else {
        return;
    };
    if let Some(bucket) = Bucket::from_id(&held.id) {
        // Once for each press: a button held a little long would pour the
        // water just taken out again.
        if using.uses_usable_block() {
            buckets::use_bucket(&mut *world, &mut inventory, body, block, bucket, mode);
        }
        return;
    }
    if held.id == BONEMEAL_ID {
        let ticks = time.map_or(0, |time| time.ticks);
        if bonemeal::use_bonemeal(&mut *world, block, drop_roll(block, ticks)) {
            using.note_used_block();
            if mode != GameMode::Creative {
                inventory.take_selected(false);
            }
        }
        return;
    }
    if Tool::from_id(&held.id).is_some_and(|tool| tool.class == ToolClass::Lighter) {
        if lighter.light(&mut *world, body, block) {
            wear.wear(&mut inventory, mode, 1);
        }
        return;
    }
    // The block the held item is placed as (`game-mechanics/BLOCKS.md`, Ids); an item that
    // stands for no block names none.
    let block_id = block_of_item(&held.id).unwrap_or_default();
    if block_id == snow::SNOW_ID
        && let Some(pos) = add_snow_layer(&mut *world, block)
    {
        placed.write(BlockPlaced {
            pos,
            id: block_id.clone(),
        });
        if mode != GameMode::Creative {
            inventory.take_selected(false);
        }
        return;
    }
    let open_sky = open_sky_level(time.map_or(0, |time| time.time_of_day()));
    if let Some((pos, id, used_up)) = farm(&mut *world, block, &held, open_sky) {
        using.note_used_block();
        placed.write(BlockPlaced { pos, id });
        if !used_up {
            wear.wear(&mut inventory, mode, 1);
        } else if mode != GameMode::Creative {
            inventory.take_selected(false);
        }
        return;
    }
    if !breaking::is_placeable(&block_id) {
        return;
    }
    let others: Vec<CreatureBox> = creatures.iter().map(|c| c.creature_box()).collect();
    let gives_way = world.block_id(block).is_some_and(placing_replaces);
    let Some(target) = place_target(body, block, gives_way, others.iter().copied()) else {
        return;
    };
    if block_id == door::ID || block_id == BED.id {
        let done = if block_id == door::ID {
            place_door(&mut *world, body, &others, target, block)
        } else {
            place_bed(&mut *world, body, &others, target)
        };
        if done {
            placed.write(BlockPlaced {
                pos: target,
                id: block_id,
            });
            if mode != GameMode::Creative {
                inventory.take_selected(false);
            }
        }
        return;
    }
    // The space over a bed is kept free for the player who returns there
    // (`specification/BLOCKS.md`, Space over a bed).
    if stops_player(&block_id) && bed::is_space_over(&*world, target) {
        return;
    }
    // A plant is placed only on the ground it stands on: a flower on soil,
    // a sapling on a grass block or dirt (`specification/BLOCKS.md`, Plants;
    // Sapling).
    if let Some(plant) = Plant::from_id(&block_id)
        && !world
            .block_id(target - IVec3::Y)
            .is_some_and(|ground| plant.stands_on(ground))
    {
        return;
    }
    // Snow lies only on a block that stops the player
    // (`specification/BLOCKS.md`, Snow).
    if block_id == snow::SNOW_ID && world.collision(target - IVec3::Y) == Collision::Passable {
        return;
    }
    // A torch is set only against a block that stops the player
    // (`specification/BLOCKS.md`, Torch).
    if block_id == torch::ID && world.collision(block) == Collision::Passable {
        return;
    }
    let Some(states) = placed_states(&block_id, &held.states, body, target, block) else {
        return;
    };
    if block_id == torch::ID && world.block_id(target) == Some(breaking::WATER_ID) {
        // Water destroys the torch into a torch item
        // (`specification/BLOCKS.md`, Torch); no block is put there.
        world.drop_item(target, ItemStack::of_block(torch::ID, 1));
    } else if world.put_block_with_states(target, &block_id, &states) {
        if block_id == chest::CHEST_ID && !body.ducking {
            chest::join_placed(&mut *world, target);
        }
        placed.write(BlockPlaced {
            pos: target,
            id: block_id,
        });
    } else {
        return;
    }
    if mode != GameMode::Creative {
        inventory.take_selected(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::world::block_world::HIGHEST_LEVEL;
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    #[test]
    fn a_bed_is_only_placed_with_its_free_space_below_the_top_of_the_world() {
        // specification/BLOCKS.md, Space over a bed; game-mechanics/BLOCKS.md,
        // Blocks: shapes: 2 blocks high.
        for (levels_above, placed) in [(0, false), (1, false), (2, true)] {
            let mut world = MadeWorld::new_world(WorldSeed::chosen(1));
            let start = world.start_feet();
            let near = start
                .floor()
                .as_ivec3()
                .with_y(HIGHEST_LEVEL - levels_above);
            for square in [near, near + IVec3::NEG_Z] {
                assert!(world.put_block(square - IVec3::Y, STONE_ID));
            }
            let body = Body::at(start, 0.0);
            assert_eq!(
                place_bed(&mut world, &body, &[], near),
                placed,
                "{levels_above} levels above the bed"
            );
            assert_eq!(world.block_id(near) == Some(BED.id), placed);
        }
    }
}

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
//! What using the pointed block does, and what the item in hand does there besides being placed,
//! are the rules of `data/scripts/core/using.lua` ([`super::item_use`]): a hoe tills, a potato, a
//! carrot and wheat seeds are planted, also when they could be eaten
//! (`specification/CONTROLS.md`), snow piles up, bonemeal makes grow, and a bucket is filled or
//! poured out. The lighter starts a fire ([`super::lighter`]).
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

use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
use bevy::math::ops;
use bevy::prelude::*;

use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::breaking;
use crate::blocks::breaking::drop_roll;
use crate::blocks::kinds::bed::BED;
use crate::blocks::kinds::chest::{self, ChestPlaces, UsedChest};
use crate::blocks::kinds::door;
use crate::blocks::kinds::snow;
use crate::blocks::kinds::torch::Mount;
use crate::blocks::kinds::wood::{LogAxis, WoodKind};
use crate::blocks::kinds::{bed, furnace};
use crate::blocks::place::{is_replaceable, is_set_on_sides, is_space_over, place_of};
use crate::blocks::state::{BlockStates, FACING, ORIENTATION};
use crate::creatures::body::{CreatureBody, CreatureBox};
use crate::day_night::PlayTime;
use crate::ids::block_of_item;
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::items::tools::{Tool, ToolClass};
use crate::light::open_sky_level;
use crate::messages::ToldAway;
use crate::modes::GameMode;
use crate::player::denial::Denial;
use crate::player::eating::Eating;
use crate::player::ground::BlockEditor;
use crate::player::item_use::{self, ItemUse, is_ground_for, place_of_spot, wish_of};
use crate::player::lighter::Lighter;
use crate::player::local::LocalPlayer;
use crate::player::movement::{Body, WIDTH};
use crate::player::pointing::{
    BlockFace, PointedAt, entered_face, entry_point, eye_and_view, pointed_face, sight_in,
    turned_to, whole_plants,
};
use crate::player::screens::Screens;
use crate::player::sleeping::UsedBed;
use crate::player::spawn::{BedSpawn, SPAWN_POINT_SET};
use crate::player::using::Using;
use crate::player::wear::ToolWear;
use crate::scripting::stopped::answer;
use crate::scripting::using::{BlockUse, Change, UseScript};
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
    if is_set_on_sides(id) {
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

/// Whether the square `pos` can take a half of a door or of a bed the player
/// with `body` places: free of blocks, of the player and of `others`, the boxes
/// of the creatures, and not in the space over a bed.
fn is_free<G: BlockEditor>(world: &G, body: &Body, others: &[CreatureBox], pos: IVec3) -> bool {
    world.holds(pos)
        && world.block_id(pos).is_none_or(is_replaceable)
        && !is_space_over(world, pos)
        && !fills_part_of(body_box(body), pos)
        && others.iter().all(|&area| !fills_part_of(area, pos))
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
    let solid = |pos| is_ground_for(world, door::ID, pos);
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
    let solid = |pos| is_ground_for(world, BED.id, pos);
    let open = |pos| world.holds(pos) && !world.block_id(pos).is_some_and(stops_player);
    let Ok(placed) = bed::place(target, body.yaw, free, solid, open) else {
        return false;
    };
    placed
        .into_iter()
        .all(|(pos, bed)| world.put_block_with_states(pos, BED.id, &bed.states()))
}

/// Opens or closes the door the player used at `pos`, and tells of it.
fn turn_door<G: BlockEditor>(world: &mut G, pos: IVec3, doors: &mut MessageWriter<DoorUsed>) {
    let changed = door::used(&*world, pos);
    if let Some((_, door)) = changed.first() {
        doors.write(DoorUsed {
            pos,
            opened: door.open,
        });
    }
    for (pos, door) in changed {
        world.set_block_states(pos, &door.states());
    }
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

/// When a player uses in this frame ([`Using`]), uses the block they point at if it
/// is usable, and otherwise places the block in hand, in the world `G`.
pub(super) fn place_pointed<G: BlockEditor>(mut uses: Uses<G>, mut players: Query<UsingPlayer>) {
    for player in &mut players {
        let (_, _, _, (pointed, body), ..) = &player;
        if let Some(on) = pointed_face(pointed, body) {
            // Nobody waits for the answer.
            _ = uses.by(player, on);
        }
    }
}

/// One player uses this face of a block, or places against it.
pub(crate) fn place_for<G: BlockEditor>(
    In((player, on)): In<(Entity, BlockFace)>,
    mut uses: Uses<G>,
    mut players: Query<UsingPlayer>,
) -> Result<(), Denial> {
    let player = players.get_mut(player).map_err(|_| Denial::NotNow)?;
    uses.by(player, on)
}

/// What using and placing read and change of a player.
type UsingPlayer = (
    Entity,
    &'static GameMode,
    &'static mut Using,
    (&'static PointedAt, &'static Body),
    &'static mut Inventory,
    (Has<Eating>, Has<LocalPlayer>),
    Option<&'static mut BedSpawn>,
);

/// What using and placing read and change of the world `G`.
#[derive(SystemParam)]
pub(crate) struct Uses<'w, 's, G: BlockEditor> {
    time: Option<Res<'w, PlayTime>>,
    creatures: Query<'w, 's, &'static CreatureBody>,
    screens: Screens<'w, 's>,
    world: ResMut<'w, G>,
    placed: MessageWriter<'w, BlockPlaced>,
    doors: MessageWriter<'w, DoorUsed>,
    beds: MessageWriter<'w, UsedBed>,
    wear: ToolWear<'w>,
    script: NonSendMut<'w, UseScript>,
    lighter: Lighter<'w>,
    told_away: MessageWriter<'w, ToldAway>,
    commands: Commands<'w, 's>,
}

impl<G: BlockEditor> Uses<'_, '_, G> {
    /// Uses or places on the face `on` for one player, if they do in this frame and can.
    /// That nothing comes of it is no denial.
    fn by(
        &mut self,
        player: <UsingPlayer as QueryData>::Item<'_, '_>,
        on: BlockFace,
    ) -> Result<(), Denial> {
        if !player.2.now() {
            return Ok(());
        }
        if !self.screens.acts(player.0) {
            return Err(Denial::NotNow);
        }
        let (&mode, body, inventory) = (player.1, player.3.1, &player.4);
        let sight = sight_in(&*self.world, inventory, whole_plants);
        let looks = turned_to(body, mode, on, sight);
        self.on_block(player, on.0, &looks.ok_or(Denial::Reach)?);
        Ok(())
    }

    /// The player, who has the body `body` as they look at `block`, uses it or places
    /// against it.
    fn on_block(
        &mut self,
        player: <UsingPlayer as QueryData>::Item<'_, '_>,
        block: IVec3,
        body: &Body,
    ) {
        let (player, &mode, mut using, _, mut inventory, (eating, own), spawn) = player;
        let Self {
            time,
            creatures,
            screens,
            world,
            placed,
            doors,
            beds,
            wear,
            script,
            lighter,
            told_away,
            commands,
        } = self;
        // The button held to eat goes on eating, wherever the player looks.
        if eating && using.repeated() {
            return;
        }
        let used = world
            .block_id(block)
            .and_then(|id| answer(script.use_block(id), &mut lighter.messages)?);
        if let Some(used) = used {
            let screen = match used {
                BlockUse::OpenWorkbench => InGameOverlay::Workbench,
                BlockUse::OpenFurnace => InGameOverlay::Furnace,
                BlockUse::OpenChest => InGameOverlay::Chest,
                BlockUse::TurnDoor => {
                    if using.uses_usable_block() {
                        turn_door(&mut **world, block, doors);
                    }
                    return;
                }
                // By day and by night (`specification/PLAYER.md`, Spawn point and
                // Sleeping). Whether they sleep is up to [`super::sleeping`].
                BlockUse::SetSpawnPoint => {
                    if !using.uses_usable_block() {
                        return;
                    }
                    beds.write(UsedBed { player, bed: block });
                    if let Some(mut spawn) = spawn {
                        let bed = spawn.bed();
                        let same = bed == Some(block)
                            || bed.is_some() && bed == bed::other_half(&**world, block);
                        if !same {
                            *spawn = BedSpawn::At(block);
                            let text = SPAWN_POINT_SET;
                            // The log is that of the player at this computer.
                            if !own {
                                told_away.write(ToldAway { player, text });
                            } else if let Some(messages) = &mut lighter.messages {
                                messages.post(text);
                            }
                        }
                    }
                    return;
                }
            };
            let chest = (screen == InGameOverlay::Chest).then(|| ChestPlaces::at(&**world, block));
            if using.uses_usable_block()
                && !chest.is_some_and(|places| chest::is_held_shut(&**world, places))
            {
                screens.open(player, screen);
                match chest {
                    Some(places) => commands.entity(player).insert(UsedChest(places)),
                    None => commands.entity(player).insert(UsedBlock(block)),
                };
            }
            return;
        }
        let Some(held) = inventory.hotbar()[inventory.selected()].clone() else {
            return;
        };
        let item_use = ItemUse {
            body,
            mode,
            held: &held,
            on: block,
            open_sky: open_sky_level(time.as_ref().map_or(0, |time| time.time_of_day())),
            roll: drop_roll(block, time.as_ref().map_or(0, |time| time.ticks)),
        };
        let wish = answer(wish_of(&**world, script, item_use), &mut lighter.messages);
        if let Some(wish) = wish.flatten() {
            if wish.once && !using.uses_usable_block() {
                return;
            }
            if !item_use::change(&mut **world, item_use, &wish.change) {
                return;
            }
            if wish.stops_eating {
                using.note_used_block();
            }
            if let Change::Put {
                at,
                block: id,
                silent: false,
                ..
            } = wish.change
                && let Some(pos) = place_of_spot(item_use, at)
            {
                placed.write(BlockPlaced { pos, id });
            }
            if wish.wear > 0 {
                wear.wear(player, &mut inventory, mode, wish.wear);
            }
            if wish.use_up {
                inventory.take_selected(false);
            }
            let turned = wish
                .turns_into
                .and_then(|id| inventory.turn_selected_into(ItemStack::new(&id, 1)));
            let given = (wish.gives.map(|id| ItemStack::new(&id, 1)))
                .filter(|given| inventory.add(given) == 0);
            for rest in turned.into_iter().chain(given) {
                world.drop_item(body.feet.floor().as_ivec3(), rest);
            }
            return;
        }
        if Tool::from_id(&held.id).is_some_and(|tool| tool.class == ToolClass::Lighter) {
            if lighter.light(&mut **world, body, block) {
                wear.wear(player, &mut inventory, mode, 1);
            }
            return;
        }
        // The block the held item is placed as (`game-mechanics/BLOCKS.md`, Ids); an item that
        // stands for no block names none.
        let block_id = block_of_item(&held.id).unwrap_or_default();
        if !breaking::is_placeable(&block_id) {
            return;
        }
        let others: Vec<CreatureBox> = creatures.iter().map(|c| c.creature_box()).collect();
        let gives_way = world.block_id(block).is_some_and(is_replaceable);
        let Some(target) = place_target(body, block, gives_way, others.iter().copied()) else {
            return;
        };
        if block_id == door::ID || block_id == BED.id {
            let done = if block_id == door::ID {
                place_door(&mut **world, body, &others, target, block)
            } else {
                place_bed(&mut **world, body, &others, target)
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
        if stops_player(&block_id) && is_space_over(&**world, target) {
            return;
        }
        // What a block stands on is in the scripts: a flower on soil, a sapling on a
        // grass block or dirt, snow on a solid block, a torch on the solid block it
        // is set on (`specification/BLOCKS.md`, Plants; Sapling; Snow; Torch).
        let support = if is_set_on_sides(&block_id) {
            block
        } else {
            target - IVec3::Y
        };
        if !is_ground_for(&**world, &block_id, support) {
            return;
        }
        let Some(states) = placed_states(&block_id, &held.states, body, target, block) else {
            return;
        };
        if place_of(&block_id).breaks_in_water && world.block_id(target) == Some(breaking::WATER_ID)
        {
            // Water destroys a torch into a torch item
            // (`specification/BLOCKS.md`, Torch); no block is put there.
            world.drop_item(target, ItemStack::of_block(&block_id, 1));
        } else if world.put_block_with_states(target, &block_id, &states) {
            if block_id == chest::CHEST_ID && !body.ducking {
                chest::join_placed(&mut **world, target);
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

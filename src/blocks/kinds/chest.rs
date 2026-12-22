//! The chest (issue #1003): its id, properties, breaking times, drop, box and
//! look, the slots it holds, when using it opens its screen and how two of
//! them join into one large chest.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Chest),
//! `game-mechanics/BLOCKS.md` (ids and states, properties, drops and tools)
//! and `game-mechanics/BREAKING-TIMES.md` (Breaking times). The items of the
//! placed chests are kept with the chunks they stand in
//! (`crate::save::load::ChunkStore`), and the screen is in
//! `crate::hud::inventory_screen`.
//!
//! A large chest is two chest blocks side by side, each with its own 27 slots
//! and its state [`JOINED`], which says which half of the large chest it is.

use bevy::input::mouse::MouseButton;
use bevy::math::{IVec3, Vec3};
use bevy::prelude::Resource;

use crate::app_state::InGameOverlay;
use crate::blocks::access::BlockAccess;
use crate::blocks::def::{BlockDef, SideAndBottom};
use crate::blocks::kinds::door::right_of;
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::shape::Shape;
use crate::blocks::state::{BlockStates, FACING, JOINED};
use crate::blocks::times;
use crate::inventory::Inventory;
use crate::inventory::Slot;
use crate::inventory::pointer::click_slot;
use crate::items::stack::ItemStack;
use crate::items::tools::ToolClass;
use crate::player::ground::{BlockEditor, Collision, Ground};

/// The full id of the chest (`game-mechanics/BLOCKS.md`, Blocks: ids and
/// states).
pub const CHEST_ID: &str = "wanderlands:block:chest";

/// The logical name of the texture of the chest's front, with its latch.
pub const FRONT_TEXTURE: &str = "wanderlands:block/chest_front";
/// The logical name of the texture of the chest's other upright faces.
pub const SIDE_TEXTURE: &str = "wanderlands:block/chest_side";
/// The logical name of the texture of the chest's lid, seen from above.
pub const TOP_TEXTURE: &str = "wanderlands:block/chest_top";
/// The logical names of the textures of the long sides of a large chest, each
/// over one of its two halves: the front with a part of the latch, and the back.
/// Left and right are as the player sees them who looks at that side.
pub const FRONT_LEFT_TEXTURE: &str = "wanderlands:block/chest_front_left";
pub const FRONT_RIGHT_TEXTURE: &str = "wanderlands:block/chest_front_right";
pub const BACK_LEFT_TEXTURE: &str = "wanderlands:block/chest_back_left";
pub const BACK_RIGHT_TEXTURE: &str = "wanderlands:block/chest_back_right";
/// The logical names of the textures of the lid of a large chest, each over the
/// half that lies at that end of it.
pub const TOP_NORTH_TEXTURE: &str = "wanderlands:block/chest_top_north";
pub const TOP_EAST_TEXTURE: &str = "wanderlands:block/chest_top_east";
pub const TOP_SOUTH_TEXTURE: &str = "wanderlands:block/chest_top_south";
pub const TOP_WEST_TEXTURE: &str = "wanderlands:block/chest_top_west";
/// The logical name of the texture of the chest's underside: oak planks.
pub const BOTTOM_TEXTURE: &str = "wanderlands:block/oak_planks";

/// The chest. Its breaking times follow from its hardness.
pub const CHEST: BlockDef = BlockDef {
    id: CHEST_ID,
    // game-mechanics/BLOCKS.md, Blocks: properties.
    solid: true,
    opaque: true,
    placeable: true,
    light: 0,
    falls: false,
    // Itself, to the hand and every tool; an axe is only faster
    // (game-mechanics/BLOCKS.md, Blocks: drops and tools).
    drop: CHEST_ID,
    faster_with: ToolClass::Axe,
    hardness: times::HARDNESS_2_5,
    texture: Some(TOP_TEXTURE),
    faces: Some(SideAndBottom {
        side: SIDE_TEXTURE,
        bottom: BOTTOM_TEXTURE,
    }),
};

/// The box a single chest fills, from its lowest corner to its highest, counted from
/// the lowest corner of its square in blocks: 14/16 wide and deep, in the
/// middle of the square, and 14/16 high (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, Chest).
pub const BOX: (Vec3, Vec3) = (
    Vec3::new(1.0 / 16.0, 0.0, 1.0 / 16.0),
    Vec3::new(15.0 / 16.0, 14.0 / 16.0, 15.0 / 16.0),
);

/// The box the chest block in the states `states` fills, counted as [`BOX`]: a
/// half of a large chest reaches to the other half, so that the two are one box
/// over both places (`game-mechanics/BLOCKS.md`, Blocks: properties, Chest).
pub fn box_in(states: &BlockStates) -> (Vec3, Vec3) {
    let (low, high) = BOX;
    let to_other = to_other_half(states).unwrap_or(IVec3::ZERO);
    let gap = |side: IVec3| side.as_vec3() / 16.0;
    (
        low + gap(to_other.min(IVec3::ZERO)),
        high + gap(to_other.max(IVec3::ZERO)),
    )
}

/// The box of the whole chest one of whose blocks is at `pos`, over both places
/// of a large one, counted from the lowest corner of the square at `pos`. `None`
/// if no chest is there.
pub fn whole_box(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<(Vec3, Vec3)> {
    if world.block_id(pos) != Some(CHEST_ID) {
        return None;
    }
    let (low, high) = box_in(&world.block_states(pos));
    let Some(other) = other_half(world, pos) else {
        return Some((low, high));
    };
    let (other_low, other_high) = box_in(&world.block_states(other));
    let step = (other - pos).as_vec3();
    Some((low.min(other_low + step), high.max(other_high + step)))
}

/// Which half of a large chest a chest block is, its state [`JOINED`]
/// (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    /// None: a single chest.
    None,
    /// The half on the left as seen from the front.
    Left,
    /// The half on the right as seen from the front.
    Right,
}

impl Joined {
    fn state_value(self) -> &'static str {
        match self {
            Joined::None => "none",
            Joined::Left => "left",
            Joined::Right => "right",
        }
    }

    /// The half a chest in the states `states` is; a single chest when they do
    /// not say, as in a world saved before there were large chests.
    pub fn from_states(states: &BlockStates) -> Joined {
        let value = states.get(JOINED);
        [Joined::Left, Joined::Right]
            .into_iter()
            .find(|joined| value == Some(joined.state_value()))
            .unwrap_or(Joined::None)
    }
}

/// One step from a half of a large chest in the states `states` to its other
/// half; `None` for a single chest.
fn to_other_half(states: &BlockStates) -> Option<IVec3> {
    let right = right_of(facing(states));
    match Joined::from_states(states) {
        Joined::None => None,
        Joined::Left => Some(right),
        Joined::Right => Some(-right),
    }
}

/// The place of the other half of the large chest one of whose halves is at
/// `pos`. `None` for a single chest and where no chest is.
pub fn other_half(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<IVec3> {
    if world.block_id(pos) != Some(CHEST_ID) {
        return None;
    }
    let states = world.block_states(pos);
    let step = to_other_half(&states)?;
    let other = pos + step;
    let other_states = world.block_states(other);
    (world.block_id(other) == Some(CHEST_ID)
        && facing(&other_states) == facing(&states)
        && to_other_half(&other_states) == Some(-step))
    .then_some(other)
}

/// Joins the single chest just placed at `pos` to a single chest directly
/// beside it that faces the same way, into one large chest
/// (`specification/BLOCKS.md`, Chest). No spec says which one it joins when
/// there is one on either side; it is the one on the left as seen from the
/// front.
pub fn join_placed(world: &mut (impl BlockEditor + ?Sized), pos: IVec3) {
    let front = facing(&world.block_states(pos));
    let right = right_of(front);
    for (beside, placed, other) in [
        (pos - right, Joined::Right, Joined::Left),
        (pos + right, Joined::Left, Joined::Right),
    ] {
        if world.block_id(beside) == Some(CHEST_ID)
            && facing(&world.block_states(beside)) == front
            && other_half(world, beside).is_none()
        {
            set_joined(world, pos, placed);
            set_joined(world, beside, other);
            return;
        }
    }
}

/// Makes the half of a large chest at `pos` a single chest, once the other half
/// is broken (`specification/BLOCKS.md`, Chest).
pub fn make_single(world: &mut (impl BlockEditor + ?Sized), pos: IVec3) {
    set_joined(world, pos, Joined::None);
}

/// Sets which half of a large chest the chest at `pos` is.
fn set_joined(world: &mut (impl BlockEditor + ?Sized), pos: IVec3, joined: Joined) {
    if let Ok(states) = world.block_states(pos).with(JOINED, joined.state_value()) {
        world.set_block_states(pos, &states);
    }
}

/// The places of the blocks of one chest, in the order of their rows on its
/// screen: a large chest's upper rows are the half on the left as seen from the
/// front (`specification/BLOCKS.md`, Chest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestPlaces {
    pub upper: IVec3,
    /// The half with the lower rows; `None` for a single chest.
    pub lower: Option<IVec3>,
}

impl ChestPlaces {
    /// The single chest at `pos`.
    pub fn single(pos: IVec3) -> ChestPlaces {
        ChestPlaces {
            upper: pos,
            lower: None,
        }
    }

    /// The chest one of whose blocks is at `pos`.
    pub fn at(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> ChestPlaces {
        let Some(other) = other_half(world, pos) else {
            return ChestPlaces::single(pos);
        };
        let (upper, lower) = match Joined::from_states(&world.block_states(pos)) {
            Joined::Right => (other, pos),
            Joined::Left | Joined::None => (pos, other),
        };
        ChestPlaces {
            upper,
            lower: Some(lower),
        }
    }

    /// The places, the one with the upper rows first.
    pub fn iter(self) -> impl Iterator<Item = IVec3> {
        std::iter::once(self.upper).chain(self.lower)
    }

    /// How many slots the chest has: 27, or 54 when it is a large one.
    pub fn slots(self) -> usize {
        CHEST_SLOTS * self.iter().count()
    }
}

/// The chest whose screen is open. Set when the player uses the chest.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsedChest(pub ChestPlaces);

/// The slots of a chest block, in rows as wide as the backpack's: 9 by 3; a
/// large chest has those of both its blocks
/// (`game-mechanics/BLOCKS.md`, Blocks: properties, Chest).
pub const CHEST_SLOTS: usize = 27;

/// What a placed chest block holds, slot by slot, row by row from the top left.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chest {
    pub slots: [Option<ItemStack>; CHEST_SLOTS],
}

impl Chest {
    /// The stacks in the chest, in slot order.
    pub fn stacks(&self) -> impl Iterator<Item = &ItemStack> {
        self.slots.iter().flatten()
    }
}

/// A click of `button` on the slot `slot` of the chest with the slots `slots`,
/// with `held` on the pointer. It moves items as on a slot of the inventory. A
/// slot beyond the last changes nothing.
pub fn click(
    slots: &mut [Option<ItemStack>],
    slot: usize,
    held: &mut Option<ItemStack>,
    button: MouseButton,
) {
    if let Some(slot) = slots.get_mut(slot) {
        click_slot(slot, held, button);
    }
}

/// Moves the stack of the slot `slot` of the chest with the slots `slots` into
/// `inventory`. What does not fit there stays in the slot.
pub fn give(slots: &mut [Option<ItemStack>], slot: usize, inventory: &mut Inventory) {
    if let Some(slot) = slots.get_mut(slot) {
        inventory.take_from(slot);
    }
}

/// Moves the stack of the slot `slot` of `inventory`, one of the hotbar or the
/// backpack, into the chest with the slots `slots`. What does not fit there
/// stays in the slot.
pub fn take(slots: &mut [Option<ItemStack>], slot: Slot, inventory: &mut Inventory) {
    inventory.give_to(slot, slots);
}

/// Using a placed block with the right mouse button: a chest opens its screen
/// (`specification/BLOCKS.md`, Chest). `None` for every other block id. The
/// caller asks whether the chest [`is_held_shut`].
pub fn use_block(id: &str) -> Option<InGameOverlay> {
    (id == CHEST_ID).then_some(InGameOverlay::Chest)
}

/// Whether the chest at `places` stays shut, because a solid full block lies
/// directly above it, or above either half of a large one
/// (`specification/BLOCKS.md`, Chest). A block that fills
/// only a part of its square, such as stairs, a bed or another chest, leaves
/// it free to open.
pub fn is_held_shut(world: &(impl Ground + ?Sized), places: ChestPlaces) -> bool {
    places.iter().any(|pos| {
        let above = pos + IVec3::Y;
        world.collision(above) == Collision::FULL && world.shape(above) == Shape::Full
    })
}

/// The states of a chest placed by a player whose view turns by `yaw`
/// (`player::Body::yaw`): its front faces the player who placed it
/// (`specification/BLOCKS.md`, Chest). It is a single chest until it is joined
/// ([`join_placed`]).
pub fn placed_states(yaw: f32) -> BlockStates {
    let facing = Facing::toward_player(yaw);
    BlockStates::new()
        .with(FACING, facing.state_value())
        .and_then(|states| states.with(JOINED, Joined::None.state_value()))
        .unwrap_or_default()
}

/// The side the front of a chest in the states `states` is on. A chest with
/// no facing or one the game does not know shows its front to the north, as a
/// furnace does (`furnace::facing`).
pub fn facing(states: &BlockStates) -> Facing {
    states
        .get(FACING)
        .and_then(Facing::from_state_value)
        .unwrap_or(Facing::North)
}

/// The logical name of the texture of the face of a chest in the states
/// `states` whose outward direction is `normal`. The two halves of a large
/// chest show one picture that goes on from one to the other.
pub fn face_texture(states: &BlockStates, normal: IVec3) -> &'static str {
    let front = facing(states).normal();
    let joined = Joined::from_states(states);
    if normal == IVec3::Y {
        // The end of the large chest that this half is.
        match to_other_half(states).map(|step| -step) {
            None => TOP_TEXTURE,
            Some(IVec3::NEG_Z) => TOP_NORTH_TEXTURE,
            Some(IVec3::X) => TOP_EAST_TEXTURE,
            Some(IVec3::Z) => TOP_SOUTH_TEXTURE,
            Some(_) => TOP_WEST_TEXTURE,
        }
    } else if normal == IVec3::NEG_Y {
        BOTTOM_TEXTURE
    } else if normal == front {
        match joined {
            Joined::None => FRONT_TEXTURE,
            Joined::Left => FRONT_LEFT_TEXTURE,
            Joined::Right => FRONT_RIGHT_TEXTURE,
        }
    } else if normal == -front {
        // From behind, the half on the left is on the right.
        match joined {
            Joined::None => SIDE_TEXTURE,
            Joined::Left => BACK_RIGHT_TEXTURE,
            Joined::Right => BACK_LEFT_TEXTURE,
        }
    } else {
        SIDE_TEXTURE
    }
}

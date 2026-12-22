//! The chest (issue #1003): its id, properties, breaking times, drop, box and
//! look, the slots it holds and when using it opens its screen.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Chest),
//! `game-mechanics/BLOCKS.md` (ids and states, properties, drops and tools)
//! and `game-mechanics/BREAKING-TIMES.md` (Breaking times). The items of the
//! placed chests are kept with the chunks they stand in
//! (`crate::save::load::ChunkStore`), and the screen is in
//! `crate::hud::inventory_screen`. The large chest is not written yet, so
//! every chest is a single one.

use bevy::input::mouse::MouseButton;
use bevy::math::{IVec3, Vec3};

use crate::app_state::InGameOverlay;
use crate::blocks::def::{BlockDef, SideAndBottom};
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::shape::Shape;
use crate::blocks::state::{BlockStates, FACING};
use crate::blocks::times;
use crate::inventory::Inventory;
use crate::inventory::Slot;
use crate::inventory::pointer::click_slot;
use crate::items::stack::ItemStack;
use crate::items::tools::ToolClass;
use crate::player::ground::{Collision, Ground};

/// The full id of the chest (`game-mechanics/BLOCKS.md`, Blocks: ids and
/// states).
pub const CHEST_ID: &str = "wanderlands:block:chest";

/// The logical name of the texture of the chest's front, with its latch.
pub const FRONT_TEXTURE: &str = "wanderlands:block/chest_front";
/// The logical name of the texture of the chest's other upright faces.
pub const SIDE_TEXTURE: &str = "wanderlands:block/chest_side";
/// The logical name of the texture of the chest's lid, seen from above.
pub const TOP_TEXTURE: &str = "wanderlands:block/chest_top";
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

/// The box a chest fills, from its lowest corner to its highest, counted from
/// the lowest corner of its square in blocks: 14/16 wide and deep, in the
/// middle of the square, and 14/16 high (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, Chest).
pub const BOX: (Vec3, Vec3) = (
    Vec3::new(1.0 / 16.0, 0.0, 1.0 / 16.0),
    Vec3::new(15.0 / 16.0, 14.0 / 16.0, 15.0 / 16.0),
);

/// The slots of a chest, in rows as wide as the backpack's: 9 by 3
/// (`game-mechanics/BLOCKS.md`, Blocks: properties, Chest).
pub const CHEST_SLOTS: usize = 27;

/// What a placed chest holds, slot by slot, row by row from the top left.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chest {
    pub slots: [Option<ItemStack>; CHEST_SLOTS],
}

impl Chest {
    /// The stacks in the chest, in slot order.
    pub fn stacks(&self) -> impl Iterator<Item = &ItemStack> {
        self.slots.iter().flatten()
    }

    /// A click of `button` on the slot `slot`, with `held` on the pointer. It
    /// moves items as on a slot of the inventory. A slot beyond the last
    /// changes nothing.
    pub fn click(&mut self, slot: usize, held: &mut Option<ItemStack>, button: MouseButton) {
        if let Some(slot) = self.slots.get_mut(slot) {
            click_slot(slot, held, button);
        }
    }

    /// Moves the stack of the chest's slot `slot` into `inventory`. What does
    /// not fit there stays in the slot.
    pub fn give(&mut self, slot: usize, inventory: &mut Inventory) {
        if let Some(slot) = self.slots.get_mut(slot) {
            inventory.take_from(slot);
        }
    }

    /// Moves the stack of the slot `slot` of `inventory`, one of the hotbar or
    /// the backpack, into the chest. What does not fit there stays in the slot.
    pub fn take(&mut self, slot: Slot, inventory: &mut Inventory) {
        inventory.give_to(slot, &mut self.slots);
    }
}

/// Using a placed block with the right mouse button: a chest opens its screen
/// (`specification/BLOCKS.md`, Chest). `None` for every other block id. The
/// caller asks whether the chest [`is_held_shut`].
pub fn use_block(id: &str) -> Option<InGameOverlay> {
    (id == CHEST_ID).then_some(InGameOverlay::Chest)
}

/// Whether the chest at `pos` stays shut, because a solid full block lies
/// directly above it (`specification/BLOCKS.md`, Chest). A block that fills
/// only a part of its square, such as stairs, a bed or another chest, leaves
/// it free to open.
pub fn is_held_shut(world: &(impl Ground + ?Sized), pos: IVec3) -> bool {
    let above = pos + IVec3::Y;
    world.collision(above) == Collision::FULL && world.shape(above) == Shape::Full
}

/// The states of a chest placed by a player whose view turns by `yaw`
/// (`player::Body::yaw`): its front faces the player who placed it
/// (`specification/BLOCKS.md`, Chest).
pub fn placed_states(yaw: f32) -> BlockStates {
    let facing = Facing::toward_player(yaw);
    BlockStates::new()
        .with(FACING, facing.state_value())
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
/// `states` whose outward direction is `normal`.
pub fn face_texture(states: &BlockStates, normal: IVec3) -> &'static str {
    if normal == IVec3::Y {
        TOP_TEXTURE
    } else if normal == IVec3::NEG_Y {
        BOTTOM_TEXTURE
    } else if normal == facing(states).normal() {
        FRONT_TEXTURE
    } else {
        SIDE_TEXTURE
    }
}

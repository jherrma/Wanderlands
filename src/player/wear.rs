//! Wear: a use of a tool or sword in hand wears it, and a worn out one breaks
//! and is gone, which the player hears and sees
//! (`specification/TOOLS-AND-WEAPONS.md`, Wear). Each action that is such a
//! use calls [`ToolWear::wear`]: breaking a block, tilling, starting a
//! fire with the lighter and hitting a creature.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::inventory::Inventory;
use crate::inventory::drops::DropAtFeet;
use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::player::events::{PlayerDid, PlayerEvent};

/// A tool or sword that broke in the player's hand, and the hotbar slot it
/// was in.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct ToolBroke {
    pub player: Entity,
    pub item: ItemStack,
    pub slot: usize,
}

/// What wearing the tool in hand tells the rest of the game.
#[derive(SystemParam)]
pub(crate) struct ToolWear<'w> {
    broke: MessageWriter<'w, ToolBroke>,
    events: MessageWriter<'w, PlayerDid>,
    leftovers: MessageWriter<'w, DropAtFeet>,
}

impl ToolWear<'_> {
    /// Wears the tool or sword in the hand of `player` by `uses` uses, as
    /// [`Inventory::wear_selected`] does. Nothing wears in creative mode
    /// (`specification/GAME-MODES.md`).
    pub(super) fn wear(
        &mut self,
        player: Entity,
        inventory: &mut Mut<Inventory>,
        mode: GameMode,
        uses: u32,
    ) {
        // An inventory that nothing wears in is not marked changed.
        if mode == GameMode::Creative || inventory.tool_in_hand().is_none() {
            return;
        }
        let worn = inventory.wear_selected(uses);
        if let Some(item) = worn.broke {
            self.events.write(PlayerDid {
                player,
                event: PlayerEvent::ToolBreaks,
            });
            self.broke.write(ToolBroke {
                player,
                item,
                slot: inventory.selected(),
            });
        }
        if let Some(rest) = worn.left_over {
            self.leftovers.write(DropAtFeet {
                player,
                stack: rest,
            });
        }
    }
}

/// Registers the messages [`ToolWear`] writes.
pub(super) fn add_messages(app: &mut App) {
    app.add_message::<ToolBroke>()
        .add_message::<PlayerDid>()
        .add_message::<DropAtFeet>();
}

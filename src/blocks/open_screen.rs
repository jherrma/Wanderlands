//! The open screen of a block that is destroyed while a player looks into it, as by the
//! cackler's blast or by fire.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::kinds::chest::UsedChest;
use crate::player::screens::Screens;

/// A player, and the block whose screen they opened last.
type LookingInto = (
    Entity,
    Option<&'static UsedBlock>,
    Option<&'static UsedChest>,
);

/// The screens of blocks that the players have open.
#[derive(SystemParam)]
pub(crate) struct BlockScreens<'w, 's> {
    screens: Screens<'w, 's>,
    used: Query<'w, 's, LookingInto>,
}

impl BlockScreens<'_, '_> {
    /// Closes each screen whose block was at one of `gone`: nothing can be put
    /// into a block that is no longer there.
    pub(crate) fn close_if_gone(&mut self, gone: &[IVec3]) {
        for (player, block, chest) in &self.used {
            let is_gone = match self.screens.screen(player) {
                InGameOverlay::Furnace | InGameOverlay::Workbench => {
                    block.is_some_and(|used| gone.contains(&used.0))
                }
                InGameOverlay::Chest => {
                    chest.is_some_and(|used| used.0.iter().any(|place| gone.contains(&place)))
                }
                _ => false,
            };
            if is_gone {
                self.screens.open(player, InGameOverlay::None);
            }
        }
    }
}

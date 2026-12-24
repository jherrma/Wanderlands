//! The open screen of a block that is destroyed while the player looks into it, as by the
//! cackler's blast or by fire.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::kinds::chest::UsedChest;

/// The screen of a block that is open.
#[derive(SystemParam)]
pub(crate) struct BlockScreen<'w> {
    overlay: Option<Res<'w, State<InGameOverlay>>>,
    next: Option<ResMut<'w, NextState<InGameOverlay>>>,
    block: Option<Res<'w, UsedBlock>>,
    chest: Option<Res<'w, UsedChest>>,
}

impl BlockScreen<'_> {
    /// Closes the screen if its block was at one of `gone`: nothing can be put
    /// into a block that is no longer there.
    pub(crate) fn close_if_gone(&mut self, gone: &[IVec3]) {
        let is_gone = match self.overlay.as_ref().map(|overlay| *overlay.get()) {
            Some(InGameOverlay::Furnace | InGameOverlay::Workbench) => {
                (self.block.as_ref()).is_some_and(|used| gone.contains(&used.0))
            }
            Some(InGameOverlay::Chest) => (self.chest.as_ref())
                .is_some_and(|used| used.0.iter().any(|place| gone.contains(&place))),
            _ => false,
        };
        if is_gone && let Some(next) = &mut self.next {
            next.set(InGameOverlay::None);
        }
    }
}

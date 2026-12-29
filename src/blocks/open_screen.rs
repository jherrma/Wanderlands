//! The open screen of a block closes when the block is destroyed, as by the cackler's
//! blast or by fire, and when its player gets out of reach of it.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::kinds::chest::UsedChest;
use crate::modes::GameMode;
use crate::player::movement::Body;
use crate::player::pointing::reaches_block;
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
        self.close_where(|_, places| places.iter().any(|place| gone.contains(place)));
    }

    /// Closes the screen of each player for whom `closes` says so of the places of
    /// the block they look into.
    fn close_where(&mut self, closes: impl Fn(Entity, &[IVec3]) -> bool) {
        for (player, block, chest) in &self.used {
            let places: Vec<IVec3> = match self.screens.screen(player) {
                InGameOverlay::Furnace | InGameOverlay::Workbench => {
                    block.iter().map(|used| used.0).collect()
                }
                InGameOverlay::Chest => chest.iter().flat_map(|used| used.0.iter()).collect(),
                _ => continue,
            };
            if !places.is_empty() && closes(player, &places) {
                self.screens.open(player, InGameOverlay::None);
            }
        }
    }
}

/// Closes the screen of a block that its player cannot reach any more, from where
/// their body is (`specification/INTERFACE.md`, Screens with slots). A large chest is
/// in reach while either half is.
pub(crate) fn close_out_of_reach(mut screens: BlockScreens, players: Query<(&Body, &GameMode)>) {
    screens.close_where(|player, places| {
        let Ok((body, &mode)) = players.get(player) else {
            return false;
        };
        !places.iter().any(|&place| reaches_block(body, mode, place))
    });
}

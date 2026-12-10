//! Breaking: while the left mouse button is held on a block within the reach
//! for blocks, the block breaks once it has been held for its breaking time
//! (`specification/PLAYER.md`, Breaking and placing blocks;
//! `specification/CONTROLS.md`, Breaking, placing, hitting and using). The
//! time comes from the block's rules (`blocks::breaking`), for the tool in
//! hand and the game mode; a block that is never broken (bedrock, water)
//! stays however long it is held. Only a block within the reach for blocks
//! can be pointed at (`pointing`).
//!
//! Breaking progress is not kept: it starts again from nothing when the
//! player points at another block or lets go of the button.
//! `specification/PLAYER.md` does not say whether progress is kept; this is
//! the choice made until it does.

use std::time::Duration;

use bevy::prelude::*;

use crate::blocks::breaking;
use crate::items::tools::Tool;
use crate::modes::GameMode;
use crate::player::ground::BlockEditor;
use crate::player::pointing::{Pointed, PointedAt};
use crate::tick::TICK;

/// The tool in the player's hand; `None` is the bare hand. Placeholder until
/// the inventory exists: the player starts with the bare hand and nothing in
/// the game changes it yet.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InHand(pub Option<Tool>);

/// How long the left mouse button has been held on one block.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BreakProgress {
    /// The block being broken, if any.
    block: Option<IVec3>,
    /// The ticks it has been held so far.
    ticks: u32,
}

impl BreakProgress {
    /// One tick: `held` says whether the button is held, `pointed` is the
    /// block pointed at, if any, and `time` gives the breaking time of a
    /// block, `None` for one that is never broken. Returns the block that
    /// breaks in this tick.
    pub fn tick(
        &mut self,
        held: bool,
        pointed: Option<IVec3>,
        time: impl FnOnce(IVec3) -> Option<Duration>,
    ) -> Option<IVec3> {
        let (true, Some(block)) = (held, pointed) else {
            *self = Self::default();
            return None;
        };
        if self.block != Some(block) {
            *self = Self {
                block: Some(block),
                ticks: 0,
            };
        }
        let time = time(block)?;
        self.ticks = self.ticks.saturating_add(1);
        if TICK.saturating_mul(self.ticks) >= time {
            *self = Self::default();
            return Some(block);
        }
        None
    }
}

/// A block the player broke: where it was, its full id, and what it gave
/// (the item's full id and the count), or `None` when it gave nothing.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct BlockBroken {
    pub pos: IVec3,
    pub id: String,
    pub drop: Option<(&'static str, u32)>,
}

/// One tick of breaking in the world `G`.
pub(super) fn break_pointed<G: BlockEditor>(
    mouse: Res<ButtonInput<MouseButton>>,
    pointed: Res<PointedAt>,
    mode: Option<Res<GameMode>>,
    hand: Option<Res<InHand>>,
    mut progress: ResMut<BreakProgress>,
    mut world: ResMut<G>,
    mut broken: MessageWriter<BlockBroken>,
) {
    let mode = mode.map_or_else(GameMode::default, |mode| *mode);
    let tool = hand.and_then(|hand| hand.0);
    let block = match pointed.0 {
        Pointed::Block(block) => Some(block),
        _ => None,
    };
    let id = block.and_then(|block| world.block_id(block));
    let held = mouse.pressed(MouseButton::Left) && id.is_some();
    let done = progress.tick(held, block, |_| {
        id.as_deref()
            .and_then(|id| breaking::break_time(id, tool, mode))
    });
    if let (Some(pos), Some(id)) = (done, id)
        && world.remove_block(pos)
    {
        let drop = breaking::drop(&id, tool);
        broken.write(BlockBroken { pos, id, drop });
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const A: IVec3 = IVec3::new(1, 2, 3);
    const B: IVec3 = IVec3::new(1, 2, 4);

    fn seconds(time: f32) -> impl Fn(IVec3) -> Option<Duration> + Copy {
        move |_| Some(Duration::from_secs_f32(time))
    }

    #[test]
    fn breaking_progress_is_not_kept_when_the_pointed_block_changes() {
        // 3 ticks of a 4-tick block, then one tick on another block and
        // back: the first block needs its 4 ticks again.
        let mut progress = BreakProgress::default();
        let time = |_| Some(TICK * 4);
        for _ in 0..3 {
            assert_eq!(progress.tick(true, Some(A), time), None);
        }
        assert_eq!(progress.tick(true, Some(B), time), None);
        for _ in 0..3 {
            assert_eq!(progress.tick(true, Some(A), time), None, "progress kept");
        }
        assert_eq!(progress.tick(true, Some(A), time), Some(A));
    }

    #[test]
    fn breaking_progress_is_not_kept_when_the_button_is_released() {
        let mut progress = BreakProgress::default();
        let time = |_| Some(TICK * 4);
        for _ in 0..3 {
            assert_eq!(progress.tick(true, Some(A), time), None);
        }
        assert_eq!(progress.tick(false, Some(A), time), None);
        for _ in 0..3 {
            assert_eq!(progress.tick(true, Some(A), time), None, "progress kept");
        }
        assert_eq!(progress.tick(true, Some(A), time), Some(A));
    }

    #[test]
    fn a_block_that_takes_no_time_breaks_in_the_first_tick() {
        let mut progress = BreakProgress::default();
        assert_eq!(progress.tick(true, Some(A), seconds(0.0)), Some(A));
    }

    #[test]
    fn a_block_that_is_never_broken_stays_however_long_it_is_held() {
        let mut progress = BreakProgress::default();
        for _ in 0..10_000 {
            assert_eq!(progress.tick(true, Some(A), |_| None), None);
        }
    }
}

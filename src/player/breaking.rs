//! Breaking: while the left mouse button or the right trigger is held on a block within the reach
//! for blocks, the block breaks once it has been held for its breaking time
//! (`specification/PLAYER.md`, Breaking and placing blocks;
//! `specification/CONTROLS.md`, Breaking, placing, hitting and using). The
//! time comes from the block's rules (`blocks::breaking`), for the tool in
//! hand (the item in the selected hotbar slot, when it is a tool) and the
//! game mode; a block that is never broken (bedrock, water)
//! stays however long it is held. Only a block within the reach for blocks
//! can be pointed at (`pointing`).
//!
//! Breaking progress is not kept: it starts again from nothing when the
//! player points at another block or lets go of the button
//! (`game-mechanics/BREAKING-TIMES.md`, Break progress: Stopping, Coming
//! back). The two halves of a door are broken as one, so it goes on from one
//! to the other (Break progress: Wooden door), and so are the two squares of a
//! bed (`specification/BLOCKS.md`, Bed). While a block is being broken,
//! the progress gives the crack stage it shows (Break progress: Stages,
//! Timing), which the render area draws.

use std::time::Duration;

use bevy::prelude::*;

use crate::blocks::kinds::door;
use crate::blocks::kinds::{bed, chest};
use crate::blocks::place::resting_on;
use crate::blocks::state::BlockStates;
use crate::blocks::{breaking, times};
use crate::controls::Action;
use crate::day_night::PlayTime;
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::items::tools::Tool;
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::player::felling::{felling_time, further_logs};
use crate::player::ground::BlockEditor;
use crate::player::hunger::PlayerHunger;
use crate::player::input::PlayerInput;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::pointing::{Pointed, PointedAt};
use crate::player::screens::OpenScreen;
use crate::player::wear::ToolWear;
use crate::scripting::hunger::{Deed, HungerScript};
use crate::scripting::stopped::answer;

/// How far a player has come in breaking one block.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BreakProgress {
    /// The block being broken, if any.
    block: Option<IVec3>,
    /// The tick of the break the last tick was, counting the tick breaking
    /// started as tick 0 (`game-mechanics/BREAKING-TIMES.md`, Break
    /// progress: Timing).
    tick: u32,
    /// The block's breaking time in whole ticks, `None` for a block that is
    /// never broken.
    breaking_ticks: Option<u32>,
}

impl BreakProgress {
    /// One tick: `held` says whether the button is held, `pointed` is the
    /// block pointed at, if any, and `time` gives the breaking time of a
    /// block, `None` for one that is never broken. Returns the block that
    /// breaks in this tick: counting the tick breaking started as tick 0, a
    /// block of T ticks breaks on tick T - 1, the T-th tick the button is
    /// held, so a block of 15 ticks shows stage 14 on tick 13 and breaks on
    /// tick 14 (`game-mechanics/BREAKING-TIMES.md`, Break progress: Break
    /// tick, Examples). A block that breaks at once, or in 1 tick, breaks on
    /// the tick breaking starts.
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
        if self.block == Some(block) {
            self.tick = self.tick.saturating_add(1);
        } else {
            *self = Self {
                block: Some(block),
                ..Self::default()
            };
        }
        self.breaking_ticks = time(block).map(times::whole_ticks);
        if self.tick >= times::break_tick(self.breaking_ticks?) {
            *self = Self::default();
            return Some(block);
        }
        None
    }

    /// Goes on with the break of the block at `from`, if that is the one being
    /// broken, on the block at `to`, which is broken as one with it.
    fn go_on(&mut self, from: IVec3, to: IVec3) {
        if self.block == Some(from) {
            self.block = Some(to);
        }
    }

    /// The block being broken and the tick of the break the last tick was,
    /// counting the tick breaking started as tick 0, if any: none when
    /// nothing is being broken, and none on a block that is never broken.
    pub fn digging(&self) -> Option<(IVec3, u32)> {
        self.breaking_ticks?;
        Some((self.block?, self.tick))
    }

    /// The block being broken and the crack stage it shows, 1 to
    /// `BREAK_STAGES` (`blocks::times`), if any: none when nothing is being
    /// broken, and none on a block that is never broken.
    pub fn stage(&self) -> Option<(IVec3, u32)> {
        let stage = times::break_stage(self.tick, self.breaking_ticks?)?;
        Some((self.block?, stage))
    }
}

/// A block the player broke: where it was, its full id, and every stack it
/// gave, none when it gave nothing.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct BlockBroken {
    pub pos: IVec3,
    pub id: String,
    pub drops: Vec<ItemStack>,
}

/// One tick of breaking in the world `G`. The block a player breaks wears
/// the tool in hand by one use, and so does each further log of a tree that
/// an axe fells (`felling`); what else comes down with a block, such as a
/// torch set on it, does not.
#[allow(clippy::too_many_arguments)]
pub(crate) fn break_pointed<G: BlockEditor>(
    mut world: ResMut<G>,
    mut broken: MessageWriter<BlockBroken>,
    mut players: Query<BreakingPlayer>,
    mut wear: ToolWear,
    time: Option<Res<PlayTime>>,
    mut script: NonSendMut<HungerScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let now = time.map_or(0, |time| time.ticks);
    for (player, mode, (input, open), pointed, body, mut inventory, mut progress, mut hunger) in
        &mut players
    {
        // A break waits while the player has a screen open.
        if !open.acts() {
            continue;
        }
        let tool = inventory.tool_in_hand();
        let done = dig(
            &*world,
            (*mode, input, pointed, body, &inventory),
            &mut progress,
        );
        let Some((pos, id, further)) = done else {
            continue;
        };
        let mut all_broken = break_with_attached(&mut *world, pos, id, tool, now);
        let mut uses = u32::from(!all_broken.is_empty());
        for log in further {
            if let Some(id) = world.block_id(log).map(str::to_owned) {
                let broken = break_with_attached(&mut *world, log, id, tool, now);
                uses += u32::from(!broken.is_empty());
                all_broken.extend(broken);
            }
        }
        if uses > 0 {
            wear.wear(player, &mut inventory, *mode, uses);
        }
        for done in all_broken {
            broken.write(done);
            // A block broken by the player is work for them (`game-mechanics/FOOD.md`,
            // Food: exhaustion and falling hunger).
            let work = script.work(Deed::BreakBlock);
            let units = answer(work, &mut messages).unwrap_or_default();
            if let Some(hunger) = &mut hunger {
                hunger.tire(units);
            }
        }
    }
}

/// One tick of `progress` of a player who has no screen open. Gives the block that
/// is broken now, its id, and the further logs that come down with it.
fn dig<G: BlockEditor>(
    world: &G,
    (mode, input, pointed, body, inventory): (
        GameMode,
        &PlayerInput,
        &PointedAt,
        &Body,
        &Inventory,
    ),
    progress: &mut BreakProgress,
) -> Option<(IVec3, String, Vec<IVec3>)> {
    // The tool in hand; `None` is the bare hand, also when the item in hand
    // is no tool.
    let tool = inventory.tool_in_hand();
    let block = match pointed.0 {
        Pointed::Block(block) => Some(block),
        _ => None,
    };
    let id = block.and_then(|block| world.block_id(block).map(str::to_owned));
    let held = input.pressed(Action::Break) && id.is_some();
    let further = match block.filter(|_| held) {
        Some(block) => further_logs(world, block, tool, body.ducking),
        None => Vec::new(),
    };
    if let Some(half) = block
        && let Some(other) = other_half(world, half)
    {
        progress.go_on(other, half);
    }
    let done = progress.tick(held, block, |_| {
        let id = id.as_deref()?;
        let one = breaking::break_time(id, tool, mode)?;
        Some(felling_time(id, one, further.len()))
    });
    done.zip(id).map(|(pos, id)| (pos, id, further))
}

/// One tick of what the player at this computer sees of their breaking in the world
/// `G` of another game, which is the one that breaks the block.
pub(crate) fn seem_to_break<G: BlockEditor>(
    world: Res<G>,
    own: Option<Single<Digging, With<LocalPlayer>>>,
) {
    let Some(own) = own else { return };
    let (&mode, input, open, pointed, body, inventory, mut progress) = own.into_inner();
    if open.acts() {
        let digs = (mode, input, pointed, body, inventory);
        dig(&*world, digs, &mut progress);
    }
}

type Digging = (
    &'static GameMode,
    &'static PlayerInput,
    &'static OpenScreen,
    &'static PointedAt,
    &'static Body,
    &'static Inventory,
    &'static mut BreakProgress,
);

/// What a tick of breaking reads and changes of a player.
type BreakingPlayer = (
    Entity,
    &'static GameMode,
    (&'static PlayerInput, &'static OpenScreen),
    &'static PointedAt,
    &'static Body,
    &'static mut Inventory,
    &'static mut BreakProgress,
    Option<&'static mut PlayerHunger>,
);

/// Breaks the block `id` at `pos` as the player does with `tool`, and with
/// it the blocks that need it: a plant on top of it
/// (`game-mechanics/BLOCKS.md`, Blocks: plants), every torch set on it
/// (Blocks: shapes) and a door standing on it (`specification/BLOCKS.md`,
/// Wooden door). Each gives its drop, as if the player had broken it, so no
/// torch is left hanging in the air. A broken door or bed takes its other half
/// with it, which gives nothing: the door gives one door, the bed one bed. What
/// needs that other half breaks too. Returns every block broken, the block at
/// `pos` first; none when it was not taken away. `now` is the ticks of play so
/// far, for a drop that goes by chance.
pub(crate) fn break_with_attached<G: BlockEditor>(
    world: &mut G,
    pos: IVec3,
    id: String,
    tool: Option<Tool>,
    now: u64,
) -> Vec<BlockBroken> {
    let places = places_of(world, pos);
    let Some(done) = break_whole(world, pos, id, tool, now) else {
        return Vec::new();
    };
    let mut broken = vec![done];
    for from in places {
        for place in resting_on(world, from) {
            if let Some(id) = world.block_id(place).map(str::to_owned)
                && let Some(done) = break_whole(world, place, id, tool, now)
            {
                broken.push(done);
            }
        }
    }
    broken
}

/// The place of the other half of the door or the bed at `pos`, which goes
/// when this one does.
fn other_half<G: BlockEditor>(world: &G, pos: IVec3) -> Option<IVec3> {
    if world.block_id(pos) == Some(door::ID) {
        return door::other_half(world, pos, &world.block_states(pos));
    }
    bed::other_half(world, pos)
}

/// Every place that is empty once [`take_whole`] took the block at `pos` away:
/// its own, and that of the other half of a door or a bed.
pub(crate) fn places_of<G: BlockEditor>(world: &G, pos: IVec3) -> Vec<IVec3> {
    std::iter::once(pos).chain(other_half(world, pos)).collect()
}

/// Breaks what needs the block that was at `pos`, once something other than the player
/// destroyed it ([`resting_on`]). Each gives its drop. `now` is as for [`break_whole`].
pub(crate) fn break_attached_to<G: BlockEditor>(world: &mut G, pos: IVec3, now: u64) {
    for attached in resting_on(world, pos) {
        if let Some(id) = world.block_id(attached).map(str::to_owned) {
            let tool = breaking::right_tool(&id);
            break_whole(world, attached, id, tool, now);
        }
    }
}

/// Takes the block `id` at `pos` away as [`take_whole`] does and leaves its
/// drop for `tool` lying there for the player to pick up
/// (`specification/PLAYER.md`, `ITEMS.md`), in every game mode
/// (`GAME-MODES.md`). `now` is the ticks of play so far, for a drop that goes by
/// chance. `None` if nothing was taken away.
pub(crate) fn break_whole<G: BlockEditor>(
    world: &mut G,
    pos: IVec3,
    id: String,
    tool: Option<Tool>,
    now: u64,
) -> Option<BlockBroken> {
    let states = take_whole(world, pos)?;
    let drops = breaking::drop_stacks(&id, &states, tool, breaking::drop_roll(pos, now));
    for stack in &drops {
        world.drop_item(pos, stack.clone());
    }
    Some(BlockBroken { pos, id, drops })
}

/// Takes the block at `pos` away and leaves nothing of it; the other half of a
/// door or a bed goes with it, and the other half of a large chest stays as a
/// single one (`specification/BLOCKS.md`, Chest). Returns the states it had,
/// `None` if nothing was taken away.
pub(crate) fn take_whole<G: BlockEditor>(world: &mut G, pos: IVec3) -> Option<BlockStates> {
    let states = world.block_states(pos);
    let other_chest = chest::other_half(world, pos);
    let other_half = other_half(world, pos);
    if !world.remove_block(pos) {
        return None;
    }
    if let Some(other) = other_chest {
        chest::make_single(world, other);
    }
    if let Some(other) = other_half {
        world.remove_block(other);
    }
    Some(states)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tick::TICK;

    const A: IVec3 = IVec3::new(1, 2, 3);
    const B: IVec3 = IVec3::new(1, 2, 4);

    fn seconds(time: f32) -> impl Fn(IVec3) -> Option<Duration> + Copy {
        move |_| Some(Duration::from_secs_f32(time))
    }

    #[test]
    fn breaking_progress_is_not_kept_when_the_pointed_block_changes() {
        // 3 ticks of a 4-tick block (ticks 0 to 2; it would break on tick
        // 3), then one tick on another block and back: the first block needs
        // its 4 ticks again (game-mechanics/BREAKING-TIMES.md, Break
        // progress: Coming back).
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
    fn a_block_breaks_on_the_tick_its_breaking_time_ends() {
        // game-mechanics/BREAKING-TIMES.md, Break progress: Break tick. The
        // tick breaking starts is tick 0; a block of 4 ticks breaks on tick
        // 3, the 4th tick the button is held.
        let mut progress = BreakProgress::default();
        let time = |_| Some(TICK * 4);
        for tick in 0..3 {
            assert_eq!(progress.tick(true, Some(A), time), None, "tick {tick}");
        }
        assert_eq!(progress.tick(true, Some(A), time), Some(A), "tick 3");
    }

    #[test]
    fn a_break_of_15_ticks_shows_stages_1_to_14_for_one_tick_each() {
        // game-mechanics/BREAKING-TIMES.md, Break progress: Examples, the
        // break of 0.75 seconds: stage k on tick k - 1, and the block breaks
        // on tick 14, where stage 15 would start.
        let mut progress = BreakProgress::default();
        for stage in 1..=14 {
            assert_eq!(progress.tick(true, Some(A), seconds(0.75)), None);
            assert_eq!(progress.stage(), Some((A, stage)), "tick {}", stage - 1);
        }
        assert_eq!(progress.tick(true, Some(A), seconds(0.75)), Some(A));
        assert_eq!(progress.stage(), None, "a broken block shows no crack");
    }

    #[test]
    fn letting_go_of_the_button_drops_the_cracks_at_once() {
        // Break progress: Stopping.
        let mut progress = BreakProgress::default();
        for _ in 0..5 {
            progress.tick(true, Some(A), seconds(0.75));
        }
        assert_eq!(progress.stage(), Some((A, 5)), "cracks while held");
        progress.tick(false, Some(A), seconds(0.75));
        assert_eq!(progress.stage(), None);
    }

    #[test]
    fn turning_to_another_block_drops_the_cracks_of_the_first() {
        // Break progress: Stopping. The other block starts at stage 1.
        let mut progress = BreakProgress::default();
        for _ in 0..5 {
            progress.tick(true, Some(A), seconds(0.75));
        }
        progress.tick(true, Some(B), seconds(0.75));
        assert_eq!(progress.stage(), Some((B, 1)));
    }

    #[test]
    fn a_block_that_breaks_at_once_shows_no_crack() {
        // Break progress: Blocks that break at once.
        let mut progress = BreakProgress::default();
        assert_eq!(progress.tick(true, Some(A), seconds(0.0)), Some(A));
        assert_eq!(progress.stage(), None);
    }

    #[test]
    fn a_block_that_is_never_broken_shows_no_crack() {
        // It has no breaking time to split into stages.
        let mut progress = BreakProgress::default();
        for _ in 0..100 {
            progress.tick(true, Some(A), |_| None);
            assert_eq!(progress.stage(), None);
        }
    }

    #[test]
    fn a_block_that_is_never_broken_stays_however_long_it_is_held() {
        let mut progress = BreakProgress::default();
        for _ in 0..10_000 {
            assert_eq!(progress.tick(true, Some(A), |_| None), None);
        }
    }
}

//! Treading on tilled dirt: a player who falls onto it, as from a jump, or
//! runs across it turns it back into dirt, and a crop on it breaks
//! (`specification/BLOCKS.md`, Tilled dirt, A crop and its tilled dirt).
//! Walking on it is safe, and creatures never do this. What a trodden block turns into, and what
//! breaks on it, is the rule of `data/scripts/core/using.lua` ([`UseScript`]); that the player fell
//! or ran, and onto which block, comes from the movement of the body.

use bevy::prelude::*;

use crate::day_night::PlayTime;
use crate::messages::MessageLog;
use crate::player::breaking::{BlockBroken, break_whole};
use crate::player::ground::{BlockEditor, Collision};
use crate::player::movement::{CONTACT, HEIGHT, WIDTH, stands_on_something};
use crate::scripting::stopped::answer;
use crate::scripting::using::UseScript;

/// The player fell onto the block at this place or ran across it in this
/// tick.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trodden(pub IVec3);

/// The one block a player with the feet at `feet` stands on: of the blocks
/// whose collision the feet rest on, the one whose square is nearest to their
/// middle. `None` in the air.
pub(super) fn block_under(feet: Vec3, collision: impl Fn(IVec3) -> Collision) -> Option<IVec3> {
    let y = (feet.y - CONTACT).floor() as i32;
    let half = WIDTH / 2.0;
    let columns = |middle: f32| (middle - half).floor() as i32..(middle + half).ceil() as i32;
    let away = |pos: &IVec3| {
        let beyond = |at: i32, middle: f32| {
            let low = at as f32;
            middle - middle.clamp(low, low + 1.0)
        };
        let (x, z) = (beyond(pos.x, feet.x), beyond(pos.z, feet.z));
        x * x + z * z
    };
    columns(feet.x)
        .flat_map(|x| columns(feet.z).map(move |z| IVec3::new(x, y, z)))
        .filter(|&pos| {
            let only_this = |at| match at == pos {
                true => collision(at),
                false => Collision::Passable,
            };
            stands_on_something(feet, HEIGHT, only_this)
        })
        .min_by(|a, b| away(a).total_cmp(&away(b)))
}

/// Turns each block a player trod on into what the script says, such as tilled dirt into dirt. A
/// crop that breaks on it gives what it gives when broken by hand.
pub(super) fn tread<G: BlockEditor>(
    mut trodden: MessageReader<Trodden>,
    mut world: ResMut<G>,
    mut broken: MessageWriter<BlockBroken>,
    time: Option<Res<PlayTime>>,
    mut script: NonSendMut<UseScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let now = time.map_or(0, |time| time.ticks);
    for &Trodden(pos) in trodden.read() {
        let above = pos + IVec3::Y;
        let Some(ground) = world.block_id(pos) else {
            continue;
        };
        let asked = script.tread(ground, world.block_id(above));
        let Some(trod) = answer(asked, &mut messages) else {
            continue;
        };
        if trod.breaks_above
            && let Some(id) = world.block_id(above).map(str::to_owned)
            && let Some(done) = break_whole(&mut *world, above, id, None, now)
        {
            broken.write(done);
        }
        if let Some(id) = trod.turns_into
            && world.remove_block(pos)
        {
            world.put_block(pos, &id);
        }
    }
}

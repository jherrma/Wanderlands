//! Treading on tilled dirt: a player who falls onto it, as from a jump, or
//! runs across it turns it back into dirt, and a crop on it breaks
//! (`specification/BLOCKS.md`, Tilled dirt, A crop and its tilled dirt).
//! Walking on it is safe, and creatures never do this.

use bevy::prelude::*;

use crate::blocks::kinds::crops::{Crop, DIRT_ID, TILLED_DIRT_ID};
use crate::day_night::PlayTime;
use crate::player::breaking::{BlockBroken, break_whole};
use crate::player::ground::{BlockEditor, Collision};
use crate::player::movement::{CONTACT, HEIGHT, WIDTH, stands_on_something};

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

/// Turns the tilled dirt the player trod on back into dirt. A crop on it
/// breaks and gives what it gives when broken by hand.
pub(super) fn tread<G: BlockEditor>(
    mut trodden: MessageReader<Trodden>,
    mut world: ResMut<G>,
    mut broken: MessageWriter<BlockBroken>,
    time: Option<Res<PlayTime>>,
) {
    let now = time.map_or(0, |time| time.ticks);
    for &Trodden(pos) in trodden.read() {
        if world.block_id(pos) != Some(TILLED_DIRT_ID) {
            continue;
        }
        let above = pos + IVec3::Y;
        if let Some(crop) = world.block_id(above).and_then(Crop::from_id)
            && let Some(done) = break_whole(&mut *world, above, crop.id().to_owned(), None, now)
        {
            broken.write(done);
        }
        if world.remove_block(pos) {
            world.put_block(pos, DIRT_ID);
        }
    }
}

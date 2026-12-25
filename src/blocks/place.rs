//! Where a block can be, asked by its full id: what it stands on and breaks with, what gives way
//! to another block, and what is solid. The scripts say it for each block
//! (`data/scripts/core/blocks.lua`; `game-mechanics/BLOCKS.md`, Blocks: properties); this reads
//! it, and finds the blocks in the world it is about.

use bevy::math::IVec3;

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::{drop_roll, drop_stacks};
use crate::blocks::kinds::door::{self, Half};
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::kinds::torch::{Mount, mount_of};
use crate::scripting::content::active;
use crate::scripting::place_defs::{MOST_SPACE_OVER, Place};

/// What the block `id` says about its place.
pub fn place_of(id: &str) -> &'static Place {
    static UNKNOWN: Place = Place::UNKNOWN;
    active().block_data(id).map_or(&UNKNOWN, |data| &data.place)
}

/// Whether a block that comes to the place of the block `id` takes it: a placed one, one that
/// falls, or lava (`specification/BLOCKS.md`, Replaceable). An unknown block keeps its place.
pub fn is_replaceable(id: &str) -> bool {
    place_of(id).replaceable
}

/// Whether a tree that grows takes the place of the block `id` (`specification/BLOCKS.md`, A tree
/// with no room).
pub fn gives_way_to_trees(id: &str) -> bool {
    let place = place_of(id);
    place.replaceable && !place.stops_trees
}

/// Whether the block `id` can stand on the block `ground` (`None` for no block), which is `solid`
/// as it stands there. A block that says nothing of it can be anywhere.
pub fn can_stand_on(id: &str, ground: Option<&str>, solid: bool) -> bool {
    (place_of(id).stands_on.as_ref()).is_none_or(|on| on.takes(ground, solid))
}

/// Whether the block `id` is set on the sides of blocks too, as a torch is.
pub fn is_set_on_sides(id: &str) -> bool {
    (place_of(id).stands_on.as_ref()).is_some_and(|on| on.sides)
}

/// Whether `pos` is in the space kept free over a block, as over a bed: nothing solid is placed
/// there and no tree grows there (`specification/BLOCKS.md`, Space over a bed; A tree with no
/// room).
pub fn is_space_over(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> bool {
    (1..=MOST_SPACE_OVER).any(|up| {
        let below = world.block_id(pos - IVec3::Y * i32::from(up));
        below.is_some_and(|id| place_of(id).space_over >= up)
    })
}

/// The places of the blocks that break when the block at `support` goes away: those set on its
/// sides and its top, as torches are, and the one that stands on it, such as a plant or a door
/// (`game-mechanics/BLOCKS.md`, Blocks: plants, shapes; `specification/BLOCKS.md`, Wooden door).
/// The block at `support` may be gone already.
pub fn resting_on(world: &(impl BlockAccess + ?Sized), support: IVec3) -> Vec<IVec3> {
    // Whether the block at `place` breaks so, and whether it can be set on sides.
    let breaks = |place: IVec3| {
        let about = place_of(world.block_id(place)?);
        let on = about.stands_on.as_ref();
        on.filter(|_| about.breaks_with_support).map(|on| on.sides)
    };
    let mounts = std::iter::once(Mount::Top).chain(Facing::ALL.map(Mount::Side));
    let set_on = mounts.filter_map(|mount| {
        let place = support.checked_add(mount.face())?;
        let set =
            breaks(place) == Some(true) && mount_of(&world.block_states(place)) == Some(mount);
        set.then_some(place)
    });
    let mut resting: Vec<IVec3> = set_on.collect();
    // The upper half of a door goes with its lower one.
    resting.extend(support.checked_add(IVec3::Y).filter(|&above| {
        breaks(above) == Some(false)
            && door::door_at(world, above).is_none_or(|door| door.half == Half::Lower)
    }));
    resting
}

/// Breaks every block that rests on the block at `support` ([`resting_on`]) when that block goes
/// away by itself, as sand that starts to fall: each gives its drop where it stood, as if broken
/// by hand, and a door goes whole and gives one door. Call it once the block at `support` is gone.
pub fn break_resting_on(world: &mut (impl BlockAccess + ?Sized), support: IVec3) {
    for place in resting_on(&*world, support) {
        let Some(id) = world.block_id(place).map(str::to_owned) else {
            continue;
        };
        let states = world.block_states(place);
        let other_half = (id == door::ID)
            .then(|| door::other_half(&*world, place, &states))
            .flatten();
        if !world.remove_block(place) {
            continue;
        }
        for stack in drop_stacks(&id, &states, None, drop_roll(place, 0)) {
            world.drop_item(place, stack);
        }
        if let Some(other_half) = other_half {
            world.remove_block(other_half);
        }
    }
}

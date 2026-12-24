//! A drawn world of one chunk for tests of light: stone with a closed room in
//! it.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::flat_world::DrawnWorld;
use crate::blocks::family;
use crate::light::world::LitWorld;

/// A place in the room of the [`Cave`], beside its wall towards -x.
pub(super) const IN_ROOM: IVec3 = IVec3::new(4, 1, 6);

/// Another place in the room, four blocks from [`IN_ROOM`].
pub(super) const TORCH: IVec3 = IVec3::new(8, 1, 6);

/// Stone up to level 4 with a closed room in it, x and z 4 to 9 and levels 1
/// and 2, and the blocks set in it.
#[derive(Resource, Default)]
pub(super) struct Cave {
    set: HashMap<IVec3, &'static str>,
    changes: u64,
}

impl Cave {
    /// Sets the block at `pos`.
    pub(super) fn set(&mut self, pos: IVec3, id: &'static str) {
        self.set.insert(pos, id);
        self.changes += 1;
    }
}

impl LitWorld for Cave {
    fn is_solid(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some()
    }

    fn highest_level(&self) -> i32 {
        5
    }

    fn block_id(&self, pos: IVec3) -> Option<&str> {
        if let Some(id) = self.set.get(&pos) {
            return Some(id);
        }
        let across = |range: std::ops::Range<i32>| range.contains(&pos.x) && range.contains(&pos.z);
        let room = across(4..10) && (1..3).contains(&pos.y);
        let ground = across(0..16) && (0..5).contains(&pos.y);
        (ground && !room).then_some("wanderlands:block:stone")
    }

    fn see_through(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some_and(family::is_see_through)
    }
}

impl DrawnWorld for Cave {
    fn width(&self) -> i32 {
        16
    }

    fn chunk_stamp(&self, _chunk: IVec2) -> u64 {
        self.changes
    }
}

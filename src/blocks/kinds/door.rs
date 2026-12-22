//! The wooden door (issue #840): a block two blocks high, a lower and an
//! upper half that are placed, used and broken as one door.
//!
//! It is one block kind with the states facing, half, open and hinge
//! (`game-mechanics/BLOCKS.md`, Ids; Blocks: ids and states). It faces the
//! player who placed it; closed, its panel stands on the edge of its square
//! nearest that player, and open, the panel turns to the hinge edge. Using
//! either half opens or closes both halves; two doors side by side, mirrored,
//! form a double door that opens and closes together. It needs a solid block
//! under it. Breaking either half removes both and gives one door. Every value
//! comes from the game spec: `specification/BLOCKS.md` (Wooden door),
//! `game-mechanics/BLOCKS.md`, `game-mechanics/BREAKING-TIMES.md` and
//! `game-mechanics/FURNACE.md`.
//!
//! A door placed with no door beside it gets its hinge on the side of the
//! point the player aims at, as the player sees it. Its panel is 1/8 block
//! thick, and its collision is the panel only, open or closed
//! (`game-mechanics/BLOCKS.md`, Blocks: shapes).

use std::time::Duration;

use bevy::math::{IVec3, Vec3};

use crate::blocks::access::BlockAccess;
use crate::blocks::kinds::stairs::Facing;
use crate::blocks::state::{BlockStates, FACING, HALF, HINGE, NO, OPEN, YES};
use crate::blocks::times;
use crate::items::stack::ItemStack;
use crate::items::tools::{Tool, ToolClass};
use crate::modes::GameMode;

/// The wooden door's id (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const ID: &str = "wanderlands:block:wooden_door";
/// The id of the wooden door item, one item whatever the wood.
pub const ITEM_ID: &str = "wanderlands:item:wooden_door";

/// The logical name of the texture of the lower half.
pub const LOWER_TEXTURE: &str = "wanderlands:block/wooden_door_lower";
/// The logical name of the texture of the upper half.
pub const UPPER_TEXTURE: &str = "wanderlands:block/wooden_door_upper";

/// How thick the panel is, in blocks: 1/8 (`game-mechanics/BLOCKS.md`,
/// Blocks: shapes).
pub const PANEL_THICKNESS: f32 = 0.125;

/// How many ticks one wooden door burns as fuel: 10 s
/// (`game-mechanics/FURNACE.md`, Fuel).
pub const BURN_TICKS: u32 = 200;

/// Which of the door's two blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Half {
    Lower,
    Upper,
}

impl Half {
    /// The value of the half state, as saves store it.
    pub fn state_value(self) -> &'static str {
        match self {
            Half::Lower => "lower",
            Half::Upper => "upper",
        }
    }
}

/// The side of the door its hinge is on, seen by a player in front of it,
/// looking at it from the side it faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hinge {
    Left,
    Right,
}

impl Hinge {
    /// The value of the hinge state, as saves store it.
    pub fn state_value(self) -> &'static str {
        match self {
            Hinge::Left => "left",
            Hinge::Right => "right",
        }
    }

    fn other(self) -> Hinge {
        match self {
            Hinge::Left => Hinge::Right,
            Hinge::Right => Hinge::Left,
        }
    }
}

/// One block of a door: its states, read by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Door {
    /// The side the door faces: toward the player who placed it.
    pub facing: Facing,
    pub half: Half,
    pub open: bool,
    pub hinge: Hinge,
}

impl Door {
    /// The door in the states `states`. A state that is missing or not
    /// known, as in a damaged save, takes the value a door placed facing
    /// north would have: the lower half, closed, hinge on the left (rule 28:
    /// never a crash).
    pub fn from_states(states: &BlockStates) -> Door {
        Door {
            facing: states
                .get(FACING)
                .and_then(Facing::from_state_value)
                .unwrap_or(Facing::North),
            half: if states.get(HALF) == Some(Half::Upper.state_value()) {
                Half::Upper
            } else {
                Half::Lower
            },
            open: states.get(OPEN) == Some(YES),
            hinge: if states.get(HINGE) == Some(Hinge::Right.state_value()) {
                Hinge::Right
            } else {
                Hinge::Left
            },
        }
    }

    /// The states of this block, by name.
    pub fn states(self) -> BlockStates {
        // Every name and value is a valid state part, so this cannot fail.
        BlockStates::new()
            .with(FACING, self.facing.state_value())
            .and_then(|s| s.with(HALF, self.half.state_value()))
            .and_then(|s| s.with(OPEN, if self.open { YES } else { NO }))
            .and_then(|s| s.with(HINGE, self.hinge.state_value()))
            .unwrap_or_default()
    }

    /// The same door with its half set to `half`.
    fn with_half(self, half: Half) -> Door {
        Door { half, ..self }
    }

    /// From this block to the door's other block.
    pub fn to_other_half(self) -> IVec3 {
        match self.half {
            Half::Lower => IVec3::Y,
            Half::Upper => IVec3::NEG_Y,
        }
    }

    /// One step toward the side of the door its hinge is on.
    pub fn hinge_side(self) -> IVec3 {
        let right = right_of(self.facing);
        match self.hinge {
            Hinge::Right => right,
            Hinge::Left => -right,
        }
    }

    /// The box the panel fills within its square, from its lowest corner to
    /// its highest, each axis from 0 to 1: closed, along the edge the door
    /// faces; open, along the hinge edge.
    pub fn panel(self) -> (Vec3, Vec3) {
        let edge = if self.open {
            self.hinge_side()
        } else {
            self.facing.normal()
        };
        let (mut low, mut high) = (Vec3::ZERO, Vec3::ONE);
        for axis in [0, 2] {
            match edge[axis] {
                1 => low[axis] = 1.0 - PANEL_THICKNESS,
                -1 => high[axis] = PANEL_THICKNESS,
                _ => {}
            }
        }
        (low, high)
    }

    /// The box, in the world, of the panel of the door whose block at `pos`
    /// is this one: the panel is as high as the door's two blocks
    /// (`game-mechanics/BLOCKS.md`, Blocks: shapes), so it covers the other
    /// block too where `other_half_is_door` says that block is still a door.
    pub fn panel_in_world(self, pos: IVec3, other_half_is_door: bool) -> (Vec3, Vec3) {
        let (low, high) = self.panel();
        let (mut low, mut high) = (pos.as_vec3() + low, pos.as_vec3() + high);
        if other_half_is_door {
            match self.half {
                Half::Lower => high.y += 1.0,
                Half::Upper => low.y -= 1.0,
            }
        }
        (low, high)
    }
}

/// The box, in the world, of the panel of the door one of whose blocks is at
/// `pos`, if `pos` holds a door ([`Door::panel_in_world`]).
pub fn panel_at(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<(Vec3, Vec3)> {
    let door = door_at(world, pos)?;
    let other_is_door = door_at(world, pos + door.to_other_half()).is_some();
    Some(door.panel_in_world(pos, other_is_door))
}

/// One step to the right of a player who looks at a door facing `facing`,
/// standing on the side it faces.
fn right_of(facing: Facing) -> IVec3 {
    let n = facing.normal();
    IVec3::new(n.z, 0, -n.x)
}

/// The door of the block at `pos`, if it is a door.
pub fn door_at(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<Door> {
    (world.block_id(pos) == Some(ID)).then(|| Door::from_states(&world.block_states(pos)))
}

/// The lower block of the door one of whose blocks is at `pos`, and that
/// door's lower half, if `pos` holds a door.
fn lower_of(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Option<(IVec3, Door)> {
    let door = door_at(world, pos)?;
    match door.half {
        Half::Lower => Some((pos, door)),
        Half::Upper => Some((pos + IVec3::NEG_Y, door.with_half(Half::Lower))),
    }
}

/// The other door of the double door whose lower block is at `lower`, if it
/// is one: a door beside it on the side away from its hinge that faces the
/// same way with its hinge on the other side, so that the two open as a pair.
fn partner_of(
    world: &(impl BlockAccess + ?Sized),
    lower: IVec3,
    door: Door,
) -> Option<(IVec3, Door)> {
    let beside = lower - door.hinge_side();
    let (at, other) = lower_of(world, beside)?;
    (at == beside && other.facing == door.facing && other.hinge != door.hinge)
        .then_some((at, other))
}

/// How breaking a wooden door takes, by hand (`None`) or with a tool: the
/// times of its hardness, faster with an axe; it needs no tool
/// (`game-mechanics/BREAKING-TIMES.md`, row "Wooden door"). In creative mode
/// it breaks at once.
pub fn break_time(tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    match tool {
        Some(Tool {
            class: ToolClass::Axe,
            material,
        }) => times::HARDNESS_3_0.tool_time(material, true),
        _ => times::HARDNESS_3_0.hand_time(true),
    }
}

/// What breaking a door gives: one door, whatever breaks it.
pub fn drops() -> (&'static str, u32) {
    (ID, 1)
}

/// Why a door cannot be placed. The item stays in the player's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceRefused {
    /// One of its two squares is not free.
    NotFree(IVec3),
    /// No solid block is under its lower square.
    NoGround,
}

/// The blocks placing a door puts or changes: each place with the door block
/// it gets.
pub type Placed = Vec<(IVec3, Door)>;

/// Where a door placed at `lower` by a player whose view turns by `yaw` goes,
/// with its states, or why it cannot be placed. `free` says whether a square
/// can take a block, and `solid` whether a block stops the player and is no
/// door. The door faces the player and takes `lower` and the square above
/// it. Its hinge is on the side `aimed`, the half of the face the player aims
/// at, unless it is placed beside a door that faces the same way and is no
/// part of a double door yet, with a solid block on its other side: then its
/// hinge goes to that solid block, and the door beside it turns its hinge
/// away from it if needed, so the two form a double door. The first place
/// returned is the lower block, the second the upper.
pub fn place(
    world: &(impl BlockAccess + ?Sized),
    lower: IVec3,
    yaw: f32,
    aimed: Hinge,
    free: impl Fn(IVec3) -> bool,
    solid: impl Fn(IVec3) -> bool,
) -> Result<Placed, PlaceRefused> {
    let upper = lower + IVec3::Y;
    if let Some(&taken) = [lower, upper].iter().find(|&&square| !free(square)) {
        return Err(PlaceRefused::NotFree(taken));
    }
    if !solid(lower + IVec3::NEG_Y) {
        return Err(PlaceRefused::NoGround);
    }
    let facing = Facing::toward_player(yaw);
    let mut door = Door {
        facing,
        half: Half::Lower,
        open: false,
        hinge: aimed,
    };
    let mut changed = Vec::new();
    let right = right_of(facing);
    for side in [right, -right] {
        let beside = lower + side;
        let Some((at, other)) = lower_of(world, beside) else {
            continue;
        };
        if at != beside || other.facing != facing || !solid(lower - side) {
            continue;
        }
        if partner_of(world, at, other).is_some() {
            continue;
        }
        door.hinge = if -side == right {
            Hinge::Right
        } else {
            Hinge::Left
        };
        let turned = Door {
            hinge: door.hinge.other(),
            ..other
        };
        if turned != other {
            changed.push((at, turned));
            changed.push((at + IVec3::Y, turned.with_half(Half::Upper)));
        }
        break;
    }
    let mut placed = vec![(lower, door), (upper, door.with_half(Half::Upper))];
    placed.extend(changed);
    Ok(placed)
}

/// What using the door one of whose blocks is at `pos` changes: both halves
/// of the door open, or close, and so do both halves of the other door of
/// its double door, if it is one. Empty when `pos` holds no door.
pub fn used(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Vec<(IVec3, Door)> {
    let Some((lower, door)) = lower_of(world, pos) else {
        return Vec::new();
    };
    let open = !door_at(world, pos).is_some_and(|door| door.open);
    let mut doors = vec![(lower, door)];
    doors.extend(partner_of(world, lower, door));
    let mut changed = Vec::new();
    for (at, door) in doors {
        for (place, half) in [(at, Half::Lower), (at + IVec3::Y, Half::Upper)] {
            if door_at(world, place).is_some_and(|here| here.half == half) {
                changed.push((place, Door { open, half, ..door }));
            }
        }
    }
    changed
}

/// The place of the other block of the door at `pos`, when `pos` held a door
/// in the states `states` and the other block is still a door.
pub fn other_half(
    world: &(impl BlockAccess + ?Sized),
    pos: IVec3,
    states: &BlockStates,
) -> Option<IVec3> {
    let other = pos + Door::from_states(states).to_other_half();
    door_at(world, other).is_some().then_some(other)
}

/// Breaks the door standing on the block at `support` once that block is
/// gone other than by the player, as sand that starts to fall: both halves
/// go and one door lies where the lower half stood
/// (`specification/BLOCKS.md`, Wooden door). Returns the places emptied.
pub fn break_resting_on(world: &mut (impl BlockAccess + ?Sized), support: IVec3) -> Vec<IVec3> {
    let lower = support + IVec3::Y;
    if door_at(&*world, lower).is_none_or(|door| door.half != Half::Lower) {
        return Vec::new();
    }
    let mut emptied = Vec::new();
    if world.remove_block(lower) {
        emptied.push(lower);
        let (item, count) = drops();
        let item = crate::ids::item_of_defined_block(item);
        world.drop_item(lower, ItemStack::new(item, count));
    }
    let upper = lower + IVec3::Y;
    if door_at(&*world, upper).is_some() && world.remove_block(upper) {
        emptied.push(upper);
    }
    emptied
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// A small world: the places in the map hold their block, every other
    /// place is air.
    #[derive(Default)]
    struct Room {
        blocks: HashMap<IVec3, (String, BlockStates)>,
    }

    impl BlockAccess for Room {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(|(id, _)| id.as_str())
        }
        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.blocks
                .get(&pos)
                .map(|(_, s)| s.clone())
                .unwrap_or_default()
        }
        fn holds(&self, _pos: IVec3) -> bool {
            true
        }
        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.blocks.remove(&pos).is_some()
        }
        fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
            self.blocks.insert(pos, (id.to_owned(), BlockStates::new()));
            true
        }
        fn drop_item(&mut self, _pos: IVec3, _stack: ItemStack) {}
    }

    impl Room {
        fn wall(&mut self, pos: IVec3) {
            self.put_block(pos, "wanderlands:block:stone");
        }

        /// Places a door at `lower` facing the player at `yaw`, as the
        /// player does, and applies every change.
        fn place_door(&mut self, lower: IVec3, yaw: f32) {
            let free = |pos: IVec3| self.block_id(pos).is_none();
            let solid = |pos: IVec3| self.block_id(pos).is_some_and(|id| id != ID);
            let placed = place(&*self, lower, yaw, Hinge::Left, free, solid);
            assert!(placed.is_ok(), "the door at {lower} is placed: {placed:?}");
            self.apply(placed.unwrap_or_default());
        }

        fn apply(&mut self, changes: Vec<(IVec3, Door)>) {
            for (pos, door) in changes {
                self.blocks.insert(pos, (ID.to_owned(), door.states()));
            }
        }

        fn is_open(&self, pos: IVec3) -> bool {
            door_at(self, pos).is_some_and(|door| door.open)
        }
    }

    /// A room with a stone floor at y = 0.
    fn floored() -> Room {
        let mut room = Room::default();
        for x in -3..=3 {
            for z in -3..=3 {
                room.wall(IVec3::new(x, 0, z));
            }
        }
        room
    }

    #[test]
    fn two_doors_side_by_side_against_a_wall_open_and_close_together() {
        // specification/BLOCKS.md, Wooden door: placed beside a wall block on
        // one side and another door on the other, the two doors form a
        // double door. A player looking north (yaw 0) places both.
        let mut room = floored();
        let (a, b) = (IVec3::new(0, 1, 0), IVec3::new(1, 1, 0));
        // The wall on the far side of the second door.
        room.wall(IVec3::new(2, 1, 0));
        room.place_door(a, 0.0);
        room.place_door(b, 0.0);

        let changes = used(&room, b + IVec3::Y);
        room.apply(changes);
        for pos in [a, a + IVec3::Y, b, b + IVec3::Y] {
            assert!(room.is_open(pos), "{pos} opened with the other door");
        }
        let changes = used(&room, a);
        room.apply(changes);
        for pos in [a, a + IVec3::Y, b, b + IVec3::Y] {
            assert!(!room.is_open(pos), "{pos} closed with the other door");
        }
    }

    #[test]
    fn a_door_alone_opens_by_itself() {
        // Two doors side by side with no wall beside either are two doors,
        // each with its hinge on the same side: the second stands on the
        // side of the first away from the first's hinge.
        let mut room = floored();
        let (a, b) = (IVec3::new(0, 1, 0), IVec3::new(1, 1, 0));
        room.place_door(a, 0.0);
        room.place_door(b, 0.0);
        let changes = used(&room, a);
        room.apply(changes);
        assert!(room.is_open(a) && room.is_open(a + IVec3::Y));
        assert!(!room.is_open(b), "the other door stays closed");
    }

    #[test]
    fn a_door_is_not_placed_without_a_solid_block_under_it() {
        let room = Room::default();
        let placed = place(
            &room,
            IVec3::new(0, 5, 0),
            0.0,
            Hinge::Left,
            |_| true,
            |_| false,
        );
        assert_eq!(placed, Err(PlaceRefused::NoGround));
    }

    #[test]
    fn a_closed_panel_stands_on_the_edge_toward_the_player_and_turns_to_the_hinge_when_open() {
        // specification/BLOCKS.md, Wooden door. A player looking north
        // (-Z) is on the south side: the closed panel lies along z = 1.
        let door = Door {
            facing: Facing::toward_player(0.0),
            half: Half::Lower,
            open: false,
            hinge: Hinge::Left,
        };
        let (low, high) = door.panel();
        assert!(low.z > 0.5 && high.z == 1.0, "closed: along the south edge");
        let (low, high) = Door { open: true, ..door }.panel();
        // Seen from the south, looking north, the left is the west (-X).
        assert!(low.x == 0.0 && high.x < 0.5, "open: along the west edge");
    }
}

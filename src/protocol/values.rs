//! What several messages carry: items, slots, bodies, looks and the like.

use serde::{Deserialize, Serialize};

use super::parts::{Digest, EntityId, Finite, Kind, List, Point, States, Text, Turn, Within};
use super::wire::{choice, record};
use crate::blocks::kinds::chest::CHEST_SLOTS;
use crate::difficulty::Difficulty;
use crate::inventory::{GRID_SLOTS, HOTBAR_SLOTS, STACK_LIMIT};
use crate::modes::GameMode;

/// The name of a player. Whether its characters are allowed is for the server
/// to say, which answers a wrong one with a code of its own.
pub type Username = Text<64>;
/// The version of a game, as it is written.
pub type GameVersion = Text<64>;
/// The logical name of a sound or an effect (`TOOLS.md`, Asset lookup).
pub type LogicalName = Text<256>;
/// The id of a pack.
pub type PackId = Text<256>;
/// The ways to sign in to a server.
pub type Methods = List<SignInMethod, 16>;

/// The number of a slot of the hotbar, from 0.
pub type HotbarSlot = Within<0, { HOTBAR_SLOTS as u32 - 1 }>;
/// The number of a slot of the backpack, from 0.
pub type BackpackSlot = Within<0, { GRID_SLOTS as u32 - 1 }>;
/// The number of a slot of the crafting grid, from 0; the largest grid is the
/// workbench's, 3 by 3.
pub type CraftingSlot = Within<0, 8>;
/// The number of a slot of a chest, from 0; the largest chest is two in one.
pub type ChestSlot = Within<0, { 2 * CHEST_SLOTS as u32 - 1 }>;

/// The difficulty as it travels: a number from 0 for the easiest.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Difficulty")]
pub(super) enum DifficultyForm {
    Peaceful,
    Easy,
    Medium,
    Hard,
}

/// The game mode as it travels.
#[derive(Serialize, Deserialize)]
#[serde(remote = "GameMode")]
pub(super) enum GameModeForm {
    Survival,
    Creative,
}

record! {
    /// The versions of a program.
    Versions {
        protocol: u32,
        game: GameVersion,
    }

    /// One way to sign in.
    SignInMethod {
        id: Text<64>,
        label: Text<64>,
    }

    /// One feature pack of a world.
    Pack {
        id: PackId,
        version: Text<64>,
        name: Text<256>,
        author: Text<256>,
        licence: Text<256>,
        has_scripts: bool,
        digest: Digest,
    }

    /// An item, or a block, and its states.
    Look {
        kind: Kind,
        states: States,
    }

    /// A stack of items.
    Stack {
        kind: Kind,
        count: Within<1, STACK_LIMIT>,
        states: States,
        wear: u32,
    }

    /// What one slot holds.
    SlotContent {
        slot: SlotPlace,
        holds: Option<Stack>,
    }

    /// The exact state of the player's own body.
    BodyState {
        feet: Point,
        vertical_speed: Finite,
        turn: Turn,
        ducking: bool,
        running: bool,
        flying: bool,
        jumped: bool,
        swimming: bool,
        swimming_pose: bool,
    }

    /// A named place of the player.
    Waypoint {
        id: u32,
        name: WaypointName,
        place: Point,
        tracked: bool,
    }

    /// A player in the world.
    Present {
        player: EntityId,
        username: Username,
    }

    /// Something that goes on in the player's body, and the ticks it has left.
    Ailment {
        what: AilmentKind,
        ticks_left: u32,
    }

    /// How a creature, a player or a thing is just now.
    Bearing {
        hurt: bool,
        dying: bool,
        ducking: bool,
        swimming: bool,
        /// Holds the key that keeps them from walking off an edge.
        keeps_footing: bool,
    }

    /// Where a creature, a player or a thing is now.
    Moved {
        entity: EntityId,
        position: Point,
        turn: Turn,
    }

    /// How far a furnace is: its work on one item in thousandths, and whether
    /// its fuel burns.
    FurnaceState {
        thousandths: Within<0, 1000>,
        burning: bool,
    }
}

/// The name of a waypoint (`game-mechanics/WAYPOINTS.md`, Waypoint names).
pub type WaypointName = Text<32>;
/// All waypoints of a player (`game-mechanics/WAYPOINTS.md`, Number of
/// waypoints).
pub type WaypointList = List<Waypoint, 100>;

choice! {
    /// One slot of a screen, or what stands for one.
    SlotPlace {
        Hotbar(HotbarSlot),
        Backpack(BackpackSlot),
        /// Of the crafting grid.
        Crafting(CraftingSlot),
        /// What the crafting grid gives.
        CraftingOutput,
        FurnaceInput,
        FurnaceFuel,
        FurnaceOutput,
        Chest(ChestSlot),
        /// The stack on the pointer.
        Pointer,
        /// An item of the item list. Only this one names an item, and the server
        /// checks that the player is in creative mode.
        ItemList(Look),
    }

    /// What goes on in a player's body.
    #[derive(Copy, Eq)]
    AilmentKind {
        Poisoned,
        Burning,
        /// Eats what is in hand.
        Eating,
        /// Sleeps in a bed.
        Sleeping,
    }

    /// How a server knows its players.
    #[derive(Copy, Eq)]
    Identity {
        Username,
        SignIn,
    }

    /// One of the six faces of a block.
    #[derive(Copy, Eq)]
    Face {
        East,
        West,
        Up,
        Down,
        South,
        North,
    }

    /// What is there to see.
    EntityLook {
        Player {
            username: Username,
            holds: Option<Look>,
        },
        Creature {
            kind: Kind,
            young: bool,
            /// Fades away in daylight.
            fading: bool,
            /// A strike or a shot goes on.
            attacking: bool,
            /// Is upright against a wall.
            upright: bool,
            /// Is a bird in the air.
            flying: bool,
            /// Stands about, and may feed and look around.
            at_ease: bool,
        },
        LyingItem(Stack),
        Arrow,
        FallingBlock(Look),
    }
}

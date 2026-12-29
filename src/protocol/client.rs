//! What a client sends (`PROTOCOL.md`, Joining and Playing). It asks and never
//! states a fact about the world; the server checks each wish.

use super::codes::ErrorCode;
use super::parts::{
    BlockPlace, ChatText, Digest, EntityId, List, Secret, Stick, Text, Turn, Within,
};
use super::values::{Face, GameVersion, HotbarSlot, PackId, SlotPlace, Username, WaypointName};
use super::wire::{CLIENT_LIMIT, State, choice, messages, record};

/// The password of a world.
pub type Password = Secret<Text<128>>;

record! {
    /// The first message.
    Hello {
        protocol: u32,
        game: GameVersion,
    }

    /// The player's sign-in of an earlier visit.
    Resume {
        token: Secret<Digest>,
    }

    /// The player wants in.
    Enter {
        username: Username,
        password: Option<Password>,
        /// In chunks around the player; the server gives at most its own.
        view_distance: u16,
    }

    /// Every pack of the list is there and loaded.
    PacksReady {}

    /// The land around the player is there.
    Ready {}

    /// The player wants to sign in.
    SignInStart {
        method: Text<64>,
        verifier_hash: Digest,
        /// Where the game listens for the browser.
        port: Within<1, 65535>,
    }

    /// The browser came back with a code.
    SignInFinish {
        code: Secret<Text<256>>,
        verifier: Secret<Digest>,
    }

    /// The player gave up signing in.
    SignInCancel {}

    /// How the player wants to move: in the tick `tick`, and then in each of
    /// the ticks before it, back to the oldest one repeated.
    Input {
        tick: u64,
        now: Moves,
        before: List<Moves, 7>,
    }

    /// How the player wants to move in one tick.
    Moves {
        forward: bool,
        back: bool,
        left: bool,
        right: bool,
        stick: Stick,
        keep_footing: bool,
        jump: bool,
        duck: bool,
        /// Starts running in this tick.
        run: bool,
        /// Starts or stops flying in this tick, in creative mode.
        fly: bool,
        turn: Turn,
    }

    /// Begins to break a block.
    BreakStart {
        sequence: u32,
        place: BlockPlace,
        face: Face,
    }

    /// No longer breaks it.
    BreakStop {
        sequence: u32,
    }

    /// Uses the item in a hotbar slot, or what the player points at.
    Use {
        sequence: u32,
        target: UseTarget,
        slot: HotbarSlot,
    }

    /// Lets go of the use button, which ends eating.
    UseStop {
        sequence: u32,
    }

    /// Hits a creature or a player.
    Hit {
        sequence: u32,
        entity: EntityId,
    }

    /// Takes another hotbar slot in hand.
    SelectSlot {
        sequence: u32,
        slot: HotbarSlot,
    }

    /// Opens the player's own inventory.
    ScreenOpen {
        sequence: u32,
    }

    /// Closes the screen that is open.
    ScreenClose {
        sequence: u32,
    }

    /// Clicks on a slot of a screen.
    SlotClick {
        sequence: u32,
        screen: u32,
        /// The revision of the screen the player saw.
        revision: u32,
        slot: SlotPlace,
        click: Click,
    }

    /// Drops one item or the whole stack of a slot.
    Drop {
        sequence: u32,
        slot: SlotPlace,
        all: bool,
    }

    /// Returns to the world after death.
    Return {
        sequence: u32,
        to: ReturnPlace,
    }

    /// Makes a waypoint where the player stands.
    WaypointAdd {
        sequence: u32,
        name: WaypointName,
    }

    /// Tracks a waypoint, or none.
    WaypointTrack {
        sequence: u32,
        waypoint: Option<u32>,
    }

    /// Deletes a waypoint.
    WaypointDelete {
        sequence: u32,
        waypoint: u32,
    }

    /// Says something to everyone.
    Chat {
        sequence: u32,
        text: ChatText,
    }

    /// Asks for a command.
    Command {
        sequence: u32,
        name: Text<64>,
        arguments: List<Text<256>, 16>,
    }

    /// Wishes for another view distance, in chunks around the player.
    ViewDistance {
        sequence: u32,
        chunks: u16,
    }

    /// The player leaves, or the game has to.
    Leave {
        reason: Option<LeaveReason>,
    }

    /// Why the game cannot stay.
    LeaveReason {
        code: ErrorCode,
        /// The pack it is about, if known.
        pack: Option<PackId>,
    }

    /// Signs out: the resume token of this connection counts no more.
    SignOut {
        sequence: u32,
    }
}

choice! {
    /// What the player uses something on.
    #[derive(Copy)]
    UseTarget {
        Nothing,
        Block { place: BlockPlace, face: Face, },
        Entity(EntityId),
    }

    /// The ways to click on a slot (`specification/ITEMS.md`, The inventory screen).
    #[derive(Copy, Eq)]
    Click {
        /// Takes or puts a whole stack.
        Left,
        /// Takes half a stack or puts one item.
        Right,
        /// Crafts as often as possible, or moves the stack to or from a chest.
        Most,
        /// Moves the stack between the backpack and the hotbar.
        Across,
    }

    /// Where a player returns after death.
    #[derive(Copy, Eq)]
    ReturnPlace {
        SpawnPoint,
        WorldStart,
    }
}

messages! {
    /// A message from a client.
    ClientMessage, at most CLIENT_LIMIT;
    1 Hello Control &[State::Connected];
    3 Resume Control &[State::Hello];
    4 Enter Control &[State::Hello];
    8 PacksReady Control &[State::Packs];
    12 Ready Control &[State::Joining];
    13 SignInStart Control &[State::Hello];
    15 SignInFinish Control &[State::Hello, State::SignIn];
    16 SignInCancel Control &[State::Hello, State::SignIn];
    32 Input Motion &[State::Playing];
    33 BreakStart Control &[State::Playing];
    34 BreakStop Control &[State::Playing];
    35 Use Control &[State::Playing];
    36 Hit Control &[State::Playing];
    37 SelectSlot Control &[State::Playing];
    38 ScreenOpen Control &[State::Playing];
    39 ScreenClose Control &[State::Playing];
    40 SlotClick Control &[State::Playing];
    41 Drop Control &[State::Playing];
    42 Return Control &[State::Playing];
    43 WaypointAdd Control &[State::Playing];
    44 WaypointTrack Control &[State::Playing];
    45 WaypointDelete Control &[State::Playing];
    46 Chat Control &[State::Playing];
    47 Command Control &[State::Playing];
    48 ViewDistance Control &[State::Playing];
    49 Leave Control &[State::Packs, State::Joining, State::Playing];
    50 UseStop Control &[State::Playing];
    51 SignOut Control &[State::Playing];
}

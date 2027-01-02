//! What a server sends (`PROTOCOL.md`, Joining and Playing). A client checks
//! it like the server checks a client: a bad server must not crash a game.

use super::codes::{DenyCode, ErrorCode, Refused};
use super::land::PackedLand;
use super::parts::{
    BlockPlace, ChunkPlace, Digest, EntityId, FullId, HealthPoints, Kind, List, Point, Secret,
    Text, Turn, Within,
};
use super::values::{
    Ailment, Bearing, BodyState, DifficultyForm, EntityLook, FurnaceState, GameModeForm,
    GameVersion, HotbarSlot, Identity, LogicalName, Look, Methods, Moved, Pack, Present,
    SlotContent, Stack, Username, WaypointList,
};
use super::wire::{SERVER_LIMIT, State, choice, messages, record};
use crate::blocks::times::BREAK_STAGES;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;

/// The slots of one screen: the player's own, a crafting grid with its output
/// and a large chest are fewer.
pub type SlotContents = List<SlotContent, 128>;

record! {
    /// What the server is, in answer to `Hello`.
    ServerInfo {
        protocol: u32,
        game: GameVersion,
        server: [u8; 16],
        server_name: Text<64>,
        world_name: Text<64>,
        players: u16,
        most_players: u16,
        password_needed: bool,
        identity: Identity,
        methods: Methods,
    }

    /// The server knows who the player is: they can ask to enter.
    SignedIn {}

    /// Where the player signs in.
    SignInPage {
        address: Text<2048>,
        seconds: u32,
    }

    /// The player is let in.
    Admitted {
        player: EntityId,
        username: Username,
        /// In chunks around the player.
        view_distance: u16,
        ticks_per_second: Within<1, 1000>,
    }

    /// The feature packs of the world, in the order they are loaded.
    PackList {
        packs: List<Pack, 64>,
    }

    /// The full id of each kind, in the order of their numbers from 0, and the
    /// digest of the finished definitions.
    Content {
        kinds: List<FullId, 65536>,
        digest: Digest,
    }

    /// The world and the player in it.
    WorldState {
        tick: u64,
        time_of_day: u32,
        #[serde(with = "DifficultyForm")]
        difficulty: Difficulty,
        #[serde(with = "GameModeForm")]
        game_mode: GameMode,
        body: BodyState,
        health: HealthPoints,
        hunger: u32,
        air: u32,
        slots: SlotContents,
        selected: HotbarSlot,
        waypoints: WaypointList,
        players: List<Present, 256>,
    }

    /// One chunk of land.
    Chunk {
        chunk: ChunkPlace,
        revision: u32,
        land: PackedLand,
    }

    /// The client no longer gets changes of this chunk.
    ChunkGone {
        chunk: ChunkPlace,
        revision: u32,
    }

    /// Places of a chunk that changed.
    Blocks {
        chunk: ChunkPlace,
        revision: u32,
        changes: List<BlockChange, 4096>,
    }

    /// What is at a place of a chunk now.
    BlockChange {
        /// Counted from the lowest level up, row by row: x, then z, then level.
        place: u16,
        block: Look,
        fluid_level: Option<FluidLevel>,
    }

    /// How far somebody is in breaking a block; 0 when they stopped.
    BreakProgress {
        entity: EntityId,
        place: BlockPlace,
        stage: Within<0, BREAK_STAGES>,
    }

    /// A creature, a player or a thing comes into sight.
    Appear {
        entity: EntityId,
        look: EntityLook,
        bearing: Bearing,
        position: Point,
        turn: Turn,
    }

    /// It looks different now.
    Change {
        entity: EntityId,
        look: EntityLook,
        bearing: Bearing,
    }

    /// It is out of sight or gone.
    Vanish {
        entity: EntityId,
    }

    /// Where the things in sight are.
    Positions {
        tick: u64,
        /// As many as fit into one datagram.
        moved: List<Moved, 36>,
    }

    /// Where the player's own body is, after the last input handled.
    OwnBody {
        last_input: u64,
        body: BodyState,
    }

    /// How the player is.
    Vitals {
        health: HealthPoints,
        hunger: u32,
        saturation: u32,
        air: u32,
        /// A bed holds their spawn point.
        has_bed: bool,
        effects: List<Ailment, 16>,
    }

    /// What the player has open now, with all slots that hold something. Screen 0
    /// is that of no block.
    Screen {
        screen: u32,
        revision: u32,
        kind: ScreenKind,
        /// The place of the block the screen belongs to, of a large chest that of
        /// the half with the upper rows.
        block: Option<BlockPlace>,
        slots: SlotContents,
        held: Option<Stack>,
        progress: Option<FurnaceState>,
    }

    /// Slots of the screen of the last `Screen` that changed.
    Slots {
        screen: u32,
        revision: u32,
        slots: SlotContents,
        held: Option<Stack>,
        progress: Option<FurnaceState>,
    }

    /// What holds for the world, and the player's own game mode.
    World {
        time_of_day: u32,
        #[serde(with = "DifficultyForm")]
        difficulty: Difficulty,
        #[serde(with = "GameModeForm")]
        game_mode: GameMode,
    }

    /// A sound at a place, or without one the player's own.
    Sound {
        name: LogicalName,
        place: Option<Point>,
    }

    /// Something to see at a place.
    Effect {
        name: LogicalName,
        place: Point,
    }

    /// All waypoints of the player, after a change to them.
    Waypoints {
        waypoints: WaypointList,
    }

    /// What signs the player in at the next visit.
    ResumeToken {
        token: Secret<Digest>,
    }

    /// Something to read in the message area; from nobody when it is the
    /// game's own.
    Message {
        from: Option<Username>,
        words: Words,
    }

    /// A kind that came after `Content`.
    KindAdded {
        kind: Kind,
        id: FullId,
    }

    /// The server ends the connection.
    Closing {
        code: ErrorCode,
        text: Text<1024>,
    }

    /// The action was done.
    Done {
        sequence: u32,
    }

    /// The action was not done.
    Denied {
        sequence: u32,
        code: DenyCode,
    }
}

choice! {
    /// A player came or went.
    Players {
        Joined(Present),
        Left(Present),
    }
}

/// The level of a fluid (`game-mechanics/FLUIDS.md`, Water).
pub type FluidLevel = Within<0, 8>;

choice! {
    /// The screens that have slots.
    #[derive(Copy, Eq)]
    ScreenKind {
        Inventory,
        Workbench,
        Furnace,
        Chest,
        LargeChest,
        /// No screen is open.
        Nothing,
    }

    /// What a message to read says.
    Words {
        /// The words as they are.
        Plain(Text<1024>),
        /// A translation key and the values that go into its text.
        Key {
            key: Text<256>,
            values: List<Text<256>, 16>,
        },
    }
}

/// Land and what is in it can come while the client still joins.
const IN_WORLD: &[State] = &[State::Joining, State::Playing];

messages! {
    /// A message from the server.
    ServerMessage, at most SERVER_LIMIT;
    2 ServerInfo Control &[State::Hello];
    5 Refused Control &[State::Hello, State::SignIn];
    6 Admitted Control &[State::Hello];
    7 PackList Control &[State::Packs];
    9 Content Control &[State::Joining];
    10 WorldState Control &[State::Joining];
    11 Chunk Bulk IN_WORLD;
    14 SignInPage Control &[State::Hello];
    17 SignedIn Control &[State::Hello, State::SignIn];
    64 ChunkGone Control IN_WORLD;
    65 Blocks Control IN_WORLD;
    66 BreakProgress Control IN_WORLD;
    67 Appear Control IN_WORLD;
    68 Change Control IN_WORLD;
    69 Vanish Control IN_WORLD;
    70 Positions Motion &[State::Playing];
    71 OwnBody Motion &[State::Playing];
    72 Vitals Control IN_WORLD;
    73 Screen Control IN_WORLD;
    74 Slots Control IN_WORLD;
    75 World Control IN_WORLD;
    76 Sound Control IN_WORLD;
    77 Effect Control IN_WORLD;
    78 Players Control IN_WORLD;
    79 Message Control IN_WORLD;
    80 KindAdded Control IN_WORLD;
    81 Closing Control &[State::Hello, State::SignIn, State::Packs, State::Joining, State::Playing];
    82 Done Control &[State::Playing];
    83 Denied Control &[State::Playing];
    84 Waypoints Control IN_WORLD;
    85 ResumeToken Control IN_WORLD;
}

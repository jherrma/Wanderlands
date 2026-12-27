//! What messages are made of: texts, lists and numbers that are never beyond
//! their limits (`PROTOCOL.md`, Format). Each can be made only within its
//! limit, and reading one beyond it fails before anything is copied.

use std::fmt;
use std::marker::PhantomData;

use bevy::math::{IVec2, IVec3, Vec2, Vec3};
use serde::de::{Error, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::blocks::state::{BlockStates, MAX_PART_LEN, MAX_STATES};
use crate::ids::is_valid_id;
use crate::world::block_world::{BlockWorld, HIGHEST_LEVEL, LOWEST_LEVEL};

/// A text of at most `MAX` characters.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Text<const MAX: usize>(String);

impl<const MAX: usize> Text<MAX> {
    /// `text`, unless it is too long.
    pub fn new(text: &str) -> Option<Self> {
        // The bytes first, so that a huge text is not counted through.
        let fits = text.len() <= MAX.saturating_mul(4) && text.chars().count() <= MAX;
        fits.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<const MAX: usize> Serialize for Text<MAX> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.0)
    }
}

impl<'de, const MAX: usize> Deserialize<'de> for Text<MAX> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = <&str>::deserialize(from)?;
        Self::new(text).ok_or_else(|| D::Error::custom("a text is too long"))
    }
}

/// A list of at most `MAX` entries.
#[derive(Debug, Clone, PartialEq)]
pub struct List<T, const MAX: usize>(Vec<T>);

impl<T, const MAX: usize> List<T, MAX> {
    /// `entries`, unless they are too many.
    pub fn new(entries: Vec<T>) -> Option<Self> {
        (entries.len() <= MAX).then_some(Self(entries))
    }

    pub fn into_vec(self) -> Vec<T> {
        self.0
    }
}

impl<T, const MAX: usize> std::ops::Deref for List<T, MAX> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T, const MAX: usize> Default for List<T, MAX> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: Serialize, const MAX: usize> Serialize for List<T, MAX> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(to)
    }
}

impl<'de, T: Deserialize<'de>, const MAX: usize> Deserialize<'de> for List<T, MAX> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Entries<T, const MAX: usize>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>, const MAX: usize> Visitor<'de> for Entries<T, MAX> {
            type Value = List<T, MAX>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "a list of at most {MAX} entries")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Self::Value, A::Error> {
                let too_long = || A::Error::custom("a list is too long");
                // The length the message claims. No memory is reserved for it:
                // the list grows with the entries that are really there.
                if from.size_hint().is_some_and(|claimed| claimed > MAX) {
                    return Err(too_long());
                }
                let mut entries = Vec::new();
                while let Some(entry) = from.next_element()? {
                    if entries.len() >= MAX {
                        return Err(too_long());
                    }
                    entries.push(entry);
                }
                Ok(List(entries))
            }
        }

        from.deserialize_seq(Entries(PhantomData))
    }
}

/// A whole number from `LOW` to `HIGH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Within<const LOW: u32, const HIGH: u32>(u32);

impl<const LOW: u32, const HIGH: u32> Within<LOW, HIGH> {
    /// `number`, if it is in the range.
    pub fn new(number: u32) -> Option<Self> {
        (LOW..=HIGH).contains(&number).then_some(Self(number))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl<const LOW: u32, const HIGH: u32> TryFrom<u32> for Within<LOW, HIGH> {
    type Error = &'static str;

    fn try_from(number: u32) -> Result<Self, Self::Error> {
        Self::new(number).ok_or("a number is out of range")
    }
}

impl<const LOW: u32, const HIGH: u32> From<Within<LOW, HIGH>> for u32 {
    fn from(number: Within<LOW, HIGH>) -> u32 {
        number.0
    }
}

/// Something only the two sides may know: a password, a token, a code. It is
/// never shown in a log (`AGENTS.md`, rule 33).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret<T>(pub T);

impl<T> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(secret)")
    }
}

/// 32 bytes that stand for something longer, or that nobody can guess.
pub type Digest = [u8; 32];

/// What a player, a creature or a thing that moves is called in one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(pub u64);

/// The number that stands for a full id in one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Kind(pub u16);

/// The longest full id a message carries, in characters.
pub const LONGEST_ID: usize = 256;

/// A full id that follows the id rules (`game-mechanics/BLOCKS.md`, Ids).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Text<LONGEST_ID>", into = "Text<LONGEST_ID>")]
pub struct FullId(Text<LONGEST_ID>);

impl FullId {
    /// `id`, if it follows the id rules and is not too long.
    pub fn new(id: &str) -> Option<Self> {
        Text::new(id)?.try_into().ok()
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<Text<LONGEST_ID>> for FullId {
    type Error = &'static str;

    fn try_from(id: Text<LONGEST_ID>) -> Result<Self, Self::Error> {
        if is_valid_id(id.as_str()) {
            Ok(Self(id))
        } else {
            Err("an id breaks the id rules")
        }
    }
}

impl From<FullId> for Text<LONGEST_ID> {
    fn from(id: FullId) -> Self {
        id.0
    }
}

/// The states of a block or an item, each a name and a value.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "StateList", into = "StateList")]
pub struct States(pub BlockStates);

type StatePart = Text<MAX_PART_LEN>;
type StateList = List<(StatePart, StatePart), MAX_STATES>;

impl TryFrom<StateList> for States {
    type Error = &'static str;

    fn try_from(list: StateList) -> Result<Self, Self::Error> {
        let mut states = BlockStates::new();
        for (name, value) in list.iter() {
            if states.get(name.as_str()).is_some() {
                return Err("a state is given twice");
            }
            states
                .set(name.as_str(), value.as_str())
                .map_err(|_| "a state breaks the rules of states")?;
        }
        Ok(Self(states))
    }
}

impl From<States> for StateList {
    fn from(states: States) -> Self {
        // States hold no longer part and no more parts than the list takes.
        let part = |text: &str| Text(text.to_owned());
        let parts = states.0.iter();
        List(
            parts
                .map(|(name, value)| (part(name), part(value)))
                .collect(),
        )
    }
}

/// The place of a block, inside the height of the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[i32; 3]", into = "[i32; 3]")]
pub struct BlockPlace(IVec3);

impl BlockPlace {
    /// `place`, if it is inside the height of the world.
    pub fn new(place: IVec3) -> Option<Self> {
        let inside = (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&place.y);
        inside.then_some(Self(place))
    }

    pub fn get(self) -> IVec3 {
        self.0
    }
}

impl TryFrom<[i32; 3]> for BlockPlace {
    type Error = &'static str;

    fn try_from(place: [i32; 3]) -> Result<Self, Self::Error> {
        Self::new(place.into()).ok_or("a block is outside the height of the world")
    }
}

impl From<BlockPlace> for [i32; 3] {
    fn from(place: BlockPlace) -> Self {
        place.0.into()
    }
}

/// The place of a chunk, counted in chunks, inside the range of blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[i32; 2]", into = "[i32; 2]")]
pub struct ChunkPlace(IVec2);

impl ChunkPlace {
    /// `chunk`, if its blocks have places.
    pub fn new(chunk: IVec2) -> Option<Self> {
        BlockWorld::chunk_corner(chunk).map(|_| Self(chunk))
    }

    pub fn get(self) -> IVec2 {
        self.0
    }
}

impl TryFrom<[i32; 2]> for ChunkPlace {
    type Error = &'static str;

    fn try_from(chunk: [i32; 2]) -> Result<Self, Self::Error> {
        Self::new(chunk.into()).ok_or("a chunk is outside the world")
    }
}

impl From<ChunkPlace> for [i32; 2] {
    fn from(chunk: ChunkPlace) -> Self {
        chunk.0.into()
    }
}

/// How far from the middle of the world anything can be, in blocks: the range
/// of the places of blocks.
const FARTHEST: f32 = 2_147_483_648.0;

/// A point in the world, finite and in the range of the places of blocks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f32; 3]", into = "[f32; 3]")]
pub struct Point(Vec3);

impl Point {
    /// `point`, if it is in the world.
    pub fn new(point: Vec3) -> Option<Self> {
        // Not a number is in no range.
        let near = |part: f32| (-FARTHEST..=FARTHEST).contains(&part);
        point
            .to_array()
            .into_iter()
            .all(near)
            .then_some(Self(point))
    }

    pub fn get(self) -> Vec3 {
        self.0
    }
}

impl TryFrom<[f32; 3]> for Point {
    type Error = &'static str;

    fn try_from(point: [f32; 3]) -> Result<Self, Self::Error> {
        Self::new(point.into()).ok_or("a point is outside the world")
    }
}

impl From<Point> for [f32; 3] {
    fn from(point: Point) -> Self {
        point.0.into()
    }
}

/// Where somebody looks or something faces, in radians: about the vertical
/// axis, at most one full turn either way, and up or down, at most straight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f32; 2]", into = "[f32; 2]")]
pub struct Turn {
    yaw: f32,
    pitch: f32,
}

impl Turn {
    /// The turn by `yaw` and `pitch`, if both are in range.
    pub fn new(yaw: f32, pitch: f32) -> Option<Self> {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let in_range = (-TAU..=TAU).contains(&yaw) && (-FRAC_PI_2..=FRAC_PI_2).contains(&pitch);
        in_range.then_some(Self { yaw, pitch })
    }

    pub fn yaw(self) -> f32 {
        self.yaw
    }

    pub fn pitch(self) -> f32 {
        self.pitch
    }
}

impl TryFrom<[f32; 2]> for Turn {
    type Error = &'static str;

    fn try_from([yaw, pitch]: [f32; 2]) -> Result<Self, Self::Error> {
        Self::new(yaw, pitch).ok_or("a turn is out of range")
    }
}

impl From<Turn> for [f32; 2] {
    fn from(turn: Turn) -> Self {
        [turn.yaw, turn.pitch]
    }
}

/// Where the left stick is pushed: x to the right and y ahead, each from -1 to
/// 1.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "[f32; 2]", into = "[f32; 2]")]
pub struct Stick(Vec2);

impl Stick {
    /// `stick`, if it is in range.
    pub fn new(stick: Vec2) -> Option<Self> {
        let in_range = |part: f32| (-1.0..=1.0).contains(&part);
        (in_range(stick.x) && in_range(stick.y)).then_some(Self(stick))
    }

    pub fn get(self) -> Vec2 {
        self.0
    }
}

impl TryFrom<[f32; 2]> for Stick {
    type Error = &'static str;

    fn try_from(stick: [f32; 2]) -> Result<Self, Self::Error> {
        Self::new(stick.into()).ok_or("a stick is pushed out of range")
    }
}

impl From<Stick> for [f32; 2] {
    fn from(stick: Stick) -> Self {
        stick.0.into()
    }
}

/// A finite number.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Finite(f32);

impl Finite {
    /// `number`, if it is finite.
    pub fn new(number: f32) -> Option<Self> {
        number.is_finite().then_some(Self(number))
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for Finite {
    type Error = &'static str;

    fn try_from(number: f32) -> Result<Self, Self::Error> {
        Self::new(number).ok_or("a number is not finite")
    }
}

impl From<Finite> for f32 {
    fn from(number: Finite) -> f32 {
        number.0
    }
}

/// Points of health, finite and never below none.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct HealthPoints(f32);

impl HealthPoints {
    /// `points`, if they can be a health.
    pub fn new(points: f32) -> Option<Self> {
        (points.is_finite() && points >= 0.0).then_some(Self(points))
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for HealthPoints {
    type Error = &'static str;

    fn try_from(points: f32) -> Result<Self, Self::Error> {
        Self::new(points).ok_or("a health is out of range")
    }
}

impl From<HealthPoints> for f32 {
    fn from(health: HealthPoints) -> f32 {
        health.0
    }
}

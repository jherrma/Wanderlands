//! How a message becomes bytes and bytes become a message (`PROTOCOL.md`,
//! Format and States): its number, its fields, the frame around it, and what
//! is checked before any of it is believed.

use std::error::Error;
use std::fmt;

/// The most bytes of a reliable message from a client, its number included
/// (`PROTOCOL.md`, Limits).
pub const CLIENT_LIMIT: usize = 4 * 1024;
/// The most bytes of a reliable message from the server, its number included.
pub const SERVER_LIMIT: usize = 1024 * 1024;
/// The most bytes of a motion message, its number included: what fits into one
/// datagram beside the headers of QUIC.
pub const MOTION_LIMIT: usize = 1100;

/// The bytes of the length a frame starts with.
const LENGTH_BYTES: usize = 4;
/// The bytes of the number a message starts with.
const NUMBER_BYTES: usize = 2;

/// The ways a message can go (`PROTOCOL.md`, Connection).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Reliable and in order.
    Control,
    /// Reliable, in any order.
    Bulk,
    /// Unreliable.
    Motion,
}

/// How far a connection has got (`PROTOCOL.md`, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Connected,
    Hello,
    SignIn,
    Packs,
    Joining,
    Playing,
}

impl State {
    /// Every state, in the order a connection takes them.
    pub const ALL: [State; 6] = [
        State::Connected,
        State::Hello,
        State::SignIn,
        State::Packs,
        State::Joining,
        State::Playing,
    ];
}

/// What is known of a kind of message before its fields are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub number: u16,
    pub name: &'static str,
    pub channel: Channel,
    /// The states in which it may arrive.
    pub states: &'static [State],
}

/// The messages one side sends.
pub trait Wire: Sized {
    /// Every kind of message this side sends.
    const RULES: &'static [Rule];
    /// The most bytes of one of its reliable messages.
    const LIMIT: usize;

    /// The rule of this message.
    fn rule(&self) -> Rule;
    /// Adds the fields to `to`.
    fn write_fields(&self, to: Vec<u8>) -> postcard::Result<Vec<u8>>;
    /// Reads the fields of the message with this number, and what is left over.
    fn read_fields(number: u16, fields: &[u8]) -> postcard::Result<(Self, &[u8])>;
}

/// A message that is beyond the limit, so it cannot be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge(pub &'static str);

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the message {} is too large to send", self.0)
    }
}

impl Error for TooLarge {}

/// Why a message is refused. Each ends the connection with
/// [`super::ErrorCode::BadMessage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadMessage {
    /// It is longer than its kind may be.
    TooLarge { number: u16, length: usize },
    /// The other side sends no message with this number.
    Unknown(u16),
    /// It is not allowed on this channel or in this state.
    OutOfPlace(u16),
    /// It does not decode, or has bytes left over.
    Damaged,
}

impl fmt::Display for BadMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadMessage::TooLarge { number, length } => {
                write!(f, "a message of type {number} has {length} bytes, too many")
            }
            BadMessage::Unknown(number) => write!(f, "no message has the type {number}"),
            BadMessage::OutOfPlace(number) => {
                write!(f, "a message of type {number} is not allowed here")
            }
            BadMessage::Damaged => write!(f, "a message is damaged"),
        }
    }
}

impl Error for BadMessage {}

/// Adds the number and the fields of `message` to `to`.
fn write<M: Wire>(message: &M, mut to: Vec<u8>, limit: usize) -> Result<Vec<u8>, TooLarge> {
    let rule = message.rule();
    let before = to.len();
    to.extend_from_slice(&rule.number.to_le_bytes());
    // Writing into memory fails for no other reason than its size.
    let written = message.write_fields(to).map_err(|_| TooLarge(rule.name))?;
    if written.len() - before > limit {
        return Err(TooLarge(rule.name));
    }
    Ok(written)
}

/// `message` as a frame for a reliable channel: its length, then the message.
pub fn frame<M: Wire>(message: &M) -> Result<Vec<u8>, TooLarge> {
    let mut framed = write(message, vec![0; LENGTH_BYTES], M::LIMIT)?;
    let length =
        u32::try_from(framed.len() - LENGTH_BYTES).map_err(|_| TooLarge(message.rule().name))?;
    if let Some(place) = framed.first_chunk_mut::<LENGTH_BYTES>() {
        *place = length.to_le_bytes();
    }
    Ok(framed)
}

/// `message` as one datagram of the motion channel.
pub fn write_motion<M: Wire>(message: &M) -> Result<Vec<u8>, TooLarge> {
    write(message, Vec::new(), MOTION_LIMIT)
}

/// The rule of the message `number`, if it may come on `channel`.
fn rule_on<M: Wire>(number: u16, channel: Channel) -> Result<Rule, BadMessage> {
    let rule = M::RULES.iter().find(|rule| rule.number == number);
    let rule = *rule.ok_or(BadMessage::Unknown(number))?;
    if rule.channel != channel {
        return Err(BadMessage::OutOfPlace(number));
    }
    Ok(rule)
}

/// Reads the fields of the message `number`, which must be all of `fields`.
fn read<M: Wire>(number: u16, fields: &[u8]) -> Result<M, BadMessage> {
    match M::read_fields(number, fields) {
        Ok((message, [])) => Ok(message),
        _ => Err(BadMessage::Damaged),
    }
}

/// Reads the first frame of `received`, what a reliable channel has brought so
/// far: the message and how many bytes the frame took. `None` while the frame
/// is not whole yet. A message that is unknown, out of place or too large is
/// refused from its first bytes, so no more than one allowed frame has to be
/// kept.
pub fn read_frame<M: Wire>(
    received: &[u8],
    channel: Channel,
    state: State,
) -> Result<Option<(M, usize)>, BadMessage> {
    let Some((length, message)) = received.split_first_chunk::<LENGTH_BYTES>() else {
        return Ok(None);
    };
    let length = u32::from_le_bytes(*length) as usize;
    if length < NUMBER_BYTES {
        return Err(BadMessage::Damaged);
    }
    let Some(number) = message.first_chunk::<NUMBER_BYTES>() else {
        return Ok(None);
    };
    let number = u16::from_le_bytes(*number);
    let rule = rule_on::<M>(number, channel)?;
    if !rule.states.contains(&state) {
        return Err(BadMessage::OutOfPlace(number));
    }
    if length > M::LIMIT {
        return Err(BadMessage::TooLarge { number, length });
    }
    let Some(fields) = message.get(NUMBER_BYTES..length) else {
        return Ok(None);
    };
    Ok(Some((read(number, fields)?, LENGTH_BYTES + length)))
}

/// Reads one datagram of the motion channel. `None` for a message that comes
/// before its state: nothing keeps a datagram behind the reliable message that
/// starts the state, so it is dropped and not held against the sender.
pub fn read_motion<M: Wire>(datagram: &[u8], state: State) -> Result<Option<M>, BadMessage> {
    let Some((number, fields)) = datagram.split_first_chunk::<NUMBER_BYTES>() else {
        return Err(BadMessage::Damaged);
    };
    let number = u16::from_le_bytes(*number);
    let rule = rule_on::<M>(number, Channel::Motion)?;
    let length = datagram.len();
    if length > MOTION_LIMIT {
        return Err(BadMessage::TooLarge { number, length });
    }
    let message = read(number, fields)?;
    Ok(rule.states.contains(&state).then_some(message))
}

/// Declares a record: a struct whose fields are written one after another in
/// their order. For tests it can also be made up at random.
macro_rules! record {
    ($($(#[$about:meta])* $name:ident {
        $($(#[$field_about:meta])* $field:ident: $type:ty,)*
    })*) => {$(
        $(#[$about])*
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        pub struct $name {
            $($(#[$field_about])* pub $field: $type,)*
        }

        #[cfg(test)]
        impl $crate::protocol::sample::Sample for $name {
            fn sample(_dice: &mut $crate::protocol::sample::Dice) -> Self {
                Self { $($field: $crate::protocol::sample::Sample::sample(_dice),)* }
            }
        }
    )*};
}

/// Declares a choice: an enum written as the number of the variant, from 0 in
/// their order, and what belongs to it. For tests it can also be made up at
/// random.
macro_rules! choice {
    ($($(#[$about:meta])* $name:ident {
        $($(#[$variant_about:meta])* $variant:ident
            $(($inner:ty))?
            $({ $($(#[$field_about:meta])* $field:ident: $type:ty,)* })?,)*
    })*) => {$(
        $(#[$about])*
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        pub enum $name {
            $($(#[$variant_about])* $variant $(($inner))?
                $({ $($(#[$field_about])* $field: $type,)* })?,)*
        }

        #[cfg(test)]
        impl $crate::protocol::sample::Sample for $name {
            fn sample(dice: &mut $crate::protocol::sample::Dice) -> Self {
                let variants: &[fn(&mut $crate::protocol::sample::Dice) -> Self] = &[
                    $(|_dice| Self::$variant
                        $((<$inner as $crate::protocol::sample::Sample>::sample(_dice)))?
                        $({ $($field: $crate::protocol::sample::Sample::sample(_dice),)* })?,)*
                ];
                dice.one_of(variants)(dice)
            }
        }
    )*};
}

/// Declares the messages of one side: for each its number, which is also in
/// the table of `PROTOCOL.md` (Every message), its channel and the states it
/// may arrive in.
macro_rules! messages {
    ($(#[$about:meta])* $side:ident, at most $limit:expr;
     $($number:literal $name:ident $channel:ident $states:expr;)*) => {
        $(#[$about])*
        #[derive(Debug, Clone, PartialEq)]
        pub enum $side {
            $($name($name),)*
        }

        impl $crate::protocol::wire::Wire for $side {
            const RULES: &'static [$crate::protocol::wire::Rule] = &[
                $($name::RULE,)*
            ];
            const LIMIT: usize = $limit;

            fn rule(&self) -> $crate::protocol::wire::Rule {
                match self {
                    $(Self::$name(_) => $name::RULE,)*
                }
            }

            fn write_fields(&self, to: Vec<u8>) -> postcard::Result<Vec<u8>> {
                match self {
                    $(Self::$name(message) => postcard::to_extend(message, to),)*
                }
            }

            fn read_fields(number: u16, fields: &[u8]) -> postcard::Result<(Self, &[u8])> {
                match number {
                    $($number => postcard::take_from_bytes(fields)
                        .map(|(message, rest)| (Self::$name(message), rest)),)*
                    _ => Err(postcard::Error::DeserializeBadEnum),
                }
            }
        }

        $(impl $name {
            const RULE: $crate::protocol::wire::Rule = $crate::protocol::wire::Rule {
                number: $number,
                name: stringify!($name),
                channel: $crate::protocol::wire::Channel::$channel,
                states: $states,
            };
        })*

        #[cfg(test)]
        impl $side {
            /// One message of every kind, made up at random.
            pub(crate) fn samples(dice: &mut $crate::protocol::sample::Dice) -> Vec<Self> {
                vec![$(Self::$name($crate::protocol::sample::Sample::sample(dice)),)*]
            }
        }
    };
}

pub(super) use {choice, messages, record};

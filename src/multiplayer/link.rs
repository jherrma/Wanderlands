//! One end of a connection as the game sees it: messages go in and come out,
//! and what carries them, the network or this process, is not to be seen.

use std::marker::PhantomData;
use std::net::IpAddr;
use std::sync::Arc;

use bevy::log::error;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::mpsc::{
    Receiver, Sender, UnboundedReceiver, UnboundedSender, channel, unbounded_channel,
};

use super::network::Place;
use crate::protocol::{
    BadMessage, Channel, ClientMessage, ServerMessage, State, Wire, frame, read_frame,
};

/// The most frames kept for the game to read. While there are as many, no more
/// are taken off the connection, so the other side has to wait.
pub const MOST_WAITING: usize = 64;

/// The end that sends `S` and gets `R`. What was sent is still delivered after
/// the game lets go of it; then the connection closes.
#[derive(Debug)]
pub struct Link<S, R> {
    outgoing: UnboundedSender<Vec<u8>>,
    pub(super) incoming: Receiver<Vec<u8>>,
    /// Where the other side is, if it is on the network.
    pub address: Option<IpAddr>,
    /// The place it takes among the connections that have not joined.
    pub(super) place: Option<Arc<Place>>,
    messages: PhantomData<fn(S) -> R>,
}

/// The server's end of a connection.
pub type HostLink = Link<ServerMessage, ClientMessage>;
/// A guest's end of a connection.
pub type GuestLink = Link<ClientMessage, ServerMessage>;

/// What carries the frames of a [`Link`]: it takes those the game sends and
/// hands in those that arrive.
pub(super) struct Carrier {
    pub outgoing: UnboundedReceiver<Vec<u8>>,
    pub incoming: Sender<Vec<u8>>,
}

/// Why nothing more comes from the other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    /// It closed the connection, or cannot be reached.
    Gone,
    /// It sent something it may not send.
    Bad(BadMessage),
}

impl<S: Wire, R: Wire> Link<S, R> {
    /// A link and what has to carry its frames.
    pub(super) fn new() -> (Self, Carrier) {
        let (outgoing, sent) = unbounded_channel();
        let (arrived, incoming) = channel(MOST_WAITING);
        let link = Self {
            outgoing,
            incoming,
            address: None,
            place: None,
            messages: PhantomData,
        };
        let carrier = Carrier {
            outgoing: sent,
            incoming: arrived,
        };
        (link, carrier)
    }

    /// Sends `message`, unless the connection is over.
    pub fn send(&self, message: &S) {
        match frame(message) {
            // Nobody is there to get it once the connection is over, which
            // the next look for messages tells.
            Ok(frame) => _ = self.outgoing.send(frame),
            Err(too_large) => error!("{too_large}"),
        }
    }

    /// The next message, which must be allowed in `state`; `None` while there is
    /// none.
    pub fn receive(&mut self, state: State) -> Option<Result<R, Over>> {
        let frame = match self.incoming.try_recv() {
            Ok(frame) => frame,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => return Some(Err(Over::Gone)),
        };
        Some(match read_frame(&frame, Channel::Control, state) {
            Ok(Some((message, _))) => Ok(message),
            Ok(None) => Err(Over::Bad(BadMessage::Damaged)),
            Err(bad) => Err(Over::Bad(bad)),
        })
    }
}

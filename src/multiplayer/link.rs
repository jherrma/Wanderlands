//! One end of a connection as the game sees it: messages go in and come out,
//! and what carries them, the network or this process, is not to be seen.

use std::marker::PhantomData;
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::log::error;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::mpsc::{
    Receiver, Sender, UnboundedReceiver, UnboundedSender, channel, unbounded_channel,
};

use super::network::Place;
use crate::protocol::{
    BadMessage, Channel, ClientMessage, ServerMessage, State, Wire, frame, read_frame, read_motion,
    write_motion,
};

/// The most frames of a channel kept for the game to read. While there are as
/// many, no more are taken off a reliable channel, so the other side has to wait;
/// motion messages beyond them are lost.
pub const MOST_WAITING: usize = 64;

/// One of something for each [`Channel`].
#[derive(Debug, Default)]
pub(super) struct Each<T> {
    pub control: T,
    pub bulk: T,
    pub motion: T,
}

impl<T> Each<T> {
    fn of(&self, channel: Channel) -> &T {
        match channel {
            Channel::Control => &self.control,
            Channel::Bulk => &self.bulk,
            Channel::Motion => &self.motion,
        }
    }
}

/// How many bytes the game has sent that are not on their way yet.
#[derive(Debug, Clone, Default)]
pub(super) struct Unsent(Arc<AtomicUsize>);

impl Unsent {
    pub fn add(&self, bytes: usize) {
        self.0.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Notes that `frame` is on its way.
    pub fn sent(&self, frame: &[u8]) {
        self.0.fetch_sub(frame.len(), Ordering::Relaxed);
    }
}

/// The end that sends `S` and gets `R`. What was sent is still delivered after
/// the game lets go of it; then the connection closes.
#[derive(Debug)]
pub struct Link<S, R> {
    outgoing: Each<UnboundedSender<Vec<u8>>>,
    pub(super) incoming: Each<Receiver<Vec<u8>>>,
    unsent: Unsent,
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
    pub outgoing: Each<UnboundedReceiver<Vec<u8>>>,
    pub incoming: Each<Sender<Vec<u8>>>,
    pub unsent: Unsent,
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
        let [control, bulk, motion] = std::array::from_fn(|_| unbounded_channel());
        let [control_in, bulk_in, motion_in] = std::array::from_fn(|_| channel(MOST_WAITING));
        let unsent = Unsent::default();
        let link = Self {
            outgoing: Each {
                control: control.0,
                bulk: bulk.0,
                motion: motion.0,
            },
            incoming: Each {
                control: control_in.1,
                bulk: bulk_in.1,
                motion: motion_in.1,
            },
            unsent: unsent.clone(),
            address: None,
            place: None,
            messages: PhantomData,
        };
        let carrier = Carrier {
            outgoing: Each {
                control: control.1,
                bulk: bulk.1,
                motion: motion.1,
            },
            incoming: Each {
                control: control_in.0,
                bulk: bulk_in.0,
                motion: motion_in.0,
            },
            unsent,
        };
        (link, carrier)
    }

    /// Sends `message`, unless the connection is over.
    pub fn send(&self, message: &S) {
        let channel = message.rule().channel;
        let written = match channel {
            Channel::Motion => write_motion(message),
            Channel::Control | Channel::Bulk => frame(message),
        };
        match written {
            Ok(frame) => {
                self.unsent.add(frame.len());
                // Nobody is there to get it once the connection is over, which
                // the next look for messages tells.
                _ = self.outgoing.of(channel).send(frame);
            }
            Err(too_large) => error!("{too_large}"),
        }
    }

    /// How many bytes were sent that the connection has not taken yet.
    pub fn unsent(&self) -> usize {
        self.unsent.0.load(Ordering::Relaxed)
    }

    /// The next message, which must be allowed in `state`; `None` while there is
    /// none. Those of the control channel come first.
    pub fn receive(&mut self, state: State) -> Option<Result<R, Over>> {
        let reliable = |frame: &[u8], channel| match read_frame(frame, channel, state) {
            Ok(Some((message, _))) => Ok(message),
            Ok(None) => Err(Over::Bad(BadMessage::Damaged)),
            Err(bad) => Err(Over::Bad(bad)),
        };
        let control = self.incoming.control.try_recv();
        if let Ok(frame) = &control {
            return Some(reliable(frame, Channel::Control));
        }
        for _ in 0..MOST_WAITING {
            let Ok(datagram) = self.incoming.motion.try_recv() else {
                break;
            };
            // One that comes before its state is passed over.
            if let Some(read) = read_motion(&datagram, state).transpose() {
                return Some(read.map_err(Over::Bad));
            }
        }
        if let Ok(frame) = self.incoming.bulk.try_recv() {
            return Some(reliable(&frame, Channel::Bulk));
        }
        (control == Err(TryRecvError::Disconnected)).then_some(Err(Over::Gone))
    }
}

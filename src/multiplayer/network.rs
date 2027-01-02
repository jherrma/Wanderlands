//! QUIC as what carries a [`Link`] (`PROTOCOL.md`, Connection and Limits). It
//! moves frames and knows no message: a frame is refused by its length before
//! memory is taken for it, and what is in it is checked where the game reads it.
//!
//! The control channel is the one stream the guest opens, the bulk channel the
//! one the server opens for its first chunk. A motion message is a datagram.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bevy::log::debug;
use bevy::tasks::futures_lite::future::{or, pending, zip};
use quinn::crypto::rustls::QuicClientConfig;
use quinn::{
    ClientConfig, Connecting, Connection, Endpoint, Incoming, RecvStream, SendStream,
    TransportConfig, VarInt,
};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{Receiver, Sender, UnboundedReceiver, channel};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::address::{ServerAddress, is_near};
use super::certificate::{Certificate, Recognise};
use super::link::{Carrier, Each, GuestLink, HostLink, Link, Unsent};
use crate::protocol::{CLIENT_LIMIT, Digest, MOTION_LIMIT, SERVER_LIMIT};

/// The most connections of one address that have not joined.
pub const WAITING_PER_ADDRESS: usize = 4;
/// The most connections that have not joined.
pub const WAITING: usize = 64;
/// How long a connection may take until it brings its first message.
pub(super) const FIRST_MESSAGE: Duration = Duration::from_secs(5);
/// How long nothing may come from the other side before the connection counts
/// as broken.
const SILENCE: Duration = Duration::from_secs(15);
/// How long the last messages may take to arrive before the connection closes.
const FAREWELL: Duration = Duration::from_secs(5);
/// How many bytes may be on their way at once.
const ON_THE_WAY: u64 = 1024 * 1024;
/// How often a guest's game shows that it is still there.
const SIGN_OF_LIFE: Duration = Duration::from_secs(5);

/// The threads the connections run on, apart from the game's.
static THREADS: LazyLock<io::Result<Runtime>> = LazyLock::new(|| {
    Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("network")
        .enable_all()
        .build()
});

fn threads() -> io::Result<&'static Runtime> {
    THREADS
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))
}

/// Does `work`, which may wait for others, on a thread that nothing else waits for.
pub(super) fn aside<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> io::Result<JoinHandle<T>> {
    Ok(threads()?.spawn_blocking(work))
}

/// A connection that has come with its first message, or the address of one that
/// ended before.
pub type Arrival = Result<HostLink, IpAddr>;

/// A server that takes connections, for as long as it is kept.
#[derive(Debug)]
pub struct Door {
    endpoint: Endpoint,
    arrived: Receiver<Arrival>,
}

impl Door {
    /// Takes connections at `address`, only those of the local network if they have to
    /// be `near`; port 0 is any free port.
    pub fn open(address: SocketAddr, certificate: &Certificate, near: bool) -> io::Result<Self> {
        let mut config = certificate.config()?;
        let mut transport = transport()?;
        transport
            .max_concurrent_bidi_streams(VarInt::from_u32(1))
            .stream_receive_window(VarInt::from_u32(4 * CLIENT_LIMIT as u32));
        config.transport_config(Arc::new(transport));

        let threads = threads()?;
        let _inside = threads.enter();
        let endpoint = Endpoint::server(config, address)?;
        let (arrives, arrived) = channel(WAITING);
        threads.spawn(let_in(endpoint.clone(), arrives, near));
        Ok(Self { endpoint, arrived })
    }

    /// Where it takes connections.
    pub fn address(&self) -> io::Result<SocketAddr> {
        self.endpoint.local_addr()
    }

    /// The next connection that has come, if there is one.
    pub fn accept(&mut self) -> Option<Arrival> {
        self.arrived.try_recv().ok()
    }

    /// Waits until every connection has closed, for as long as last messages may
    /// take to arrive. The game ends after it.
    pub fn finish(self) {
        if let Ok(threads) = threads() {
            _ = threads.block_on(async { timeout(FAREWELL, self.endpoint.wait_idle()).await });
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        // The connections there are may still end in order; then the port is free.
        self.endpoint.set_server_config(None);
    }
}

/// What holds for both sides. Neither may open a stream until it is said
/// otherwise.
fn transport() -> io::Result<TransportConfig> {
    let mut transport = TransportConfig::default();
    transport
        .max_idle_timeout(Some(SILENCE.try_into().map_err(io::Error::other)?))
        .max_concurrent_bidi_streams(VarInt::from_u32(0))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .send_window(ON_THE_WAY)
        .datagram_receive_buffer_size(Some(64 * MOTION_LIMIT));
    Ok(transport)
}

/// The addresses of the connections that have not joined, one entry for each
/// connection.
type Waiting = Arc<Mutex<Vec<IpAddr>>>;

fn lock(waiting: &Waiting) -> MutexGuard<'_, Vec<IpAddr>> {
    waiting.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The place of a connection among those that have not joined: taken until it has
/// joined or closed.
#[derive(Debug)]
pub struct Place {
    waiting: Waiting,
    address: IpAddr,
    taken: AtomicBool,
}

impl Place {
    fn take(waiting: &Waiting, address: IpAddr) -> Option<Self> {
        let mut taken = lock(waiting);
        let of_address = taken.iter().filter(|other| **other == address).count();
        if taken.len() >= WAITING || of_address >= WAITING_PER_ADDRESS {
            return None;
        }
        taken.push(address);
        Some(Self {
            waiting: waiting.clone(),
            address,
            taken: true.into(),
        })
    }

    /// Gives the place to others.
    pub fn free(&self) {
        let mut taken = lock(&self.waiting);
        if self.taken.swap(false, Ordering::Relaxed)
            && let Some(at) = taken.iter().position(|address| *address == self.address)
        {
            taken.swap_remove(at);
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.free();
    }
}

/// Takes the connections that come to `endpoint` and hands each to the game with
/// its first message, until the game closes the door.
async fn let_in(endpoint: Endpoint, arrives: Sender<Arrival>, near: bool) {
    let waiting = Waiting::default();
    let taking = async {
        while let Some(incoming) = endpoint.accept().await {
            // A host's world is for the local network only.
            let address = incoming.remote_address().ip().to_canonical();
            if near && !is_near(address) {
                incoming.refuse();
                continue;
            }
            // An address counts only once it is proven, or somebody could take
            // the places of another one.
            if !incoming.remote_address_validated() {
                _ = incoming.retry();
                continue;
            }
            match Place::take(&waiting, address) {
                Some(place) => _ = tokio::spawn(bring(incoming, place, arrives.clone())),
                None => incoming.refuse(),
            }
        }
    };
    or(taking, arrives.closed()).await;
}

/// Hands the connection that comes in to the game and carries it to its end. It
/// keeps its place that long, unless it joins.
async fn bring(incoming: Incoming, place: Place, arrives: Sender<Arrival>) {
    let place = Arc::new(place);
    let opened = timeout(FIRST_MESSAGE, first_stream(incoming)).await;
    let Ok(Some((connection, to, from))) = opened else {
        _ = arrives.send(Err(place.address)).await;
        return;
    };
    let (mut link, carrier) = Link::new();
    link.address = Some(place.address);
    link.place = Some(place.clone());
    if arrives.send(Ok(link)).await.is_ok() {
        drop(arrives);
        carry(connection, to, from, carrier, CLIENT_LIMIT).await;
    }
    drop(place);
}

/// The connection and its control stream, which is there once the guest has
/// sent something on it.
async fn first_stream(incoming: Incoming) -> Option<(Connection, SendStream, RecvStream)> {
    let connection = incoming.await.ok()?;
    let (to, from) = connection.accept_bi().await.ok()?;
    Some((connection, to, from))
}

/// The fingerprint of the server that answered last, once one has.
#[derive(Debug, Clone, Default)]
pub(super) struct Met(Arc<Mutex<Option<Digest>>>);

impl Met {
    pub fn note(&self, fingerprint: Digest) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(fingerprint);
    }

    pub fn get(&self) -> Option<Digest> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Connects to the server at `address`, which must have the fingerprint `known`
/// if one is known. The link is there at once: what is sent before the
/// connection stands follows then, and if it never does the link is
/// [`super::link::Over::Gone`].
pub(super) fn connect(
    address: ServerAddress,
    known: Option<Digest>,
) -> io::Result<(GuestLink, Met)> {
    let met = Met::default();
    let (link, carrier) = Link::new();
    threads()?.spawn(call(address, known, met.clone(), carrier));
    Ok((link, met))
}

/// Connects to the server at `address` and carries the connection to its end,
/// unless the player gives up before it stands.
async fn call(address: ServerAddress, known: Option<Digest>, met: Met, carrier: Carrier) {
    let reaching = async { Some(reach(address.look_up().await?, known, &met).await).transpose() };
    let given_up = async {
        carrier.incoming.control.closed().await;
        Ok(None)
    };
    let connection = match or(reaching, given_up).await {
        Ok(Some(connection)) => connection,
        Ok(None) => return,
        Err(error) => return debug!("no connection to the server: {error}"),
    };
    if let Ok((to, from)) = connection.open_bi().await {
        carry(connection, to, from, carrier, SERVER_LIMIT).await;
    }
}

/// A connection to the first of `numbers` that answers and is the server that is
/// `known`.
async fn reach(
    numbers: Vec<SocketAddr>,
    known: Option<Digest>,
    met: &Met,
) -> io::Result<Connection> {
    let mut reached = Err(io::ErrorKind::NotFound.into());
    for number in numbers {
        reached = async { Ok(dial(number, known, met)?.await?) }.await;
        if reached.is_ok() {
            break;
        }
    }
    reached
}

/// Starts to connect to the server at `address`, as [`connect`] does, and notes
/// which it `met`.
fn dial(address: SocketAddr, known: Option<Digest>, met: &Met) -> io::Result<Connecting> {
    #[expect(
        deprecated,
        reason = "it has no exchange of keys that a quantum computer cannot break; the library \
                  that has one needs far more to be built"
    )]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let recognise = Recognise {
        known,
        met: met.clone(),
        provider: provider.clone(),
    };
    let crypto = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(recognise))
        .with_no_client_auth();
    let crypto = QuicClientConfig::try_from(crypto).map_err(io::Error::other)?;
    let mut config = ClientConfig::new(Arc::new(crypto));
    let mut transport = transport()?;
    transport
        .keep_alive_interval(Some(SIGN_OF_LIFE))
        .max_concurrent_uni_streams(VarInt::from_u32(1));
    config.transport_config(Arc::new(transport));

    let _inside = threads()?.enter();
    let any: IpAddr = match address {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    Endpoint::client((any, 0).into())?
        .connect_with(config, address, &address.ip().to_string())
        .map_err(io::Error::other)
}

/// Carries frames of at most `limit` bytes in and any out, until the other side
/// ends its control stream or the game lets go of its link. What the game has
/// sent by then still gets some time to arrive.
async fn carry(
    connection: Connection,
    to: SendStream,
    from: RecvStream,
    carrier: Carrier,
    limit: usize,
) {
    let Carrier {
        outgoing,
        incoming,
        unsent,
    } = carrier;
    let sending = tokio::spawn(send_out(connection.clone(), to, outgoing, unsent));
    let others = or(
        bring_bulk(&connection, &incoming.bulk, limit),
        bring_motion(&connection, &incoming.motion),
    );
    let bringing = or(bring_in(from, &incoming.control, limit), others);
    or(bringing, incoming.control.closed()).await;
    drop(incoming);
    _ = timeout(FAREWELL, sending).await;
    connection.close(VarInt::from_u32(0), b"");
}

/// Sends the frames of the game until it lets go of its link and the other side
/// has all of them. No channel waits for another, and the control channel goes
/// before the bulk channel.
async fn send_out(
    connection: Connection,
    control: SendStream,
    outgoing: Each<UnboundedReceiver<Vec<u8>>>,
    unsent: Unsent,
) {
    _ = control.set_priority(1);
    let Each {
        control: controls,
        bulk: mut chunks,
        mut motion,
    } = outgoing;
    let bulk = async {
        // The stream is opened for the first of them.
        if let Some(first) = chunks.recv().await
            && let Ok(mut to) = connection.open_uni().await
            && to.write_all(&first).await.is_ok()
        {
            unsent.sent(&first);
            send_frames(to, chunks, &unsent).await;
        }
    };
    let motion = async {
        while let Some(datagram) = motion.recv().await {
            unsent.sent(&datagram);
            // It may be lost anyway.
            _ = connection.send_datagram(datagram.into());
        }
    };
    zip(send_frames(control, controls, &unsent), zip(bulk, motion)).await;
}

/// Sends `frames` `to` the other side until there will be no more and it has all
/// of them.
async fn send_frames(mut to: SendStream, mut frames: UnboundedReceiver<Vec<u8>>, unsent: &Unsent) {
    while let Some(frame) = frames.recv().await {
        if to.write_all(&frame).await.is_err() {
            return;
        }
        unsent.sent(&frame);
    }
    if to.finish().is_ok() {
        _ = to.stopped().await;
    }
}

/// Hands the frames of the bulk channel to the game. It has no end of its own:
/// the control channel tells when the connection is over.
async fn bring_bulk(connection: &Connection, game: &Sender<Vec<u8>>, limit: usize) {
    if let Ok(from) = connection.accept_uni().await {
        bring_in(from, game, limit).await;
    }
    pending().await
}

/// Hands the motion messages to the game that it has room for, as
/// [`bring_bulk`] does.
async fn bring_motion(connection: &Connection, game: &Sender<Vec<u8>>) {
    while let Ok(datagram) = connection.read_datagram().await {
        _ = game.try_send(datagram.into());
    }
    pending().await
}

/// Hands the frames that come `from` the other side to the game. Of one beyond
/// `limit` only the start is handed on, by which it is refused; nothing is read
/// after it.
async fn bring_in(mut from: RecvStream, game: &Sender<Vec<u8>>, limit: usize) {
    // The length of the message and its number.
    let mut start = [0; 6];
    while from.read_exact(&mut start).await.is_ok() {
        let [a, b, c, d, ..] = start;
        let length = u32::from_le_bytes([a, b, c, d]) as usize;
        let mut frame = start.to_vec();
        let allowed = length <= limit;
        while allowed && frame.len() < length + 4 {
            // The frame grows with what has really come.
            match from.read_chunk(length + 4 - frame.len(), true).await {
                Ok(Some(chunk)) => frame.extend_from_slice(&chunk.bytes),
                _ => return,
            }
        }
        if game.send(frame).await.is_err() || !allowed {
            return;
        }
    }
}

#[cfg(test)]
mod tests;

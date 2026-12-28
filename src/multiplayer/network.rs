//! QUIC as what carries a [`Link`] (`PROTOCOL.md`, Connection and Limits). It
//! moves frames and knows no message: a frame is refused by its length before
//! memory is taken for it, and what is in it is checked where the game reads it.
//!
//! The control channel is the one stream the guest opens. The other two have
//! nothing to carry yet.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use bevy::log::debug;
use bevy::tasks::futures_lite::future::or;
use quinn::crypto::rustls::QuicClientConfig;
use quinn::{
    ClientConfig, Connecting, Connection, Endpoint, Incoming, RecvStream, SendStream,
    TransportConfig, VarInt,
};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::{Receiver, Sender, UnboundedReceiver, channel};
use tokio::time::timeout;

use super::certificate::{Certificate, Recognise};
use super::link::{Carrier, GuestLink, HostLink, Link};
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
    /// Takes connections at `address`; port 0 is any free port.
    pub fn open(address: SocketAddr, certificate: &Certificate) -> io::Result<Self> {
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
        threads.spawn(let_in(endpoint.clone(), arrives));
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
async fn let_in(endpoint: Endpoint, arrives: Sender<Arrival>) {
    let waiting = Waiting::default();
    let taking = async {
        while let Some(incoming) = endpoint.accept().await {
            // An address counts only once it is proven, or somebody could take
            // the places of another one.
            if !incoming.remote_address_validated() {
                _ = incoming.retry();
                continue;
            }
            let address = incoming.remote_address().ip().to_canonical();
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

/// The fingerprint of the server that answered, once one has.
pub(super) type Met = Arc<OnceLock<Digest>>;

/// Connects to the server at `address`, which must have the fingerprint `known`
/// if one is known. The link is there at once: what is sent before the
/// connection stands follows then, and if it never does the link is
/// [`super::link::Over::Gone`].
pub(super) fn connect(address: SocketAddr, known: Option<Digest>) -> io::Result<(GuestLink, Met)> {
    let (connecting, met) = dial(address, known)?;
    let (link, carrier) = Link::new();
    threads()?.spawn(async move {
        let connection = match connecting.await {
            Ok(connection) => connection,
            Err(error) => return debug!("no connection to the server: {error}"),
        };
        // The player may have given up meanwhile.
        if !carrier.outgoing.is_closed()
            && let Ok((to, from)) = connection.open_bi().await
        {
            carry(connection, to, from, carrier, SERVER_LIMIT).await;
        }
    });
    Ok((link, met))
}

/// Starts to connect to the server at `address`, as [`connect`] does.
fn dial(address: SocketAddr, known: Option<Digest>) -> io::Result<(Connecting, Met)> {
    let met = Met::default();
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
    transport.keep_alive_interval(Some(SIGN_OF_LIFE));
    config.transport_config(Arc::new(transport));

    let _inside = threads()?.enter();
    let any: IpAddr = match address {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let connecting = Endpoint::client((any, 0).into())?
        .connect_with(config, address, &address.ip().to_string())
        .map_err(io::Error::other)?;
    Ok((connecting, met))
}

/// Carries frames of at most `limit` bytes in and any out, until the other side
/// ends its stream or the game lets go of its link. What the game has sent by
/// then still gets some time to arrive.
async fn carry(
    connection: Connection,
    to: SendStream,
    from: RecvStream,
    carrier: Carrier,
    limit: usize,
) {
    let Carrier { outgoing, incoming } = carrier;
    let sending = tokio::spawn(send_out(to, outgoing));
    or(bring_in(from, &incoming, limit), incoming.closed()).await;
    drop(incoming);
    _ = timeout(FAREWELL, sending).await;
    connection.close(VarInt::from_u32(0), b"");
}

/// Sends the frames of the game until it lets go of its link and the other side
/// has all of them.
async fn send_out(mut to: SendStream, mut outgoing: UnboundedReceiver<Vec<u8>>) {
    while let Some(frame) = outgoing.recv().await {
        if to.write_all(&frame).await.is_err() {
            return;
        }
    }
    if to.finish().is_ok() {
        _ = to.stopped().await;
    }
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

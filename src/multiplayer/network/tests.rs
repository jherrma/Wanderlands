//! Connections within this computer. Each test waits for what comes, never for
//! a time.

use bevy::tasks::futures_lite::future::poll_once;

use super::*;
use crate::multiplayer::link::{MOST_WAITING, Over};
use crate::multiplayer::tests::wait_until;
use crate::protocol::sample::Dice;
use crate::protocol::{
    ClientMessage, Closing, ErrorCode, Leave, LeaveReason, ServerMessage, State, Text, Wire,
};

/// A server on this computer.
fn door() -> (Door, SocketAddr) {
    let Ok(certificate) = Certificate::new() else {
        unreachable!("a certificate can be made");
    };
    door_of(&certificate)
}

fn door_of(certificate: &Certificate) -> (Door, SocketAddr) {
    let opened = Door::open((Ipv4Addr::LOCALHOST, 0).into(), certificate, true);
    match opened.map(|door| (door.address(), door)) {
        Ok((Ok(address), door)) => (door, address),
        failed => unreachable!("a port of this computer is free: {failed:?}"),
    }
}

/// Does `work` on the threads of the network and waits for its end.
fn wait_for<T>(work: impl Future<Output = T>) -> T {
    match threads() {
        Ok(threads) => threads.block_on(work),
        Err(error) => unreachable!("{error}"),
    }
}

/// A connection to `address` in the hands of the test.
fn connection(address: SocketAddr) -> Result<Connection, quinn::ConnectionError> {
    match dial(address, None, &Met::default()) {
        Ok(connecting) => wait_for(connecting),
        Err(error) => unreachable!("{error}"),
    }
}

/// Sends `bytes` as the first ones on the control channel of `connection`.
fn send(connection: &Connection, bytes: &[u8]) -> (SendStream, RecvStream) {
    wait_for(async {
        let Ok((mut to, from)) = connection.open_bi().await else {
            unreachable!("the server takes one stream");
        };
        assert!(to.write_all(bytes).await.is_ok());
        (to, from)
    })
}

/// The next link that comes through `door`.
fn next_link(door: &mut Door) -> HostLink {
    let link = wait_for(door.arrived.recv());
    let Some(Ok(link)) = link else {
        unreachable!("the door is open, and somebody has sent something");
    };
    link
}

/// What comes next to a server from a guest in the state `Packs`.
fn next_message(link: &mut HostLink) -> Option<Result<ClientMessage, Over>> {
    // Waits for it, and puts it back for the link to read.
    let frame = wait_for(link.incoming.control.recv());
    let (mut again, carrier) = HostLink::new();
    if let Some(frame) = frame {
        assert!(carrier.incoming.control.try_send(frame).is_ok());
    } else {
        drop(carrier);
    }
    again.receive(State::Packs)
}

// PROTOCOL.md, Connection and Limits: a motion message is one datagram.
#[test]
fn a_whole_motion_message_fits_into_a_datagram() {
    let (_door, address) = door();
    let connection = connection(address).ok();
    let fits = connection.and_then(|connection| connection.max_datagram_size());
    assert!(fits.is_some_and(|fits| fits >= MOTION_LIMIT), "{fits:?}");
}

// PROTOCOL.md, Connection, Server certificate: a name may stand for several
// computers. Each is judged by the certificate it shows itself.
#[test]
fn another_server_at_a_number_does_not_stand_for_the_one_at_the_next() {
    let (_other_door, other) = door();
    let Ok(certificate) = Certificate::new() else {
        unreachable!("a certificate can be made");
    };
    let (_own_door, own) = door_of(&certificate);
    let known = certificate.fingerprint();
    for (numbers, reached) in [
        (vec![other, own], true),
        (vec![own, other], true),
        (vec![other], false),
    ] {
        let met = Met::default();
        let connection = wait_for(reach(numbers, Some(known), &met)).ok();
        let at = connection.map(|connection| connection.remote_address());
        assert_eq!(at, reached.then_some(own));
        assert_eq!(met.get() == Some(known), reached);
    }
}

// Whoever closes the screen that asks a server waits for no answer any more.
#[test]
fn a_server_is_not_called_for_somebody_who_has_given_up() {
    let (_door, address) = door();
    let (guest, carrier) = GuestLink::new();
    drop(guest);
    let calling = call(address.into(), None, Met::default(), carrier);
    assert_eq!(wait_for(poll_once(calling)), Some(()));
}

// PROTOCOL.md, Connection. It is more than can be on its way at once.
#[test]
fn what_was_sent_arrives_although_the_guest_lets_go_at_once() {
    const MESSAGES: usize = 200;
    let (mut door, address) = door();
    let Ok((guest, _)) = connect(address.into(), None) else {
        unreachable!("the address is one to connect to");
    };
    let reason = Some(LeaveReason {
        code: ErrorCode::PackMissing,
        pack: Text::new(&"p".repeat(256)),
    });
    let message = ClientMessage::Leave(Leave { reason });
    (0..MESSAGES).for_each(|_| guest.send(&message));
    let mut host = next_link(&mut door);
    drop(guest);
    for at in 0..MESSAGES {
        assert_eq!(next_message(&mut host), Some(Ok(message.clone())), "{at}");
    }
    assert_eq!(next_message(&mut host), Some(Err(Over::Gone)));
}

/// The next message for `link`, whatever its channel.
fn wait_for_any<S: Wire, R: Wire>(link: &mut Link<S, R>) -> Option<R> {
    wait_until(|| link.receive(State::Playing)).ok()
}

// PROTOCOL.md, Connection: the three channels. More chunks come than the game
// has room for, and it reads none at first: the other two channels do not wait.
#[test]
fn each_channel_carries_its_messages_and_waits_for_no_other() {
    let (mut door, address) = door();
    let Ok((mut guest, _)) = connect(address.into(), None) else {
        unreachable!("the address is one to connect to");
    };
    let leave = ClientMessage::Leave(Leave { reason: None });
    guest.send(&leave);
    let mut host = next_link(&mut door);
    assert_eq!(wait_for_any(&mut host), Some(leave));

    let mut dice = Dice::new(1235);
    let mut one = |number| {
        let samples = ServerMessage::samples(&mut dice);
        let mut kinds = samples.into_iter();
        let kind = kinds.find(|message| message.rule().number == number);
        kind.unwrap_or_else(|| unreachable!("there is a message {number}"))
    };
    let (chunk, positions, vanish) = (one(11), one(70), one(69));
    const CHUNKS: usize = 2 * MOST_WAITING;
    (0..CHUNKS).for_each(|_| host.send(&chunk));
    wait_until(|| (guest.incoming.bulk.len() == MOST_WAITING).then_some(()));
    host.send(&vanish);
    wait_until(|| (!guest.incoming.control.is_empty()).then_some(()));
    assert_eq!(wait_for_any(&mut guest), Some(vanish));
    // A datagram may be lost, even within one computer.
    wait_until(|| {
        host.send(&positions);
        (!guest.incoming.motion.is_empty()).then_some(())
    });
    assert_eq!(wait_for_any(&mut guest), Some(positions.clone()));
    let mut chunks = 0;
    while chunks < CHUNKS {
        match wait_for_any(&mut guest) {
            Some(message) if message == chunk => chunks += 1,
            other => assert_eq!(other, Some(positions.clone())),
        }
    }
    wait_until(|| (host.unsent() == 0).then_some(()));
}

// Whoever takes the connections holds the port.
#[test]
fn nobody_takes_connections_for_a_closed_door() {
    let (door, _) = door();
    let (arrives, arrived) = channel(1);
    drop(arrived);
    let taking = let_in(door.endpoint.clone(), arrives, true);
    assert_eq!(wait_for(poll_once(taking)), Some(()));
}

// specification/MULTIPLAYER.md, Opening a world: guests are told before the game
// ends.
#[test]
fn the_game_ends_after_its_connections() {
    let (mut door, address) = door();
    let Ok((guest, _)) = connect(address.into(), None) else {
        unreachable!("the address is one to connect to");
    };
    guest.send(&ClientMessage::Leave(Leave { reason: None }));
    drop(next_link(&mut door));
    let endpoint = door.endpoint.clone();
    door.finish();
    assert_eq!(endpoint.open_connections(), 0);
}

// PROTOCOL.md, Format: the length is checked before memory is reserved. Only the
// start of each frame is ever sent; one that is waited for is found cut off.
#[test]
fn a_frame_beyond_the_limit_is_refused_by_its_start() {
    let (mut door, address) = door();
    let limit = CLIENT_LIMIT as u32;
    for (length, refused) in [
        (limit + 1, true),
        (u32::MAX, true),
        (1, true),
        (limit, false),
    ] {
        let Ok(connection) = connection(address) else {
            unreachable!("the server is there");
        };
        let start = [&length.to_le_bytes()[..], &8_u16.to_le_bytes()].concat();
        drop(send(&connection, &start));
        let next = next_message(&mut next_link(&mut door));
        if refused {
            let bad = matches!(next, Some(Err(Over::Bad(_))));
            assert!(bad, "{length} bytes: {next:?}");
        } else {
            assert_eq!(next, Some(Err(Over::Gone)), "{length} bytes");
        }
    }
}

// PROTOCOL.md, Limits: 4 connections of an address that have not joined.
#[test]
fn an_address_has_few_connections_that_have_neither_joined_nor_closed() {
    let (mut door, address) = door();
    let join = |door: &mut Door| {
        let connection = connection(address).ok()?;
        let streams = send(&connection, &[0]);
        Some((next_link(door), connection, streams))
    };
    let mut waiting: Vec<_> = (0..WAITING_PER_ADDRESS)
        .map(|at| join(&mut door).unwrap_or_else(|| unreachable!("connection {at}")))
        .collect();
    assert!(connection(address).is_err(), "one more");
    // The guest takes no more than fits on the way, so the last words of the game
    // keep the connection.
    let (link, _connection, _streams) = waiting.remove(0);
    let last_words = ServerMessage::Closing(Closing {
        code: ErrorCode::BadMessage,
        text: Text::new(&"€".repeat(1024)).unwrap_or_default(),
    });
    (0..600).for_each(|_| link.send(&last_words));
    drop(link);
    assert!(connection(address).is_err(), "it has not closed");
    if let Some(place) = &waiting[0].0.place {
        place.free();
    }
    assert!(connection(address).is_ok(), "one of them has joined");
}

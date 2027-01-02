//! Signing in to a server whose sign-in service is a mock on this computer.

use std::sync::Arc;

use super::*;
use crate::multiplayer::sign_in::SignIn;
use crate::multiplayer::sign_in::mock::Mock;
use crate::protocol::{Digest, Resume, SignInFinish, SignInStart, SignOut};

/// A server whose players have to sign in.
fn party(mock: &Mock) -> Party {
    let mut party = Party::start();
    let entry = Entry {
        sign_in: Some(SignIn {
            services: vec![Arc::new(mock.service())],
            accounts: default(),
        }),
        ..Entry::of_most(2)
    };
    let host = Host::new("Server".to_owned(), None, entry);
    party.app.insert_resource(host);
    // However many frames the service takes, hardly any time passes.
    party.each_frame_takes(Duration::from_millis(1));
    party
}

/// The next message to `guest` in `state`, but for what tells of the world.
fn next(party: &mut Party, guest: &mut GuestLink, state: State) -> ServerMessage {
    wait_until(|| {
        party.frame();
        match guest.receive(state)? {
            Ok(message) => Some(message),
            Err(over) => unreachable!("{over:?}"),
        }
    })
}

/// Somebody who has said hello and heard what the server is.
fn comes(party: &mut Party) -> GuestLink {
    let mut guest = party.come_from(None);
    guest.send(&hello());
    let info = next(party, &mut guest, State::Hello);
    assert!(matches!(info, ServerMessage::ServerInfo(info)
            if info.identity == Identity::SignIn && info.methods.len() == 1));
    guest
}

/// `guest` signs in to the service as `account`.
fn signs_in(party: &mut Party, mock: &Mock, guest: &mut GuestLink, account: &str) {
    let (method, port) = (
        text("Mock"),
        Within::new(4000).unwrap_or_else(|| unreachable!()),
    );
    guest.send(&ClientMessage::SignInStart(SignInStart { method, port }));
    let ServerMessage::SignInPage(page) = next(party, guest, State::Hello) else {
        unreachable!("the service has a page");
    };
    let way_back = mock.sign_in(page.address.as_str(), account);
    // The mock gives codes without what an address has to encode, but for the space.
    let code = way_back
        .split(['?', '&'])
        .find_map(|it| it.strip_prefix("code="));
    let code = Secret(text(&code.unwrap_or_default().replace('+', " ")));
    guest.send(&ClientMessage::SignInFinish(SignInFinish { code }));
    let answer = next(party, guest, State::SignIn);
    assert!(matches!(answer, ServerMessage::SignedIn(_)), "{answer:?}");
}

/// Why `guest`, who is signed in, does not get in as `name`.
fn refused(party: &mut Party, guest: &mut GuestLink, name: &str) -> Option<ErrorCode> {
    guest.send(&enter(name));
    match next(party, guest, State::Hello) {
        ServerMessage::Refused(refused) => Some(refused.code()),
        ServerMessage::Admitted(_) => None,
        other => unreachable!("{other:?}"),
    }
}

/// `guest` enters the world as `name`. Gives what keeps them signed in.
fn enters(party: &mut Party, guest: &mut GuestLink, name: &str) -> Secret<Digest> {
    assert_eq!(refused(party, guest, name), None);
    guest.send(&ClientMessage::PacksReady(PacksReady {}));
    guest.send(&ClientMessage::Ready(Ready {}));
    let mut state = State::Packs;
    loop {
        match next(party, guest, state) {
            ServerMessage::PackList(_) => state = State::Joining,
            ServerMessage::ResumeToken(told) => {
                party.frame();
                return told.token;
            }
            _ => {}
        }
    }
}

/// Whether `token` still says who somebody is, and their connection.
fn resumes(party: &mut Party, token: &Secret<Digest>) -> (bool, GuestLink) {
    let mut guest = comes(party);
    let token = token.clone();
    guest.send(&ClientMessage::Resume(Resume { token }));
    match next(party, &mut guest, State::Hello) {
        ServerMessage::SignedIn(_) => (true, guest),
        ServerMessage::Refused(refused) => {
            assert_eq!(refused.code(), ErrorCode::SignInExpired);
            (false, guest)
        }
        other => unreachable!("{other:?}"),
    }
}

/// Gives the only player in the world a stack by which they are known again.
fn mark(party: &mut Party) {
    let players = party.players();
    let [(_, player)] = players[..] else {
        unreachable!("one is there: {players:?}");
    };
    let mut player = party.app.world_mut().entity_mut(player);
    let stone = ItemStack::new(STONE_ID, 7);
    player.insert(HeldStack(Some(stone)));
}

/// The names of those who are in the world, and whether they are who was marked.
fn there(party: &mut Party) -> Vec<(String, bool)> {
    let world = party.app.world_mut();
    let mut players = world.query_filtered::<(&Username, &Inventory), With<Body>>();
    let players = players.iter(world).map(|(name, inventory)| {
        let mut slots = inventory.hotbar().iter().chain(inventory.grid());
        let marked = slots.any(|slot| slot.as_ref().is_some_and(|stack| stack.count == 7));
        (name.as_str().to_owned(), marked)
    });
    players.collect()
}

// specification/MULTIPLAYER.md, With sign-in.
#[test]
fn the_character_and_the_username_stay_with_the_account() {
    let mock = Mock::start();
    let mut party = party(&mock);
    let mut anna = comes(&mut party);
    let required = refused(&mut party, &mut anna, "Anna");
    assert_eq!(required, Some(ErrorCode::SignInRequired));
    signs_in(&mut party, &mock, &mut anna, "a");
    enters(&mut party, &mut anna, "Anna");
    mark(&mut party);
    drop(anna);
    party.frame();

    let mut ben = comes(&mut party);
    signs_in(&mut party, &mock, &mut ben, "b");
    let taken = refused(&mut party, &mut ben, "ANNA");
    assert_eq!(taken, Some(ErrorCode::NameTaken));
    drop(ben);

    let mut anna = comes(&mut party);
    signs_in(&mut party, &mock, &mut anna, "a");
    enters(&mut party, &mut anna, "Bella");
    assert_eq!(there(&mut party), [("Bella".to_owned(), true)]);
}

// PROTOCOL.md, Joining and Staying signed in.
#[test]
fn a_player_stays_signed_in_and_takes_their_place_from_elsewhere() {
    let mock = Mock::start();
    let mut party = party(&mock);
    let mut first = comes(&mut party);
    signs_in(&mut party, &mock, &mut first, "a");
    let token = enters(&mut party, &mut first, "Anna");
    mark(&mut party);

    let (signed_in, mut second) = resumes(&mut party, &token);
    assert!(signed_in);
    let renewed = enters(&mut party, &mut second, "Anna");
    assert_eq!(there(&mut party), [("Anna".to_owned(), true)]);
    let end = wait_until(|| match first.receive(State::Playing)? {
        Ok(ServerMessage::Closing(closing)) => Some(closing.code),
        _ => None,
    });
    assert_eq!(end, ErrorCode::Kicked);

    assert!(!resumes(&mut party, &token).0, "it counts once");
    second.send(&ClientMessage::SignOut(SignOut { sequence: 1 }));
    party.frame();
    assert!(!resumes(&mut party, &renewed).0, "she has signed out");
}

// PROTOCOL.md, Sign-in; AGENTS.md rules 28 and 35.
#[test]
fn a_sign_in_that_fails_or_comes_out_of_order_lets_nobody_in() {
    let mock = Mock::start();
    let mut party = party(&mock);
    let port = Within::new(4000).unwrap_or_else(|| unreachable!());
    let start = |method| {
        let method = text(method);
        ClientMessage::SignInStart(SignInStart { method, port })
    };
    let code = Secret(text("no such code"));
    let finish = ClientMessage::SignInFinish(SignInFinish { code });
    let failed = |message| match message {
        ServerMessage::Refused(refused) => refused.code() == ErrorCode::SignInFailed,
        _ => false,
    };
    let mut guest = comes(&mut party);
    guest.send(&start("Another"));
    assert!(failed(next(&mut party, &mut guest, State::Hello)));
    guest.send(&start("Mock"));
    let page = next(&mut party, &mut guest, State::Hello);
    assert!(matches!(page, ServerMessage::SignInPage(_)));
    guest.send(&finish);
    assert!(failed(next(&mut party, &mut guest, State::SignIn)));
    let required = refused(&mut party, &mut guest, "Anna");
    assert_eq!(required, Some(ErrorCode::SignInRequired));

    guest.send(&finish);
    let end = next(&mut party, &mut guest, State::Hello);
    assert!(
        matches!(end, ServerMessage::Closing(closing) if closing.code == ErrorCode::BadMessage)
    );
}

// PROTOCOL.md, Staying signed in; specification/SERVER.md: the owner bans a player.
#[test]
fn a_ban_holds_for_the_account_under_every_username() {
    let mock = Mock::start();
    let mut party = party(&mock);
    let mut anna = comes(&mut party);
    signs_in(&mut party, &mock, &mut anna, "a");
    enters(&mut party, &mut anna, "Anna");
    drop(anna);
    party.frame();
    let mut host = party.app.world_mut().resource_mut::<Host>();
    host.entry.banned.insert("anna".to_owned());

    let mut anna = comes(&mut party);
    signs_in(&mut party, &mock, &mut anna, "a");
    let banned = refused(&mut party, &mut anna, "Bella");
    assert_eq!(banned, Some(ErrorCode::Banned));
    let mut ben = comes(&mut party);
    signs_in(&mut party, &mock, &mut ben, "b");
    assert_eq!(refused(&mut party, &mut ben, "Ben"), None);
}

//! Players write to each other, and the game tells everybody what is for all.

use super::*;
use crate::messages::{MessageLog, Said};
use crate::protocol::{Chat, ChatText, DenyCode};

/// What a game has told its player since Anna joined, each with who wrote it.
fn read(app: &App) -> Vec<(Option<String>, String)> {
    let log = app.world().resource::<MessageLog>();
    let messages = log.messages();
    let messages = messages.filter(|it| it.text != "Anna joined the world.");
    messages
        .map(|it| (it.from.clone(), it.text.clone()))
        .collect()
}

fn of(name: &str, text: &str) -> (Option<String>, String) {
    (Some(name.to_owned()), text.to_owned())
}

fn news(text: &str) -> (Option<String>, String) {
    (None, text.to_owned())
}

/// A party that Anna visits.
fn party() -> Party {
    let mut party = Party::start();
    party.app.init_resource::<MessageLog>();
    party.visit("Anna");
    party
}

// Issue #1239; specification/MULTIPLAYER.md, Playing together.
#[test]
fn everybody_reads_what_a_player_writes_in_the_same_order() {
    let mut party = party();
    let anna = party.visitor.world_mut();
    anna.write_message(Said("Hello".to_owned()));
    (0..3).for_each(|_| party.frame());
    let host = party.app.world_mut();
    host.write_message(Said("Welcome".to_owned()));
    (0..3).for_each(|_| party.frame());
    let expected = [of("Anna", "Hello"), of("Host", "Welcome")];
    assert_eq!(read(&party.app), expected);
    assert_eq!(read(&party.visitor), expected);
}

// PROTOCOL.md, Limits: 1 a second, bursts of 4; as many again end the connection.
#[test]
fn a_guest_who_writes_too_much_is_ignored_and_then_sent_away() {
    let mut party = party();
    let mut ben = party.guest_in(State::Playing, "Ben");
    let write = |guest: &GuestLink, count| {
        for sequence in 0..count {
            let text = ChatText::new("Hi").unwrap_or_else(|| unreachable!("it is one"));
            guest.send(&ClientMessage::Chat(Chat { sequence, text }));
        }
    };
    write(&ben, 5);
    party.frame();
    let mut answers = Vec::new();
    while let Some(Ok(message)) = ben.receive(State::Playing) {
        match message {
            ServerMessage::Done(_) => answers.push(Ok(())),
            ServerMessage::Denied(denied) => answers.push(Err(denied.code)),
            _ => {}
        }
    }
    let done = Ok(());
    assert_eq!(answers, [done, done, done, done, Err(DenyCode::NotNow)]);
    write(&ben, 4);
    party.frame();
    assert_eq!(sent_away(&mut ben), Some(ErrorCode::TooFast));
    assert_eq!(party.visit_state(), Some(State::Playing), "nobody else is");
}

// specification/MULTIPLAYER.md, Opening a world: the host sees who is in it.
#[test]
fn everybody_reads_who_comes_and_who_goes() {
    let mut party = party();
    let ben = party.guest_in(State::Playing, "Ben");
    party.frame();
    drop(ben);
    (0..2).for_each(|_| party.frame());
    let expected = [news("Ben joined the world."), news("Ben left the world.")];
    assert_eq!(read(&party.app), expected);
    assert_eq!(read(&party.visitor), expected);
}

// specification/MULTIPLAYER.md, Packs of the server: a player is told which pack failed.
// The rules run in the host's game only.
#[test]
fn guests_read_what_is_for_everyone_and_not_what_is_for_the_host() {
    let mut party = party();
    let mut log = party.app.world_mut().resource_mut::<MessageLog>();
    log.post_for_everyone("A script was stopped.");
    log.post("Your bed is gone.");
    (0..2).for_each(|_| party.frame());
    assert_eq!(read(&party.visitor), [news("A script was stopped.")]);
}

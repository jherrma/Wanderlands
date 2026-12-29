//! What the game tells the player in text (`specification/MENUS.md`, Messages),
//! such as that a script was stopped. Any area posts a message to the
//! [`MessageLog`]; how the messages are shown is not known here.

use std::collections::VecDeque;

use bevy::prelude::*;
use chrono::NaiveTime;

/// How many messages the area keeps; an older one is forgotten.
pub const KEPT_MESSAGES: usize = 100;

/// One message: its text, the player's local time when it arrived and, once it
/// has been shown in a world, when, in seconds of the game's running time.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// Its own in the log.
    pub id: u64,
    pub text: String,
    /// The player who wrote it; none for a message of the game.
    pub from: Option<String>,
    /// Whether every player of the world is to read it.
    pub for_everyone: bool,
    pub arrived: NaiveTime,
    pub shown_at: Option<f64>,
}

/// The `player`, who plays at another computer, gets a message from the game.
#[derive(bevy::prelude::Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToldAway {
    pub player: Entity,
    pub text: &'static str,
}

/// The player at this computer writes this to the others.
#[derive(bevy::prelude::Message, Debug, Clone, PartialEq, Eq)]
pub struct Said(pub String);

fn now() -> NaiveTime {
    chrono::Local::now().time()
}

/// The messages of the session, oldest first, at most [`KEPT_MESSAGES`].
#[derive(Resource, Debug, Default)]
pub struct MessageLog {
    messages: VecDeque<Message>,
    next_id: u64,
}

impl MessageLog {
    /// Adds a message that arrives now. It is shown in the world that is open, or in the next
    /// one that opens.
    pub fn post(&mut self, text: impl Into<String>) {
        self.post_at(text, now());
    }

    /// The same for a message that every player of the world is to read.
    pub fn post_for_everyone(&mut self, text: impl Into<String>) {
        self.add(text.into(), None, true, now());
    }

    /// Adds what the player called `name` has written.
    pub fn post_from(&mut self, name: impl Into<String>, text: impl Into<String>) {
        self.add(text.into(), Some(name.into()), false, now());
    }

    /// Adds a message that arrived at the local time `arrived`.
    pub fn post_at(&mut self, text: impl Into<String>, arrived: NaiveTime) {
        self.add(text.into(), None, false, arrived);
    }

    fn add(&mut self, text: String, from: Option<String>, for_everyone: bool, arrived: NaiveTime) {
        self.messages.push_back(Message {
            id: self.next_id,
            text,
            from,
            for_everyone,
            arrived,
            shown_at: None,
        });
        self.next_id = self.next_id.wrapping_add(1);
        while self.messages.len() > KEPT_MESSAGES {
            self.messages.pop_front();
        }
    }

    /// The kept messages, oldest first.
    pub fn messages(&self) -> impl Iterator<Item = &Message> {
        self.messages.iter()
    }

    /// Marks every message not yet shown as shown at `now`.
    pub fn show_new(&mut self, now: f64) {
        for message in &mut self.messages {
            message.shown_at.get_or_insert(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_keeps_the_last_100_messages() {
        let mut log = MessageLog::default();
        for number in 0..150 {
            log.post(format!("message {number}"));
        }
        let kept: Vec<&str> = log.messages().map(|m| m.text.as_str()).collect();
        assert_eq!(kept.len(), 100);
        assert_eq!(
            kept.first(),
            Some(&"message 50"),
            "the oldest are forgotten"
        );
        assert_eq!(kept.last(), Some(&"message 149"));
    }
}

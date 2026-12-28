//! The username of a player (`specification/MULTIPLAYER.md`, Username;
//! `game-mechanics/MULTIPLAYER.md`).

use bevy::prelude::*;
use serde::Serialize;

/// The name a player joined a world under.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Username(String);

impl Username {
    /// `name`, if it has the form of a username.
    pub fn new(name: &str) -> Option<Self> {
        (name.len() >= 2 && Self::can_start(name)).then(|| Self(name.to_owned()))
    }

    /// Whether `typed` is a username or may still become one.
    pub fn can_start(typed: &str) -> bool {
        let allowed = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
        typed.len() <= 64 && typed.bytes().all(allowed)
    }

    /// The name as the player wrote it.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What the player is recognised by: names that differ only in upper and
    /// lower case are the same.
    pub fn key(&self) -> String {
        self.0.to_ascii_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_username_has_2_to_64_allowed_characters() {
        // game-mechanics/MULTIPLAYER.md.
        for good in ["ab", "Anna_B-7", &"x".repeat(64)] {
            assert!(Username::new(good).is_some(), "{good}");
        }
        for bad in ["", "a", "an na", "../up", "änna", "a\0b", &"x".repeat(65)] {
            assert_eq!(Username::new(bad), None, "{bad:?}");
        }
    }
}

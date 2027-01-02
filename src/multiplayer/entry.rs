//! Who is let into a world (`PROTOCOL.md`, Joining and Limits).

use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::num::NonZeroU32;

use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use ring::pbkdf2;

use super::sign_in::SignIn;
use super::sign_in::service::AccountId;
use crate::player::username::Username;
use crate::protocol::{Digest, ErrorCode, Password, Secret, digest_of};

/// Whom a host lets in.
#[derive(Debug, Default)]
pub struct Entry {
    /// What they have to know, if anything.
    pub lock: Option<Lock>,
    /// The most players there can be, the host among them.
    pub most_players: usize,
    /// The only ones who may come, by [`Username::key`]; everybody may if it is empty.
    pub listed: BTreeSet<String>,
    /// Those who may not, in the same way.
    pub banned: BTreeSet<String>,
    /// How they sign in. Without it a player is whoever they say.
    pub sign_in: Option<SignIn>,
}

/// The password of a world.
#[derive(Debug)]
pub enum Lock {
    /// As a host's game keeps it while the world is open.
    Password(Password),
    /// As a server keeps it.
    Hash(PasswordHash),
}

impl Entry {
    pub fn of_most(most_players: usize) -> Self {
        Self {
            most_players,
            ..Self::default()
        }
    }

    /// Whether the player `name`, who knows the password, may come. Whoever has signed in
    /// to `account` is the same player under all its names.
    pub(super) fn admits(
        &self,
        name: &Username,
        account: Option<AccountId>,
    ) -> Result<(), ErrorCode> {
        let accounts = self.sign_in.as_ref().map(|it| &it.accounts).zip(account);
        let names = accounts.map_or(&[][..], |(accounts, id)| accounts.names(id));
        let is_in = |names_of: &BTreeSet<String>| {
            names_of.contains(&name.key()) || names.iter().any(|name| names_of.contains(name))
        };
        if is_in(&self.banned) {
            return Err(ErrorCode::Banned);
        }
        if !self.listed.is_empty() && !is_in(&self.listed) {
            return Err(ErrorCode::NotAllowed);
        }
        accounts.map_or(Ok(()), |(accounts, id)| accounts.can_have(id, name))
    }

    /// All names the player called `name` is known by here.
    pub fn names_with(&self, name: &Username) -> Vec<String> {
        match &self.sign_in {
            Some(sign_in) => sign_in.accounts.names_with(name.key()),
            None => vec![name.key()],
        }
    }

    /// Looks whether `typed` is the right password.
    pub(super) fn check(&self, typed: Option<&Password>) -> Check {
        let right = match (&self.lock, typed) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(Lock::Password(own)), Some(typed)) => {
                let print = |it: &Password| digest_of(it.0.as_str().as_bytes());
                // How long it takes says nothing about how much of it is right.
                let pairs = print(own).into_iter().zip(print(typed));
                pairs.fold(0, |differs, (a, b)| differs | (a ^ b)) == 0
            }
            (Some(Lock::Hash(own)), Some(typed)) => {
                let (own, typed) = (own.clone(), typed.clone());
                // It takes longer than a tick may.
                match AsyncComputeTaskPool::try_get() {
                    Some(pool) => return Check::Running(pool.spawn(async move { own.is(&typed) })),
                    None => own.is(&typed),
                }
            }
        };
        Check::Done(right)
    }
}

/// The answer to whether a password is right, which may still take some frames.
#[derive(Debug)]
pub(super) enum Check {
    Done(bool),
    Running(Task<bool>),
}

impl Check {
    pub fn answer(&mut self) -> Option<bool> {
        match self {
            Self::Done(right) => Some(*right),
            Self::Running(check) => block_on(poll_once(check)),
        }
    }
}

/// What a password is recognised by and cannot be read from: a salt and the slow hash of
/// both.
#[derive(Debug, Clone)]
pub struct PasswordHash(Secret<([u8; 16], Digest)>);

/// How its text begins, with how often it is hashed.
const FORM: &str = "pbkdf2-sha256-600000:";
const ROUNDS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();

impl PasswordHash {
    pub fn of(password: &Password) -> io::Result<Self> {
        let (mut salt, mut hash) = <([u8; 16], Digest)>::default();
        getrandom::fill(&mut salt).map_err(io::Error::other)?;
        let password = password.0.as_str().as_bytes();
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ROUNDS,
            &salt,
            password,
            &mut hash,
        );
        Ok(Self(Secret((salt, hash))))
    }

    fn is(&self, password: &Password) -> bool {
        let Self(Secret((salt, hash))) = self;
        let password = password.0.as_str().as_bytes();
        pbkdf2::verify(pbkdf2::PBKDF2_HMAC_SHA256, ROUNDS, salt, password, hash).is_ok()
    }

    /// Whether `text` is meant to be one.
    pub fn is_meant(text: &str) -> bool {
        text.starts_with(FORM)
    }

    /// The one that [`fmt::Display`] wrote as `text`.
    pub fn parse(text: &str) -> Option<Self> {
        let (salt, hash) = text.strip_prefix(FORM)?.split_once(':')?;
        Some(Self(Secret((bytes_of(salt)?, bytes_of(hash)?))))
    }
}

impl fmt::Display for PasswordHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(Secret((salt, hash))) = self;
        f.write_str(FORM)?;
        salt.iter().try_for_each(|byte| write!(f, "{byte:02x}"))?;
        f.write_str(":")?;
        hash.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// The `N` bytes that `digits` are in hexadecimal.
fn bytes_of<const N: usize>(digits: &str) -> Option<[u8; N]> {
    if digits.len() != 2 * N || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, at) in bytes.iter_mut().zip((0..).step_by(2)) {
        *byte = u8::from_str_radix(digits.get(at..at + 2)?, 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Text;

    fn password(text: &str) -> Password {
        Secret(Text::new(text).unwrap_or_default())
    }

    // PROTOCOL.md, Joining: a server stores only a slow salted hash.
    #[test]
    fn a_password_is_recognised_by_its_hash_and_not_readable_in_it() {
        let hash = || PasswordHash::of(&password("sesame")).ok();
        let written = hash().map(|hash| hash.to_string()).unwrap_or_default();
        assert!(!written.contains("sesame"));
        assert_ne!(hash().map(|hash| hash.to_string()), Some(written.clone()));
        let read = PasswordHash::parse(&written);
        assert!(read.as_ref().is_some_and(|it| it.is(&password("sesame"))));
        assert!(!read.is_some_and(|it| it.is(&password("Sesame"))));
        for damaged in [&written[..60], FORM, "", &format!("{written}0")] {
            assert!(PasswordHash::parse(damaged).is_none(), "{damaged}");
        }
        let foreign = written.replace(':', ":é");
        assert!(PasswordHash::parse(&foreign).is_none());
    }
}

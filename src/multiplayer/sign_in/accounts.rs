//! The accounts that have been on a server with sign-in (`PROTOCOL.md`, Sign-in, Data): the
//! usernames each has, and what keeps its player signed in.

use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::service::AccountId;
use crate::player::username::Username;
use crate::protocol::{Digest, ErrorCode, Secret, digest_of};
use crate::storage::write_replacing_secret;

/// How long a player stays signed in (`game-mechanics/MULTIPLAYER.md`).
const SIGNED_IN: Duration = Duration::from_secs(32 * 24 * 60 * 60);
/// On how many computers a player can stay signed in, and how many usernames an account can
/// have, so that nobody takes them all.
const MOST_TOKENS: usize = 8;
const MOST_NAMES: usize = 8;

/// The accounts a server knows.
#[derive(Debug, Default)]
pub struct Accounts {
    /// Where they are kept; without it they are forgotten when the server ends.
    file: Option<PathBuf>,
    all: Vec<Account>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Account {
    id: AccountId,
    /// By [`Username::key`]. No two accounts have the same. The character is kept under the
    /// first, whatever the player calls themselves later.
    names: Vec<String>,
    tokens: Vec<Token>,
}

/// What a player shows to be signed in again, as the server keeps it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Token {
    hash: Digest,
    /// When it ends, as [`since_1970`].
    ends: Duration,
}

/// The time by the computer's clock.
fn since_1970() -> Duration {
    let now = std::time::SystemTime::now();
    now.duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
}

impl Accounts {
    /// Those kept in `file`; none if there is no file. One that cannot be read is an error,
    /// or anybody could take the usernames of others.
    pub fn kept_in(file: PathBuf) -> Result<Self, String> {
        let problem = |problem: String| format!("{}: {problem}", file.display());
        let all: Vec<Account> = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|it| problem(it.to_string()))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(problem(error.to_string())),
        };
        let mut names = BTreeSet::new();
        for name in all.iter().flat_map(|account| &account.names) {
            let is_key = Username::new(name).is_some_and(|it| it.key() == *name);
            if !is_key || !names.insert(name) {
                return Err(problem(
                    "a username in it is wrong or there twice".to_owned(),
                ));
            }
        }
        let file = Some(file);
        Ok(Self { file, all })
    }

    fn of(&self, id: AccountId) -> Option<&Account> {
        self.all.iter().find(|account| account.id == id)
    }

    /// The names of the account `id`.
    pub fn names(&self, id: AccountId) -> &[String] {
        self.of(id).map_or(&[], |account| &account.names)
    }

    /// The names of the account that has `name`, or else this one alone.
    pub fn names_with(&self, name: String) -> Vec<String> {
        let mut all = self.all.iter().map(|account| &account.names);
        all.find(|names| names.contains(&name))
            .cloned()
            .unwrap_or_else(|| vec![name])
    }

    /// Whose `token` this is, if it still counts.
    pub fn signed_in(&self, token: &Secret<Digest>) -> Option<AccountId> {
        let (hash, now) = (digest_of(&token.0), since_1970());
        let counts = |it: &Token| it.hash == hash && it.ends > now;
        let account = self.all.iter().find(|it| it.tokens.iter().any(counts));
        account.map(|account| account.id)
    }

    /// Whether the account `id` can have `name`.
    pub fn can_have(&self, id: AccountId, name: &Username) -> Result<(), ErrorCode> {
        let name = name.key();
        let names = self.names(id);
        if names.contains(&name) {
            return Ok(());
        }
        if self.all.iter().any(|account| account.names.contains(&name)) {
            return Err(ErrorCode::NameTaken);
        }
        (names.len() < MOST_NAMES)
            .then_some(())
            .ok_or(ErrorCode::NotAllowed)
    }

    /// From now on `name` belongs to the account `id`, which [`Self::can_have`] it. Gives the
    /// name its character is kept under.
    pub fn give(&mut self, id: AccountId, name: &Username) -> io::Result<String> {
        let name = name.key();
        if !self.names(id).contains(&name) {
            self.change(|all| match all.iter_mut().find(|it| it.id == id) {
                Some(account) => account.names.push(name.clone()),
                None => all.push(Account {
                    id,
                    names: vec![name.clone()],
                    tokens: Vec::new(),
                }),
            })?;
        }
        Ok(self.names(id).first().cloned().unwrap_or(name))
    }

    /// A new token for the account `id`, in place of the one the player came with.
    pub fn renew(
        &mut self,
        id: AccountId,
        old: Option<&Secret<Digest>>,
    ) -> io::Result<Secret<Digest>> {
        let mut token = Secret(Digest::default());
        getrandom::fill(&mut token.0).map_err(io::Error::other)?;
        let new = Token {
            hash: digest_of(&token.0),
            ends: since_1970() + SIGNED_IN,
        };
        let old = old.map(|old| digest_of(&old.0));
        self.change(|all| {
            for account in all.iter_mut().filter(|it| it.id == id) {
                account.tokens.retain(|it| Some(it.hash) != old);
                let many = (account.tokens.len() + 1).saturating_sub(MOST_TOKENS);
                account.tokens.drain(..many);
                account.tokens.push(new.clone());
            }
        })?;
        Ok(token)
    }

    /// The player with this token signs out.
    pub fn sign_out(&mut self, token: &Secret<Digest>) -> io::Result<()> {
        let hash = digest_of(&token.0);
        self.change(|all| {
            for account in all {
                account.tokens.retain(|it| it.hash != hash);
            }
        })
    }

    /// The account that has `name` is signed in nowhere any more.
    pub fn sign_out_everywhere(&mut self, name: &str) -> io::Result<()> {
        self.change(|all| {
            for account in all {
                if account.names.iter().any(|it| it == name) {
                    account.tokens.clear();
                }
            }
        })
    }

    /// Changes and keeps them. What cannot be kept is not changed.
    fn change(&mut self, change: impl FnOnce(&mut Vec<Account>)) -> io::Result<()> {
        let mut all = self.all.clone();
        let now = since_1970();
        for account in &mut all {
            account.tokens.retain(|token| token.ends > now);
        }
        change(&mut all);
        if let Some(file) = &self.file {
            let bytes = serde_json::to_vec_pretty(&all)?;
            write_replacing_secret(file, |out| out.write_all(&bytes))?;
        }
        self.all = all;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANNA: AccountId = [1; 32];
    const BEN: AccountId = [2; 32];

    fn name(name: &str) -> Username {
        Username::new(name).unwrap_or_else(|| unreachable!("{name} is a username"))
    }

    /// Calls `test` with a file of its own.
    fn with_file(test: impl FnOnce(PathBuf)) {
        let folder = format!("wanderlands-accounts-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        assert!(std::fs::create_dir_all(&folder).is_ok());
        test(folder.join("accounts.json"));
        _ = std::fs::remove_dir_all(folder);
    }

    // specification/MULTIPLAYER.md, With sign-in.
    #[test]
    fn a_username_belongs_to_the_account_that_first_used_it() {
        let mut accounts = Accounts::default();
        assert_eq!(accounts.give(ANNA, &name("Anna")).ok(), Some("anna".into()));
        // Whatever the player calls themselves, the character stays the same.
        assert_eq!(
            accounts.give(ANNA, &name("Bella")).ok(),
            Some("anna".into())
        );
        for taken in ["ANNA", "bella"] {
            assert_eq!(
                accounts.can_have(BEN, &name(taken)),
                Err(ErrorCode::NameTaken)
            );
            assert_eq!(accounts.can_have(ANNA, &name(taken)), Ok(()));
        }
        assert_eq!(accounts.can_have(BEN, &name("Ben")), Ok(()));
        for number in 0..MOST_NAMES - 2 {
            assert!(accounts.give(ANNA, &name(&format!("more{number}"))).is_ok());
        }
        assert!(accounts.can_have(ANNA, &name("Ben")).is_err(), "too many");
    }

    // PROTOCOL.md, Staying signed in; AGENTS.md rule 33.
    #[test]
    fn a_player_stays_signed_in_by_a_token_of_which_only_the_hash_is_kept() {
        with_file(|file| {
            let kept = || Accounts::kept_in(file.clone()).unwrap_or_default();
            let mut accounts = kept();
            assert!(accounts.give(ANNA, &name("Anna")).is_ok());
            let token = |accounts: &mut Accounts, old| {
                let token = accounts.renew(ANNA, old);
                token.unwrap_or_else(|error| unreachable!("{error}"))
            };
            let first = token(&mut accounts, None);
            let elsewhere = token(&mut accounts, None);
            assert_eq!(kept().signed_in(&first), Some(ANNA));
            let written = std::fs::read(&file).unwrap_or_default();
            let written: Vec<Account> = serde_json::from_slice(&written).unwrap_or_default();
            let tokens = written.iter().flat_map(|account| &account.tokens);
            assert!(tokens.clone().count() == 2 && tokens.clone().all(|it| it.hash != first.0));

            let second = token(&mut accounts, Some(&first));
            assert_eq!(kept().signed_in(&first), None, "it is replaced");
            assert!(accounts.sign_out(&second).is_ok());
            assert_eq!(kept().signed_in(&second), None, "signed out");
            assert_eq!(kept().signed_in(&elsewhere), Some(ANNA));
            assert!(accounts.sign_out_everywhere("anna").is_ok());
            assert_eq!(kept().signed_in(&elsewhere), None, "everywhere");

            let late = token(&mut accounts, None);
            for token in accounts.all.iter_mut().flat_map(|it| &mut it.tokens) {
                token.ends = since_1970();
            }
            assert_eq!(accounts.signed_in(&late), None, "its time is over");
        });
    }

    // AGENTS.md rule 28. Without the accounts anybody could take a username.
    #[test]
    fn a_damaged_file_is_an_error_and_not_empty() {
        let account = |name: &str| {
            let id: AccountId = ANNA;
            serde_json::json!({ "id": id, "names": [name], "tokens": [] })
        };
        let folder = format!("wanderlands-damaged-accounts-{}", std::process::id());
        let file = std::env::temp_dir().join(folder);
        for (written, right) in [
            (serde_json::json!([account("anna")]), true),
            (serde_json::json!([account("Anna")]), false),
            (serde_json::json!([account("anna"), account("anna")]), false),
            (serde_json::json!({}), false),
        ] {
            assert!(std::fs::write(&file, written.to_string()).is_ok());
            assert_eq!(Accounts::kept_in(file.clone()).is_ok(), right, "{written}");
        }
        _ = std::fs::remove_file(file);
    }
}

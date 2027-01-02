//! Signing in to a server through the browser (`PROTOCOL.md`, Sign-in).

pub mod accounts;
pub mod service;

#[cfg(test)]
pub(super) mod mock;

use std::sync::Arc;

use bevy::tasks::{block_on, poll_once};
use tokio::task::JoinHandle;

use super::network::aside;
use crate::protocol::{List, Methods, Secret, SignInCode, SignInMethod, Text, hex_of};
use accounts::Accounts;
use service::{AccountId, Begun, Failed, Service};

/// Where the browser of a player whose game listens at `port` comes back to from a
/// sign-in for the server `server`. Each server has an address of its own, and the service
/// returns the browser only to the one the sign-in was begun with: so no server can pass
/// on the sign-in of another one.
pub(super) fn way_back(port: u16, server: &[u8; 16]) -> String {
    format!("http://127.0.0.1:{port}{}", path_of(server))
}

/// The path of [`way_back`].
pub(super) fn path_of(server: &[u8; 16]) -> String {
    format!("/{}", hex_of(server))
}

/// How the players of a server sign in.
#[derive(Debug)]
pub struct SignIn {
    /// Each has a name of its own.
    pub services: Vec<Arc<Service>>,
    pub accounts: Accounts,
}

impl SignIn {
    /// What a player can choose from.
    pub(super) fn methods(&self) -> Methods {
        let methods = self.services.iter().map(|service| SignInMethod {
            id: service.name.clone(),
            label: service.name.clone(),
        });
        List::new(methods.collect()).unwrap_or_default()
    }

    pub(super) fn service(&self, method: &str) -> Option<&Arc<Service>> {
        let mut services = self.services.iter();
        services.find(|service| service.name.as_str() == method)
    }
}

/// The sign-in of somebody, as their server sees it. What the service is asked is asked
/// beside the game, which does not wait for it.
#[derive(Debug)]
pub(super) enum Signing {
    Begins(Arc<Service>, JoinHandle<Result<Begun, Failed>>),
    /// The player is on the page of the service.
    OnPage(Arc<Service>, Box<Begun>),
    Finishes(JoinHandle<Result<AccountId, Failed>>),
}

/// How a [`Signing`] has gone on.
pub(super) enum Step {
    /// The player has to go to this page.
    Page(Text<2048>),
    /// This is who they are.
    Known(AccountId),
}

/// What `work` has come to, once it has.
fn end_of<T>(work: &mut JoinHandle<Result<T, Failed>>) -> Option<Result<T, Failed>> {
    // It fails by itself only if it panicked.
    block_on(poll_once(work)).map(|end| end.unwrap_or(Err(Failed::Unreachable)))
}

impl Signing {
    /// Somebody whose game listens at `port` wants to sign in to the server `server` with
    /// `service`.
    pub fn begin(service: &Arc<Service>, port: u16, server: [u8; 16]) -> Option<Self> {
        let asked = service.clone();
        let work = aside(move || asked.begin(port, &server)).ok()?;
        Some(Self::Begins(service.clone(), work))
    }

    /// The player is back from the page with `code`. `None` if they were not on it.
    pub fn finish(self, code: Secret<SignInCode>) -> Option<Self> {
        let Self::OnPage(service, begun) = self else {
            return None;
        };
        let work = aside(move || service.finish(*begun, &code)).ok()?;
        Some(Self::Finishes(work))
    }

    /// Whether the service is being asked.
    pub fn is_asking(&self) -> bool {
        !matches!(self, Self::OnPage(..))
    }

    /// How it has gone on since the last look, if it has.
    pub fn go_on(&mut self) -> Option<Result<Step, Failed>> {
        match self {
            Self::OnPage(..) => None,
            Self::Finishes(work) => end_of(work).map(|end| end.map(Step::Known)),
            Self::Begins(service, work) => {
                let service = service.clone();
                let begun = match end_of(work)? {
                    Ok(begun) => begun,
                    Err(failed) => return Some(Err(failed)),
                };
                let page = begun.page.clone();
                *self = Self::OnPage(service, Box::new(begun));
                Some(Ok(Step::Page(page)))
            }
        }
    }
}

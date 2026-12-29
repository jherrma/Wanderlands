//! A question to a server what it is, without joining it (`PROTOCOL.md`, Joining):
//! what the player sees of a world before they join.

use std::io;
use std::path::Path;

use super::address::ServerAddress;
use super::host::own_versions;
use super::link::{GuestLink, Over};
use super::visit::{Server, VisitEnd};
use crate::protocol::{
    ClientMessage, ErrorCode, Hello, Identity, ServerInfo, ServerMessage, State, Versions,
};

/// A question that is on its way. Letting go of it closes the connection.
#[derive(Debug)]
pub struct Query {
    link: GuestLink,
    server: Server,
}

impl Query {
    /// Asks the server at `address`. The servers the game knows are kept in the data
    /// folder `folder`.
    pub fn to(address: &ServerAddress, folder: Option<&Path>) -> io::Result<Self> {
        let (link, server) = Server::connect(address, folder)?;
        let Versions { protocol, game } = own_versions();
        link.send(&ClientMessage::Hello(Hello { protocol, game }));
        Ok(Self { link, server })
    }

    /// What the server says it is, or why nobody can join it; `None` until it has
    /// answered.
    pub fn answer(&mut self) -> Option<Result<ServerInfo, VisitEnd>> {
        Some(match self.link.receive(State::Hello)? {
            Ok(ServerMessage::ServerInfo(info)) if info.identity == Identity::SignIn => {
                Err(VisitEnd::Told(ErrorCode::SignInRequired, String::new()))
            }
            Ok(ServerMessage::ServerInfo(info)) => Ok(info),
            Ok(ServerMessage::Refused(refused)) => Err(VisitEnd::refused(&refused)),
            Ok(ServerMessage::Closing(closing)) => {
                Err(VisitEnd::Told(closing.code, closing.text.as_str().into()))
            }
            Ok(_) | Err(Over::Bad(_)) => Err(VisitEnd::Told(ErrorCode::BadMessage, String::new())),
            Err(Over::Gone) if self.server.is_another() => Err(VisitEnd::OtherServer),
            Err(Over::Gone) => Err(VisitEnd::Unreachable),
        })
    }
}

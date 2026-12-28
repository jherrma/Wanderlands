//! The side of a connection that comes to somebody else's world (`PROTOCOL.md`,
//! States and Joining): it asks to be let in, goes through the steps of joining
//! and tells the player in plain words why it ended.
//!
//! The visit goes on while the resource [`Visit`] is there. Removing it cancels
//! joining, or leaves. What the server's world holds is not asked for yet: the
//! guest is in it, and does not see it.

use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use bevy::prelude::*;

use super::certificate::KnownServers;
use super::host::own_versions;
use super::link::{GuestLink, MOST_WAITING, Over};
use super::network::{Met, connect};
use crate::player::username::Username;
use crate::protocol::{
    ClientMessage, Details, Enter, ErrorCode, Hello, Identity, Leave, LeaveReason, PacksReady,
    Ready, ServerMessage, State, Text, Versions,
};

/// How long joining may take.
const JOIN_LIMIT: Duration = Duration::from_secs(60);

/// A visit to a server, from the wish to join on.
#[derive(Resource, Debug)]
pub struct Visit {
    link: GuestLink,
    state: State,
    username: Username,
    view_distance: u16,
    /// Whether the server has said what it is.
    informed: bool,
    /// How long joining has taken.
    waited: Duration,
    server: Option<Server>,
}

/// Which server it is, if it is on the network.
#[derive(Debug)]
struct Server {
    address: String,
    known: KnownServers,
    /// The fingerprint of the one that is there.
    met: Met,
}

impl Visit {
    /// Asks the server at `address` to let the player in as `username`. The
    /// servers the game knows are kept in the data folder `folder`.
    pub fn to(
        address: SocketAddr,
        username: Username,
        view_distance: u16,
        folder: Option<&Path>,
    ) -> io::Result<Self> {
        let known = KnownServers::kept_in(folder);
        let name = address.to_string();
        let (link, met) = connect(address, known.fingerprint(&name))?;
        let mut visit = Self::over(link, username, view_distance);
        visit.server = Some(Server {
            address: name,
            known,
            met,
        });
        Ok(visit)
    }

    /// Asks the server at the other end of `link`.
    pub(super) fn over(link: GuestLink, username: Username, view_distance: u16) -> Self {
        let Versions { protocol, game } = own_versions();
        link.send(&ClientMessage::Hello(Hello { protocol, game }));
        Self {
            link,
            state: State::Hello,
            username,
            view_distance,
            informed: false,
            waited: Duration::ZERO,
            server: None,
        }
    }

    /// How far joining has got; the player is in the world when it is
    /// [`State::Playing`].
    pub fn state(&self) -> State {
        self.state
    }

    /// Goes on with what the server has sent in the `time` since the last look, up
    /// to the end of the visit.
    fn go_on(&mut self, time: Duration) -> Result<(), VisitEnd> {
        let bad_message = || VisitEnd::Told(ErrorCode::BadMessage, String::new());
        for _ in 0..MOST_WAITING {
            let Some(message) = self.link.receive(self.state) else {
                break;
            };
            let message = message.map_err(|over| self.end_by(over))?;
            match message {
                // It says what it is once, and first.
                ServerMessage::ServerInfo(_) if self.informed => return Err(bad_message()),
                ServerMessage::Admitted(_) if !self.informed => return Err(bad_message()),
                ServerMessage::ServerInfo(info) => {
                    self.informed = true;
                    if info.identity == Identity::SignIn {
                        return Err(VisitEnd::Told(ErrorCode::SignInRequired, String::new()));
                    }
                    if let Some(Server {
                        address,
                        known,
                        met,
                    }) = &mut self.server
                        && let Some(met) = met.get()
                    {
                        known.remember(address, *met);
                    }
                    self.link.send(&ClientMessage::Enter(Enter {
                        username: Text::new(self.username.as_str()).unwrap_or_default(),
                        password: None,
                        view_distance: self.view_distance,
                    }));
                }
                ServerMessage::Refused(refused) => {
                    let details = match refused.details() {
                        Details::Versions(versions) => versions.game.as_str(),
                        Details::Reason(reason) => reason.as_str(),
                        _ => "",
                    };
                    return Err(VisitEnd::Told(refused.code(), details.to_owned()));
                }
                ServerMessage::Closing(closing) => {
                    return Err(VisitEnd::Told(
                        closing.code,
                        closing.text.as_str().to_owned(),
                    ));
                }
                ServerMessage::Admitted(_) => self.state = State::Packs,
                ServerMessage::PackList(list) => {
                    // The game cannot compare packs yet (#1238), so it has none.
                    if let Some(pack) = list.packs.first() {
                        let reason = Some(LeaveReason {
                            code: ErrorCode::PackMissing,
                            pack: Some(pack.id.clone()),
                        });
                        self.link.send(&ClientMessage::Leave(Leave { reason }));
                        // There is nothing to leave any more.
                        self.state = State::Hello;
                        let name = pack.name.as_str().to_owned();
                        return Err(VisitEnd::Told(ErrorCode::PackMissing, name));
                    }
                    self.link.send(&ClientMessage::PacksReady(PacksReady {}));
                    // The land comes in between with #1235.
                    self.link.send(&ClientMessage::Ready(Ready {}));
                    self.state = State::Playing;
                }
                // What is in the world comes later (#1235).
                _ => {}
            }
        }
        self.waited += time;
        if self.state != State::Playing && self.waited > JOIN_LIMIT {
            return Err(VisitEnd::TooSlow);
        }
        Ok(())
    }

    /// Why nothing more comes, when the connection says only `over`.
    fn end_by(&self, over: Over) -> VisitEnd {
        let is_another = |server: &Server| {
            let known = server.known.fingerprint(&server.address);
            known.is_some_and(|known| server.met.get().is_some_and(|met| *met != known))
        };
        match over {
            Over::Bad(_) => VisitEnd::Told(ErrorCode::BadMessage, String::new()),
            Over::Gone if self.server.as_ref().is_some_and(is_another) => VisitEnd::OtherServer,
            Over::Gone if self.informed => VisitEnd::Broken,
            Over::Gone => VisitEnd::Unreachable,
        }
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        if matches!(self.state, State::Packs | State::Joining | State::Playing) {
            self.link
                .send(&ClientMessage::Leave(Leave { reason: None }));
        }
    }
}

/// Why a visit ended that the player did not end.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum VisitEnd {
    /// No server answered.
    Unreachable,
    /// The server that answered is not the one the player knows at that address.
    /// They may agree to it ([`KnownServers::forget`]) and join again.
    OtherServer,
    /// The connection broke.
    Broken,
    /// The server did not let the player in or say no in time.
    TooSlow,
    /// For the reason of this code, with what the server says besides.
    Told(ErrorCode, String),
}

impl VisitEnd {
    /// What the player reads.
    pub fn words(&self) -> String {
        use ErrorCode::*;
        let (code, details) = match self {
            Self::Unreachable => return "The server cannot be reached.".to_owned(),
            Self::OtherServer => {
                return "This is not the server you joined before at this address. Someone may be \
                        posing as it."
                    .to_owned();
            }
            Self::Broken => return "The connection to the server broke.".to_owned(),
            Self::TooSlow => return "The server took too long to answer.".to_owned(),
            Self::Told(code, details) => (code, details),
        };
        let reason = match code {
            Version => {
                let own = own_versions().game;
                return format!(
                    "The server runs another version of the game: {details}. Yours is {}.",
                    own.as_str()
                );
            }
            PackMissing => return format!("The server needs a pack you do not have: {details}."),
            Password => "The password is wrong.",
            SignInRequired => "The server requires signing in, which the game cannot do yet.",
            SignInFailed => "Signing in failed.",
            SignInExpired => "Signing in took too long, or was too long ago.",
            NameInvalid => "The server does not accept your username.",
            NameInUse => "Somebody with your username is in this world already.",
            NameTaken => "Your username belongs to somebody else on this server.",
            Full => "The world is full.",
            NotAllowed => "You are not allowed to join this server.",
            Banned => "You are banned from this server.",
            Kicked => "You were removed from the world.",
            PackFailed => "A pack of the server failed.",
            ContentDiffers => "Your game's content differs from the server's.",
            BadMessage => "The game and the server did not understand each other.",
            TooFast => "Your game asked the server too often. Try again in a minute.",
            TooSlow => "Your connection is too slow for this server.",
            Timeout => "Your game took too long to answer.",
            Stopping => "The server is stopping.",
            HostLeft => "The host left the world.",
            Closed => "The world was closed to the network.",
            Internal => "The server had a problem.",
        };
        if details.is_empty() {
            reason.to_owned()
        } else {
            format!("{reason} The server says: \"{details}\"")
        }
    }
}

/// Goes on with the visit until it ends.
fn follow(
    mut commands: Commands,
    mut visit: ResMut<Visit>,
    time: Res<Time<Real>>,
    mut ended: MessageWriter<VisitEnd>,
) {
    if let Err(end) = visit.go_on(time.delta()) {
        commands.remove_resource::<Visit>();
        ended.write(end);
    }
}

/// Goes on with the [`Visit`], if there is one, and tells how it ended.
pub struct VisitPlugin;

impl Plugin for VisitPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<VisitEnd>()
            .add_systems(Update, follow.run_if(resource_exists::<Visit>));
    }
}

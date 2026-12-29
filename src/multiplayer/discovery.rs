//! Open worlds on the local network (`PROTOCOL.md`, Discovery on the local network): a
//! host tells the network of theirs, and the Multiplayer screen looks for those of
//! others. What an entry says is only a hint; the game asks the server itself before the
//! player sees it.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use bevy::prelude::*;
use mdns_sd::{IfKind, Receiver, ResolvedService, ServiceDaemon, ServiceEvent, ServiceInfo};

use super::address::is_near;
use super::host::Host;
use crate::protocol::{Identity, ServerInfo};
use crate::save::OpenWorld;

/// What a server is called among the services of a network.
const SERVICE: &str = "_wanderlands._udp.local.";
/// The version of what an entry says.
const RECORD: &str = "1";
/// The most worlds that are shown.
const MOST: usize = 64;
/// The most characters of a name in an entry, as each part of one holds 255 bytes.
const LONGEST: usize = 48;
/// How long the game waits at its end until the network was told.
const FAREWELL: Duration = Duration::from_secs(1);

/// What speaks to the network, for as long as it is kept. Then it takes back what it
/// told.
struct Daemon(ServiceDaemon);

impl Daemon {
    fn start() -> Option<Self> {
        // Worlds are open on the older kind of addresses only (`Host::open_to_network`).
        let daemon = ServiceDaemon::new().and_then(|daemon| {
            daemon.disable_interface(IfKind::IPv6)?;
            Ok(daemon)
        });
        let daemon = daemon.inspect_err(|error| warn!("no worlds are found or told of: {error}"));
        daemon.ok().map(Self)
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        _ = self.0.shutdown();
    }
}

/// The entry of the server that says it is `info` and listens at `port`.
fn entry(info: &ServerInfo, port: u16) -> mdns_sd::Result<ServiceInfo> {
    let id: String = info.server.iter().map(|b| format!("{b:02x}")).collect();
    let name = |text: &str| text.chars().take(LONGEST).collect::<String>();
    let says = [
        ("record", RECORD.to_owned()),
        ("protocol", info.protocol.to_string()),
        ("game", info.game.as_str().to_owned()),
        ("id", id.clone()),
        ("world", name(info.world_name.as_str())),
        ("host", name(info.server_name.as_str())),
        ("players", info.players.to_string()),
        ("most", info.most_players.to_string()),
        ("sign_in", (info.identity == Identity::SignIn).to_string()),
        ("password", info.password_needed.to_string()),
    ];
    // The name of the computer is nobody's business.
    let computer = format!("wanderlands-{id}.local.");
    let entry = ServiceInfo::new(SERVICE, &id, &computer, (), port, &says[..])?;
    Ok(entry.enable_addr_auto())
}

/// What the network is told of the open world.
#[derive(Resource, Default)]
struct Announcer {
    daemon: Option<Daemon>,
    said: Option<(ServerInfo, u16)>,
}

/// Tells the network of the world while it is open, and of each change.
fn announce(
    host: Option<Res<Host>>,
    open: Option<Res<OpenWorld>>,
    mut announcer: ResMut<Announcer>,
) {
    let world_name = open.as_ref().map_or("", |open| &open.name);
    let now = host.and_then(|host| Some((host.info(world_name), host.address()?.port())));
    if announcer.said == now {
        return;
    }
    announcer.said = now;
    let Announcer { daemon, said } = &mut *announcer;
    let Some((info, port)) = said else {
        *daemon = None;
        return;
    };
    if daemon.is_none() {
        *daemon = Daemon::start();
    }
    if let Some(Daemon(daemon)) = daemon {
        let told = entry(info, *port).and_then(|entry| daemon.register(entry));
        if let Err(error) = told {
            warn!("the network is not told of the world: {error}");
        }
    }
}

/// The game ends: it takes back what it told the network.
fn end(mut announcer: ResMut<Announcer>) {
    if let Some(Daemon(daemon)) = &announcer.daemon
        && let Ok(done) = daemon.shutdown()
    {
        _ = done.recv_timeout(FAREWELL);
    }
    announcer.daemon = None;
}

/// A world somebody has opened on the local network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub address: SocketAddr,
    /// What it is called, which is not checked yet.
    pub name: String,
}

/// The worlds of the local network, while the game looks for them.
#[derive(Resource, Default)]
pub struct Nearby {
    search: Option<(Daemon, Receiver<ServiceEvent>)>,
    /// By their entries, whose names hold the ids of the servers.
    found: BTreeMap<String, Found>,
}

impl Nearby {
    pub fn start(&mut self) {
        self.search = Daemon::start().and_then(|daemon| {
            let events = daemon.0.browse(SERVICE);
            let events = events.inspect_err(|error| warn!("no worlds are found: {error}"));
            Some((daemon, events.ok()?))
        });
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub fn worlds(&self) -> impl Iterator<Item = &Found> {
        self.found.values()
    }

    fn hear(&mut self, event: ServiceEvent) {
        match event {
            ServiceEvent::ServiceResolved(entry) => match found(&entry) {
                Some(found)
                    if self.found.len() < MOST || self.found.contains_key(&entry.fullname) =>
                {
                    self.found.insert(entry.fullname, found);
                }
                Some(_) => {}
                None => _ = self.found.remove(&entry.fullname),
            },
            ServiceEvent::ServiceRemoved(_, entry) => _ = self.found.remove(&entry),
            _ => {}
        }
    }
}

/// The world that `entry` tells of, if it makes sense.
fn found(entry: &ResolvedService) -> Option<Found> {
    let (says, name) = (&entry.txt_properties, entry.txt_properties.get("world")?);
    if says.get_property_val_str("record") != Some(RECORD) || entry.port == 0 {
        return None;
    }
    let near = entry.get_addresses_v4().into_iter();
    let near = near.filter(|number| is_near(IpAddr::V4(*number)));
    // What only this computer reaches comes last.
    let nearest = near.min_by_key(|number| (number.is_loopback(), *number))?;
    Some(Found {
        address: (nearest, entry.port).into(),
        name: name.val_str().chars().take(LONGEST).collect(),
    })
}

fn listen(mut nearby: ResMut<Nearby>) {
    for _ in 0..MOST {
        let event = nearby
            .search
            .as_ref()
            .and_then(|(_, events)| events.try_recv().ok());
        let Some(event) = event else { break };
        nearby.hear(event);
    }
}

/// Tells the local network of the open world and finds those of others. It is apart from
/// the rest of the network, so that tests speak to nobody.
pub struct DiscoveryPlugin;

impl Plugin for DiscoveryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Announcer>()
            .init_resource::<Nearby>()
            .add_systems(Update, (announce, listen))
            .add_systems(Last, end.run_if(on_message::<AppExit>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Text;
    use std::net::Ipv4Addr;

    fn info() -> ServerInfo {
        let world = "\u{1F33E}".repeat(64);
        ServerInfo {
            protocol: 0,
            game: Text::new("0.1.0").unwrap_or_default(),
            server: [7; 16],
            server_name: Text::new("Anna").unwrap_or_default(),
            world_name: Text::new(&world).unwrap_or_default(),
            players: 1,
            most_players: 8,
            password_needed: false,
            identity: Identity::Username,
            methods: default(),
        }
    }

    /// What a network makes of an entry at `address` that says `says`.
    fn heard(address: &str, port: u16, says: &[(&str, &str)]) -> ServiceEvent {
        let entry = ServiceInfo::new(SERVICE, "x", "x.local.", address, port, says);
        let Ok(entry) = entry else {
            unreachable!("it is an entry");
        };
        ServiceEvent::ServiceResolved(Box::new(entry.as_resolved_service()))
    }

    // PROTOCOL.md, Discovery on the local network: a world is found by its entry until
    // that is withdrawn. A name of 64 characters may be longer than an entry holds.
    #[test]
    fn a_world_is_found_until_its_entry_is_withdrawn() {
        let mut nearby = Nearby::default();
        let entry = entry(&info(), 28473).map(ServiceInfo::as_resolved_service);
        let Ok(mut entry) = entry else {
            unreachable!("every world has an entry");
        };
        for address in ["127.0.0.1", "192.168.1.20", "8.8.8.8"] {
            let address: IpAddr = address.parse().unwrap_or(Ipv4Addr::LOCALHOST.into());
            entry.addresses.insert(address.into());
        }
        let name = entry.fullname.clone();
        nearby.hear(ServiceEvent::ServiceResolved(Box::new(entry)));
        let worlds: Vec<_> = nearby.worlds().cloned().collect();
        let expected = Found {
            address: (Ipv4Addr::new(192, 168, 1, 20), 28473).into(),
            name: "\u{1F33E}".repeat(48),
        };
        assert_eq!(worlds, [expected]);
        nearby.hear(ServiceEvent::ServiceRemoved(SERVICE.to_owned(), name));
        assert_eq!(nearby.worlds().count(), 0);
    }

    // AGENTS.md rules 28 and 35; PROTOCOL.md: everything in an entry is untrusted, and at
    // most 64 are shown.
    #[test]
    fn a_senseless_entry_is_no_world_and_too_many_are_left_out() {
        let good = [("record", "1"), ("world", "Hills")];
        for (address, port, says, found) in [
            ("192.168.1.20", 7, &good[..], 1),
            ("192.168.1.20", 0, &good[..], 0),
            ("8.8.8.8", 7, &good[..], 0),
            ("192.168.1.20", 7, &good[..1], 0),
            ("192.168.1.20", 7, &good[1..], 0),
            ("192.168.1.20", 7, &[("record", "2"), good[1]][..], 0),
        ] {
            let mut nearby = Nearby::default();
            nearby.hear(heard(address, port, says));
            assert_eq!(nearby.worlds().count(), found, "{address}:{port} {says:?}");
        }
        let mut nearby = Nearby::default();
        for at in 0..MOST + 9 {
            let ServiceEvent::ServiceResolved(mut entry) = heard("10.0.0.1", 7, &good) else {
                continue;
            };
            entry.fullname = format!("{at}.{SERVICE}");
            nearby.hear(ServiceEvent::ServiceResolved(entry));
        }
        assert_eq!(nearby.worlds().count(), MOST);
    }
}

//! Where a server is, as a player writes it (`PROTOCOL.md`, Connection).

use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tokio::net::lookup_host;

/// The port of a server whose address names none.
pub const DEFAULT_PORT: u16 = 28473;

/// How an address may begin.
const SCHEME: &str = "wanderlands://";
/// The longest name of a computer, and of a part of it between two dots.
const LONGEST_NAME: usize = 253;
const LONGEST_PART: usize = 63;

/// The address of a server: the name or the number of its computer, and its port.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ServerAddress {
    host: String,
    port: u16,
}

impl ServerAddress {
    /// The address that `typed` is, if it is one.
    pub fn parse(typed: &str) -> Option<Self> {
        let typed = typed.trim().to_ascii_lowercase();
        let typed = typed.strip_prefix(SCHEME).unwrap_or(&typed);
        let (host, port) = if let Some(rest) = typed.strip_prefix('[') {
            let (host, port) = rest.split_once(']')?;
            (host.parse::<Ipv6Addr>().ok()?.to_string(), port)
        } else {
            let (host, port) = typed.split_at(typed.find(':').unwrap_or(typed.len()));
            (is_name(host).then(|| host.to_owned())?, port)
        };
        let port = match port {
            "" => DEFAULT_PORT,
            port => {
                let port = port.strip_prefix(':')?;
                let digits = port.bytes().all(|c| c.is_ascii_digit());
                port.parse().ok().filter(|port| digits && *port != 0)?
            }
        };
        Some(Self { host, port })
    }

    /// The numbers it stands for. Those of the older kind come first, as every
    /// network has them.
    pub(super) async fn look_up(&self) -> io::Result<Vec<SocketAddr>> {
        let mut found: Vec<_> = lookup_host((self.host.as_str(), self.port))
            .await?
            .collect();
        found.sort_by_key(SocketAddr::is_ipv6);
        Ok(found)
    }
}

/// Whether `host` can be the name of a computer.
fn is_name(host: &str) -> bool {
    let allowed = |c: u8| c.is_ascii_alphanumeric() || c == b'-' || c == b'_';
    let is_part =
        |part: &str| (1..=LONGEST_PART).contains(&part.len()) && part.bytes().all(allowed);
    host.len() <= LONGEST_NAME && host.split('.').all(is_part)
}

impl From<SocketAddr> for ServerAddress {
    fn from(address: SocketAddr) -> Self {
        Self {
            host: address.ip().to_string(),
            port: address.port(),
        }
    }
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

/// Whether `address` is within the local network, or this computer.
pub(super) fn is_near(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(it) => it.is_private() || it.is_link_local() || it.is_loopback(),
        IpAddr::V6(it) => it.is_unique_local() || it.is_unicast_link_local() || it.is_loopback(),
    }
}

/// The numbers this computer has on its local networks.
pub fn own_addresses() -> Vec<Ipv4Addr> {
    let all = if_addrs::get_if_addrs().unwrap_or_default().into_iter();
    let mut near: Vec<_> = all
        .filter_map(|own| match own.ip() {
            IpAddr::V4(it) => Some(it).filter(|it| !it.is_loopback() && is_near((*it).into())),
            IpAddr::V6(_) => None,
        })
        .collect();
    // Those that programs on this computer make for themselves are most often of
    // this kind, and few home networks are.
    near.sort_by_key(|it| it.octets()[0] == 172);
    near
}

#[cfg(test)]
mod tests {
    use super::*;

    // PROTOCOL.md, Connection, Address.
    #[test]
    fn an_address_is_a_name_or_a_number_and_maybe_a_port() {
        let port = DEFAULT_PORT;
        for (typed, is) in [
            ("example.org", format!("example.org:{port}")),
            (" Wanderlands://My-PC:7 ", "my-pc:7".to_owned()),
            ("192.168.1.20:65535", "192.168.1.20:65535".to_owned()),
            ("[::1]", format!("[::1]:{port}")),
            ("wanderlands://[FE80:0::2]:80", "[fe80::2]:80".to_owned()),
        ] {
            let address = ServerAddress::parse(typed);
            assert_eq!(address.as_ref().map(ToString::to_string), Some(is.clone()));
            assert_eq!(ServerAddress::parse(&is), address, "it is kept as {is}");
        }
        let long = format!("{}.org", "a".repeat(64));
        for bad in [
            "",
            "http://example.org",
            "wanderlands://",
            "example.org/path",
            "example.org?a=b",
            "me@example.org",
            "me:secret@example.org",
            "example..org",
            "example.org:",
            "example.org:0",
            "example.org:+7",
            "example.org:65536",
            "::1",
            "[::1",
            "[::1]7",
            "[example.org]",
            "exam ple.org",
            "\u{1F600}.org",
            &long,
        ] {
            assert_eq!(ServerAddress::parse(bad), None, "{bad:?}");
        }
    }

    // PROTOCOL.md, Discovery on the local network: a forwarded port opens no world
    // to the internet.
    #[test]
    fn only_addresses_of_the_local_network_are_near() {
        for (address, near) in [
            ("192.168.1.20", true),
            ("10.0.0.7", true),
            ("169.254.3.4", true),
            ("127.0.0.1", true),
            ("fe80::1", true),
            ("fd00::1", true),
            ("8.8.8.8", false),
            ("172.32.0.1", false),
            ("2001:db8::1", false),
        ] {
            let is = address.parse().map(is_near);
            assert_eq!(is, Ok(near), "{address}");
        }
    }
}

//! How a guest's game knows a server again (`PROTOCOL.md`, Connection): the
//! certificate a server makes for itself and keeps, and the certificates a game
//! remembers of the servers it has been to.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::log::warn;
use quinn::ServerConfig;
use ring::digest::{SHA256, digest};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, Error, SignatureScheme};

use super::network::Met;
use crate::protocol::Digest;
use crate::storage::write_replacing;

/// The file of a server's own certificate and secret key in the data folder.
const CERTIFICATE_FILE: &str = "server_certificate.json";
/// The file of the servers this game has been to in the data folder.
const KNOWN_FILE: &str = "known_servers.json";

/// A server's certificate, which it made itself, and the secret key to it.
pub struct Certificate {
    certificate: CertificateDer<'static>,
    key: PrivatePkcs8KeyDer<'static>,
}

impl Certificate {
    /// The certificate kept in the data folder `folder`; a new one, which is kept
    /// there, if there is none or it cannot be read.
    pub fn kept_in(folder: &Path) -> io::Result<Self> {
        let file = folder.join(CERTIFICATE_FILE);
        let kept = std::fs::read(&file).ok();
        let kept = kept.and_then(|bytes| {
            let (certificate, key) = serde_json::from_slice::<(Vec<u8>, Vec<u8>)>(&bytes).ok()?;
            let (certificate, key) = (certificate.into(), key.into());
            Some(Self { certificate, key })
        });
        if let Some(kept) = kept.filter(|kept| kept.config().is_ok()) {
            return Ok(kept);
        }
        let made = Self::new()?;
        let bytes = serde_json::to_vec(&(&*made.certificate, made.key.secret_pkcs8_der()))?;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(file)?.write_all(&bytes)?;
        Ok(made)
    }

    /// A certificate nobody has seen before.
    pub fn new() -> io::Result<Self> {
        // The name is not looked at: a server has no fixed one.
        let made = rcgen::generate_simple_self_signed(vec!["wanderlands".to_owned()])
            .map_err(io::Error::other)?;
        Ok(Self {
            certificate: made.cert.into(),
            key: made.signing_key.serialize_der().into(),
        })
    }

    pub fn fingerprint(&self) -> Digest {
        fingerprint(&self.certificate)
    }

    /// What a server needs to show that it is this one.
    pub(super) fn config(&self) -> io::Result<ServerConfig> {
        let chain = vec![self.certificate.clone()];
        ServerConfig::with_single_cert(chain, self.key.clone_key().into()).map_err(io::Error::other)
    }
}

fn fingerprint(certificate: &CertificateDer) -> Digest {
    let mut print = Digest::default();
    print.copy_from_slice(digest(&SHA256, certificate).as_ref());
    print
}

/// The servers this game has been to, by address, each with the fingerprint of
/// its certificate.
#[derive(Debug, Default)]
pub struct KnownServers {
    /// Where they are kept; without a data folder they are forgotten.
    file: Option<PathBuf>,
    servers: BTreeMap<String, Digest>,
}

impl KnownServers {
    /// The servers kept in the data folder `folder`; none if the file is
    /// missing or cannot be read.
    pub fn kept_in(folder: Option<&Path>) -> Self {
        let file = folder.map(|folder| folder.join(KNOWN_FILE));
        let bytes = file.as_ref().and_then(|file| std::fs::read(file).ok());
        let servers = bytes.map(|bytes| serde_json::from_slice(&bytes));
        let servers = servers.transpose().unwrap_or_else(|error| {
            warn!("the known servers cannot be read and are forgotten: {error}");
            None
        });
        Self {
            file,
            servers: servers.unwrap_or_default(),
        }
    }

    pub fn fingerprint(&self, address: &str) -> Option<Digest> {
        self.servers.get(address).copied()
    }

    /// Remembers the server at `address`.
    pub fn remember(&mut self, address: &str, fingerprint: Digest) {
        if self.servers.insert(address.to_owned(), fingerprint) != Some(fingerprint) {
            self.write();
        }
    }

    /// Forgets the server at `address`: the player agrees to take the one that
    /// is there now for it.
    pub fn forget(&mut self, address: &str) {
        if self.servers.remove(address).is_some() {
            self.write();
        }
    }

    fn write(&self) {
        let Some(file) = &self.file else { return };
        let written = serde_json::to_vec(&self.servers)
            .map_err(io::Error::from)
            .and_then(|bytes| write_replacing(file, |out| out.write_all(&bytes)));
        if let Err(error) = written {
            warn!("the known servers cannot be written: {error}");
        }
    }
}

/// Accepts the server with the fingerprint `known`, or any if none is known,
/// and tells which it `met`.
#[derive(Debug)]
pub(super) struct Recognise {
    pub known: Option<Digest>,
    pub met: Met,
    pub provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Recognise {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let met = *self.met.get_or_init(|| fingerprint(certificate));
        if self.known.is_some_and(|known| known != met) {
            return Err(Error::General("this is another server".to_owned()));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("QUIC has no TLS 1.2".to_owned()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls13_signature(message, certificate, signature, algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        (self.provider.signature_verification_algorithms).supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A data folder of the test's own.
    fn scratch(name: &str) -> PathBuf {
        let folder = format!("wanderlands-certificate-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        _ = std::fs::remove_dir_all(&folder);
        assert!(std::fs::create_dir_all(&folder).is_ok());
        folder
    }

    // PROTOCOL.md, Connection, Server certificate; AGENTS.md rules 28 and 33.
    #[test]
    fn a_server_keeps_its_certificate_and_makes_a_new_one_for_a_damaged_one() {
        let folder = scratch("own");
        let print = || {
            let kept = Certificate::kept_in(&folder).ok()?;
            assert!(kept.config().is_ok(), "a server can use it");
            Some(kept.fingerprint())
        };
        let first = print();
        assert!(first.is_some());
        assert_eq!(print(), first);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file = std::fs::metadata(folder.join(CERTIFICATE_FILE));
            let mode = file.map(|file| file.permissions().mode() & 0o777).ok();
            assert_eq!(mode, Some(0o600), "nobody else reads the key");
        }
        for damaged in ["", "[[1],[2]]"] {
            assert!(std::fs::write(folder.join(CERTIFICATE_FILE), damaged).is_ok());
            let new = print();
            assert!(new.is_some() && new != first, "{damaged:?}");
            assert_eq!(print(), new, "it is kept");
        }
        _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn known_servers_are_kept_and_a_damaged_file_knows_none() {
        let folder = scratch("known");
        let known = || KnownServers::kept_in(Some(&folder)).fingerprint("[::1]:7");
        assert_eq!(known(), None);
        KnownServers::kept_in(Some(&folder)).remember("[::1]:7", [7; 32]);
        assert_eq!(known(), Some([7; 32]));
        KnownServers::kept_in(Some(&folder)).forget("[::1]:7");
        assert_eq!(known(), None);
        assert!(std::fs::write(folder.join(KNOWN_FILE), "{\"[::1]:7\": [7]}").is_ok());
        assert_eq!(known(), None);
        _ = std::fs::remove_dir_all(folder);
    }
}

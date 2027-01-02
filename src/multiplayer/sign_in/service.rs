//! A server as the client of a sign-in service, which speaks OpenID Connect. The browser of
//! the player brings a code, for which the service tells the server itself who they are.
//! Nothing of it reaches the player's game, and the server keeps none of the tokens.

use std::fmt;
use std::io;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use openidconnect::core::{
    CoreAuthenticationFlow, CoreClient, CoreClientAuthMethod, CoreJwsSigningAlgorithm,
    CoreProviderMetadata,
};
use openidconnect::url::{Host, Url};
use openidconnect::{
    AuthType, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet,
    EndpointNotSet, EndpointSet, HttpRequest, HttpResponse, IssuerUrl, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, RequestTokenError, TokenResponse,
};
use ureq::tls::{Certificate, RootCerts, TlsConfig};

use super::way_back;
use crate::protocol::{Digest, Secret, SignInCode, Text, digest_of};

/// How long a service may take for one answer, and how large that may be.
const PATIENCE: Duration = Duration::from_secs(10);
const LARGEST: u64 = 1024 * 1024;
/// How long what a service says of itself is believed, and how long it is not asked again
/// when it did not answer.
const BELIEVED: Duration = Duration::from_secs(10 * 60);
const LEFT_ALONE: Duration = Duration::from_secs(10);

/// What tells an account from all others of all services. Nobody can read from it whose it
/// is.
pub type AccountId = Digest;

/// A sign-in service that the owner of the server chose.
#[derive(Debug)]
pub struct Service {
    /// What the players know it by.
    pub name: Text<64>,
    issuer: IssuerUrl,
    client: ClientId,
    secret: Option<ClientSecret>,
    /// What it says of itself, if it answered, and when it was asked.
    known: Mutex<Option<(Instant, Option<Arc<CoreProviderMetadata>>)>>,
}

/// Why nobody is signed in. The owner of the server reads it; it says nothing of the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    /// The service did not answer, or not as OpenID Connect says.
    Unreachable,
    /// It refused the code, for the reason of this word of OAuth.
    Refused(String),
    /// What it sent does not say who the player is, or not for this sign-in.
    Unproven,
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable => f.write_str("the service gives no answer that can be used"),
            Self::Refused(why) => write!(f, "the service refused the server: {why}"),
            Self::Unproven => f.write_str("the service's answer is not for this sign-in"),
        }
    }
}

/// A sign-in on its way: the player is on the page of the service.
#[derive(Debug)]
pub struct Begun {
    /// The page.
    pub page: Text<2048>,
    metadata: Arc<CoreProviderMetadata>,
    way_back: RedirectUrl,
    verifier: PkceCodeVerifier,
    nonce: Nonce,
}

/// The client that a page, a code and a token are asked of.
type Client = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

impl Service {
    /// The service at the address `issuer`, where the server is registered as `client`. The
    /// error is the setting that is wrong and why.
    pub fn new(
        name: &str,
        issuer: &str,
        client: &str,
        secret: Option<String>,
    ) -> Result<Self, &'static str> {
        let name = Text::new(name).filter(|_| !name.trim().is_empty());
        let issuer = IssuerUrl::new(issuer.to_owned()).ok();
        let issuer = issuer.filter(|it| it.url().host().is_some() && is_private(it.url()));
        if client.is_empty() {
            return Err("client_id: it must not be empty");
        }
        Ok(Self {
            name: name.ok_or("name: it must be a text of 1 to 64 characters")?,
            issuer: issuer.ok_or("issuer: it must be an address that begins with https://")?,
            client: ClientId::new(client.to_owned()),
            secret: secret.map(ClientSecret::new),
            known: Mutex::default(),
        })
    }

    /// Begins the sign-in of a player whose game listens at `port` of their computer, to the
    /// server `server`. It may ask the service and wait for it.
    pub fn begin(&self, port: u16, server: &[u8; 16]) -> Result<Begun, Failed> {
        let metadata = self.metadata().ok_or(Failed::Unreachable)?;
        let way_back = RedirectUrl::new(way_back(port, server)).map_err(|_| Failed::Unreachable)?;
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let client = self.client(&metadata, &way_back);
        let (page, _, nonce) = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .set_pkce_challenge(challenge)
            .url();
        let fits = Text::new(page.as_str()).filter(|_| is_private(&page));
        Ok(Begun {
            page: fits.ok_or(Failed::Unreachable)?,
            metadata,
            way_back,
            verifier,
            nonce,
        })
    }

    /// Asks the service whose `code` it is, which the browser brought back from the page of
    /// `begun`. It waits for the answer.
    pub fn finish(&self, begun: Begun, code: &Secret<SignInCode>) -> Result<AccountId, Failed> {
        let client = self.client(&begun.metadata, &begun.way_back);
        let code = AuthorizationCode::new(code.0.as_str().to_owned());
        let asked = client
            .exchange_code(code)
            .map_err(|_| Failed::Unreachable)?
            .set_pkce_verifier(begun.verifier)
            .request(&fetch);
        let tokens = asked.map_err(|error| match error {
            RequestTokenError::ServerResponse(told) => {
                // It is a word of the service's own if it is none of OAuth.
                let why = told.error().to_string().replace(char::is_control, " ");
                Failed::Refused(why.chars().take(64).collect())
            }
            _ => Failed::Unreachable,
        })?;
        // Only with the keys that the service shows to everybody, so never with a secret
        // that others may know.
        let keys = client.id_token_verifier().set_allowed_algs([
            CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256,
            CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha384,
            CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha512,
            CoreJwsSigningAlgorithm::RsaSsaPssSha256,
            CoreJwsSigningAlgorithm::RsaSsaPssSha384,
            CoreJwsSigningAlgorithm::RsaSsaPssSha512,
            CoreJwsSigningAlgorithm::EcdsaP256Sha256,
            CoreJwsSigningAlgorithm::EcdsaP384Sha384,
            CoreJwsSigningAlgorithm::EdDsa,
        ]);
        let token = tokens.id_token().ok_or(Failed::Unproven)?;
        let claims = token.claims(&keys, &begun.nonce);
        let claims = claims.map_err(|_| Failed::Unproven)?;
        let account = (claims.issuer().as_str(), claims.subject().as_str());
        let account = serde_json::to_vec(&account).map_err(|_| Failed::Unproven)?;
        Ok(digest_of(&account))
    }

    fn client(&self, metadata: &CoreProviderMetadata, way_back: &RedirectUrl) -> Client {
        let (id, secret) = (self.client.clone(), self.secret.clone());
        let client = CoreClient::from_provider_metadata(metadata.clone(), id, secret)
            .set_redirect_uri(way_back.clone());
        let methods = metadata.token_endpoint_auth_methods_supported();
        let takes = |way| methods.is_none_or(|methods| methods.contains(&way));
        if takes(CoreClientAuthMethod::ClientSecretBasic) {
            client
        } else {
            client.set_auth_type(AuthType::RequestBody)
        }
    }

    /// What the service says of itself. Whoever asks meanwhile waits for the same answer.
    fn metadata(&self) -> Option<Arc<CoreProviderMetadata>> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((asked, said)) = &*known {
            let holds = if said.is_some() { BELIEVED } else { LEFT_ALONE };
            if asked.elapsed() < holds {
                return said.clone();
            }
        }
        let said = CoreProviderMetadata::discover(&self.issuer, &fetch);
        let said = said.ok().map(Arc::new);
        *known = Some((Instant::now(), said.clone()));
        said
    }
}

/// Whether nobody on the way can read or change what is sent to `address`: it is encrypted,
/// or does not leave this computer.
pub(super) fn is_private(address: &Url) -> bool {
    let is_here = match address.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(it)) => it.is_loopback(),
        Some(Host::Ipv6(it)) => it.is_loopback(),
        None => false,
    };
    address.scheme() == "https" || (address.scheme() == "http" && is_here)
}

/// Sends the requests of every [`Service`]. It trusts whom the system trusts, and follows
/// no address that an answer names.
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    let trusted = rustls_native_certs::load_native_certs().certs;
    let trusted = trusted
        .iter()
        .map(|it| Certificate::from_der(it).to_owned());
    #[expect(deprecated, reason = "the one of the game's own connections")]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let encryption = TlsConfig::builder()
        .root_certs(RootCerts::Specific(Arc::new(trusted.collect())))
        .unversioned_rustls_crypto_provider(provider)
        .build();
    let config = ureq::Agent::config_builder()
        .tls_config(encryption)
        .timeout_global(Some(PATIENCE))
        .max_redirects(0)
        .http_status_as_error(false)
        .build();
    config.into()
});

fn fetch(request: HttpRequest) -> io::Result<HttpResponse> {
    let address = Url::parse(&request.uri().to_string()).map_err(io::Error::other)?;
    if !is_private(&address) {
        return Err(io::Error::other("the address is not encrypted"));
    }
    let (parts, mut body) = AGENT.run(request).map_err(io::Error::other)?.into_parts();
    let body = body.with_config().limit(LARGEST).read_to_vec();
    Ok(HttpResponse::from_parts(
        parts,
        body.map_err(io::Error::other)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::mock::{Lie, Mock};
    use super::*;

    const SERVER: [u8; 16] = [7; 16];
    const OTHER_SERVER: [u8; 16] = [8; 16];

    fn code(way_back: &str) -> Secret<SignInCode> {
        let way_back = Url::parse(way_back).ok();
        let mut pairs = way_back.iter().flat_map(Url::query_pairs);
        let code = pairs.find_map(|(name, value)| (name == "code").then_some(value));
        Secret(Text::new(&code.unwrap_or_default()).unwrap_or_default())
    }

    fn begun(service: &Service, server: &[u8; 16]) -> Begun {
        let begun = service.begin(4000, server);
        begun.unwrap_or_else(|failed| unreachable!("{failed}"))
    }

    /// Who `player` is for `service`.
    fn signs_in(mock: &Mock, service: &Service, player: &str) -> Result<AccountId, Failed> {
        let begun = begun(service, &SERVER);
        let way_back = mock.sign_in(begun.page.as_str(), player);
        service.finish(begun, &code(&way_back))
    }

    // specification/MULTIPLAYER.md, With sign-in: the account is the player's identity.
    #[test]
    fn a_player_is_known_again_by_their_account_alone() {
        let mock = Mock::start();
        let service = mock.service();
        let anna = signs_in(&mock, &service, "anna");
        assert!(anna.is_ok(), "{anna:?}");
        assert_eq!(signs_in(&mock, &service, "anna"), anna);
        assert_ne!(signs_in(&mock, &service, "ben"), anna);
        let elsewhere = Mock::start();
        let other = signs_in(&elsewhere, &elsewhere.service(), "anna");
        assert!(other.is_ok() && other != anna, "another service");
    }

    // PROTOCOL.md, Sign-in, Data: the smallest scope.
    #[test]
    fn the_page_asks_for_nothing_but_who_the_player_is() {
        let mock = Mock::start();
        let page = begun(&mock.service(), &SERVER).page;
        let page = Url::parse(page.as_str()).ok();
        let scope = page.iter().flat_map(Url::query_pairs);
        let scope = scope.filter(|(name, _)| name == "scope");
        let scope: Vec<_> = scope.map(|(_, value)| value.into_owned()).collect();
        assert_eq!(scope, ["openid"]);
    }

    // PROTOCOL.md, Sign-in: the server believes only a token that the service signed for
    // it and for this sign-in.
    #[test]
    fn a_token_that_is_not_for_this_sign_in_proves_nothing() {
        for lie in Lie::ALL {
            let mock = Mock::start();
            mock.lie(lie);
            let signed_in = signs_in(&mock, &mock.service(), "anna");
            assert_eq!(signed_in, Err(Failed::Unproven), "{lie:?}");
        }
    }

    // PROTOCOL.md, Sign-in, What the steps protect against.
    #[test]
    fn a_code_counts_once_and_only_for_the_sign_in_it_was_given_for() {
        let mock = Mock::start();
        let service = mock.service();
        let refused = |answer: Result<AccountId, Failed>| matches!(answer, Err(Failed::Refused(_)));

        let first = begun(&service, &SERVER);
        let stolen = code(&mock.sign_in(first.page.as_str(), "anna"));
        let of_another = begun(&service, &SERVER);
        assert!(refused(service.finish(of_another, &stolen)), "stolen");

        let first = begun(&service, &SERVER);
        let once = code(&mock.sign_in(first.page.as_str(), "anna"));
        assert!(service.finish(first, &once).is_ok());
        let again = begun(&service, &SERVER);
        assert!(refused(service.finish(again, &once)), "used twice");

        // A bad server begins a sign-in here and sends the player to its page, but with the
        // way back to itself, or their game would not take the code.
        let here = begun(&service, &SERVER);
        let (own, bad) = (way_back(4000, &SERVER), way_back(4000, &OTHER_SERVER));
        let encoded = |address: &str| address.replace(':', "%3A").replace('/', "%2F");
        let page = here.page.as_str();
        let changed = page.replace(&encoded(&own), &encoded(&bad));
        assert_ne!(changed, page);
        let passed_on = code(&mock.sign_in(&changed, "anna"));
        assert!(refused(service.finish(here, &passed_on)), "passed on");
    }

    // AGENTS.md rules 28 and 35.
    #[test]
    fn a_service_that_is_not_there_or_talks_nonsense_lets_nobody_in() {
        let mock = Mock::start();
        mock.talk_nonsense();
        let begun = mock.service().begin(4000, &SERVER);
        assert_eq!(begun.err(), Some(Failed::Unreachable));
        for issuer in ["http://example.org", "ftp://example.org", "example.org", ""] {
            assert!(Service::new("a", issuer, "b", None).is_err(), "{issuer}");
        }
    }
}

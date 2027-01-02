//! A sign-in service on this computer for tests, and the browser of a player on its page.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use openidconnect::core::{
    CoreEdDsaPrivateSigningKey, CoreIdToken, CoreIdTokenClaims, CoreJsonWebKeySet,
    CoreJwsSigningAlgorithm,
};
use openidconnect::url::{Url, form_urlencoded};
use openidconnect::{
    Audience, EmptyAdditionalClaims, IssuerUrl, JsonWebKeyId, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, PrivateSigningKey, StandardClaims, SubjectIdentifier,
};
use serde_json::json;

use super::service::Service;

const CLIENT: &str = "wanderlands-server";
/// It is nobody's: only this service knows it.
const SECRET: &str = "only for tests";

/// What is wrong with the tokens of a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lie {
    /// They are signed with a key that is not its own.
    Key,
    /// They are of another sign-in, service or client.
    Nonce,
    Issuer,
    Audience,
    /// Their time is over.
    Expired,
}

impl Lie {
    pub const ALL: [Self; 5] = [
        Self::Key,
        Self::Nonce,
        Self::Issuer,
        Self::Audience,
        Self::Expired,
    ];
}

/// What a code was given for.
struct Given {
    player: String,
    way_back: String,
    challenge: String,
    nonce: String,
}

struct State {
    key: CoreEdDsaPrivateSigningKey,
    codes: HashMap<String, Given>,
    count: u32,
    lie: Option<Lie>,
    nonsense: bool,
}

/// The service. It answers until the tests end.
pub struct Mock {
    address: String,
    state: Arc<Mutex<State>>,
}

fn key() -> CoreEdDsaPrivateSigningKey {
    let pem = rcgen::KeyPair::generate_for(&rcgen::PKCS_ED25519).map(|key| key.serialize_pem());
    let id = Some(JsonWebKeyId::new("first".to_owned()));
    let key = CoreEdDsaPrivateSigningKey::from_ed25519_pem(&pem.unwrap_or_default(), id);
    key.unwrap_or_else(|error| unreachable!("{error}"))
}

fn pairs(text: &[u8]) -> BTreeMap<String, String> {
    form_urlencoded::parse(text).into_owned().collect()
}

impl Mock {
    pub fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0));
        let listener = listener.unwrap_or_else(|error| unreachable!("{error}"));
        let port = listener.local_addr().map_or(0, |address| address.port());
        let address = format!("http://127.0.0.1:{port}");
        let state = Arc::new(Mutex::new(State {
            key: key(),
            codes: HashMap::new(),
            count: 0,
            lie: None,
            nonsense: false,
        }));
        let mock = Self {
            address: address.clone(),
            state: state.clone(),
        };
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                _ = answer(stream, &address, &state);
            }
        });
        mock
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// It as the owner of a server would name it.
    pub fn service(&self) -> Service {
        let service = Service::new("Mock", &self.address, CLIENT, Some(SECRET.to_owned()));
        service.unwrap_or_else(|problem| unreachable!("{problem}"))
    }

    pub fn lie(&self, lie: Lie) {
        self.state().lie = Some(lie);
    }

    pub fn talk_nonsense(&self) {
        self.state().nonsense = true;
    }

    /// `player` signs in on `page`. Gives the address the browser is sent to.
    pub fn sign_in(&self, page: &str, player: &str) -> String {
        assert!(page.starts_with(&self.address), "its own page");
        let page = Url::parse(page).ok();
        let mut asked = pairs(page.as_ref().and_then(Url::query).unwrap_or("").as_bytes());
        let mut take = |name| asked.remove(name).unwrap_or_default();
        assert_eq!(take("client_id"), CLIENT);
        assert_eq!(take("response_type"), "code");
        assert_eq!(take("code_challenge_method"), "S256");
        let (way_back, state) = (take("redirect_uri"), take("state"));
        let given = Given {
            player: player.to_owned(),
            way_back: way_back.clone(),
            challenge: take("code_challenge"),
            nonce: take("nonce"),
        };
        let mut service = self.state();
        service.count += 1;
        let code = format!("code {}", service.count);
        service.codes.insert(code.clone(), given);
        let back = [("code", code.as_str()), ("state", &state)];
        Url::parse_with_params(&way_back, back).map_or_else(|_| String::new(), String::from)
    }
}

/// Answers the one request of `stream`.
fn answer(stream: TcpStream, address: &str, state: &Mutex<State>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut from = BufReader::new(&stream);
    let mut first = String::new();
    from.read_line(&mut first)?;
    let (mut length, mut is_client) = (0, false);
    loop {
        let mut line = String::new();
        from.read_line(&mut line)?;
        let Some((name, value)) = line.trim().split_once(": ") else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            // That the client knows the secret is between it and the library.
            "authorization" => is_client = value.starts_with("Basic "),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body)?;

    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    let path = first.split(' ').nth(1).unwrap_or_default();
    let (status, said) = match path {
        _ if state.nonsense => (200, json!({ "issuer": 7 })),
        "/.well-known/openid-configuration" => (200, about(address)),
        "/keys" => {
            let keys = CoreJsonWebKeySet::new(vec![state.key.as_verification_key()]);
            (200, json!(keys))
        }
        "/token" if is_client => match state.token(address, pairs(&body)) {
            Some(token) => (200, token),
            None => (400, json!({ "error": "invalid_grant" })),
        },
        _ => (401, json!({ "error": "invalid_client" })),
    };
    let said = said.to_string();
    let length = said.len();
    write!(
        &stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\
         Connection: close\r\n\r\n{said}"
    )
}

fn about(address: &str) -> serde_json::Value {
    json!({
        "issuer": address,
        "authorization_endpoint": format!("{address}/authorize"),
        "token_endpoint": format!("{address}/token"),
        "jwks_uri": format!("{address}/keys"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["EdDSA"],
    })
}

impl State {
    /// The answer to somebody who brings a code, if all is right with it.
    fn token(
        &mut self,
        address: &str,
        asked: BTreeMap<String, String>,
    ) -> Option<serde_json::Value> {
        let given = self.codes.remove(asked.get("code")?)?;
        let verifier = PkceCodeVerifier::new(asked.get("code_verifier")?.clone());
        let challenge = PkceCodeChallenge::from_code_verifier_sha256(&verifier);
        if challenge.as_str() != given.challenge || asked.get("redirect_uri")? != &given.way_back {
            return None;
        }
        let lies = |lie| self.lie == Some(lie);
        let or = |lie, truth: &str, other: &str| if lies(lie) { other } else { truth }.to_owned();
        let issuer = IssuerUrl::new(or(Lie::Issuer, address, "http://127.0.0.1:1")).ok()?;
        let now = chrono::Utc::now();
        let lasts = chrono::Duration::minutes(if lies(Lie::Expired) { -5 } else { 5 });
        let claims = CoreIdTokenClaims::new(
            issuer,
            vec![Audience::new(or(Lie::Audience, CLIENT, "another"))],
            now + lasts,
            now,
            StandardClaims::new(SubjectIdentifier::new(given.player)),
            EmptyAdditionalClaims {},
        )
        .set_nonce(Some(Nonce::new(or(Lie::Nonce, &given.nonce, "another"))));
        let other = lies(Lie::Key).then(key);
        let key = other.as_ref().unwrap_or(&self.key);
        let token =
            CoreIdToken::new(claims, key, CoreJwsSigningAlgorithm::EdDsa, None, None).ok()?;
        Some(json!({ "access_token": "unused", "token_type": "bearer", "id_token": token }))
    }
}

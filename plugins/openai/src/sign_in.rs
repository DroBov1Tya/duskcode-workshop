//! Signing in with a ChatGPT account, the way OpenAI offers it to open-source and local
//! apps: the browser asks the user, OpenAI issues this install a client ID of its own,
//! and requests then run on the user's plan. There is no API key and no client secret.
//!
//! What is kept is one record: the issued client ID, the host ID of this install and the
//! tokens. duskcode keeps it in the system keychain and hands it to each call; the refresh
//! token rotates, so a call that renews the tokens answers with the new record.

use std::{
    io::Read,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{
    Url,
    blocking::{Client, Response},
};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{signed_out, unavailable};

const ISSUER: &str = "https://auth.openai.com";
const AUTHORIZE: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const KEYS: &str = "https://auth.openai.com/.well-known/jwks.json";
/// The API the tokens are for.
pub const RESOURCE: &str = "https://api.openai.com/v1";
const SCOPE: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// Without this scope the account is known but its plan may not be used.
const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";
/// The client ID of a first sign-in; OpenAI answers it with the one it issues.
const FIRST_CLIENT: &str = "dynamic_agent_client";
const APP_NAME: &str = "duskcode";
/// Two requests must fit in the 45 seconds a call has.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_ANSWER_BYTES: usize = 256 * 1024;
/// A token this close to its end is renewed before it is used.
const RENEW_BEFORE: i64 = 120;
/// Refresh answers that mean the refresh token is of no use any more.
const SIGNED_OUT: [&str; 6] = [
    "invalid_grant",
    "invalid_refresh_token",
    "token_expired",
    "refresh_token_expired",
    "refresh_token_invalidated",
    "refresh_token_reused",
];

/// What a sign-in leaves, kept by duskcode where a provider's API key is kept. The field
/// names are those the core wrote before this plugin, so its records still read. It has
/// no `Debug`: nothing may print the tokens.
#[derive(Clone, Serialize, Deserialize)]
pub struct Credential {
    pub client_id: String,
    /// Names this install to OpenAI; made once and sent with every sign-in.
    pub host_id: String,
    /// The account, as OpenAI names it.
    pub subject: String,
    pub email: Option<String>,
    pub access_token: String,
    refresh_token: String,
    /// Unix seconds.
    pub expires_at: i64,
    saved_at: i64,
}

impl Credential {
    pub fn read(record: &str) -> Result<Self> {
        serde_json::from_str(record)
            .map_err(|_| signed_out("the ChatGPT sign-in record is damaged; sign in again"))
    }

    pub fn record(&self) -> String {
        serde_json::to_string(self).expect("a credential is plain text fields")
    }

    /// The token is about to end and is renewed before it is used.
    pub fn stale(&self) -> bool {
        self.expires_at.saturating_sub(now()) < RENEW_BEFORE
    }
}

/// What a sign-in must remember between the page and the browser's return. duskcode
/// hands it back unchanged, as `pending`.
#[derive(Serialize, Deserialize)]
struct Pending {
    state: String,
    nonce: String,
    verifier: String,
    redirect_uri: String,
    host_id: String,
}

/// The page to open in the browser.
pub struct Started {
    pub url: Url,
    pub state: String,
    pub pending: String,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
    id_token: Option<String>,
    expires_in: Option<i64>,
    scope: Option<String>,
}

#[derive(Deserialize)]
struct Refused {
    error: Option<serde_json::Value>,
}

/// The one client every request goes out with: rustls, no redirects followed, and the
/// broker from `HTTPS_PROXY`, which reqwest reads by itself.
pub fn client() -> Result<Client> {
    Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .build()
        .context("cannot set up HTTPS")
}

/// A request that got no answer: the network may be back in a moment.
pub fn unsent(_: reqwest::Error) -> anyhow::Error {
    unavailable("OpenAI did not answer")
}

/// The page to open in the browser, which comes back to `redirect`. With `earlier`, the
/// same client and host sign in again.
pub fn sign_in(earlier: Option<&Credential>, redirect: &str) -> Result<Started> {
    Url::parse(redirect).context("the redirect address is not a URL")?;
    let (state, nonce, verifier) = (random()?, random()?, random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let host_id = match earlier {
        Some(earlier) => earlier.host_id.clone(),
        None => format!("urn:uuid:{}", uuid::Uuid::new_v4()),
    };
    let client_id = earlier.map_or(FIRST_CLIENT, |earlier| earlier.client_id.as_str());
    let mut page = Url::parse(AUTHORIZE)?;
    {
        let mut query = page.query_pairs_mut();
        query
            .append_pair("response_type", "code")
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", redirect)
            .append_pair("scope", SCOPE)
            .append_pair("resource", RESOURCE)
            .append_pair("state", &state)
            .append_pair("nonce", &nonce)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge)
            .append_pair("ext_agent_host_id", &host_id);
        if earlier.is_none() {
            query.append_pair("agent_name_hint", APP_NAME);
        }
    }
    let pending = Pending {
        state: state.clone(),
        nonce,
        verifier,
        redirect_uri: redirect.to_owned(),
        host_id,
    };
    let pending = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&pending)?);
    Ok(Started {
        url: page,
        state,
        pending,
    })
}

/// The record to keep, from the address the browser came back to.
pub fn finish(
    http: &Client,
    earlier: Option<&Credential>,
    callback: &str,
    pending: &str,
) -> Result<Credential> {
    let pending: Pending = URL_SAFE_NO_PAD
        .decode(pending)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .context("the sign-in in progress cannot be read; start it again")?;
    let callback = Url::parse(callback).context("the browser came back to no URL")?;
    let value = |name: &str| {
        callback
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    ensure!(
        value("state").as_deref() == Some(pending.state.as_str()),
        "the browser came back from another sign-in"
    );
    if let Some(error) = value("error") {
        // A code, not prose: what else the server wrote could carry anything.
        let error: String = error
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(60)
            .collect();
        bail!("the server refused the sign-in ({error})");
    }
    let code = value("code").context("the sign-in came back without a code")?;
    let client_id = issued_client(earlier, value("client_id"))?;
    let tokens = ask_tokens(
        http,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client_id),
            ("code", &code),
            ("code_verifier", &pending.verifier),
            ("redirect_uri", &pending.redirect_uri),
            ("resource", RESOURCE),
        ],
    )?;
    let id_token = tokens
        .id_token
        .as_deref()
        .context("the sign-in gave no identity")?;
    let identity = verified(http, id_token, &client_id, &pending.nonce)?;
    if let Some(earlier) = earlier {
        ensure!(
            earlier.subject == identity.sub,
            "this is another ChatGPT account; remove the provider to change accounts"
        );
    }
    ensure!(
        granted(tokens.scope.as_deref()),
        "the account signed in, but use of its ChatGPT plan was not allowed"
    );
    Ok(Credential {
        client_id,
        host_id: pending.host_id,
        subject: identity.sub,
        email: identity.email,
        access_token: tokens.access_token,
        refresh_token: tokens
            .refresh_token
            .context("the sign-in gave no refresh token")?,
        expires_at: expiry(tokens.expires_in),
        saved_at: now(),
    })
}

/// The client ID to go on with. A first sign-in must be answered with an issued one; a
/// later one may repeat its own and nothing else.
fn issued_client(earlier: Option<&Credential>, answered: Option<String>) -> Result<String> {
    match (earlier, answered) {
        (None, Some(issued)) if issued != FIRST_CLIENT && !issued.is_empty() => Ok(issued),
        (None, _) => bail!("the sign-in did not issue a client ID"),
        (Some(earlier), Some(other)) if other != earlier.client_id => {
            bail!("the sign-in answered for another client")
        }
        (Some(earlier), _) => Ok(earlier.client_id.clone()),
    }
}

/// When a token ends, from the seconds the server gave: an hour when it gave none, and
/// never an absurd span.
fn expiry(expires_in: Option<i64>) -> i64 {
    now() + expires_in.unwrap_or(3600).clamp(0, 30 * 24 * 3600)
}

fn granted(scope: Option<&str>) -> bool {
    scope.is_some_and(|scope| scope.split_whitespace().any(|one| one == PLAN_SCOPE))
}

/// New tokens for `credential`. The refresh token it held is spent: the record this
/// gives is the only one that works from now on.
pub fn refresh(http: &Client, credential: &Credential) -> Result<Credential> {
    let tokens = ask_tokens(
        http,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", &credential.client_id),
            ("refresh_token", &credential.refresh_token),
            ("resource", RESOURCE),
        ],
    )?;
    Ok(Credential {
        access_token: tokens.access_token,
        // It rotates; an answer without one keeps the old.
        refresh_token: tokens
            .refresh_token
            .unwrap_or_else(|| credential.refresh_token.clone()),
        expires_at: expiry(tokens.expires_in),
        // Later than the record it came from even within one second, or after the
        // clock stepped back.
        saved_at: now().max(credential.saved_at + 1),
        ..credential.clone()
    })
}

/// Asks the token endpoint. Its answers can echo what was sent, so an error names only
/// the code.
fn ask_tokens(http: &Client, form: &[(&str, &str)]) -> Result<Tokens> {
    // The query of a URL is the same encoding as a form's body.
    let encoded = Url::parse_with_params("http://form.invalid/", form)?
        .query()
        .unwrap_or_default()
        .to_owned();
    let response = http
        .post(TOKEN)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(encoded)
        .send()
        .map_err(unsent)?;
    let status = response.status();
    let body = limited(response, MAX_ANSWER_BYTES)?;
    if status.is_success() {
        return serde_json::from_slice(&body)
            .map_err(|_| anyhow!("the ChatGPT sign-in server gave an answer that is not tokens"));
    }
    let code = serde_json::from_slice::<Refused>(&body)
        .ok()
        .and_then(|refused| refused.error)
        .and_then(|error| match error {
            serde_json::Value::String(code) => Some(code),
            other => other.get("code")?.as_str().map(str::to_owned),
        })
        .unwrap_or_default();
    if SIGNED_OUT.contains(&code.as_str()) {
        bail!(signed_out("the ChatGPT sign-in has ended; sign in again"));
    }
    let code: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(60)
        .collect();
    if status.is_server_error() || status.as_u16() == 429 {
        bail!(unavailable(format!(
            "the ChatGPT sign-in server is busy ({status} {code})"
        )));
    }
    bail!("the ChatGPT sign-in server refused ({status} {code})")
}

/// A body of at most `limit` bytes; a longer one is not an answer of this server.
pub fn limited(response: Response, limit: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    response
        .take(limit as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|_| unavailable("OpenAI's answer was cut off"))?;
    ensure!(body.len() <= limit, "OpenAI's answer is too long");
    Ok(body)
}

#[derive(Deserialize)]
struct Identity {
    iss: String,
    aud: Audience,
    /// The party the token was issued to; stated when there are several audiences.
    azp: Option<String>,
    exp: i64,
    nonce: Option<String>,
    sub: String,
    email: Option<String>,
}

/// OpenID Connect Core 3.1.3.7: the client is one of the audiences, and the authorized
/// party, when one is stated, is the client.
fn for_client(aud: &Audience, azp: Option<&str>, client_id: &str) -> bool {
    let among = match aud {
        Audience::One(one) => one == client_id,
        Audience::Many(many) => many.iter().any(|one| one == client_id),
    };
    among && azp.is_none_or(|azp| azp == client_id)
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize)]
struct TokenHead {
    alg: String,
    kid: Option<String>,
}

#[derive(Deserialize)]
struct KeySet {
    keys: Vec<Key>,
}

#[derive(Deserialize)]
struct Key {
    kty: String,
    kid: Option<String>,
    n: Option<String>,
    e: Option<String>,
}

/// The identity an ID token states, once its signature is OpenAI's and it was made for
/// this client, this sign-in and this moment.
fn verified(http: &Client, token: &str, client_id: &str, nonce: &str) -> Result<Identity> {
    let response = http
        .get(KEYS)
        .send()
        .map_err(|_| unavailable("cannot fetch the keys the sign-in is checked with"))?;
    ensure!(
        response.status().is_success(),
        "the keys the sign-in is checked with were refused"
    );
    let keys: KeySet = serde_json::from_slice(&limited(response, MAX_ANSWER_BYTES)?)
        .map_err(|_| anyhow!("the keys the sign-in is checked with are not keys"))?;
    check_identity(token, &keys, client_id, nonce, now())
}

fn check_identity(
    token: &str,
    keys: &KeySet,
    client_id: &str,
    nonce: &str,
    now: i64,
) -> Result<Identity> {
    let unsigned = || anyhow!("the sign-in's identity is not a signed token");
    let mut parts = token.split('.');
    let (Some(head), Some(body), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(unsigned());
    };
    let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).map_err(|_| unsigned());
    let stated: TokenHead = serde_json::from_slice(&decode(head)?).map_err(|_| unsigned())?;
    // One algorithm, named here: the token does not choose how it is checked.
    ensure!(
        stated.alg == "RS256",
        "the sign-in's identity is signed in an unexpected way"
    );
    let key = keys
        .keys
        .iter()
        .find(|key| key.kty == "RSA" && key.kid.is_some() && key.kid == stated.kid)
        .context("the sign-in's identity is signed with an unknown key")?;
    let (n, e) = (
        decode(key.n.as_deref().unwrap_or_default())?,
        decode(key.e.as_deref().unwrap_or_default())?,
    );
    let signed = &token[..head.len() + 1 + body.len()];
    RsaPublicKeyComponents { n: &n, e: &e }
        .verify(
            &RSA_PKCS1_2048_8192_SHA256,
            signed.as_bytes(),
            &decode(signature)?,
        )
        .map_err(|_| anyhow!("the sign-in's identity has a wrong signature"))?;
    let identity: Identity = serde_json::from_slice(&decode(body)?).map_err(|_| unsigned())?;
    ensure!(
        identity.iss == ISSUER,
        "the sign-in's identity was made by someone other than OpenAI"
    );
    if !for_client(&identity.aud, identity.azp.as_deref(), client_id) {
        // Client IDs name an app's registration, not a person; they say what went wrong.
        // Standard error goes to duskcode's debug log.
        eprintln!(
            "the ChatGPT sign-in's identity is for another client: expected {client_id}, aud {:?}, azp {:?}",
            identity.aud, identity.azp
        );
        bail!("the sign-in's identity was made for another app");
    }
    ensure!(identity.exp > now, "the sign-in's identity has expired");
    ensure!(
        identity.nonce.as_deref() == Some(nonce),
        "the sign-in's identity belongs to another sign-in"
    );
    ensure!(
        !identity.sub.is_empty(),
        "the sign-in's identity names nobody"
    );
    Ok(identity)
}

/// 32 bytes from the system, as text for a URL.
fn random() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| anyhow!("the system gave no random bytes"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn part(json: &str) -> String {
        URL_SAFE_NO_PAD.encode(json)
    }

    fn keys() -> KeySet {
        KeySet {
            keys: vec![Key {
                kty: "RSA".into(),
                kid: Some("k1".into()),
                n: Some(part("not a real modulus")),
                e: Some("AQAB".into()),
            }],
        }
    }

    /// The checks that stand before the signature: a token cannot pick its algorithm or
    /// an unknown key, and a forged signature is refused.
    #[test]
    fn an_identity_that_is_not_openais_is_refused() {
        let body = part(r#"{"iss":"https://auth.openai.com","aud":"c","exp":9,"sub":"u"}"#);
        let token = |head: &str| format!("{}.{body}.{}", part(head), part("sig"));
        let refused = |token: String| check_identity(&token, &keys(), "c", "n", 0).is_err();
        assert!(refused(token(r#"{"alg":"none","kid":"k1"}"#)));
        assert!(refused(token(r#"{"alg":"HS256","kid":"k1"}"#)));
        assert!(refused(token(r#"{"alg":"RS256","kid":"other"}"#)));
        assert!(refused(token(r#"{"alg":"RS256"}"#)));
        assert!(refused(token(r#"{"alg":"RS256","kid":"k1"}"#)));
        assert!(refused("a.b".into()));
        assert!(refused("a.b.c.d".into()));
    }

    #[test]
    fn an_identity_is_for_this_client_only() {
        let many = |list: &[&str]| Audience::Many(list.iter().map(|one| one.to_string()).collect());
        assert!(for_client(&Audience::One("c".into()), None, "c"));
        assert!(for_client(&many(&["c", "api"]), None, "c"));
        assert!(for_client(&many(&["c", "api"]), Some("c"), "c"));
        assert!(!for_client(&Audience::One("other".into()), None, "c"));
        assert!(!for_client(&many(&["other", "api"]), None, "c"));
        assert!(!for_client(&many(&["c", "api"]), Some("other"), "c"));
        assert!(!for_client(&Audience::One("c".into()), Some("other"), "c"));
    }

    pub fn credential(expires_at: i64, access_token: &str) -> Credential {
        Credential {
            client_id: "oaiapp_1".into(),
            host_id: "urn:uuid:x".into(),
            subject: "u".into(),
            email: None,
            access_token: access_token.into(),
            refresh_token: "r".into(),
            expires_at,
            saved_at: 0,
        }
    }

    #[test]
    fn a_first_sign_in_needs_an_issued_client_and_a_later_one_keeps_its_own() {
        let earlier = credential(0, "a");
        assert!(issued_client(None, None).is_err());
        assert!(issued_client(None, Some(FIRST_CLIENT.into())).is_err());
        assert_eq!(
            issued_client(None, Some("oaiapp_2".into())).unwrap(),
            "oaiapp_2"
        );
        assert_eq!(issued_client(Some(&earlier), None).unwrap(), "oaiapp_1");
        assert!(issued_client(Some(&earlier), Some("oaiapp_2".into())).is_err());
        assert!(granted(Some("openid chatgpt.tokens.use.direct")));
        assert!(!granted(Some("openid email")));
        assert!(!granted(None));
    }

    /// A record the core wrote before this plugin reads, and is written back the same.
    #[test]
    fn a_record_of_the_core_reads_unchanged() {
        let record = r#"{"client_id":"oaiapp_1","host_id":"urn:uuid:x","subject":"u","email":"a@b.c","access_token":"t","refresh_token":"r","expires_at":5,"saved_at":4}"#;
        assert_eq!(Credential::read(record).unwrap().record(), record);
        assert!(Credential::read("{}").is_err());
    }

    /// The page asks for this app by name on a first sign-in, and what the browser
    /// brings back is checked against the sign-in it started.
    #[test]
    fn a_sign_in_page_and_its_return() {
        let redirect = "http://127.0.0.1:53682/auth/callback";
        let started = sign_in(None, redirect).unwrap();
        assert_eq!(started.url.origin().ascii_serialization(), ISSUER);
        let query: Vec<(String, String)> = started.url.query_pairs().into_owned().collect();
        let field = |name: &str| {
            query
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(field("client_id"), Some(FIRST_CLIENT));
        assert_eq!(field("agent_name_hint"), Some(APP_NAME));
        assert_eq!(field("redirect_uri"), Some(redirect));
        assert_eq!(field("state"), Some(started.state.as_str()));
        assert!(field("ext_agent_host_id").unwrap().starts_with("urn:uuid:"));

        let again = sign_in(Some(&credential(0, "a")), redirect).unwrap();
        let query: Vec<(String, String)> = again.url.query_pairs().into_owned().collect();
        assert!(query.contains(&("client_id".into(), "oaiapp_1".into())));
        assert!(query.contains(&("ext_agent_host_id".into(), "urn:uuid:x".into())));
        assert!(!query.iter().any(|(key, _)| key == "agent_name_hint"));

        let http = client().unwrap();
        let back = |query: &str| {
            finish(
                &http,
                None,
                &format!("{redirect}?{query}"),
                &started.pending,
            )
        };
        let other = back("code=c&state=other").err().unwrap();
        assert!(other.to_string().contains("another sign-in"));
        let state = &started.state;
        let denied = back(&format!("error=access_denied&state={state}"))
            .err()
            .unwrap();
        assert!(denied.to_string().contains("access_denied"));
        let unissued = back(&format!("code=c&state={state}")).err().unwrap();
        assert!(unissued.to_string().contains("client ID"));
        assert!(finish(&http, None, redirect, "not pending").is_err());
    }
}

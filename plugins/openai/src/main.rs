//! The OpenAI provider plugin: serves duskcode's `provider` contract, version 1. duskcode
//! starts it once per call, writes one `call` line and reads one `result` line back; it
//! makes the model requests itself. The program runs the ChatGPT sign-in and hands over
//! the headers, the models and the plan's usage. The API-key kind needs no call at all.

mod catalogue;
mod sign_in;

use std::{
    fmt,
    io::{BufRead, Write},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};

use sign_in::Credential;

/// The kind that is signed in to; the other kind of the manifest takes a key.
const SIGNED_IN_KIND: &str = "chatgpt";
/// What the settings show of an account.
const MAX_ACCOUNT: usize = 100;

/// A failure the core reads by its kind; any other error is `failed`.
#[derive(Debug)]
pub struct Failure {
    kind: &'static str,
    message: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Failure {}

/// The sign-in has ended; the provider shows "sign in again".
pub fn signed_out(message: impl Into<String>) -> anyhow::Error {
    Failure {
        kind: "signed_out",
        message: message.into(),
    }
    .into()
}

/// The service did not answer; the core tries again later.
pub fn unavailable(message: impl Into<String>) -> anyhow::Error {
    Failure {
        kind: "unavailable",
        message: message.into(),
    }
    .into()
}

fn unsupported(message: impl Into<String>) -> anyhow::Error {
    Failure {
        kind: "unsupported",
        message: message.into(),
    }
    .into()
}

#[derive(Deserialize)]
struct Call {
    #[serde(rename = "type")]
    line: String,
    contract: String,
    version: u64,
    op: String,
    #[serde(default)]
    args: Args,
}

/// The arguments of every operation; each takes the ones it needs.
#[derive(Default, Deserialize)]
struct Args {
    #[serde(default)]
    kind: String,
    redirect_uri: Option<String>,
    earlier: Option<String>,
    callback: Option<String>,
    pending: Option<String>,
    credential: Option<String>,
    #[serde(default)]
    refused: bool,
}

fn main() {
    let mut line = String::new();
    let answer = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .context("no call came")
        .and_then(|_| serde_json::from_str(&line).context("the call line cannot be read"))
        .and_then(serve);
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", result(answer));
    let _ = out.flush();
}

/// The one `result` line for an answer.
fn result(answer: Result<Value>) -> Value {
    match answer {
        Ok(ok) => json!({"type": "result", "ok": ok}),
        Err(error) => {
            let kind = error
                .downcast_ref::<Failure>()
                .map_or("failed", |failure| failure.kind);
            json!({"type": "result", "error": {"kind": kind, "message": format!("{error:#}")}})
        }
    }
}

fn serve(call: Call) -> Result<Value> {
    ensure!(call.line == "call", "the line is not a call");
    ensure!(
        call.contract == "provider" && call.version == 1,
        "this program speaks the provider contract, version 1"
    );
    let args = call.args;
    if args.kind != SIGNED_IN_KIND {
        bail!(unsupported(format!(
            "the kind `{}` is not signed in to",
            args.kind
        )));
    }
    // A record that cannot be read is no account to sign in again.
    let earlier = args
        .earlier
        .as_deref()
        .and_then(|record| Credential::read(record).ok());
    let credential = || Credential::read(args.credential.as_deref().context("no credential")?);
    match call.op.as_str() {
        "sign_in" => {
            let redirect = args.redirect_uri.as_deref().context("no redirect_uri")?;
            let started = sign_in::sign_in(earlier.as_ref(), redirect)?;
            Ok(
                json!({"url": started.url.as_str(), "state": started.state, "pending": started.pending}),
            )
        }
        "finish_sign_in" => {
            let callback = args.callback.as_deref().context("no callback")?;
            let pending = args.pending.as_deref().context("no pending sign-in")?;
            let http = sign_in::client()?;
            let signed = sign_in::finish(&http, earlier.as_ref(), callback, pending)?;
            let account: String = signed
                .email
                .as_deref()
                .unwrap_or(&signed.subject)
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_ACCOUNT)
                .collect();
            Ok(json!({"credential": signed.record(), "account": account}))
        }
        "headers" => headers(credential()?, args.refused),
        "models" => {
            let looked = catalogue::look(&sign_in::client()?, credential()?)?;
            let mut ok = json!({"models": looked.models, "usage": looked.usage});
            renewed(&mut ok, looked.renewed);
            Ok(ok)
        }
        "usage" => {
            let looked = catalogue::look(&sign_in::client()?, credential()?)?;
            let mut ok = json!({"usage": looked.usage});
            renewed(&mut ok, looked.renewed);
            Ok(ok)
        }
        other => bail!(unsupported(format!("no operation `{other}`"))),
    }
}

/// The bearer of `credential`, renewed first when it is about to end or the server just
/// refused it. The network is asked only then.
fn headers(mut credential: Credential, refused: bool) -> Result<Value> {
    let mut renewal = None;
    if refused || credential.stale() {
        credential = sign_in::refresh(&sign_in::client()?, &credential)?;
        renewal = Some(credential.clone());
    }
    let mut ok = json!({
        "headers": {"Authorization": format!("Bearer {}", credential.access_token)},
        "expires_in": credential.expires_at.saturating_sub(sign_in::now()).max(0),
    });
    renewed(&mut ok, renewal);
    Ok(ok)
}

/// A renewal spent the refresh token the core holds: the new record goes with the answer.
fn renewed(ok: &mut Value, credential: Option<Credential>) {
    if let Some(credential) = credential {
        ok["credential"] = credential.record().into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sign_in::tests::credential;

    fn call(op: &str, args: Value) -> Value {
        let line = json!({"type": "call", "contract": "provider", "version": 1, "op": op,
            "folder": "/data", "args": args});
        result(
            serde_json::from_value(line)
                .map_err(Into::into)
                .and_then(serve),
        )
    }

    /// A fresh token is handed over as it is, without the network and without a record.
    #[test]
    fn headers_of_a_fresh_sign_in_need_no_network() {
        let record = credential(sign_in::now() + 3600, "tok").record();
        let answer = call(
            "headers",
            json!({"kind": "chatgpt", "credential": record, "refused": false}),
        );
        assert_eq!(answer["type"], "result");
        let ok = answer["ok"].as_object().expect("an ok answer");
        assert_eq!(ok["headers"], json!({"Authorization": "Bearer tok"}));
        assert!(matches!(ok["expires_in"].as_i64(), Some(3590..=3600)));
        assert!(!ok.contains_key("credential"));
        assert!(!answer.as_object().unwrap().contains_key("error"));
    }

    #[test]
    fn failures_answer_by_their_kind() {
        let kind = |answer: Value| answer["error"]["kind"].as_str().unwrap().to_owned();
        assert_eq!(
            kind(call(
                "headers",
                json!({"kind": "chatgpt", "credential": "{"})
            )),
            "signed_out"
        );
        assert_eq!(
            kind(call("headers", json!({"kind": "openai"}))),
            "unsupported"
        );
        assert_eq!(
            kind(call("rename", json!({"kind": "chatgpt"}))),
            "unsupported"
        );
        assert_eq!(kind(call("headers", json!({"kind": "chatgpt"}))), "failed");
        let answer = call(
            "sign_in",
            json!({"kind": "chatgpt", "redirect_uri": "http://127.0.0.1:1/auth/callback"}),
        );
        assert!(
            answer["ok"]["url"]
                .as_str()
                .unwrap()
                .starts_with("https://auth.openai.com/")
        );
        assert!(answer["ok"]["pending"].as_str().unwrap().len() < 16 * 1024);
    }
}

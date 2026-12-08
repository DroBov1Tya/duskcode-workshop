//! The NanoGPT provider plugin: serves duskcode's `provider` contract, version 1. duskcode
//! starts it once per call, writes one `call` line and reads one `result` line back. It
//! makes the model requests itself with the key; this program only answers `account`:
//! the balance and the subscription's usage windows, read from NanoGPT's API through the
//! core's broker, which puts the key into the requests. The program never sees the key.

mod account;
mod broker;

use std::{
    fmt,
    io::{BufRead, Write},
};

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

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

/// The service did not answer; the core tries again at the next check.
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

fn main() {
    let mut line = String::new();
    let answer = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .context("no call came")
        .and_then(|_| serde_json::from_str(&line).context("the call line cannot be read"))
        .and_then(|call: Value| serve(&call));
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

fn serve(call: &Value) -> Result<Value> {
    ensure!(call["type"] == "call", "the line is not a call");
    ensure!(
        call["contract"] == "provider" && call["version"] == 1,
        "this program speaks the provider contract, version 1"
    );
    let args = &call["args"];
    match call["op"].as_str().unwrap_or_default() {
        "account" => {
            let base_url = args["base_url"].as_str().context("no base_url")?;
            let key = args["key"].as_str().context("no key placeholder")?;
            let broker = broker::Broker::from_env()?;
            account::read(&broker, base_url, key)
        }
        other => bail!(unsupported(format!("no operation `{other}`"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operation_left_out_is_unsupported() {
        let call = json!({"type": "call", "contract": "provider", "version": 1,
            "op": "headers", "args": {"kind": "nanogpt"}});
        let answer = result(serve(&call));
        assert_eq!(answer["error"]["kind"], "unsupported");
        let other = json!({"type": "call", "contract": "forge", "version": 1, "op": "x"});
        assert_eq!(result(serve(&other))["error"]["kind"], "failed");
    }
}

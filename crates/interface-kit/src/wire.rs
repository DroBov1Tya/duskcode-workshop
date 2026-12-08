//! The pipe to the core: JSON lines on stdin and stdout, as "Interfaces" in Dusk Code's
//! `docs/plugins.md` says. The hello first, then requests out and the core's frames in,
//! with host lines between them for what the sandbox keeps from this program.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Stdin, Write, stdin, stdout},
};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// The `PROTOCOL_VERSION` the page's requests were written against.
const PROTOCOL: u32 = 46;

/// The host lines the page may send.
const HOST_OPS: [&str; 5] = ["picture", "open_link", "reveal", "edit", "use"];

/// Who in the page waits for an answer: the document that asked, and its own number.
#[derive(Clone)]
pub struct Asker {
    pub document: String,
    pub id: u64,
}

/// What a line from the core is to the window.
pub enum Heard {
    /// A `Status` or an `Event`, as it came: the page reads it.
    Frame(String),
    Answer {
        asker: Asker,
        result: Value,
    },
    /// The core took `use`: another interface opens and this program goes.
    Leave,
    Closed(String),
    Nothing,
}

/// Says hello and reads the greeting; the reader then gives the core's lines.
pub fn hello(client: &str) -> Result<BufReader<Stdin>> {
    say(&json!({ "protocol": PROTOCOL, "client": client }));
    let mut reader = BufReader::new(stdin());
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let greeting: Value = serde_json::from_str(&line).context("no greeting from the app")?;
    if greeting.get("Welcome").is_some() {
        return Ok(reader);
    }
    match greeting.pointer("/Refused/reason").and_then(Value::as_str) {
        Some(reason) => bail!("refused: {reason}"),
        None => bail!("not welcome: {}", line.trim_end()),
    }
}

/// The next line; none when stdin ended, which is the app gone or letting go.
pub fn next_line(reader: &mut BufReader<Stdin>) -> Option<String> {
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            line.truncate(line.trim_end().len());
            Some(line)
        }
    }
}

fn say(line: &Value) {
    let mut out = stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// The requests and host lines in flight, by the numbers they went out under.
#[derive(Default)]
pub struct Wire {
    next: u64,
    requests: HashMap<u64, Asker>,
    /// A host line's asker, when the page waits for it, and whether it was `use`.
    host: HashMap<u64, (Option<Asker>, bool)>,
    /// The last `Status`, for a page that loads after it came.
    pub status: Option<Value>,
}

impl Wire {
    pub fn request(&mut self, asker: Asker, request: &Value) {
        self.next += 1;
        self.requests.insert(self.next, asker);
        say(&json!({ "id": self.next, "request": request }));
    }

    /// A host line of the page's; refused here when it is not one this page may send.
    pub fn host(&mut self, asker: Asker, mut call: Value) -> Result<(), &'static str> {
        let op = call.get("op").and_then(Value::as_str).unwrap_or_default();
        if !call.is_object() || !HOST_OPS.contains(&op) {
            return Err("unsupported");
        }
        let leaving = op == "use";
        self.next += 1;
        call["id"] = json!(self.next);
        self.host.insert(self.next, (Some(asker), leaving));
        say(&json!({ "host": call }));
        Ok(())
    }

    /// Opens a web link in the user's browser; nobody waits for the answer.
    pub fn open_link(&mut self, url: &str) {
        self.next += 1;
        self.host.insert(self.next, (None, false));
        say(&json!({ "host": { "id": self.next, "op": "open_link", "url": url } }));
    }

    pub fn hear(&mut self, line: String) -> Heard {
        let Ok(mut value) = serde_json::from_str::<Value>(&line) else {
            return Heard::Nothing;
        };
        if value.get("Event").is_some() {
            return Heard::Frame(line);
        }
        if let Some(status) = value.get_mut("Status") {
            self.status = Some(status.take());
            return Heard::Frame(line);
        }
        if let Some(response) = value.get_mut("Response") {
            let id = response.get("id").and_then(Value::as_u64);
            return match id.and_then(|id| self.requests.remove(&id)) {
                Some(asker) => Heard::Answer {
                    asker,
                    result: json!({ "ok": response["response"].take() }),
                },
                None => Heard::Nothing,
            };
        }
        if let Some(reply) = value.get_mut("host_reply") {
            let id = reply.get("id").and_then(Value::as_u64).unwrap_or_default();
            let Some((asker, leaving)) = self.host.remove(&id) else {
                return Heard::Nothing;
            };
            let error = reply.get("error").and_then(Value::as_str);
            if leaving && error.is_none() {
                return Heard::Leave;
            }
            let result = match error {
                Some(error) => json!({ "error": error }),
                None => json!({ "ok": reply["ok"].take() }),
            };
            return match asker {
                Some(asker) => Heard::Answer { asker, result },
                None => Heard::Nothing,
            };
        }
        match value.pointer("/Closed/reason").and_then(Value::as_str) {
            Some(reason) => Heard::Closed(reason.to_owned()),
            None => Heard::Nothing,
        }
    }
}

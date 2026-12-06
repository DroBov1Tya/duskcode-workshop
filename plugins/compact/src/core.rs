//! The pipe to the core: JSON lines on stdin and stdout, as `docs/plugins.md` of Dusk Code
//! says under "Interfaces". The hello first, then request frames out and server frames in,
//! with host lines between them for what the sandbox keeps from this program.

use std::{
    collections::{BTreeMap, VecDeque},
    io::{BufRead, BufReader, Stdin, Write, stdin, stdout},
};

use anyhow::{Context, Result, bail};
use serde::de::IgnoredAny;
use serde_json::{Value, json};

/// The `PROTOCOL_VERSION` the page's requests were written against (Dusk Code 0.79.0).
const PROTOCOL: u32 = 43;

/// The host lines the page may ask for; anything else stays in this program.
const HOST_OPS: [&str; 7] = [
    "card",
    "picture",
    "pdf",
    "open_link",
    "reveal",
    "edit",
    "use",
];

/// Who in the page waits for an answer: the document that asked, and its own number.
#[derive(Clone)]
pub struct Asker {
    pub document: String,
    pub id: u64,
}

/// What a line from the core means for the window.
pub enum Line {
    /// A `Status` or an `Event` frame, as text: it goes to the page as it is.
    Frame(String),
    /// The answer to a request or a host line of the page.
    Answer { asker: Asker, result: Value },
    /// The core agreed to `use`: the choice is saved and this program leaves.
    Leave,
    /// Nothing for the window.
    Nothing,
    /// The core closed the stream, with its reason.
    Closed(String),
}

/// Says hello and reads the greeting. The reader goes on to [`read`] the frames.
pub fn hello() -> Result<BufReader<Stdin>> {
    say(&json!({ "protocol": PROTOCOL, "client": "compact" }));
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

/// The next line, without its end; none when stdin ended: the app is gone or let go.
pub fn read(reader: &mut BufReader<Stdin>) -> Option<String> {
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
    requests: BTreeMap<u64, Asker>,
    /// Whether the request in flight under this number is a terminal one.
    terminal: Option<u64>,
    /// Terminal requests wait for the one before: keystrokes and resizes keep their order,
    /// which requests worked on side by side would not.
    waiting: VecDeque<(Asker, Value)>,
    host: BTreeMap<u64, (Option<Asker>, bool)>,
    /// The last `Status` frame, for a page that loads after it came.
    pub status: Option<String>,
}

impl Wire {
    pub fn request(&mut self, asker: Asker, request: Value) {
        let terminal = request.get("Terminal").is_some();
        if terminal && self.terminal.is_some() {
            self.waiting.push_back((asker, request));
            return;
        }
        self.next += 1;
        if terminal {
            self.terminal = Some(self.next);
        }
        self.requests.insert(self.next, asker);
        say(&json!({ "id": self.next, "request": request }));
    }

    /// A host line of the page's; refused here when it is not one a page may send.
    pub fn host(&mut self, asker: Asker, call: Value) -> Result<(), &'static str> {
        let op = call.get("op").and_then(Value::as_str).unwrap_or_default();
        if !call.is_object() || !HOST_OPS.contains(&op) {
            return Err("unsupported");
        }
        self.call(Some(asker), op == "use", call);
        Ok(())
    }

    /// Opens a web link in the user's browser; nobody waits for the answer.
    pub fn open_link(&mut self, url: &str) {
        self.call(None, false, json!({ "op": "open_link", "url": url }));
    }

    fn call(&mut self, asker: Option<Asker>, leaving: bool, mut call: Value) {
        self.next += 1;
        call["id"] = json!(self.next);
        self.host.insert(self.next, (asker, leaving));
        say(&json!({ "host": call }));
    }

    /// Sorts a line from the core.
    pub fn hear(&mut self, line: String) -> Line {
        // Most lines are events of a reply being written: they pass through unparsed, once
        // seen to be JSON, since the page reads them as script.
        let frame = line.starts_with("{\"Event\":") || line.starts_with("{\"Status\":");
        if frame && serde_json::from_str::<IgnoredAny>(&line).is_ok() {
            if line.starts_with("{\"Status\":") {
                self.status = Some(line.clone());
            }
            return Line::Frame(line);
        }
        let Ok(mut value) = serde_json::from_str::<Value>(&line) else {
            return Line::Nothing;
        };
        if let Some(response) = value.get_mut("Response") {
            let Some(id) = response.get("id").and_then(Value::as_u64) else {
                return Line::Nothing;
            };
            if self.terminal == Some(id) {
                self.terminal = None;
                if let Some((asker, request)) = self.waiting.pop_front() {
                    self.request(asker, request);
                }
            }
            return match self.requests.remove(&id) {
                Some(asker) => Line::Answer {
                    asker,
                    result: response["response"].take(),
                },
                None => Line::Nothing,
            };
        }
        if let Some(reply) = value.get_mut("host_reply") {
            let id = reply.get("id").and_then(Value::as_u64).unwrap_or_default();
            let Some((asker, leaving)) = self.host.remove(&id) else {
                return Line::Nothing;
            };
            let error = reply.get("error").and_then(Value::as_str);
            if leaving && error.is_none() {
                return Line::Leave;
            }
            let result = match error {
                Some(error) => json!({ "Error": error }),
                None => reply["ok"].take(),
            };
            return match asker {
                Some(asker) => Line::Answer { asker, result },
                None => Line::Nothing,
            };
        }
        match value.pointer("/Closed/reason").and_then(Value::as_str) {
            Some(reason) => Line::Closed(reason.to_owned()),
            None => Line::Nothing,
        }
    }
}

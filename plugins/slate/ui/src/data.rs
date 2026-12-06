//! What the page reads of the core's answers, and what a chat is made of on screen.
//! Only the fields the page draws are named; the rest of each answer is passed over.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Status {
    /// The model new chats talk to, as `provider/model`.
    pub model: Option<String>,
    pub effort: Option<String>,
    /// The approval mode chats start in.
    pub approvals: String,
    pub edit_diffs: bool,
    /// Where a chat without a project works.
    pub workspace_dir: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Branch {
    pub dir: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Chat {
    pub id: String,
    pub title: Option<String>,
    pub created_at: i64,
    pub active_at: i64,
    pub parent_thread_id: Option<String>,
    pub project: Option<String>,
    pub unread: bool,
    pub branch: Option<Branch>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub dir: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    pub role: String,
    pub content: String,
    pub reasoning: Option<String>,
    pub tool_calls: Vec<Call>,
    pub tool_call_id: Option<String>,
    pub from_thread_id: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Change {
    pub call_id: Option<String>,
    pub path: String,
    pub diff: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Question {
    pub question: String,
    pub options: Vec<String>,
    pub multiple: bool,
}

/// A tool's wish for a yes, with the chat that answers for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    pub thread: String,
    /// The agent's thread, when an agent below the chat asks.
    pub agent: Option<String>,
    pub id: u64,
    pub title: String,
    pub steps: Vec<String>,
    pub diff: Option<String>,
    /// What a yes for the session covers, when the core offers one.
    pub session: Option<String>,
}

/// What a file was changed to by one call.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub path: String,
    pub diff: String,
}

#[derive(Clone)]
pub struct Tool {
    pub call_id: String,
    pub name: String,
    pub arguments: Value,
    /// None while it runs; then its text and whether it failed.
    pub result: ArcRwSignal<Option<(String, bool)>>,
    pub edits: ArcRwSignal<Vec<Edit>>,
    pub open: ArcRwSignal<bool>,
}

#[derive(Clone)]
pub enum RowKind {
    /// What the model wrote, as Markdown.
    Text(ArcRwSignal<String>),
    Thought(ArcRwSignal<String>, ArcRwSignal<bool>),
    Tool(Tool),
    /// A line of the interface's own: an error, a stop, a compaction.
    Note {
        text: String,
        bad: bool,
    },
}

#[derive(Clone)]
pub struct Row {
    pub id: u64,
    pub kind: RowKind,
}

/// A message of the user's and everything done until the next one.
#[derive(Clone)]
pub struct Segment {
    pub id: u64,
    pub user: Option<String>,
    pub rows: ArcRwSignal<Vec<Row>>,
    /// The work is over: its steps fold under one line.
    pub done: ArcRwSignal<bool>,
    /// How long the work took, in milliseconds, when that is known.
    pub worked: ArcRwSignal<Option<i64>>,
    pub open: ArcRwSignal<bool>,
}

thread_local! {
    static NEXT_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub fn next_id() -> u64 {
    NEXT_ID.with(|next| {
        next.set(next.get() + 1);
        next.get()
    })
}

impl Segment {
    pub fn new(user: Option<String>, done: bool) -> Self {
        Self {
            id: next_id(),
            user,
            rows: ArcRwSignal::new(Vec::new()),
            done: ArcRwSignal::new(done),
            worked: ArcRwSignal::new(None),
            open: ArcRwSignal::new(false),
        }
    }

    pub fn push(&self, kind: RowKind) {
        let row = Row {
            id: next_id(),
            kind,
        };
        self.rows.update(|rows| rows.push(row));
    }

    pub fn note(&self, text: impl Into<String>, bad: bool) {
        self.push(RowKind::Note {
            text: text.into(),
            bad,
        });
    }

    pub fn tool(&self, call: Call, open: bool) -> Tool {
        let tool = Tool {
            call_id: call.id,
            name: call.name,
            arguments: call.arguments,
            result: ArcRwSignal::new(None),
            edits: ArcRwSignal::new(Vec::new()),
            open: ArcRwSignal::new(open),
        };
        self.push(RowKind::Tool(tool.clone()));
        tool
    }

    /// Adds to the text being written, or starts a new one after a step.
    pub fn write(&self, piece: &str) {
        let last = self.rows.with_untracked(|rows| match rows.last() {
            Some(Row {
                kind: RowKind::Text(text),
                ..
            }) => Some(text.clone()),
            _ => None,
        });
        match last {
            Some(text) => text.update(|text| text.push_str(piece)),
            None => self.push(RowKind::Text(ArcRwSignal::new(piece.to_owned()))),
        }
    }

    pub fn think(&self, piece: &str) {
        let last = self.rows.with_untracked(|rows| match rows.last() {
            Some(Row {
                kind: RowKind::Thought(text, _),
                ..
            }) => Some(text.clone()),
            _ => None,
        });
        match last {
            Some(text) => text.update(|text| text.push_str(piece)),
            None => self.push(RowKind::Thought(
                ArcRwSignal::new(piece.to_owned()),
                ArcRwSignal::new(false),
            )),
        }
    }
}

/// What the user typed, without the marks the core keeps around pastes and files; the
/// names of the files it came with are given apart.
pub fn typed(content: &str) -> (String, Vec<String>) {
    let mut text = content.replace("<pasted>\n", "").replace("\n</pasted>", "");
    let mut files = Vec::new();
    while let Some(start) = text.find("<source>") {
        let Some(length) = text[start..].find("</source>") else {
            break;
        };
        files.push(text[start + 8..start + length].to_owned());
        text.replace_range(start..start + length + 9, "");
    }
    (text.trim().to_owned(), files)
}

/// The last part of a path, for a folder's or a file's short name.
pub fn base(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

/// A step in a few words: what was done, and to what.
pub fn step_label(name: &str, arguments: &Value, running: bool) -> (String, String) {
    let text = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| arguments.get(*key).and_then(Value::as_str))
            .map(|value| value.lines().next().unwrap_or("").to_owned())
            .unwrap_or_default()
    };
    let (now, then) = match name {
        "run_command" | "terminal" => ("Running", "Ran"),
        "read_file" | "read_history" => ("Reading", "Read"),
        "search_files" => ("Searching", "Searched"),
        "web" => ("Looking up", "Looked up"),
        "ask_agent" => ("Asking an agent", "Asked an agent"),
        "ask_user" => ("Asking you", "Asked you"),
        "tasks" | "plan_edit" => ("Updating the plan", "Updated the plan"),
        _ => {
            let mut words = name.replace('_', " ");
            if let Some(first) = words.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            let detail = text(&[
                "path", "file", "command", "query", "pattern", "url", "name", "task", "title",
            ]);
            return (words, detail);
        }
    };
    let detail = text(&[
        "command", "path", "file", "pattern", "query", "url", "question", "task", "agent", "input",
    ]);
    ((if running { now } else { then }).to_owned(), detail)
}

/// How long ago, in a word.
pub fn ago(at: i64, now: f64) -> String {
    let seconds = ((now - at as f64) / 1000.0).max(0.0) as i64;
    match seconds {
        ..60 => "now".into(),
        60..3600 => format!("{}m", seconds / 60),
        3600..86_400 => format!("{}h", seconds / 3600),
        86_400..604_800 => format!("{}d", seconds / 86_400),
        _ => format!("{}w", seconds / 604_800),
    }
}

/// A length of time as a person says it: `32s`, `4m 10s`.
pub fn lasted(milliseconds: i64) -> String {
    let seconds = (milliseconds / 1000).max(0);
    if seconds < 60 {
        format!("{seconds}s")
    } else {
        format!("{}m {}s", seconds / 60, seconds % 60)
    }
}

pub const MODES: [(&str, &str, &str); 4] = [
    (
        "ask",
        "Ask",
        "Edits files in the project on its own; asks before commands and anything outside.",
    ),
    (
        "sandbox",
        "Sandbox",
        "Runs commands without asking, held to the project; asks before anything outside.",
    ),
    (
        "arbiter",
        "Auto",
        "A second model answers each request for you and says why.",
    ),
    (
        "full_access",
        "Full access",
        "Runs commands and edits files without asking.",
    ),
];

pub fn mode_title(mode: &str) -> &'static str {
    MODES
        .iter()
        .find(|(name, ..)| *name == mode)
        .map_or("Ask", |(_, title, _)| title)
}

pub const EFFORTS: [&str; 9] = [
    "default", "off", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
];

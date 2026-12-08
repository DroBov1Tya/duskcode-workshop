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
    /// The MCP servers and how each stands.
    pub mcp: Vec<Server>,
    pub plugins: Vec<Plugin>,
    /// The share of the input limit at which a chat is compacted on its own; none while
    /// that is off.
    pub auto_compact_at: Option<u64>,
    /// The rate limits and plan windows of the current model's account, when its
    /// provider reports them.
    pub limits: Option<Limits>,
    /// Where the account of the current model's provider shows what it used.
    pub usage_url: Option<String>,
    /// The editor a file a message names opens in, by its id; none leaves it to the system.
    pub open_files_with: Option<String>,
}

/// What a provider account may still use, as its provider last reported it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Limits {
    pub requests: Option<RateLimit>,
    pub tokens: Option<RateLimit>,
    pub plan: Vec<PlanWindow>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct RateLimit {
    pub limit: u64,
    pub remaining: u64,
    pub resets_in: Option<u64>,
}

/// One usage window of a plan, such as five hours or a week.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlanWindow {
    pub minutes: Option<u64>,
    pub used_percent: u8,
    pub resets_in: Option<u64>,
    /// `five_hour`, `daily`, `weekly`, `monthly` or `{"other": name}`.
    pub kind: Option<Value>,
}

impl PlanWindow {
    /// The window's title as the core's own clients say it.
    pub fn name(&self) -> String {
        match (&self.kind, self.minutes) {
            (Some(Value::String(kind)), _) if kind == "five_hour" => "5-hour limit".into(),
            (Some(Value::String(kind)), _) if kind == "daily" => "Daily limit".into(),
            (Some(Value::String(kind)), _) if kind == "weekly" => "Weekly".into(),
            (Some(Value::String(kind)), _) if kind == "monthly" => "Monthly limit".into(),
            (Some(Value::Object(other)), _) => other
                .get("other")
                .and_then(Value::as_str)
                .unwrap_or("Plan limit")
                .to_owned(),
            (_, Some(300)) => "5-hour limit".into(),
            (_, Some(1440)) => "Daily limit".into(),
            (_, Some(10_080)) => "Weekly".into(),
            (_, Some(m)) if m > 0 && m % 1440 == 0 => format!("{}-day limit", m / 1440),
            (_, Some(m)) if m > 0 && m % 60 == 0 => format!("{}-hour limit", m / 60),
            (_, Some(m)) if m > 0 => format!("{m}-minute limit"),
            _ => "Plan limit".into(),
        }
    }
}

impl Limits {
    /// The largest share used of any limit, 0 to 100; none when nothing has a size.
    pub fn used(&self) -> Option<u8> {
        let rates = [&self.requests, &self.tokens]
            .into_iter()
            .flatten()
            .filter(|rate| rate.limit > 0)
            .map(|rate| (100 - rate.remaining.min(rate.limit) * 100 / rate.limit) as u8);
        rates
            .chain(self.plan.iter().map(|window| window.used_percent.min(100)))
            .max()
    }
}

/// A length of time from seconds, in a word or two: `3h 20m`, `2d 4h`.
pub fn span(seconds: u64) -> String {
    match seconds {
        ..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86_400 => format!("{}h {}m", seconds / 3600, seconds % 3600 / 60),
        _ => format!("{}d {}h", seconds / 86_400, seconds % 86_400 / 3600),
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Server {
    pub name: String,
    /// `"Starting"`, `"Off"`, `{"Ready": [...]}` or `{"Failed": "why"}`.
    pub state: Value,
}

impl Server {
    /// How it stands in a word, and whether that is trouble.
    pub fn standing(&self) -> (String, bool) {
        match &self.state {
            Value::String(state) if state == "Off" => ("Off".to_owned(), false),
            Value::String(_) => ("Starting".to_owned(), false),
            Value::Object(state) if state.contains_key("Failed") => ("Failed".to_owned(), true),
            Value::Object(state) => {
                let tools = state
                    .get("Ready")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                (format!("{tools} tools"), false)
            }
            _ => (String::new(), false),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Plugin {
    pub name: String,
    pub title: Option<String>,
    /// What it brings, such as `mcp`, `hooks` or `interface`.
    pub parts: Vec<String>,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Branch {
    pub branch: String,
    pub dir: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Chat {
    pub id: String,
    pub title: Option<String>,
    /// What an agent's thread goes by.
    pub name: Option<String>,
    pub created_at: i64,
    pub active_at: i64,
    pub parent_thread_id: Option<String>,
    /// For an agent's thread: which agent it is, such as `explorer`.
    pub agent: Option<String>,
    pub project: Option<String>,
    pub unread: bool,
    pub branch: Option<Branch>,
    /// The pull requests the chat linked.
    pub pulls: Vec<Pull>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pull {
    pub repository: String,
    pub number: u64,
    pub url: String,
}

/// A command a thread runs in the background.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Job {
    pub job_id: String,
    pub name: String,
    pub command: String,
    /// In words: running, completed, failed, cancelled, timed_out, interrupted…
    pub status: String,
    pub running: bool,
    pub stoppable: bool,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

impl Job {
    pub fn failed(&self) -> bool {
        matches!(self.status.as_str(), "failed" | "timed_out")
    }
}

/// One thing a source of the Workshop offers, or a plugin found here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Listing {
    pub name: String,
    pub version: String,
    pub description: String,
    pub homepage: Option<String>,
    /// The version here, when this source installed it.
    pub installed: Option<String>,
    pub unfit: Option<String>,
    /// `official`, `verified`, `community`, `unverified` or `local`.
    pub tier: String,
    pub source: String,
    /// `plugin`, `skill`, `pack`, `agent` or `connector`.
    pub kind: String,
    pub category: String,
    pub cover: Option<Value>,
    pub installs: Option<u64>,
    pub author: String,
    pub license: String,
    pub permissions: Vec<String>,
    pub interface: Option<String>,
    pub update: Option<String>,
}

impl Listing {
    /// Signed for the Workshop by duskcode's own key.
    pub fn vouched(&self) -> bool {
        matches!(self.tier.as_str(), "official" | "verified")
    }

    /// Its kind as the page says it.
    pub fn kind_title(&self) -> &'static str {
        if self.interface.is_some() {
            return "Interface";
        }
        match self.kind.as_str() {
            "skill" => "Skill",
            "pack" => "Skills",
            "agent" => "Agent",
            "connector" => "Connector",
            _ => "Plugin",
        }
    }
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
    /// `Created`, `Modified` or `Deleted`.
    pub kind: String,
}

/// What a thread changed in its project, as the core sums it up.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChangeSum {
    pub added: u64,
    pub removed: u64,
    pub files: u32,
}

/// A project's repository now: its branch and the lines changed against the last commit.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Git {
    pub branch: Option<String>,
    pub stat: ChangeSum,
}

/// A file the agents made or keep, as the core lists them.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Output {
    pub path: String,
    /// `Text`, `Image`, `Document` or `Other`.
    pub kind: String,
    pub modified: i64,
    pub bytes: u64,
}

/// How full the open thread's context is, and what of it is the user's instructions and
/// memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub total: u64,
    pub limit: u64,
    /// What each kind of content takes, largest first.
    pub categories: Vec<(String, u64)>,
    /// The system prompt's parts, by their first line.
    pub instructions: Vec<String>,
    /// The memory files the agent reads.
    pub memory: Vec<String>,
}

impl Context {
    /// The share of the limit in use, 0 to 100.
    pub fn percent(&self) -> u64 {
        (self.total * 100)
            .checked_div(self.limit)
            .unwrap_or(0)
            .min(100)
    }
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
    /// When the answer was finished, in Unix milliseconds, when that is known.
    pub at: ArcRwSignal<Option<i64>>,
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
            at: ArcRwSignal::new(None),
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

/// A turn's steps in a few words, in the order first done: `Ran 2 commands, read a file`.
pub fn summary(rows: &[Row]) -> String {
    // What each kind of step is called, once and more than once.
    let mut kinds: Vec<(&str, &str, usize)> = Vec::new();
    let mut count = |one: &'static str, many: &'static str, by: usize| match kinds
        .iter_mut()
        .find(|(first, ..)| *first == one)
    {
        Some((.., total)) => *total += by,
        None => kinds.push((one, many, by)),
    };
    let mut thought = false;
    for row in rows {
        match &row.kind {
            RowKind::Thought(..) => thought = true,
            RowKind::Tool(tool) => {
                let edited = tool.edits.with(Vec::len);
                if edited > 0 {
                    count("edited a file", "edited {} files", edited);
                    continue;
                }
                match tool.name.as_str() {
                    "run_command" | "terminal" => count("ran a command", "ran {} commands", 1),
                    "read_file" | "read_history" => count("read a file", "read {} files", 1),
                    "search_files" => count("searched once", "searched {} times", 1),
                    "web" => count("looked up a page", "looked up {} pages", 1),
                    "ask_agent" => count("asked an agent", "asked {} agents", 1),
                    _ => count("used a tool", "used {} tools", 1),
                }
            }
            _ => {}
        }
    }
    let words: Vec<String> = kinds
        .into_iter()
        .map(|(one, many, total)| {
            if total == 1 {
                one.to_owned()
            } else {
                many.replace("{}", &total.to_string())
            }
        })
        .collect();
    let mut text = match (words.is_empty(), thought) {
        (true, true) => "thought".to_owned(),
        (true, false) => "worked".to_owned(),
        _ => words.join(", "),
    };
    if let Some(first) = text.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    text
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

/// How long ago, as a sentence says it: `13 minutes ago`.
pub fn ago_words(at: i64, now: f64) -> String {
    let seconds = ((now - at as f64) / 1000.0).max(0.0) as i64;
    let (count, unit) = match seconds {
        ..60 => return "just now".into(),
        60..3600 => (seconds / 60, "minute"),
        3600..86_400 => (seconds / 3600, "hour"),
        86_400..604_800 => (seconds / 86_400, "day"),
        _ => (seconds / 604_800, "week"),
    };
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{s} ago")
}

/// A count of tokens as a person reads it: `786`, `23.4K`, `1.2M`.
pub fn tokens(count: u64) -> String {
    match count {
        ..1000 => count.to_string(),
        1000..1_000_000 => trim(format!("{:.1}", count as f64 / 1000.0)) + "K",
        _ => trim(format!("{:.1}", count as f64 / 1_000_000.0)) + "M",
    }
}

fn trim(number: String) -> String {
    number
        .strip_suffix(".0")
        .map(str::to_owned)
        .unwrap_or(number)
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

/// An effort level as a chip says it: `Medium`, `XHigh`, `Default effort`.
pub fn effort_title(level: &str) -> String {
    match level {
        "default" => "Default effort".to_owned(),
        "xhigh" => "XHigh".to_owned(),
        level => {
            let mut title = level.to_owned();
            if let Some(first) = title.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            title
        }
    }
}

pub const EFFORTS: [&str; 8] = [
    "default", "off", "low", "medium", "high", "xhigh", "max", "ultra",
];

/// The levels a model reasons at, least first: the stops of the effort slider.
pub const LEVELS: [&str; 7] = ["off", "low", "medium", "high", "xhigh", "max", "ultra"];

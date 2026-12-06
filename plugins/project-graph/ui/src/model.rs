//! The graph as the core answers it (`ProjectRequest::Graph`, `GraphFile`, `GraphEdges`,
//! `GraphRun` of Dusk Code's protocol 48): only the fields the page reads. Every text
//! here was written by a model or the user and is drawn as plain text.

use serde::Deserialize;

/// A saved project.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub dir: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Mark {
    Described,
    /// The file changed since it was described.
    Stale,
    /// Nothing is recorded about the file.
    Missing,
}

/// A file of the project in the overview.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub path: String,
    pub lines: u64,
    pub mark: Mark,
    pub nodes: u32,
    /// Its nodes recorded without a summary.
    #[serde(default)]
    pub bare: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Commit {
    pub sha: String,
    pub dirty: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Overview {
    pub commit: Option<Commit>,
    pub files: Vec<Entry>,
    pub described: u32,
    pub stale: u32,
}

/// A stored edge with where it leads resolved by the core.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Edge {
    /// The file the edge was recorded in.
    pub path: String,
    /// The node it leaves; none for an edge of the file itself (an import).
    pub from: Option<String>,
    pub kind: String,
    /// The target as it was written.
    pub to: String,
    /// The file it leads to; none when no recorded file holds the name.
    pub to_path: Option<String>,
    pub to_node: Option<String>,
    pub stale: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct EdgesPage {
    pub edges: Vec<Edge>,
    pub next: Option<String>,
}

/// One end of an edge seen from a file: in `out` the target, in `used_by` the source.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Link {
    pub kind: String,
    pub to: String,
    pub path: Option<String>,
    pub node: Option<String>,
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Node {
    pub name: String,
    pub kind: String,
    pub line: Option<u32>,
    pub end_line: Option<u32>,
    pub summary: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub stale: bool,
    #[serde(default)]
    pub out: Vec<Link>,
    #[serde(default)]
    pub used_by: Vec<Link>,
}

/// One file with its nodes and every edge of theirs, resolved.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FileDetail {
    pub path: String,
    pub lines: u64,
    pub summary: String,
    pub mark: Mark,
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// The edges of the file itself.
    #[serde(default)]
    pub out: Vec<Link>,
    #[serde(default)]
    pub used_by: Vec<Link>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum RunState {
    Running,
    Done,
    Stopped,
    Failed { error: String },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct Progress {
    pub files: u32,
    pub described: u32,
    pub stale: u32,
}

/// A describe run in the background, as the core tells it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Run {
    pub project_id: String,
    pub argument: String,
    pub model: Option<String>,
    pub state: RunState,
    /// Unix milliseconds.
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub before: Progress,
    pub now: Progress,
}

impl Run {
    pub fn running(&self) -> bool {
        self.state == RunState::Running
    }

    pub fn title(&self) -> String {
        match self.argument.as_str() {
            "" => "Describing the project".to_owned(),
            "update" => "Updating stale files".to_owned(),
            path => format!("Describing {path}"),
        }
    }

    /// How it ended, in a line; none while it runs.
    pub fn outcome(&self) -> Option<String> {
        let counts = format!(
            "described {} → {} of {} files, stale {} → {}",
            self.before.described,
            self.now.described,
            self.now.files,
            self.before.stale,
            self.now.stale
        );
        match &self.state {
            RunState::Running => None,
            RunState::Done => Some(format!("Done: {counts}")),
            RunState::Stopped => Some(format!("Stopped: {counts}")),
            RunState::Failed { error } => Some(format!("Failed: {error}")),
        }
    }
}

/// What `GraphFind` found.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Hit {
    pub path: String,
    pub node: Option<String>,
    pub kind: String,
    pub summary: String,
}

/// `1m 05s` for a time in milliseconds.
pub fn elapsed(ms: i64) -> String {
    let seconds = ms.max(0) / 1000;
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, s) => format!("{s}s"),
        (0, m, s) => format!("{m}m {s:02}s"),
        (h, m, _) => format!("{h}h {m:02}m"),
    }
}

/// The file's name and the folder it is in.
pub fn split(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((folder, name)) => (name, folder),
        None => (path, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_core_answers() {
        let run: Run = serde_json::from_str(
            r#"{"project_id":"p","argument":"update","model":null,
                "state":{"Failed":{"error":"no model"}},"started_at":1,"ended_at":2,
                "before":{"files":3,"described":1,"stale":1},
                "now":{"files":3,"described":2,"stale":0}}"#,
        )
        .unwrap();
        assert!(!run.running());
        assert_eq!(run.title(), "Updating stale files");
        assert_eq!(run.outcome().unwrap(), "Failed: no model");

        let file: FileDetail = serde_json::from_str(
            r#"{"path":"src/a.rs","lines":10,"summary":"","mark":"Stale","by_user":false,
                "commit":null,"recorded_at":null,
                "nodes":[{"name":"run","kind":"function","line":1,"end_line":4,"summary":"s",
                  "tags":[],"stale":true,"by_user":false,
                  "out":[{"kind":"calls","to":"x","path":null,"node":null,"stale":false}],
                  "used_by":[]}],
                "out":[],"used_by":[]}"#,
        )
        .unwrap();
        assert_eq!(file.mark, Mark::Stale);
        assert_eq!(file.nodes[0].out[0].path, None);

        // An overview written before `bare` was counted.
        let entry: Entry =
            serde_json::from_str(r#"{"path":"a","lines":1,"mark":"Missing","nodes":0}"#).unwrap();
        assert_eq!(entry.bare, 0);
    }

    #[test]
    fn says_a_time_and_splits_a_path() {
        assert_eq!(elapsed(4_900), "4s");
        assert_eq!(elapsed(65_000), "1m 05s");
        assert_eq!(elapsed(3_720_000), "1h 02m");
        assert_eq!(split("src/a/b.rs"), ("b.rs", "src/a"));
        assert_eq!(split("b.rs"), ("b.rs", ""));
    }
}

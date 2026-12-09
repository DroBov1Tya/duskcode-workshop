//! What the page reads: the PentaCore connector as Dusk Code runs it, and what its
//! memory holds as the program reads it, with the words and numbers they are shown as.

use serde::Deserialize;

/// The connector's name in Dusk Code's MCP servers.
pub const CONNECTOR: &str = "pentacore";
/// `resume` lists at most this many goals, steps or questions.
pub const LISTED: usize = 30;

/// One MCP server as `{"Catalog": "McpServers"}` gives it.
#[derive(Debug, Clone, Deserialize)]
pub struct McpServer {
    pub name: String,
    /// The command line or the URL.
    pub target: String,
    #[serde(default)]
    pub remote: bool,
    pub state: serde_json::Value,
}

/// How Dusk Code's PentaCore stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connector {
    /// No MCP server of that name.
    Absent,
    Installed {
        state: State,
        /// Its program; none when it is not a program on this computer.
        binary: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Off,
    Starting,
    Ready,
    Failed(String),
}

impl State {
    pub fn word(&self) -> &str {
        match self {
            State::Off => "Off",
            State::Starting => "Starting",
            State::Ready => "Running",
            State::Failed(_) => "Failed",
        }
    }
}

impl Connector {
    /// PentaCore among the servers.
    pub fn find(servers: &[McpServer]) -> Self {
        let Some(server) = servers.iter().find(|server| server.name == CONNECTOR) else {
            return Connector::Absent;
        };
        let state = match &server.state {
            serde_json::Value::String(word) if word == "Off" => State::Off,
            serde_json::Value::String(word) if word == "Starting" => State::Starting,
            value if value.get("Ready").is_some() => State::Ready,
            value => State::Failed(
                value
                    .get("Failed")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("unknown state")
                    .to_owned(),
            ),
        };
        // A program is started by its path alone; PentaCore takes no arguments.
        let binary =
            (!server.remote && server.target.starts_with('/')).then(|| server.target.clone());
        Connector::Installed { state, binary }
    }
}

/// What the program answers `stats` with.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub home: String,
    pub exists: bool,
    pub files: Vec<FileSize>,
    pub models_bytes: Option<u64>,
    /// When the database was last written, Unix milliseconds.
    pub written: Option<f64>,
    /// The project's name in PentaCore; none outside a project.
    pub project_name: Option<String>,
    pub all: Option<Resume>,
    pub project: Option<Resume>,
    /// Why the database could not be read; the files are still shown.
    pub read_error: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FileSize {
    pub name: String,
    pub bytes: u64,
}

/// PentaCore's `resume` without a task.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Resume {
    pub total_notes: u64,
    pub entities: Vec<EntityCount>,
    pub goals: Vec<Brief>,
    pub active_steps: Vec<Brief>,
    pub open_questions: Vec<Brief>,
    pub checkpoint: Option<Checkpoint>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EntityCount {
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Brief {
    pub id: i64,
    pub title: String,
    pub project: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Checkpoint {
    pub created_at: String,
    pub summary: String,
}

/// What `clear` answers.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Cleared {
    pub deleted: Vec<String>,
    /// Programs still holding a file of the old memory; none when it cannot be told.
    pub still_open: Option<u64>,
}

impl Stats {
    /// The database's files together, the model apart.
    pub fn database_bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }

    pub fn has_database(&self) -> bool {
        !self.files.is_empty()
    }
}

impl Resume {
    pub fn entities(&self) -> u64 {
        self.entities.iter().map(|entity| entity.count).sum()
    }

    /// The entities by type, most first: `host 12 · endpoint 3`.
    pub fn entity_kinds(&self) -> String {
        let mut kinds: Vec<(String, u64)> = Vec::new();
        for entity in &self.entities {
            match kinds.iter_mut().find(|(kind, _)| *kind == entity.kind) {
                Some((_, count)) => *count += entity.count,
                None => kinds.push((entity.kind.clone(), entity.count)),
            }
        }
        kinds.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        kinds
            .iter()
            .map(|(kind, count)| format!("{kind} {count}"))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// A listed number: `30+` when `resume` stopped at its limit.
pub fn listed(count: usize) -> String {
    match count >= LISTED {
        true => format!("{LISTED}+"),
        false => count.to_string(),
    }
}

/// Bytes as people read them: `812 B`, `14.2 KB`, `90.4 MB`.
pub fn bytes(count: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if count < 1000 {
        return format!("{count} B");
    }
    let mut value = count as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn server(name: &str, target: &str, state: serde_json::Value) -> McpServer {
        serde_json::from_value(json!({
            "name": name, "target": target, "remote": false, "state": state, "tools": [],
        }))
        .unwrap()
    }

    #[test]
    fn the_connector_is_found_with_its_state_and_program() {
        assert_eq!(Connector::find(&[]), Connector::Absent);
        let other = server("github", "/bin/gh", json!("Off"));
        assert_eq!(Connector::find(&[other]), Connector::Absent);
        let program = "/Users/me/.local/share/duskcode/connectors/pentacore/v0.8.0/pentacore";
        let ready = server("pentacore", program, json!({ "Ready": ["note"] }));
        assert_eq!(
            Connector::find(&[ready]),
            Connector::Installed {
                state: State::Ready,
                binary: Some(program.into())
            }
        );
        let failed = server("pentacore", "npx pentacore", json!({ "Failed": "gone" }));
        assert_eq!(
            Connector::find(&[failed]),
            Connector::Installed {
                state: State::Failed("gone".into()),
                binary: None
            }
        );
        let off = server("pentacore", program, json!("Off"));
        assert!(matches!(
            Connector::find(&[off]),
            Connector::Installed {
                state: State::Off,
                ..
            }
        ));
    }

    #[test]
    fn resume_is_read_as_pentacore_writes_it() {
        let resume: Resume = serde_json::from_value(json!({
            "total_notes": 5,
            "entities": [
                {"type": "host", "status": "new", "count": 2},
                {"type": "endpoint", "status": "done", "count": 3},
                {"type": "host", "status": "done", "count": 2},
            ],
            "goals": [{"id": 1, "kind": "goal", "parent": null, "project": "a", "status": "open",
                       "title": "Check example.com", "updated_at": "2026-12-09T07:27:40.438Z"}],
            "active_steps": [], "open_questions": [], "checkpoint": null, "recent": [], "tasks": [],
        }))
        .unwrap();
        assert_eq!(resume.total_notes, 5);
        assert_eq!(resume.entities(), 7);
        assert_eq!(resume.entity_kinds(), "host 4 · endpoint 3");
        assert_eq!(resume.goals[0].title, "Check example.com");
    }

    #[test]
    fn numbers_read_plainly() {
        assert_eq!(bytes(812), "812 B");
        assert_eq!(bytes(14_200), "14.2 KB");
        assert_eq!(bytes(90_400_000), "90.4 MB");
        assert_eq!(listed(3), "3");
        assert_eq!(listed(30), "30+");
    }
}

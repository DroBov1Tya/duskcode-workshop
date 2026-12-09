//! The memory itself: PentaCore's folder (`~/.pentacore`), what its database holds as
//! the connector's own program reads it, and clearing it.
//!
//! The database is encrypted with a key only PentaCore's program holds, so the counts are
//! asked of that program over MCP, as an agent asks: `resume` for every project and for
//! this one. It runs on a copy of the database in the temporary folder, so reading never
//! waits on, or writes into, the memory the connector is using.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

/// The database, its write-ahead log and shared memory, the plain database releases up
/// to 0.7.0 kept (copied into a new `brain.db` whenever there is none, so it goes too)
/// with its own, and a copy left half made. Clear deletes these and nothing else.
pub const DATABASE: [&str; 7] = [
    "brain.db",
    "brain.db-wal",
    "brain.db-shm",
    "brain.sqlite",
    "brain.sqlite-wal",
    "brain.sqlite-shm",
    "brain.db.partial",
];
/// Where PentaCore keeps the embedding model it downloads; kept by Clear.
const MODELS: &str = "models";
/// A reading that takes longer than this is given up.
const READ_TIME: Duration = Duration::from_secs(20);
/// How long Clear waits for a PentaCore that was switched off to let go of the files.
const LET_GO_TIME: Duration = Duration::from_secs(5);
/// A project name as PentaCore takes it: at most this many characters.
const MAX_PROJECT_CHARS: usize = 64;

/// PentaCore's folder: `~/.pentacore`, where the connector keeps its memory.
fn home() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(".pentacore"))
}

/// What is on disk: the folder, each database file there with its size, the model's
/// size, and when the database was last written (Unix milliseconds).
fn files(home: &Path) -> Value {
    let mut found = Vec::new();
    let mut written: Option<u128> = None;
    for name in DATABASE {
        let Ok(meta) = fs::metadata(home.join(name)) else {
            continue;
        };
        found.push(json!({ "name": name, "bytes": meta.len() }));
        if let Some(time) = meta.modified().ok().and_then(millis) {
            written = Some(written.map_or(time, |was| was.max(time)));
        }
    }
    let models = home.join(MODELS);
    json!({
        "home": home.display().to_string(),
        "exists": home.is_dir(),
        "files": found,
        "models_bytes": models.is_dir().then(|| size_of(&models)),
        "written": written.map(|time| time as f64),
    })
}

fn millis(time: SystemTime) -> Option<u128> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|since| since.as_millis())
}

/// The bytes of every file under `folder`, links not followed.
fn size_of(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size_of(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |meta| meta.len()),
            _ => 0,
        })
        .sum()
}

/// The name PentaCore gives the project in `folder`, as it names the one it is started
/// in: the folder's name with anything but ASCII letters, digits, `.`, `_` and `-`
/// written as `-`. None outside a project.
pub fn project_name(folder: &str) -> Option<String> {
    let name = Path::new(folder).file_name()?.to_str()?;
    let name: String = name
        .chars()
        .map(
            |c| match c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                true => c,
                false => '-',
            },
        )
        .take(MAX_PROJECT_CHARS)
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The files, and what the memory holds for every project (`all`) and for the project
/// in `folder` (`project`), as `resume` gives them. Without a database, or without the
/// program (`binary` empty), there is nothing to read; when reading fails the files are
/// still given, with the error.
pub fn stats(binary: &str, folder: &str) -> Result<Value> {
    let home = home()?;
    let mut value = files(&home);
    let name = project_name(folder);
    value["project_name"] = json!(name);
    let has_database = ["brain.db", "brain.sqlite"]
        .iter()
        .any(|file| home.join(file).is_file());
    // Without Dusk Code's PentaCore there is no program to read it with.
    if has_database && !binary.is_empty() {
        match read(binary, &home, name.as_deref()) {
            Ok((all, project)) => {
                value["all"] = all;
                value["project"] = project;
            }
            Err(error) => value["read_error"] = json!(format!("{error:#}")),
        }
    }
    Ok(value)
}

/// Runs the connector's program on a copy of the database and asks it.
fn read(binary: &str, home: &Path, project: Option<&str>) -> Result<(Value, Value)> {
    let binary = Path::new(binary);
    ensure!(
        binary.is_absolute()
            && binary.is_file()
            && binary.file_name().and_then(|name| name.to_str()) == Some("pentacore"),
        "the PentaCore connector's program is not where Dusk Code runs it from: {}",
        binary.display()
    );
    let copy = Copy::new(home)?;
    let mut server = Server::start(binary, &copy.folder)?;
    server.initialize()?;
    let all = server.call("resume", json!({ "project": "*" }))?;
    let project = match project {
        Some(project) => server.call("resume", json!({ "project": project }))?,
        None => Value::Null,
    };
    Ok((all, project))
}

/// A copy of the database in a folder of the temporary folder, gone when dropped.
struct Copy {
    folder: PathBuf,
}

impl Copy {
    fn new(home: &Path) -> Result<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let folder =
            std::env::temp_dir().join(format!("pentacore-memory-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let copy = Self { folder };
        // The log holds what was written since the last checkpoint; the shared memory is
        // made again from it.
        for name in [
            "brain.db",
            "brain.db-wal",
            "brain.sqlite",
            "brain.sqlite-wal",
        ] {
            let from = home.join(name);
            if from.is_file() {
                fs::copy(&from, copy.folder.join(name))
                    .with_context(|| format!("cannot copy {}", from.display()))?;
            }
        }
        Ok(copy)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The connector's program, spoken to over MCP on its stdin and stdout.
struct Server {
    child: Child,
    lines: mpsc::Receiver<String>,
    next: u64,
    deadline: Instant,
}

impl Server {
    fn start(binary: &Path, home: &Path) -> Result<Self> {
        let mut child = Command::new(binary)
            .env_clear()
            .env("HOME", std::env::var_os("HOME").unwrap_or_default())
            .env("PATH", "/usr/bin:/bin")
            .env("TMPDIR", std::env::temp_dir())
            .env("PENTACORE_HOME", home)
            .env("RUST_LOG", "error")
            .current_dir(home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("cannot start {}", binary.display()))?;
        let stdout = child.stdout.take().context("no output from PentaCore")?;
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { return };
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Ok(Self {
            child,
            lines,
            next: 0,
            deadline: Instant::now() + READ_TIME,
        })
    }

    fn send(&mut self, message: &Value) -> Result<()> {
        let stdin = self
            .child
            .stdin
            .as_mut()
            .context("PentaCore takes no input")?;
        writeln!(stdin, "{message}")?;
        stdin.flush()?;
        Ok(())
    }

    /// Sends a request and waits for its answer, past any notification.
    fn ask(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            let left = self.deadline.saturating_duration_since(Instant::now());
            let line = match self.lines.recv_timeout(left) {
                Ok(line) => line,
                Err(mpsc::RecvTimeoutError::Timeout) => bail!("PentaCore did not answer in time"),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    bail!("PentaCore stopped before it answered")
                }
            };
            let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if message.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(error) = message.get("error") {
                let text = error.get("message").and_then(Value::as_str).unwrap_or("");
                bail!("PentaCore refused {method}: {text}");
            }
            return Ok(message["result"].take());
        }
    }

    fn initialize(&mut self) -> Result<()> {
        self.ask(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "pentacore-memory", "version": env!("CARGO_PKG_VERSION") },
            }),
        )?;
        self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
    }

    /// Calls a tool and reads the JSON its text answer holds.
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let result = self.ask(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )?;
        let text = result
            .pointer("/content/0/text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if result.get("isError").and_then(Value::as_bool) == Some(true) {
            bail!("PentaCore's {tool} failed: {text}");
        }
        serde_json::from_str(text).with_context(|| format!("cannot read PentaCore's {tool}"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Deletes the database files, keeping the rest of the folder (the embedding model).
/// The page has switched Dusk Code's PentaCore off first; this waits a moment for it to
/// let go of the files. A PentaCore another program runs keeps the copy it has open
/// until it stops: `still_open` counts those still holding a file, when that can be told.
pub fn clear() -> Result<Value> {
    let home = home()?;
    let present: Vec<PathBuf> = DATABASE
        .iter()
        .map(|name| home.join(name))
        .filter(|file| file.exists())
        .collect();
    let started = Instant::now();
    let mut open = holders(&present);
    while open.is_some_and(|count| count > 0) && started.elapsed() < LET_GO_TIME {
        std::thread::sleep(Duration::from_millis(200));
        open = holders(&present);
    }
    let mut deleted = Vec::new();
    for file in &present {
        fs::remove_file(file).with_context(|| format!("cannot delete {}", file.display()))?;
        deleted.push(
            file.file_name()
                .map(|name| name.to_string_lossy().into_owned()),
        );
    }
    Ok(json!({ "deleted": deleted, "still_open": open }))
}

/// How many programs have one of `files` open, by the system's `lsof`; none when it
/// cannot tell.
fn holders(files: &[PathBuf]) -> Option<usize> {
    if files.is_empty() {
        return Some(0);
    }
    let output = Command::new("/usr/sbin/lsof")
        .arg("-t")
        .arg("--")
        .args(files)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    // 1 with nothing printed: no program has them open.
    let text = String::from_utf8(output.stdout).ok()?;
    if !output.status.success() && !text.trim().is_empty() {
        return None;
    }
    let mut pids: Vec<&str> = text.split_whitespace().collect();
    pids.sort_unstable();
    pids.dedup();
    Some(pids.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_named_as_pentacore_names_it() {
        assert_eq!(project_name("/Users/me/My App").as_deref(), Some("My-App"));
        assert_eq!(
            project_name("/Users/me/dusk_code").as_deref(),
            Some("dusk_code")
        );
        assert_eq!(project_name(""), None);
        assert_eq!(project_name("/").as_deref(), None);
        assert_eq!(
            project_name(&format!("/x/{}", "a".repeat(80)))
                .unwrap()
                .len(),
            64
        );
    }

    /// Writes a memory with the real program, reads it, clears it and reads it empty, in
    /// a home of its own. Runs only when `PENTACORE_TEST_BINARY` names a PentaCore
    /// program; it never touches the user's `~/.pentacore`.
    #[test]
    fn a_memory_is_read_and_cleared_by_the_program() {
        let Some(binary) = std::env::var_os("PENTACORE_TEST_BINARY") else {
            eprintln!("PENTACORE_TEST_BINARY is not set; skipped");
            return;
        };
        let binary = PathBuf::from(binary);
        let home =
            std::env::temp_dir().join(format!("pentacore-memory-home-{}", std::process::id()));
        let memory = home.join(".pentacore");
        fs::create_dir_all(memory.join("models")).unwrap();
        fs::write(memory.join("models/model.onnx"), "weights").unwrap();
        // SAFETY: the only test that reads HOME.
        unsafe { std::env::set_var("HOME", &home) };
        {
            let mut server = Server::start(&binary, &memory).unwrap();
            server.initialize().unwrap();
            let goal = json!({ "kind": "goal", "title": "Check example.com", "project": "app" });
            server.call("note", goal).unwrap();
            let lesson = json!({ "kind": "lesson", "title": "A lesson", "project": "other" });
            server.call("note", lesson).unwrap();
            let host = json!({ "type": "host", "key": "a.example.com", "project": "app" });
            server.call("upsert_entity", host).unwrap();
        }
        let read = stats(binary.to_str().unwrap(), "/Users/me/app").unwrap();
        assert_eq!(read["read_error"], Value::Null, "{read}");
        assert_eq!(read["project_name"], "app");
        assert!(read["all"]["total_notes"].as_u64().unwrap() >= 2, "{read}");
        assert_eq!(read["all"]["goals"].as_array().unwrap().len(), 1);
        assert_eq!(read["project"]["entities"][0]["count"], 1);
        assert_eq!(read["models_bytes"], 7);
        assert!(read["written"].is_number());

        let cleared = clear().unwrap();
        assert_eq!(cleared["deleted"][0], "brain.db", "{cleared}");
        assert_eq!(cleared["still_open"], 0);
        assert!(memory.join("models/model.onnx").is_file());
        let empty = stats(binary.to_str().unwrap(), "/Users/me/app").unwrap();
        assert_eq!(empty["files"], json!([]));
        assert_eq!(empty["all"], Value::Null);
        let _ = fs::remove_dir_all(&home);
    }
}

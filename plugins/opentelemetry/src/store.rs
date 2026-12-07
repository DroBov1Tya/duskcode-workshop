//! The buffer on disk: events and counters waiting to be sent, and how delivery went.
//! Every change runs under a lock file and is written to a temporary file readable by
//! the owner only, which then replaces the old one, so a hook and the panel never see
//! half a state.

use std::{
    collections::{BTreeMap, VecDeque},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Events kept at most; the oldest go first and are counted in `dropped`.
pub const MAX_EVENTS: usize = 10_000;

const STATE_FILE: &str = "state.json";
const LOCK_FILE: &str = "lock";

pub type Attributes = BTreeMap<String, Value>;
pub type Labels = BTreeMap<String, String>;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub seq: u64,
    pub name: String,
    pub at_ms: u64,
    pub attributes: Attributes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Counter {
    pub name: String,
    pub attributes: Labels,
    pub value: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// A random id made once, so batches of one install can be told apart.
    pub install_id: String,
    /// Dusk Code's version, as its last start reported it.
    pub app_version: Option<String>,
    pub next_seq: u64,
    /// Where the counters' current window began.
    pub window_start_ms: u64,
    pub dropped: u64,
    pub events: VecDeque<Event>,
    pub counters: Vec<Counter>,
    pub delivery: crate::delivery::Delivery,
}

/// What one send carries: a copy of the buffer at `end_ms`.
#[derive(Clone, Debug)]
pub struct Batch {
    pub events: Vec<Event>,
    pub counters: Vec<Counter>,
    pub dropped: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    /// The counters are running totals since `start_ms`, kept after a taken send; else
    /// they are what came in since the last taken send, and go with it.
    pub cumulative: bool,
}

/// The parts of a batch a receiver can take separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Events,
    /// The counters and the dropped count.
    Counters,
}

impl State {
    fn ensure_identity(&mut self, now: u64) {
        if self.install_id.is_empty() {
            self.install_id = uuid::Uuid::new_v4().to_string();
        }
        if self.window_start_ms == 0 {
            self.window_start_ms = now;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty() && self.counters.is_empty() && self.dropped == 0
    }

    pub fn push_event(&mut self, name: &str, attributes: Attributes, at_ms: u64) {
        self.next_seq += 1;
        self.events.push_back(Event {
            seq: self.next_seq,
            name: name.to_owned(),
            at_ms,
            attributes,
        });
        while self.events.len() > MAX_EVENTS {
            self.events.pop_front();
            self.dropped += 1;
        }
    }

    pub fn add(&mut self, name: &str, attributes: Labels, amount: u64) {
        let index = match self
            .counters
            .iter()
            .position(|counter| counter.name == name && counter.attributes == attributes)
        {
            Some(index) => index,
            None => {
                self.counters.push(Counter {
                    name: name.to_owned(),
                    attributes,
                    value: 0,
                });
                self.counters.len() - 1
            }
        };
        let counter = &mut self.counters[index];
        counter.value = counter.value.saturating_add(amount);
    }

    pub fn snapshot(&self, now: u64, cumulative: bool) -> Batch {
        Batch {
            events: self.events.iter().cloned().collect(),
            counters: self.counters.clone(),
            dropped: self.dropped,
            start_ms: self.window_start_ms,
            end_ms: now,
            cumulative,
        }
    }

    /// Takes out what `batch` carried of `part`, keeping what came in since. Running
    /// totals stay.
    pub fn commit(&mut self, batch: &Batch, part: Part) {
        match part {
            Part::Events => {
                if let Some(last) = batch.events.last() {
                    self.events.retain(|event| event.seq > last.seq);
                }
            }
            Part::Counters if batch.cumulative => {}
            Part::Counters => {
                for sent in &batch.counters {
                    if let Some(counter) = self.counters.iter_mut().find(|counter| {
                        counter.name == sent.name && counter.attributes == sent.attributes
                    }) {
                        counter.value = counter.value.saturating_sub(sent.value);
                    }
                }
                self.counters.retain(|counter| counter.value > 0);
                self.dropped = self.dropped.saturating_sub(batch.dropped);
                self.window_start_ms = batch.end_ms;
            }
        }
    }

    pub fn clear(&mut self, now: u64) {
        self.events.clear();
        self.counters.clear();
        self.dropped = 0;
        self.window_start_ms = now;
    }
}

/// The plugin's data folder.
pub struct Data {
    dir: PathBuf,
}

impl Data {
    pub fn from_env() -> Result<Self> {
        let dir =
            std::env::var_os("DUSKCODE_PLUGIN_DATA").context("DUSKCODE_PLUGIN_DATA is not set")?;
        Ok(Self::new(dir.into()))
    }

    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Runs `change` on the state under the lock, then writes it back if it changed,
    /// also when `change` fails.
    pub fn with<R>(&self, change: impl FnOnce(&mut State) -> Result<R>) -> Result<R> {
        fs::create_dir_all(&self.dir)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(LOCK_FILE))?;
        lock.lock()?;
        let file = self.dir.join(STATE_FILE);
        let mut state = load(&file)?;
        state.ensure_identity(now_ms());
        let before = state.clone();
        let result = change(&mut state);
        if state != before || !file.exists() {
            save(&file, &state)?;
        }
        result
    }
}

fn load(file: &Path) -> Result<State> {
    match File::open(file) {
        Ok(opened) => serde_json::from_reader(io::BufReader::new(opened))
            .with_context(|| format!("cannot read {}", file.display())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(State::default()),
        Err(error) => Err(error.into()),
    }
}

/// Writes `state` to a temporary file readable by the owner only, then renames it over
/// `file`.
fn save(file: &Path, state: &State) -> Result<()> {
    let temp = file.with_extension("tmp");
    let mut options = OpenOptions::new();
    options.create(true).write(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut written = options.open(&temp)?;
    serde_json::to_writer(&mut written, state)?;
    written.flush()?;
    written.sync_all()?;
    fs::rename(temp, file)?;
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("otel-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_oldest_events_go_and_are_counted() {
        let mut state = State::default();
        for at in 0..(MAX_EVENTS as u64 + 3) {
            state.push_event("tick", Attributes::new(), at);
        }
        assert_eq!(state.events.len(), MAX_EVENTS);
        assert_eq!(state.dropped, 3);
        assert_eq!(state.events.front().unwrap().seq, 4);
    }

    #[test]
    fn a_commit_takes_out_only_what_was_sent() {
        let mut state = State::default();
        let labels = Labels::from([("control".into(), "composer.send".into())]);
        state.push_event("a", Attributes::new(), 1);
        state.add("ui.press", labels.clone(), 2);
        state.dropped = 1;
        let batch = state.snapshot(10, false);
        // What comes in while the batch is on its way.
        state.push_event("b", Attributes::new(), 11);
        state.add("ui.press", labels.clone(), 3);
        state.add("turn.end", Labels::new(), 1);
        state.dropped += 4;

        state.commit(&batch, Part::Events);
        assert_eq!(
            state.events.iter().map(|e| &e.name).collect::<Vec<_>>(),
            ["b"]
        );
        assert_eq!(state.counters[0].value, 5);

        state.commit(&batch, Part::Counters);
        let left: Vec<_> = state.counters.iter().map(|c| (&*c.name, c.value)).collect();
        assert_eq!(left, [("ui.press", 3), ("turn.end", 1)]);
        assert_eq!(state.dropped, 4);
        assert_eq!(state.window_start_ms, 10);
    }

    #[test]
    fn running_totals_stay_after_a_send() {
        let mut state = State {
            window_start_ms: 5,
            ..State::default()
        };
        state.push_event("a", Attributes::new(), 6);
        state.add("ui.press", Labels::new(), 2);
        let batch = state.snapshot(10, true);
        state.add("ui.press", Labels::new(), 1);
        state.commit(&batch, Part::Events);
        state.commit(&batch, Part::Counters);
        assert!(state.events.is_empty(), "events go either way");
        assert_eq!(state.counters[0].value, 3);
        assert_eq!(state.window_start_ms, 5, "the start stays fixed");
        assert_eq!(state.snapshot(20, true).start_ms, 5);
    }

    #[test]
    fn changes_persist_privately() {
        let dir = temp_dir();
        let data = Data::new(dir.clone());
        data.with(|state| {
            state.add("x", Labels::new(), 1);
            Ok(())
        })
        .unwrap();
        let (id, value) = data
            .with(|state| Ok((state.install_id.clone(), state.counters[0].value)))
            .unwrap();
        assert_eq!(value, 1);
        assert_eq!(id.len(), 36);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join(STATE_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}

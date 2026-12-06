//! What the window keeps between runs: preferences, layout and unsent drafts, as one JSON
//! file in the plugin's data folder (`DUSKCODE_PLUGIN_DATA`), the only place this program
//! may write. Written to a temporary file and renamed, so a kill leaves the old one whole.

use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Map, Value};

/// All values together, as the page's store allowed before.
const MAX_BYTES: usize = 96_000_000;

pub struct Store {
    /// None when the program runs outside the app: then nothing is kept.
    path: Option<PathBuf>,
    values: BTreeMap<String, String>,
}

/// The page's changes since its last save.
#[derive(Deserialize)]
pub struct Patch {
    changes: BTreeMap<String, Value>,
}

impl Store {
    pub fn open() -> Self {
        let path = std::env::var_os("DUSKCODE_PLUGIN_DATA")
            .filter(|folder| !folder.is_empty())
            .map(|folder| PathBuf::from(folder).join("ui.json"));
        let values = path.as_deref().map(read).unwrap_or_default();
        Self { path, values }
    }

    pub fn values(&self) -> &BTreeMap<String, String> {
        &self.values
    }

    /// A text sets a value, null removes it; an object changes the named entries of a
    /// value that is itself a JSON object (the drafts, one entry a conversation).
    pub fn patch(&mut self, patch: Patch) -> Result<()> {
        ensure!(patch.changes.len() <= 100, "too many changes at once");
        let mut values = self.values.clone();
        for (key, change) in patch.changes {
            ensure!(known_key(&key), "unknown preference");
            match change {
                Value::Null => {
                    values.remove(&key);
                }
                Value::String(text) => {
                    values.insert(key, text);
                }
                Value::Object(delta) => {
                    let mut merged: Map<String, Value> = values
                        .get(&key)
                        .and_then(|old| serde_json::from_str(old).ok())
                        .unwrap_or_default();
                    for (name, item) in delta {
                        ensure!(name.len() <= 8192, "draft key is too large");
                        if item.is_null() {
                            merged.remove(&name);
                        } else {
                            merged.insert(name, item);
                        }
                    }
                    values.insert(key, serde_json::to_string(&merged)?);
                }
                _ => anyhow::bail!("invalid preference"),
            }
        }
        let size: usize = values.values().map(String::len).sum();
        ensure!(size <= MAX_BYTES, "Saved drafts exceed 96 MB.");
        if let Some(path) = &self.path {
            write(path, &values)?;
        }
        self.values = values;
        Ok(())
    }
}

fn read(path: &Path) -> BTreeMap<String, String> {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(path: &Path, values: &BTreeMap<String, String>) -> Result<()> {
    let temporary = path.with_extension("json.new");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .open(&temporary)
        .context("cannot write in the plugin's data folder")?;
    file.write_all(&serde_json::to_vec(values)?)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    Ok(())
}

fn known_key(key: &str) -> bool {
    key.len() <= 200
        && !key.contains(char::is_control)
        && (key.starts_with("compact.")
            || key.starts_with("dusk.chat.")
            || matches!(
                key,
                "dusk.theme"
                    | "dusk.workbench.models"
                    | "folded"
                    | "sectionsFolded"
                    | "next"
                    | "noside"
            ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn patch(changes: Value) -> Patch {
        serde_json::from_value(json!({ "changes": changes, "client": "c", "seq": 1 })).unwrap()
    }

    #[test]
    fn drafts_merge_by_entry_and_survive_a_reopen() {
        let folder = std::env::temp_dir().join(format!("compact-state-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("ui.json");
        let mut store = Store {
            path: Some(path.clone()),
            values: BTreeMap::new(),
        };
        store
            .patch(patch(
                json!({ "dusk.theme": "dark", "compact.drafts": { "a": "one", "b": "two" } }),
            ))
            .unwrap();
        store
            .patch(patch(
                json!({ "compact.drafts": { "a": null, "c": "three" } }),
            ))
            .unwrap();
        assert!(store.patch(patch(json!({ "other": "x" }))).is_err());
        let again = read(&path);
        assert_eq!(again["dusk.theme"], "dark");
        let drafts: Value = serde_json::from_str(&again["compact.drafts"]).unwrap();
        assert_eq!(drafts, json!({ "b": "two", "c": "three" }));
        store.patch(patch(json!({ "dusk.theme": null }))).unwrap();
        assert!(!read(&path).contains_key("dusk.theme"));
        fs::remove_dir_all(folder).unwrap();
    }
}

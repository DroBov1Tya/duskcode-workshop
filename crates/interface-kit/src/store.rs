//! What the window keeps between runs (the look, the chat last shown, folded projects),
//! as one JSON file, `<name>.json`, in the plugin's data folder (`DUSKCODE_PLUGIN_DATA`), the only place
//! this program may write. Written beside and renamed, so a kill leaves the old one whole.

use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde_json::Value;

const MAX_KEYS: usize = 64;
const MAX_BYTES: usize = 1024 * 1024;

pub struct Store {
    /// None when the program runs outside the app: then nothing is kept.
    path: Option<PathBuf>,
    values: BTreeMap<String, Value>,
}

impl Store {
    pub fn open(name: &str) -> Self {
        let path = std::env::var_os("DUSKCODE_PLUGIN_DATA")
            .filter(|folder| !folder.is_empty())
            .map(|folder| PathBuf::from(folder).join(format!("{name}.json")));
        let values = path.as_deref().map(read).unwrap_or_default();
        Self { path, values }
    }

    pub fn values(&self) -> &BTreeMap<String, Value> {
        &self.values
    }

    /// Sets each named value; null removes it.
    pub fn save(&mut self, changes: BTreeMap<String, Value>) -> Result<()> {
        let mut values = self.values.clone();
        for (key, value) in changes {
            ensure!(
                !key.is_empty() && key.len() <= 64 && key.is_ascii(),
                "a kept value has a short plain name"
            );
            if value.is_null() {
                values.remove(&key);
            } else {
                values.insert(key, value);
            }
        }
        ensure!(values.len() <= MAX_KEYS, "too many kept values");
        let bytes = serde_json::to_vec(&values)?;
        ensure!(bytes.len() <= MAX_BYTES, "the kept values are too large");
        if let Some(path) = &self.path {
            write(path, &bytes)?;
        }
        self.values = values;
        Ok(())
    }
}

fn read(path: &Path) -> BTreeMap<String, Value> {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = path.with_extension("json.new");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .open(&temporary)
        .context("cannot write in the plugin's data folder")?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn values_are_set_removed_and_read_back() {
        let folder = std::env::temp_dir().join(format!("interface-store-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("test.json");
        let mut store = Store {
            path: Some(path.clone()),
            values: BTreeMap::new(),
        };
        let changes = |value: Value| serde_json::from_value(value).unwrap();
        store
            .save(changes(json!({ "look": "dark", "chat": "a" })))
            .unwrap();
        store.save(changes(json!({ "chat": null }))).unwrap();
        assert!(store.save(changes(json!({ "": 1 }))).is_err());
        assert_eq!(read(&path), changes(json!({ "look": "dark" })));
        fs::remove_dir_all(folder).unwrap();
    }
}

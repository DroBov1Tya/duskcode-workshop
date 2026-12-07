//! What the core asks of a command, as it sends it: where it may write, where not even
//! inside a writable folder, and what it may not see at all. Reading elsewhere and the
//! network stay open. A field this program does not know is refused: a rule it would
//! leave out is not kept.

use std::path::PathBuf;

use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// Folders it may write in, with everything under them; `/` is anywhere.
    pub writable: Vec<PathBuf>,
    /// Folders closed to writing inside a writable one; a folder of `writable` under one
    /// of them stays open.
    pub read_only: Vec<PathBuf>,
    /// Folders it may neither read nor write.
    pub hidden: Vec<PathBuf>,
}

impl Policy {
    pub fn check(&self) -> Result<()> {
        let all = self
            .writable
            .iter()
            .chain(&self.read_only)
            .chain(&self.hidden);
        for path in all {
            ensure!(
                path.is_absolute(),
                "{} is not an absolute path",
                path.display()
            );
        }
        Ok(())
    }

    /// The writable folders inside a read-only one, which are opened again there.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn reopened(&self) -> impl Iterator<Item = &PathBuf> {
        self.writable.iter().filter(|folder| {
            self.read_only
                .iter()
                .any(|closed| folder.starts_with(closed))
        })
    }
}

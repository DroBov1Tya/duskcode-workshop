//! Linux: Landlock, the kernel's own sandbox for unprivileged processes, applied to this
//! process before it runs the command: reading what is not hidden, writing only in the
//! writable folders.
//!
//! Landlock grants and never denies, so a hidden folder is hidden by granting everything
//! around it: each folder on the way down to it is opened entry by entry, all but the
//! hidden one. What appears there later stays closed. For the same reason it cannot close
//! a folder inside a writable one, so a policy with read-only folders is refused; the core
//! sends none on Linux.

use std::{
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Result, anyhow, ensure};
use landlock::{
    ABI, Access, AccessFs, BitFlags, CompatLevel, Compatible, Ruleset, RulesetAttr, RulesetCreated,
    RulesetCreatedAttr, path_beneath_rules,
};

use crate::policy::Policy;

/// The oldest Landlock, in kernels since 5.13, is enough for the file rules.
const ABI_VERSION: ABI = ABI::V1;

/// Runs `line` confined in this program's place; returns only when it could not.
pub fn run(policy: &Policy, line: &[String]) -> anyhow::Error {
    if let Err(error) = confine(policy) {
        return error;
    }
    let (program, arguments) = line.split_first().expect("a command line has a program");
    let error = Command::new(program).args(arguments).exec();
    anyhow!(error).context(format!("cannot start {program}"))
}

fn confine(policy: &Policy) -> Result<()> {
    ensure!(
        policy.read_only.is_empty(),
        "Landlock cannot close a folder inside a writable one"
    );
    // A file removed while the rules are made can fail them (some file systems fail
    // fstat on its open descriptor then): once more.
    let rules = rules(policy).or_else(|_| rules(policy))?;
    rules.restrict_self()?;
    Ok(())
}

fn rules(policy: &Policy) -> Result<RulesetCreated> {
    let all = AccessFs::from_all(ABI_VERSION);
    let read = AccessFs::from_read(ABI_VERSION);
    // `> /dev/null` opens it with O_TRUNC; ioctls on the terminal stay closed.
    let device_rights: BitFlags<AccessFs> = all & (AccessFs::WriteFile | AccessFs::Truncate);
    let devices = ["/dev/null", "/dev/zero", "/dev/tty"];
    let created = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(all)?
        .create()?
        .add_rules(path_beneath_rules(readable(&policy.hidden), read))?
        .add_rules(path_beneath_rules(devices, device_rights))?
        .add_rules(path_beneath_rules(&policy.writable, all))?;
    Ok(created)
}

/// What to grant so that everything but `hidden` can be read.
fn readable(hidden: &[PathBuf]) -> Vec<PathBuf> {
    let mut open = Vec::new();
    grant(Path::new("/"), hidden, &mut open);
    open
}

fn grant(folder: &Path, hidden: &[PathBuf], open: &mut Vec<PathBuf>) {
    if hidden.iter().any(|closed| folder.starts_with(closed)) {
        return;
    }
    if !hidden.iter().any(|closed| closed.starts_with(folder)) {
        open.push(folder.to_path_buf());
        return;
    }
    // A folder that cannot be listed stays closed.
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        // A link is granted where it leads, so one into or around a hidden folder stays
        // closed.
        if entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
            let leads_in = path.canonicalize().map_or(true, |target| {
                hidden
                    .iter()
                    .any(|closed| target.starts_with(closed) || closed.starts_with(&target))
            });
            if leads_in {
                continue;
            }
        }
        grant(&path, hidden, open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_but_the_hidden_folder_is_granted() {
        let root = std::env::temp_dir().join(format!("sandbox-grant-{}", std::process::id()));
        let (open, closed) = (root.join("open"), root.join("closed"));
        for folder in [&open, &closed] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let granted = readable(std::slice::from_ref(&closed));
        assert!(granted.contains(&open));
        assert!(!granted.iter().any(|path| path.starts_with(&closed)));
        assert!(!granted.contains(&PathBuf::from("/")));
        std::fs::remove_dir_all(&root).unwrap();
    }
}

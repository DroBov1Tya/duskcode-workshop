//! macOS: a Seatbelt profile written for the command, run by `sandbox-exec`: everything
//! allowed but writing outside the writable folders, writing in the read-only ones and
//! any access to the hidden ones. `sandbox-exec` is deprecated in name only; the system
//! and Apple's own tools still use it.

use std::{os::unix::process::CommandExt, path::Path, process::Command};

use anyhow::{Result, anyhow, ensure};

use crate::policy::Policy;

const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// Runs `line` confined in this program's place; returns only when it could not.
pub fn run(policy: &Policy, line: &[String]) -> anyhow::Error {
    match command(policy, line) {
        Ok(mut command) => anyhow!(command.exec()).context("cannot start sandbox-exec"),
        Err(error) => error,
    }
}

fn command(policy: &Policy, line: &[String]) -> Result<Command> {
    ensure!(
        Path::new(SANDBOX_EXEC).is_file(),
        "this Mac has no {SANDBOX_EXEC}"
    );
    let mut sandboxed = Command::new(SANDBOX_EXEC);
    sandboxed.arg("-p").arg(profile(policy)?).args(line);
    Ok(sandboxed)
}

fn profile(policy: &Policy) -> Result<String> {
    let mut profile = String::from(
        "(version 1)\n(allow default)\n(deny file-write*)\n(allow file-write*\n  \
         (literal \"/dev/null\") (literal \"/dev/zero\") (literal \"/dev/dtracehelper\")\n  \
         (regex #\"^/dev/tty\") (regex #\"^/dev/fd/\")",
    );
    for folder in &policy.writable {
        profile.push_str(&format!("\n  (subpath {})", quoted(folder)?));
    }
    profile.push_str(")\n");
    for folder in &policy.hidden {
        profile.push_str(&format!(
            "(deny file-read* file-write* (subpath {}))\n",
            quoted(folder)?
        ));
    }
    for folder in &policy.read_only {
        profile.push_str(&format!(
            "(deny file-write* (subpath {}))\n",
            quoted(folder)?
        ));
    }
    // After the closed ones: the later rule wins in Seatbelt.
    for folder in policy.reopened() {
        profile.push_str(&format!(
            "(allow file-read* file-write* (subpath {}))\n",
            quoted(folder)?
        ));
    }
    Ok(profile)
}

/// A path as a profile string; one that could break out of the string is refused.
fn quoted(path: &Path) -> Result<String> {
    let Some(text) = path.to_str() else {
        anyhow::bail!("{} cannot be named in a sandbox profile", path.display());
    };
    ensure!(
        !text
            .chars()
            .any(|c| c.is_control() || c == '"' || c == '\\'),
        "{} cannot be named in a sandbox profile",
        path.display()
    );
    Ok(format!("\"{text}\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_could_leave_the_string_is_refused() {
        assert!(quoted(Path::new("/a\"b")).is_err());
        assert!(quoted(Path::new("/a\\b")).is_err());
        assert!(quoted(Path::new("/a\nb")).is_err());
        assert_eq!(quoted(Path::new("/a b")).unwrap(), "\"/a b\"");
    }

    #[test]
    fn a_reopened_folder_comes_after_the_one_it_is_in() {
        let policy = Policy {
            writable: vec!["/".into(), "/main/own".into()],
            read_only: vec!["/main".into()],
            hidden: vec!["/keys".into()],
        };
        let profile = profile(&policy).unwrap();
        let closed = profile
            .find("(deny file-write* (subpath \"/main\"))")
            .unwrap();
        let reopened = profile
            .find("(allow file-read* file-write* (subpath \"/main/own\"))")
            .unwrap();
        assert!(closed < reopened, "{profile}");
        assert!(profile.contains("(deny file-read* file-write* (subpath \"/keys\"))"));
    }
}

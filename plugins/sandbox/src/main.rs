//! The command wrapper of Dusk Code's Sandbox plugin. The core starts every command a chat
//! confines as
//!
//! ```text
//! sandbox --policy <json> -- sh -c <command>
//! ```
//!
//! in the command's folder and with its environment. This program confines itself as the
//! policy says (Seatbelt on macOS, Landlock on Linux) and then runs the words after `--`
//! in its place, so the core keeps the process group, the output and the timeout. When the
//! policy cannot be kept here it exits with an error and nothing runs.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod policy;

use std::process::ExitCode;

use anyhow::{Context, Result, bail};

use policy::Policy;

/// The exit code of a command that could not be started, as a shell has it.
const NOT_STARTED: u8 = 126;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    // Only returns when the command could not take this program's place.
    let error = match read(&words) {
        Ok((policy, line)) => run(&policy, line),
        Err(error) => error,
    };
    eprintln!("sandbox: {error:#}");
    ExitCode::from(NOT_STARTED)
}

/// The policy and the command line, from `--policy <json> -- <program> <arguments>`.
fn read(words: &[String]) -> Result<(Policy, &[String])> {
    let [flag, json, dashes, line @ ..] = words else {
        bail!("usage: sandbox --policy <json> -- <program> [arguments]");
    };
    if flag != "--policy" || dashes != "--" || line.is_empty() {
        bail!("usage: sandbox --policy <json> -- <program> [arguments]");
    }
    let policy: Policy = serde_json::from_str(json).context("the policy is not valid")?;
    policy.check()?;
    Ok((policy, line))
}

#[cfg(target_os = "macos")]
fn run(policy: &Policy, line: &[String]) -> anyhow::Error {
    macos::run(policy, line)
}

#[cfg(target_os = "linux")]
fn run(policy: &Policy, line: &[String]) -> anyhow::Error {
    linux::run(policy, line)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn run(_: &Policy, _: &[String]) -> anyhow::Error {
    anyhow::anyhow!("this system has no sandbox for commands")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &[&str]) -> Vec<String> {
        line.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn the_line_is_the_policy_then_the_command() {
        let json = r#"{"writable": ["/tmp"], "read_only": [], "hidden": []}"#;
        let line = words(&["--policy", json, "--", "sh", "-c", "ls"]);
        let (policy, command) = read(&line).unwrap();
        assert_eq!(policy.writable, ["/tmp"].map(std::path::PathBuf::from));
        assert_eq!(command, ["sh", "-c", "ls"]);
        for wrong in [
            words(&["--policy", json, "--"]),
            words(&["--policy", json, "sh"]),
            words(&["--rules", json, "--", "sh"]),
            words(&["--policy", "{}", "--", "sh"]),
            words(&[
                "--policy",
                r#"{"writable": [], "read_only": [], "hidden": [], "network": false}"#,
                "--",
                "sh",
            ]),
            words(&[
                "--policy",
                r#"{"writable": ["tmp"], "read_only": [], "hidden": []}"#,
                "--",
                "sh",
            ]),
        ] {
            assert!(read(&wrong).is_err(), "{wrong:?}");
        }
    }
}

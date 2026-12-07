//! The wrapper as the core starts it: `sandbox --policy <json> -- sh -c <command>`.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::json;

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sandbox-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

/// Whether `script` succeeds under `policy`, run as the core runs a command.
fn run(policy: &serde_json::Value, script: &str) -> bool {
    Command::new(env!("CARGO_BIN_EXE_sandbox"))
        .arg("--policy")
        .arg(policy.to_string())
        .args(["--", "sh", "-c", script])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Where this machine has no sandbox to confine with, as a kernel without Landlock.
fn confines_here() -> bool {
    run(
        &json!({"writable": ["/"], "read_only": [], "hidden": []}),
        "true",
    )
}

#[test]
fn a_confined_command_writes_only_in_the_writable_folder() {
    if !confines_here() {
        eprintln!("no sandbox on this machine; skipped");
        return;
    }
    let root = folder("writes");
    let (open, closed) = (root.join("open"), root.join("closed"));
    for folder in [&open, &closed] {
        std::fs::create_dir_all(folder).unwrap();
    }
    std::fs::write(closed.join("key"), "secret").unwrap();
    let policy = json!({"writable": [open], "read_only": [], "hidden": [closed]});
    let shell = |script: String| run(&policy, &script);
    assert!(shell(format!("echo yes > {}/file", open.display())));
    assert!(!shell(format!("echo no > {}/file", root.display())));
    assert!(!shell(format!("cat {}/key", closed.display())));
    assert!(!shell(format!("ls {}", closed.display())));
    assert!(
        shell(format!("cat {}/file", open.display())),
        "reading stays open"
    );
    assert!(!root.join("file").exists());
    std::fs::remove_dir_all(&root).unwrap();
}

/// A team member's guard (macOS): the user's checkout is read and never written, its own
/// worktree is written even inside it, and everything else is as without one.
#[cfg(target_os = "macos")]
#[test]
fn a_guarded_command_reads_the_closed_folder_and_writes_everywhere_else() {
    let root = folder("guard");
    let (checkout, other) = (root.join("checkout"), root.join("other"));
    let own = checkout.join("worktrees/own");
    for folder in [&own, &other] {
        std::fs::create_dir_all(folder).unwrap();
    }
    std::fs::write(checkout.join("kept"), "the user's\n").unwrap();
    let policy = json!({"writable": ["/", own], "read_only": [checkout], "hidden": []});
    let shell = |script: String| run(&policy, &script);
    assert!(shell(format!("cat {}/kept", checkout.display())));
    assert!(!shell(format!("echo no > {}/a.txt", checkout.display())));
    assert!(!shell(format!("echo no >> {}/kept", checkout.display())));
    assert!(!shell(format!("rm {}/kept", checkout.display())));
    assert!(!shell(format!(
        "cd {} && echo no > a.txt",
        checkout.display()
    )));
    assert!(shell(format!("echo yes > {}/a.txt", own.display())));
    assert!(shell(format!("echo yes > {}/a.txt", other.display())));
    assert!(!checkout.join("a.txt").exists());
    assert_eq!(
        std::fs::read_to_string(checkout.join("kept")).unwrap(),
        "the user's\n"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

/// Linux cannot close a folder inside a writable one: such a policy runs nothing.
#[cfg(target_os = "linux")]
#[test]
fn a_guard_is_refused_on_linux() {
    let root = folder("guard");
    let marker = root.join("ran");
    let policy = json!({"writable": ["/"], "read_only": [root], "hidden": []});
    assert!(!run(&policy, &format!("touch {}", marker.display())));
    assert!(!marker.exists());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_policy_it_cannot_read_runs_nothing() {
    let root = folder("unknown");
    let marker = root.join("ran");
    let policy = json!({"writable": ["/"], "read_only": [], "hidden": [], "network": false});
    assert!(!run(&policy, &format!("touch {}", marker.display())));
    assert!(!Path::new(&marker).exists());
    std::fs::remove_dir_all(&root).unwrap();
}

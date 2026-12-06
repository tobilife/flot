//! A push that loses the race to the remote's runs ref tries again, and
//! one that keeps losing gives up and says so.

use std::path::Path;
use std::time::Duration;

use crate::engine::git::Git;
use crate::service::{fault_kind, FaultKind};

use super::super::RUNS_REF;
use super::land;

fn git(dir: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", dir.join("no-global-gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// A repository and a bare remote whose runs ref holds `f/1.json`.
fn shared() -> (tempfile::TempDir, tempfile::TempDir, String) {
    let (local, remote) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    git(local.path(), &["init", "-q"]);
    git(remote.path(), &["init", "-q", "--bare"]);
    let url = remote.path().to_str().unwrap().to_string();
    let here = Git::open(local.path()).unwrap();
    land(&here, &url, "f/1.json", &blob(&here, "one"), "one", []).unwrap();
    (local, remote, url)
}

fn blob(git: &Git, text: &str) -> String {
    git.run(&["hash-object", "-w", "--stdin"], Some(text.as_bytes()))
        .unwrap()
}

fn shared_files(remote: &Path) -> String {
    git(remote, &["ls-tree", "-r", "--name-only", RUNS_REF])
}

#[test]
fn a_push_held_off_by_another_tries_again_once_that_one_is_done() {
    let (local, remote, url) = shared();
    let here = Git::open(local.path()).unwrap();
    // Another push holds the ref; it is done by the time this one tries again.
    let lock = remote.path().join("refs/flot/runs.lock");
    std::fs::write(&lock, "").unwrap();
    let waits = std::iter::once_with(|| {
        std::fs::remove_file(&lock).unwrap();
        Duration::ZERO
    });
    let two = blob(&here, "two");
    let landed = land(&here, &url, "f/2.json", &two, "two", waits).unwrap();
    assert!(!landed.unchanged);
    assert!(!lock.exists(), "the push did not wait for the other one");
    assert_eq!(shared_files(remote.path()), "f/1.json\nf/2.json");
}

#[test]
fn a_push_that_never_gets_the_ref_gives_up_and_says_so() {
    let (local, remote, url) = shared();
    let here = Git::open(local.path()).unwrap();
    std::fs::write(remote.path().join("refs/flot/runs.lock"), "").unwrap();
    let two = blob(&here, "two");
    let waits = [Duration::ZERO; 2];
    let error = land(&here, &url, "f/2.json", &two, "two", waits)
        .err()
        .unwrap();
    assert_eq!(
        format!("{error:#}"),
        format!("gave up after 3 tries: other pushes kept changing refs/flot/runs on `{url}`, or holding it, so the run is not there; run `flot push` again")
    );
    assert_eq!(fault_kind(&error), FaultKind::Environment);
    assert_eq!(shared_files(remote.path()), "f/1.json");
}

#[cfg(unix)]
#[test]
fn a_push_the_remote_refuses_for_another_reason_is_not_tried_again() {
    use std::os::unix::fs::PermissionsExt;

    let (local, remote, url) = shared();
    let here = Git::open(local.path()).unwrap();
    let hooks = remote.path().join("hooks");
    let hook = hooks.join("pre-receive");
    std::fs::create_dir_all(&hooks).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho no runs here >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Whatever hooks this host's git configuration names instead.
    git(
        remote.path(),
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    let waits = std::iter::from_fn(|| panic!("a refusal that is not a race is tried again"));
    let two = blob(&here, "two");
    let error = land(&here, &url, "f/2.json", &two, "two", waits)
        .err()
        .unwrap();
    assert!(format!("{error:#}").contains("no runs here"), "{error:#}");
}

//! HEAD checked out outside the work tree: a repository of its own, with
//! the commits and tags a project's version may be read from, that leaves
//! the work tree's repository as it was.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::engine::exec::StopSignal;

use super::super::checkout;

/// What git prints in `dir`, as a host with no git config of its own.
fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// A repository with two commits, the first tagged `v1.2.0`, and work not
/// committed beside HEAD.
fn repository(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(dir, &["add", "a.txt"]);
    git(dir, &["commit", "-qm", "one"]);
    git(dir, &["tag", "-a", "v1.2.0", "-m", "v1.2.0"]);
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    git(dir, &["commit", "-qam", "two"]);
    std::fs::write(dir.join("a.txt"), "not committed\n").unwrap();
    std::fs::write(dir.join("new.txt"), "not added\n").unwrap();
}

/// What the work tree's repository holds that a checkout could change.
fn state(dir: &Path) -> String {
    let git_dir = git(dir, &["rev-parse", "--git-common-dir"]);
    let alternates = dir.join(&git_dir).join("objects/info/alternates");
    format!(
        "{}\n{}\n{}\n{}",
        git(dir, &["worktree", "list", "--porcelain"]),
        git(dir, &["for-each-ref"]),
        git(dir, &["status", "--porcelain"]),
        alternates.exists(),
    )
}

#[test]
fn head_is_checked_out_as_a_repository_with_its_tags_and_the_work_tree_is_left_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let (root, out) = (dir.path().join("root"), dir.path().join("out"));
    std::fs::create_dir_all(&root).unwrap();
    repository(&root);
    let before = state(&root);
    let head = git(&root, &["rev-parse", "HEAD"]);
    let scratch = checkout(&root, &out, Duration::from_secs(60), &StopSignal::default()).unwrap();
    let at = scratch.at("");
    assert_eq!(std::fs::read_to_string(at.join("a.txt")).unwrap(), "two\n");
    assert!(!at.join("new.txt").exists());
    assert_eq!(git(&at, &["rev-parse", "HEAD"]), head);
    // As setuptools-scm and hatch-vcs read a version.
    assert_eq!(
        git(&at, &["describe", "--tags"]),
        format!("v1.2.0-1-g{}", &head[..7])
    );
    assert_eq!(git(&at, &["status", "--porcelain"]), "");
    assert_eq!(state(&root), before);
    drop(scratch);
    assert!(!at.exists());
    assert_eq!(state(&root), before);
}

#[test]
fn a_detached_head_and_a_linked_work_tree_are_checked_out_at_their_own_head() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir_all(&root).unwrap();
    repository(&root);
    let first = git(&root, &["rev-parse", "v1.2.0^{commit}"]);
    let linked = dir.path().join("linked");
    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            &linked.to_string_lossy(),
            "v1.2.0",
        ],
    );
    let before = state(&root);
    let scratch = checkout(
        &linked,
        &dir.path().join("out"),
        Duration::from_secs(60),
        &StopSignal::default(),
    )
    .unwrap();
    let at = scratch.at("");
    assert_eq!(git(&at, &["rev-parse", "HEAD"]), first);
    assert_eq!(std::fs::read_to_string(at.join("a.txt")).unwrap(), "one\n");
    drop(scratch);
    assert_eq!(state(&root), before);
}

use std::path::Path;
use std::process::Command;

use super::*;

/// What git prints in `dir`, as a host with no git config of its own.
fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", dir.join("no-global-gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// The error of the base `rev`, which names no commit in `root`.
fn refused(root: &Path, rev: &str) -> String {
    let error = commit(&Git::open(root).unwrap(), rev).unwrap_err();
    let said = format!("{error:#}");
    assert!(
        said.starts_with(&format!("`{rev}` names no commit here")),
        "{said}"
    );
    said
}

#[test]
fn a_base_that_names_no_commit_is_refused_with_the_branches_that_do() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    let head = git(root, &["rev-parse", "HEAD"]);
    git(root, &["branch", "feature"]);
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        root,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    assert_eq!(
        commit(&Git::open(root).unwrap(), "origin/main").unwrap(),
        head
    );
    assert!(refused(root, "origin/mian").ends_with(
        "; the branches here are feature, main, origin/main: name one, or `git fetch` the base first"
    ));

    for number in 0..10 {
        git(root, &["branch", &format!("topic-{number}")]);
    }
    assert!(refused(root, "mian").ends_with(
        "; the branches here include feature, main, topic-0, topic-1, topic-2, topic-3, topic-4, topic-5, topic-6, topic-7 and 3 more: name one, or `git fetch` the base first"
    ));

    // As a CI checkout of one commit has it.
    git(root, &["checkout", "-q", "--detach"]);
    let branches = git(
        root,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes",
        ],
    );
    for branch in branches.lines() {
        git(root, &["update-ref", "-d", "--no-deref", branch]);
    }
    assert!(
        refused(root, "origin/main").ends_with("; no branch is here: `git fetch` the base first")
    );
}

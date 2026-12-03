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

/// A repository whose first commit holds `a.txt` and `b.txt`.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    std::fs::write(dir.path().join("b.txt"), "b\n").unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-qm", "base"]);
    dir
}

#[test]
fn what_the_work_tree_holds_past_its_commit_is_each_path_once() {
    let dir = repo();
    let root = dir.path();
    let git_here = Git::open(root).unwrap();
    assert!(git_here.uncommitted().unwrap().is_empty());
    git(root, &["mv", "a.txt", "c.txt"]);
    std::fs::write(root.join("b.txt"), "b, changed\n").unwrap();
    std::fs::write(root.join("d.txt"), "d\n").unwrap();
    let mut paths = git_here.uncommitted().unwrap();
    paths.sort();
    assert_eq!(paths, ["b.txt", "c.txt", "d.txt"]);
    let error = git_here.committed_only().unwrap_err().to_string();
    assert!(
        error.starts_with("the work tree holds what HEAD does not: ")
            && error.contains(" and 2 more; "),
        "{error}"
    );
}

#[test]
fn a_commit_names_its_tree_and_its_diff_lists_each_file_without_renames() {
    let dir = repo();
    let root = dir.path();
    // However git is told to show a diff here.
    git(root, &["config", "diff.renames", "true"]);
    git(root, &["config", "color.diff", "always"]);
    let base = git(root, &["rev-parse", "HEAD"]);
    git(root, &["mv", "a.txt", "c.txt"]);
    git(root, &["commit", "-qm", "rename"]);
    let head = git(root, &["rev-parse", "HEAD"]);
    let git_here = Git::open(root).unwrap();
    assert_eq!(
        git_here.tree_of(&head).unwrap(),
        git(root, &["rev-parse", "HEAD^{tree}"])
    );
    assert_ne!(
        git_here.tree_of(&base).unwrap(),
        git_here.tree_of(&head).unwrap()
    );
    let raw = git_here.raw_between(&base, &head).unwrap();
    let fields: Vec<&[u8]> = raw.split(|&byte| byte == 0).collect();
    let blob = git(root, &["rev-parse", "HEAD:c.txt"]);
    let zeros = "0".repeat(40);
    assert_eq!(
        fields,
        [
            format!(":100644 000000 {blob} {zeros} D").as_bytes(),
            b"a.txt",
            format!(":000000 100644 {zeros} {blob} A").as_bytes(),
            b"c.txt",
            b"",
        ]
    );
}

#[test]
fn the_default_base_is_the_first_name_of_a_commit_other_than_head() {
    let dir = repo();
    let root = dir.path();
    let git_here = Git::open(root).unwrap();
    let base = || git_here.default_base().map_err(|error| error.to_string());
    // On `main` alone, each name is missing or HEAD's own commit.
    let none = "no base to judge HEAD's change since: origin/HEAD, origin/main, origin/master, main, master each name no commit here or HEAD's own; name one with --base";
    assert_eq!(base().unwrap_err(), none);
    git(root, &["switch", "-qc", "work"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "work"]);
    assert_eq!(base().unwrap(), "main");
    git(root, &["branch", "-q", "-m", "main", "master"]);
    assert_eq!(base().unwrap(), "master");

    // A remote's branches come before the local ones.
    let remote = tempfile::tempdir().unwrap();
    let bare = remote.path().to_str().unwrap();
    git(root, &["init", "-q", "--bare", bare]);
    git(root, &["remote", "add", "origin", bare]);
    git(root, &["push", "-q", "origin", "master"]);
    assert_eq!(base().unwrap(), "origin/master");
    git(root, &["push", "-q", "origin", "master:main"]);
    assert_eq!(base().unwrap(), "origin/main");
    git(root, &["push", "-q", "origin", "master:trunk"]);
    let names = ["symbolic-ref", "refs/remotes/origin/HEAD"];
    git(root, &[names[0], names[1], "refs/remotes/origin/trunk"]);
    assert_eq!(base().unwrap(), "origin/trunk");

    // Each name once, when the branch `origin/HEAD` names is HEAD's.
    git(root, &["push", "-qf", "origin", "work:main"]);
    git(root, &["branch", "-qf", "master", "work"]);
    git(root, &[names[0], names[1], "refs/remotes/origin/main"]);
    git(root, &["push", "-q", "origin", ":trunk"]);
    git(root, &["push", "-q", "origin", "work:master"]);
    assert_eq!(base().unwrap_err(), none.replace("origin/HEAD, ", ""));
}

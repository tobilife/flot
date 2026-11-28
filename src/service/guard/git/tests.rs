//! What git is asked of a merge, a pick or a clean, and the files read
//! from what git answers.

use std::path::Path;

use super::*;

#[test]
fn the_files_git_names_are_read_from_its_output() {
    assert_eq!(
        status_paths(b" M check.sh\0R  new.sh\0old.sh\0?? x y\0"),
        ["check.sh", "new.sh", "old.sh", "x y"]
    );
    assert_eq!(
        numstat_paths(b"1\t1\ta\x002\t0\t\0from\0to\0"),
        ["a", "from", "to"]
    );
}

#[test]
fn a_merge_or_a_pick_changes_only_what_head_does_not_already_hold() {
    let words = |line: &str| line.split(' ').map(str::to_string).collect::<Vec<_>>();
    let Some(GitAsk::Diff(changes)) = merge_changes(&words("-m msg topic")) else {
        panic!("a merge is asked of git");
    };
    assert_eq!(changes, [[vec!["HEAD...topic"], vec!["HEAD", "topic"]]]);
    let Some(GitAsk::Diff(changes)) = pick_changes(&words("abc"), true) else {
        panic!("a revert is asked of git");
    };
    assert_eq!(changes, [[vec!["abc^1", "abc"], vec!["HEAD", "abc^1"]]]);
    assert!(merge_changes(&words("--abort")).is_none());
    assert!(clean_changes(&words("-n -fdx")).is_none());
    let Some(GitAsk::Clean(asked)) = clean_changes(&words("-fdx -e keep")) else {
        panic!("a clean is asked of git");
    };
    assert_eq!(asked, ["--dry-run", "-d", "-x", "-e", "keep", "--"]);
}

fn git(dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", dir.join("no-global-gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

#[test]
fn the_options_before_a_git_command_choose_where_it_runs_or_are_passed_over() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "base"]);
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    let changes = |dir: &Path, line: &str| {
        let args: Vec<String> = line.split(' ').map(str::to_string).collect();
        git_would_change(dir, &args).map(|changed| changed.map_err(|error| error.to_string()))
    };
    let stashed = changes(&repo, "stash").expect("a stash is asked of git");
    assert!(!stashed.as_ref().unwrap().is_empty(), "{stashed:?}");
    for line in ["-c core.pager=cat stash", "--no-pager stash"] {
        assert_eq!(changes(&repo, line), Some(stashed.clone()), "{line}");
    }
    let repo = repo.to_string_lossy();
    for line in [
        format!("--git-dir={repo}/.git --work-tree={repo} stash"),
        format!("--work-tree={repo} --git-dir={repo}/.git stash"),
        format!("-C {repo} stash"),
    ] {
        assert_eq!(changes(&elsewhere, &line), Some(stashed.clone()), "{line}");
    }
    assert!(changes(&elsewhere, "stash").unwrap().is_err());
    assert_eq!(changes(&elsewhere, "-C"), None);
}

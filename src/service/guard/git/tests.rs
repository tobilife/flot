//! What git is asked of a merge, a pick or a clean, and the files read
//! from what git answers.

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

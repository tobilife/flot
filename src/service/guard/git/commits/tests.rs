//! What git is asked of a merge, a rebase, a cherry-pick or revert and an
//! `am`, and which of them git cannot answer or that change nothing more.

use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// The comparisons a command that git answers with a diff is asked as.
fn diffs(asked: Option<GitAsk>) -> Vec<Vec<Vec<String>>> {
    let Some(GitAsk::Diff(changes)) = asked else {
        panic!("it is asked of git as a diff");
    };
    changes
}

fn unknowable(asked: Option<GitAsk>) -> &'static str {
    let Some(GitAsk::Unknown(why)) = asked else {
        panic!("it is said to be unknowable");
    };
    why
}

#[test]
fn going_on_with_or_out_of_one_already_started_changes_nothing_more() {
    for line in [
        "--continue",
        "--abort",
        "--edit-todo",
        "--show-current-patch",
    ] {
        assert!(rebase_changes(&words(line)).is_none(), "rebase {line}");
    }
    for line in ["--skip", "--show-current-patch"] {
        assert!(am_changes(&words(line)).is_none(), "am {line}");
    }
    assert!(pick_changes(&words("--quit"), false).is_none());
}

#[test]
fn a_rebase_compares_the_branch_with_where_it_lands_and_what_switching_to_it_changes() {
    assert_eq!(
        diffs(rebase_changes(&words("main"))),
        [
            vec![vec!["HEAD", "main"]],
            vec![vec!["main...HEAD"], vec!["HEAD...main"]],
        ]
    );
    for line in ["--onto new old topic", "--onto=new old topic"] {
        assert_eq!(
            diffs(rebase_changes(&words(line))),
            [
                vec![vec!["topic", "new"]],
                vec![vec!["old...topic"], vec!["topic...new"]],
                vec![vec!["HEAD", "topic"]],
            ],
            "{line}"
        );
    }
}

#[test]
fn a_rebase_that_runs_commands_or_is_edited_as_it_goes_cannot_be_answered() {
    for line in ["-i main", "--root", "--exec=make main", "-x make main"] {
        assert_eq!(
            unknowable(rebase_changes(&words(line))),
            "an interactive rebase, or one that runs commands, does what it is told as it goes",
            "{line}"
        );
    }
}

#[test]
fn a_pick_of_commits_from_standard_input_cannot_be_answered() {
    for line in ["--stdin", "--stdin abc", ""] {
        assert_eq!(
            unknowable(pick_changes(&words(line), false)),
            "it reads its commits from standard input",
            "{line}"
        );
    }
}

#[test]
fn an_am_is_asked_with_the_options_that_place_the_paths_of_its_patches() {
    let Some(GitAsk::Apply(asked)) = am_changes(&words(
        "-p2 -p --directory=sub --exclude=a --include=b --3way x.mbox",
    )) else {
        panic!("an am of a mailbox is asked of git");
    };
    assert_eq!(
        asked,
        [
            "-p2",
            "--directory=sub",
            "--exclude=a",
            "--include=b",
            "x.mbox"
        ]
    );
    assert_eq!(
        unknowable(am_changes(&words("--3way"))),
        "it reads the patches from standard input"
    );
}

#[test]
fn a_pick_compares_a_merge_with_the_parent_its_mainline_names() {
    let words = |line: &str| line.split(' ').map(str::to_string).collect::<Vec<_>>();
    for line in ["abc -m 2", "--mainline 2 abc"] {
        let Some(GitAsk::Diff(changes)) = pick_changes(&words(line), false) else {
            panic!("a cherry-pick is asked of git");
        };
        assert_eq!(
            changes,
            [[vec!["abc^2", "abc"], vec!["HEAD", "abc"]]],
            "{line}"
        );
    }
}

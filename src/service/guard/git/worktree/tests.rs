//! What git is asked of a stash, a checkout or switch, a clean and an
//! apply: the options that choose what changes are passed on, and what git
//! cannot answer is said to be so.

use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// What `git clean` with `line` is asked as.
fn clean_asked(line: &str) -> Vec<String> {
    let Some(GitAsk::Clean(asked)) = clean_changes(&words(line)) else {
        panic!("`git clean {line}` is asked of git");
    };
    asked
}

#[test]
fn a_stash_pop_or_apply_changes_what_the_entry_changed_and_head_does_not_hold() {
    let Some(GitAsk::Diff(changes)) = stash_changes(&words("pop")) else {
        panic!("a stash pop is asked of git");
    };
    assert_eq!(
        changes,
        [[vec!["stash@{0}^1", "stash@{0}"], vec!["HEAD", "stash@{0}"]]]
    );
    let Some(GitAsk::Diff(changes)) = stash_changes(&words("apply stash@{2}")) else {
        panic!("a stash apply is asked of git");
    };
    assert_eq!(
        changes,
        [[vec!["stash@{2}^1", "stash@{2}"], vec!["HEAD", "stash@{2}"]]]
    );
}

#[test]
fn a_stash_branch_cannot_be_answered_for_it_checks_out_another_revision() {
    let Some(GitAsk::Unknown(why)) = stash_changes(&words("branch topic")) else {
        panic!("a stash branch is said to be unknowable");
    };
    assert_eq!(why, "`git stash branch` checks out another revision");
}

#[test]
fn a_checkout_that_names_no_revision_changes_nothing_unless_it_is_forced() {
    assert!(switch_changes(&words("-q")).is_none());
    assert!(switch_changes(&words("-b topic")).is_none());
    let Some(GitAsk::Diff(changes)) = switch_changes(&words("-f")) else {
        panic!("a forced checkout is asked of git");
    };
    assert_eq!(changes, [[vec!["HEAD"]]]);
}

#[test]
fn a_clean_keeps_an_exclude_pattern_given_in_the_same_word() {
    assert_eq!(
        clean_asked("-f --exclude=keep -ekept"),
        ["--dry-run", "--exclude=keep", "-ekept", "--"]
    );
}

#[test]
fn a_clean_takes_the_word_after_exclude_for_its_pattern_even_when_it_looks_like_an_option() {
    assert_eq!(clean_asked("-f -e -x"), ["--dry-run", "-e", "-x", "--"]);
}

#[test]
fn a_clean_takes_an_operand_for_a_path_and_not_for_bundled_options() {
    assert_eq!(clean_asked("-f xd"), ["--dry-run", "--", "xd"]);
}

#[test]
fn a_clean_takes_what_follows_the_double_dash_for_paths_and_not_for_options() {
    assert_eq!(clean_asked("-f -- -x"), ["--dry-run", "--", "-x"]);
}

#[test]
fn an_apply_is_asked_with_the_options_that_place_the_paths_and_without_those_that_print_or_apply() {
    let GitAsk::Apply(asked) = apply_changes(&words("--index -p2 --directory=sub --check x.diff"))
    else {
        panic!("an apply of a patch file is asked of git");
    };
    assert_eq!(asked, ["-p2", "--directory=sub", "x.diff"]);
}

#[test]
fn an_apply_that_reads_its_patch_from_standard_input_cannot_be_answered() {
    for line in ["", "--index", "-", "x.diff -"] {
        let GitAsk::Unknown(why) = apply_changes(&words(line)) else {
            panic!("`git apply {line}` is said to be unknowable");
        };
        assert_eq!(why, "it reads the patch from standard input");
    }
}

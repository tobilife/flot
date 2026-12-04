//! The tests libtest names in what it printed: those that failed, and those
//! it started that had not ended when they were stopped.

use std::collections::BTreeSet;

/// The most tests an error names; past it, how many more there are.
const NAMED: usize = 5;

/// The tests `printed` says failed, as libtest says it: `test NAME ...
/// FAILED`, or `---- NAME stdout ----` before what a failed test printed.
pub(super) fn failed(printed: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in printed.lines() {
        let name = line
            .strip_prefix("test ")
            .and_then(|rest| rest.strip_suffix(" ... FAILED"))
            .or_else(|| {
                line.strip_prefix("---- ")
                    .and_then(|rest| rest.strip_suffix(" stdout ----"))
            });
        if let Some(name) = name.filter(|name| !names.iter().any(|n| n == name)) {
            names.push(name.to_string());
        }
    }
    names
}

/// Of `listed`, the tests `printed` does not say ended, as libtest says what
/// one came to, `test NAME ... ok`: those still running when they were
/// stopped. None when more than one was listed and it says none ended, as
/// libtest's terse format, which names no test, would print it.
pub(super) fn unfinished(listed: &BTreeSet<String>, printed: &str) -> Vec<String> {
    let ended: BTreeSet<&str> = printed
        .lines()
        .filter_map(|line| line.strip_prefix("test ")?.split_once(" ... "))
        .filter(|(_, came)| !came.trim().is_empty())
        .map(|(name, _)| name)
        .collect();
    if ended.is_empty() && listed.len() > 1 {
        return Vec::new();
    }
    listed
        .iter()
        .filter(|name| !ended.contains(name.as_str()))
        .cloned()
        .collect()
}

/// `names` as an error says them: the first five, and how many more.
pub(super) fn said(names: &[String]) -> String {
    let mut said = names
        .iter()
        .take(NAMED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > NAMED {
        said.push_str(&format!(" and {} more", names.len() - NAMED));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tests_that_failed_are_named_as_libtest_names_them_once_each() {
        let printed = "running 3 tests\ntest a::b ... FAILED\ntest a::c ... ok\n\nfailures:\n\n---- a::b stdout ----\npanicked\n---- d stdout ----\n\nfailures:\n    a::b\n    d\n";
        assert_eq!(failed(printed), ["a::b", "d"]);
        assert!(failed("test a ... ok\n").is_empty());
    }

    #[test]
    fn the_tests_that_had_not_ended_are_those_libtest_did_not_say_came_to_anything() {
        let listed: BTreeSet<String> = ["a", "b", "c"].map(String::from).into();
        // One thread: `test c ... ` is printed before c runs.
        let printed = "running 3 tests\ntest a ... ok\ntest b ... ignored\ntest c ... ";
        assert_eq!(unfinished(&listed, printed), ["c"]);
        // The terse format names none: which did not end is not known.
        assert!(unfinished(&listed, "running 3 tests\n..").is_empty());
        let one: BTreeSet<String> = ["a".to_string()].into();
        assert_eq!(unfinished(&one, "running 1 test\n"), ["a"]);
    }

    #[test]
    fn an_error_names_five_tests_and_counts_the_rest() {
        let names: Vec<String> = (1..=7).map(|n| format!("t{n}")).collect();
        assert_eq!(said(&names[..1]), "t1");
        assert_eq!(said(&names[..5]), "t1, t2, t3, t4, t5");
        assert_eq!(said(&names), "t1, t2, t3, t4, t5 and 2 more");
    }
}

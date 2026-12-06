//! How many tests run at once: as many as libtest runs in a binary when
//! `cargo test` runs it, which a project whose tests mostly wait sets
//! above its cores.

use super::Binary;

/// How many tests libtest runs at once in `binary`, run as the schemata
/// run it: as `RUST_TEST_THREADS` says, set by cargo's configuration or
/// in the gate's environment, else one a core of `cores`.
pub(super) fn of(binary: &Binary, cores: usize) -> usize {
    threads(binary, cores, &|key| std::env::var(key).ok())
}

/// The threads each of `jobs` mutants run at once gives its tests in
/// `binary`: the binary's, shared among them, one at least.
pub(super) fn each(binary: &Binary, cores: usize, jobs: usize) -> usize {
    (of(binary, cores) / jobs.max(1)).max(1)
}

/// `args`, what the policy passes the tests, with `--test-threads=each`
/// unless they set it.
pub(super) fn bounded(args: &[String], each: usize) -> Vec<String> {
    let mut bounded = args.to_vec();
    if !args.iter().any(|arg| arg.starts_with("--test-threads")) {
        bounded.push(format!("--test-threads={each}"));
    }
    bounded
}

/// [`of`], the gate's environment read through `var`.
fn threads(binary: &Binary, cores: usize, var: &dyn Fn(&str) -> Option<String>) -> usize {
    binary
        .env
        .get("RUST_TEST_THREADS")
        .cloned()
        .or_else(|| var("RUST_TEST_THREADS"))
        .and_then(|threads| threads.trim().parse().ok())
        .filter(|&threads: &usize| threads > 0)
        .unwrap_or(cores)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn binary(threads: Option<&str>) -> Binary {
        Binary {
            package: "p".into(),
            path: "t".into(),
            dir: ".".into(),
            root: "src/lib.rs".into(),
            env: threads
                .map(|threads| ("RUST_TEST_THREADS".to_string(), threads.to_string()))
                .into_iter()
                .collect::<BTreeMap<_, _>>(),
        }
    }

    #[test]
    fn a_binary_runs_as_many_tests_at_once_as_its_configuration_or_the_gate_says() {
        let none = |_: &str| None;
        let gate = |_: &str| Some("12".to_string());
        assert_eq!(threads(&binary(Some("16")), 4, &none), 16);
        // cargo's configuration sets it only when the gate's environment
        // does not, so what the binary has is the one that holds.
        assert_eq!(threads(&binary(Some("16")), 4, &gate), 16);
        assert_eq!(threads(&binary(None), 4, &gate), 12);
        assert_eq!(threads(&binary(None), 4, &none), 4);
        for unusable in ["0", "", "many", "-2"] {
            assert_eq!(threads(&binary(Some(unusable)), 4, &none), 4, "{unusable}");
        }
    }

    #[test]
    fn the_mutants_run_at_once_share_a_binary_s_threads() {
        assert_eq!(each(&binary(Some("16")), 4, 3), 5);
        assert_eq!(each(&binary(Some("16")), 4, 1), 16);
        assert_eq!(each(&binary(Some("2")), 4, 3), 1);
        assert_eq!(each(&binary(Some("16")), 4, 0), 16);
    }

    #[test]
    fn a_policy_that_sets_the_test_threads_keeps_them() {
        let words = |args: &[&str]| args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        assert_eq!(
            bounded(&words(&["--include-ignored"]), 5),
            words(&["--include-ignored", "--test-threads=5"])
        );
        for set in [&["--test-threads=2"][..], &["--test-threads", "2"]] {
            assert_eq!(bounded(&words(set), 5), words(set));
        }
    }
}

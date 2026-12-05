//! What the gate says when the tests do not pass unmutated: the code does
//! not build, a test fails, or a test does not end, in the policy's time
//! for the tests or in the budget; and that a gate stopped at its budget
//! leaves no copy of the tree behind.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::super::{gate, Request};
use super::{short, Fixture};

/// A crate whose change adds `triple`, a test that checks it, and a test
/// that does not end.
fn hanging() -> Fixture {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn triple(x: u32) -> u32 {\n    x * 3\n}\n\n#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn triples() {
        assert_eq!(super::triple(3), 9);
    }

    #[test]
    fn hangs() {
        std::thread::sleep(std::time::Duration::from_secs(600));
    }",
    );
    fixture.commit("triple, and a test that does not end");
    fixture
}

/// The error of the gate on HEAD since `main` by the policy `text`, the
/// directory it wrote to, and how long it took.
fn refused(fixture: &Fixture, text: &str) -> (String, PathBuf, Duration) {
    let out = fixture.outside("out");
    let started = Instant::now();
    let gated = gate(&Request {
        root: fixture.root(),
        base: Some("main"),
        policy: Some(&fixture.policy(text)),
        out: Some(&out),
        key: None,
        cache: Some(&fixture.outside("cache")),
        stop: &Default::default(),
        shard: None,
        progress: None,
    });
    match gated {
        Ok(gated) => panic!("{:#?}", gated.envelope.receipt),
        Err(error) => (format!("{error:#}"), out, started.elapsed()),
    }
}

/// cargo-mutants' log of the tests unmutated, in `out`.
fn unmutated_log(out: &Path) -> String {
    out.join("mutants.out")
        .join("log")
        .join("baseline.log")
        .display()
        .to_string()
}

#[cfg(unix)]
#[test]
fn a_test_that_does_not_end_unmutated_ends_the_gate_at_the_policy_s_time_for_the_tests() {
    let fixture = hanging();
    let (error, out, took) = refused(&fixture, "budget_secs = 200\n[rust]\ntimeout_secs = 3");
    let log = out.join("schemata.log");
    assert_eq!(
        error,
        format!("the tests ran past the policy's `rust.timeout_secs` of 3 s unmutated, on the schemata, so no mutant was tested (tests::hangs had not ended); raise it, or fix the test that does not end; what each step took is in {}", log.display())
    );
    // Not the budget: before, the schemata ran them until it ran out.
    assert!(took < Duration::from_secs(100), "{took:?}");
    assert!(!out.join("mutants.out").exists());
    // cargo-mutants holds them to it as well.
    let policy = "budget_secs = 200\n[rust]\ntimeout_secs = 3\nschemata = false";
    let (error, out, _) = refused(&fixture, policy);
    assert_eq!(
        error,
        format!("the tests ran past the policy's `rust.timeout_secs` of 3 s unmutated, so no mutant was tested; raise it, or fix the test that does not end; cargo-mutants' log of them is {}", unmutated_log(&out))
    );
}

#[cfg(unix)]
#[test]
fn a_gate_past_its_budget_while_the_schemata_run_the_tests_unmutated_names_the_test() {
    // The shorter budget first: on a busy runner it may run out while the
    // schemata are built, and then the gate runs again on the longer.
    let built = "the gate ran past its budget of 5 s, the policy's `budget_secs`, while the schemata were built";
    let (mut error, _, _) = refused(&hanging(), "budget_secs = 5");
    let mut budget = 5;
    if error.starts_with(built) {
        (error, _, _) = refused(&hanging(), "budget_secs = 30");
        budget = 30;
    }
    let said = format!("the gate ran past its budget of {budget} s, the policy's `budget_secs`, while the tests ran unmutated on the schemata (tests::hangs had not ended); the policy's `rust.timeout_secs` bounds them; what each step took is in ");
    assert!(error.starts_with(&said), "{error}");
    assert!(error.ends_with("schemata.log"), "{error}");
}

/// The copies of the tree at `root` cargo-mutants made under `dir`, the
/// system's directory for temporary files, or a gate's own there.
fn copies(root: &Path, dir: &Path) -> Vec<PathBuf> {
    let name = root.file_name().unwrap().to_string_lossy();
    let entries = || std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries()
        .filter(|entry| {
            let made = entry.file_name().to_string_lossy().into_owned();
            made.starts_with(&format!("cargo-mutants-{name}-"))
        })
        .map(|entry| entry.path())
        .collect();
    for gate in entries().filter(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .starts_with("flot-gate-")
    }) {
        found.extend(copies(root, &gate.path()));
    }
    found
}

#[test]
fn a_gate_past_its_budget_while_cargo_mutants_runs_the_tests_unmutated_leaves_no_copy_of_the_tree()
{
    let (budget, (fixture, error, out)) = short(
        |budget| {
            let fixture = hanging();
            let policy = format!("budget_secs = {budget}\n[rust]\nschemata = false");
            let (error, out, _) = refused(&fixture, &policy);
            (fixture, error, out)
        },
        |(_, error, _)| error.contains(", while cargo-mutants built and ran the tests unmutated"),
    );
    assert_eq!(
        error,
        format!("the gate ran past its budget of {budget} s, the policy's `budget_secs`, while cargo-mutants built and ran the tests unmutated, which the policy's `rust.timeout_secs` bounds; cargo-mutants' log is {}", out.join("cargo-mutants.log").display())
    );
    // cargo-mutants, stopped, could not remove the copy it built in.
    let left = copies(fixture.root(), &std::env::temp_dir());
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn code_that_does_not_build_or_a_test_that_fails_unmutated_is_named_with_the_log() {
    let fixture = Fixture::new();
    fixture.edit(
        "pub fn add",
        "pub fn widen(x: u32) -> u32 {\n    x as u64\n}\n\npub fn add",
    );
    fixture.commit("widen, which does not build");
    let (error, out, _) = refused(&fixture, "");
    // Where, as the compiler wrote it: with the platform's separator.
    let at = std::path::Path::new("src").join("lib.rs");
    let said = format!("the code does not build unmutated, so no mutant was tested: error[E0308]: mismatched types, at {}:2:5; cargo-mutants' log of them is ", at.display());
    assert_eq!(error, format!("{said}{}", unmutated_log(&out)));

    let fixture = Fixture::new();
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);",
        "        assert_eq!(super::add(2, 3), 6);",
    );
    fixture.edit("    a + b\n", "    b + a\n");
    fixture.commit("add, and a test that fails");
    let (error, out, _) = refused(&fixture, "");
    assert_eq!(
        error,
        format!(
            "the tests fail unmutated, so no mutant was tested: tests::adds failed; cargo-mutants' log of them is {}",
            unmutated_log(&out)
        )
    );
}

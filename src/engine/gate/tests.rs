use super::tested::exactly;
use super::*;

#[test]
fn the_mutants_build_without_debug_info_unless_the_environment_says_how() {
    let unset = environment(|_| false);
    let zero = |key: &str| (key.to_string(), "0".to_string());
    assert_eq!(
        unset,
        BTreeMap::from([
            zero("CARGO_PROFILE_DEV_DEBUG"),
            zero("CARGO_PROFILE_TEST_DEBUG")
        ])
    );
    let one_set = environment(|key| key == "CARGO_PROFILE_TEST_DEBUG");
    assert_eq!(one_set, BTreeMap::from([zero("CARGO_PROFILE_DEV_DEBUG")]));
    assert!(environment(|_| true).is_empty());
}

#[test]
fn a_mutant_is_named_to_cargo_mutants_by_a_pattern_that_matches_it_alone() {
    let name = "src/a.rs:1:6: replace a.b() -> [u8; 2] with {x} | ^$*+?#&-~\\";
    assert_eq!(
        exactly(name),
        "^src/a\\.rs:1:6: replace a\\.b\\(\\) \\-> \\[u8; 2\\] with \\{x\\} \\| \\^\\$\\*\\+\\?\\#\\&\\-\\~\\\\$"
    );
}

#[test]
fn every_run_starts_without_the_variables_of_cargo_mutants_or_of_a_schemata_it_runs_in() {
    let unset: Vec<&str> = ITS_VARIABLES.split(' ').collect();
    for key in [
        schemata::MUTANT,
        schemata::TRACE,
        "CARGO_TARGET_DIR",
        "CARGO_MUTANTS_JOBS",
    ] {
        assert!(unset.contains(&key), "{key}");
    }
}

#[test]
fn cargo_nextest_is_named_by_the_first_two_words_it_prints() {
    assert_eq!(
        versioned("cargo-nextest 0.9.152 (26ebeda79 2026-11-13)\nrelease: 0.9.152\n").as_deref(),
        Some("cargo-nextest 0.9.152")
    );
    // Another tool's, or nothing, is none.
    assert_eq!(versioned("cargo-mutants 27.1.0\n"), None);
    assert_eq!(versioned("cargo-nextest\n"), None);
    assert_eq!(versioned(""), None);
}

/// Before, a listing past the budget was named as cargo-mutants failing,
/// which the gate's callers do not take for its budget running out.
#[test]
fn a_listing_past_the_budget_is_the_gate_running_past_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"listed\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "pub fn one() -> u32 {\n    1\n}\n").unwrap();
    std::fs::write(root.join("changes.diff"), "").unwrap();
    let policy = crate::core::gate::parse_policy("budget_secs = 7").unwrap();
    let stop = StopSignal::default();
    let past = |error: anyhow::Error| {
        let error = error.downcast::<OutOfTime>().unwrap();
        error.0
    };
    let said = "the gate ran past its budget of 7 s, the policy's `budget_secs`, while cargo-mutants listed";
    let files = visited(root, &policy, Duration::ZERO, &stop).err().unwrap();
    assert_eq!(past(files), format!("{said} the files it mutates"));
    let changes = root.join("changes.diff");
    let mutants = listed(root, &policy, &changes, Duration::ZERO, &stop);
    assert_eq!(
        past(mutants.err().unwrap()),
        format!("{said} the mutants of the change")
    );
    // With the time to, it lists them.
    let files = visited(root, &policy, Duration::from_secs(60), &stop).unwrap();
    assert_eq!(files.into_iter().collect::<Vec<_>>(), ["src/lib.rs"]);
}

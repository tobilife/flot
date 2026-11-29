//! Tests of reading cargo-mutants' outcomes: a survivor named without its
//! place, and the outcomes refused as incomplete or not understood.

use anyhow::Result;

use crate::core::digest;
use crate::core::mutants::{read_report, Report, Survivor};

/// cargo-mutants 27.1.0 on flot: the baseline, a mutant it missed in
/// `Builds::digests` and one it caught, as `outcomes.json` and
/// `mutants.json` record them.
fn cargo(baseline: &str, missed: &str) -> (String, String) {
    let mutant = |name: &str, line: u32, start: u32, end: u32| {
        serde_json::json!({
            "name": name, "package": "flot-cli", "file": "src/store.rs",
            "span": { "start": { "line": line, "column": start }, "end": { "line": line, "column": end } },
            "replacement": "Default::default()", "genre": "FnValue"
        })
    };
    let digests = mutant(
        "src/store.rs:3:9: replace Builds::digests -> PathBuf with Default::default()",
        3,
        9,
        36,
    );
    let work = mutant(
        "src/store.rs:1:9: replace Builds::work -> PathBuf with Default::default()",
        1,
        9,
        31,
    );
    let outcomes = serde_json::json!({
        "outcomes": [
            { "scenario": "Baseline", "summary": baseline },
            { "scenario": { "Mutant": digests }, "summary": missed },
            { "scenario": { "Mutant": work }, "summary": "CaughtMutant" },
        ],
        "total_mutants": 2, "missed": 1, "caught": 1, "timeout": 0, "unviable": 0,
        "success": 0, "cargo_mutants_version": "27.1.0"
    });
    (
        outcomes.to_string(),
        serde_json::json!([digests, work]).to_string(),
    )
}

const STORE: &str =
    "        self.root.join(\"work\")\n    /// What the copy's files held.\n        self.root.join(\"work.json\")\n";

fn read_cargo(outcomes: &str, planned: Option<&str>) -> Result<Report> {
    read_report(
        outcomes.as_bytes(),
        planned.map(str::as_bytes),
        &|path| (path == "src/store.rs").then(|| STORE.to_string()),
        &|path| {
            LOGS.iter()
                .find(|(name, _)| *name == path)
                .map(|(_, log)| log.to_vec())
        },
        std::path::Path::new("/work"),
    )
}

/// Logs a mutant's run may leave: of tests that failed, two saying half of
/// what Rust says of an allocation that failed, of one that ran out of
/// memory as Rust says it, and of one the kernel killed for it.
const LOGS: [(&str, &[u8]); 5] = [
    ("log/partial.log", b"memory allocation of the arena\n"),
    ("log/arena.log", b"2 bytes failed to match\n"),
    ("log/failed.log", b"thread 'store::tests::work' panicked at src/store.rs:9:5:\nassertion failed\nerror: test failed, to rerun pass `--lib`\n"),
    ("log/allocation.log", b"running 380 tests\nmemory allocation of 3221225472 bytes failed\nerror: test failed, to rerun pass `--lib`\n\nCaused by:\n  process didn't exit successfully: `/work/target/debug/deps/flot-1` (signal: 6, SIGABRT: process abort signal)\n"),
    ("log/killed.log", b"running 380 tests\nerror: test failed, to rerun pass `--lib`\n\nCaused by:\n  process didn't exit successfully: `/work/target/debug/deps/flot-1` (signal: 9, SIGKILL: kill)\n"),
];

#[test]
fn cargo_mutants_outcomes_name_a_survivor_by_its_description_without_its_place() {
    let (outcomes, planned) = cargo("Success", "MissedMutant");
    let report = read_cargo(&outcomes, Some(&planned)).unwrap();
    assert_eq!((report.caught, report.untested), (1, 0));
    assert_eq!(
        report.survived,
        [Survivor {
            file: "src/store.rs".into(),
            mutation: "replace Builds::digests -> PathBuf with Default::default()".into(),
            code: digest::bytes(b"self.root.join(\"work.json\")"),
            line: 3,
        }]
    );
    let (outcomes, planned) = cargo("Success", "Timeout");
    let report = read_cargo(&outcomes, Some(&planned)).unwrap();
    assert_eq!((report.caught, report.timed_out.len()), (1, 1));
    assert_eq!(report.timed_out[0].mutation, report_survivor_name());
    let (outcomes, planned) = cargo("Success", "Unviable");
    assert_eq!(read_cargo(&outcomes, Some(&planned)).unwrap().untested, 1);
}

fn report_survivor_name() -> &'static str {
    "replace Builds::digests -> PathBuf with Default::default()"
}

#[test]
fn a_mutant_whose_tests_ran_out_of_memory_is_not_caught() {
    let (outcomes, planned) = cargo("Success", "CaughtMutant");
    let mut value: serde_json::Value = serde_json::from_str(&outcomes).unwrap();
    let logged = |value: &mut serde_json::Value, log: Option<&str>| {
        value["outcomes"][1]["log_path"] = log.into();
        read_cargo(&value.to_string(), Some(&planned)).unwrap()
    };
    for log in [
        None,
        Some("log/failed.log"),
        Some("log/gone.log"),
        Some("log/partial.log"),
        Some("log/arena.log"),
    ] {
        let report = logged(&mut value, log);
        assert_eq!(
            (report.caught, report.out_of_memory.len()),
            (2, 0),
            "{log:?}"
        );
    }
    for log in ["log/allocation.log", "log/killed.log"] {
        let report = logged(&mut value, Some(log));
        assert_eq!((report.caught, report.untested), (1, 0), "{log}");
        assert!(report.survived.is_empty() && report.timed_out.is_empty());
        assert_eq!(
            report.out_of_memory,
            [Survivor {
                file: "src/store.rs".into(),
                mutation: report_survivor_name().into(),
                code: digest::bytes(b"self.root.join(\"work.json\")"),
                line: 3,
            }],
            "{log}"
        );
    }
}

#[test]
fn cargo_mutants_outcomes_that_are_not_all_there_are_refused() {
    let (outcomes, planned) = cargo("Failure", "MissedMutant");
    let error = format!("{:#}", read_cargo(&outcomes, Some(&planned)).unwrap_err());
    assert!(error.contains("failed before any mutation"), "{error}");

    let (outcomes, planned) = cargo("Success", "MissedMutant");
    let error = format!("{:#}", read_cargo(&outcomes, None).unwrap_err());
    assert!(error.contains("no mutants.json beside it"), "{error}");

    // Stopped before the last mutant: only the plan tells.
    let value: serde_json::Value = serde_json::from_str(&outcomes).unwrap();
    let mut stopped = value.clone();
    stopped["outcomes"].as_array_mut().unwrap().pop();
    let error = format!(
        "{:#}",
        read_cargo(&stopped.to_string(), Some(&planned)).unwrap_err()
    );
    assert!(
        error.contains("replace Builds::work -> PathBuf with Default::default() was never tested"),
        "{error}"
    );
    stopped["outcomes"].as_array_mut().unwrap().pop();
    let error = format!(
        "{:#}",
        read_cargo(&stopped.to_string(), Some(&planned)).unwrap_err()
    );
    assert!(error.contains(", nor 1 more"), "{error}");

    let (outcomes, planned) = cargo("Success", "Exploded");
    let error = format!("{:#}", read_cargo(&outcomes, Some(&planned)).unwrap_err());
    assert!(error.contains("unknown outcome `Exploded`"), "{error}");

    let (outcomes, planned) = cargo("Success", "MissedMutant");
    let error = format!(
        "{:#}",
        read_report(
            outcomes.as_bytes(),
            Some(planned.as_bytes()),
            &|_| None,
            &|_| None,
            std::path::Path::new("/work")
        )
        .unwrap_err()
    );
    assert!(error.contains("cannot read src/store.rs"), "{error}");
}

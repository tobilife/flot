//! What cargo-mutants' `outcomes.json` says of the tests unmutated, and how
//! many mutants it has tested: when the tests did not pass unmutated, why no
//! mutant was tested, the code not building, a test failing or the tests
//! running past their time, and where its log of them is.

use std::path::{Component, Path};

use anyhow::{bail, Result};
use serde::Deserialize;
use serde_json::Value;

use crate::core::gate::Policy;

use super::super::named;

#[derive(Deserialize)]
struct Outcomes {
    outcomes: Vec<Scenario>,
}

#[derive(Deserialize)]
struct Scenario {
    /// `"Baseline"`, or the mutant.
    scenario: Value,
    summary: String,
    /// Its log, relative to the outcomes' directory.
    #[serde(default)]
    log_path: Option<String>,
    #[serde(default)]
    phase_results: Vec<Phase>,
}

#[derive(Deserialize)]
struct Phase {
    /// `Build`, `Check` or `Test`.
    phase: String,
    /// `"Success"`, or how it did not succeed.
    process_status: Value,
}

/// The scenarios `value` holds, when it reads as outcomes.
fn scenarios(value: &Value) -> Vec<Scenario> {
    Outcomes::deserialize(value).map_or_else(|_| Vec::new(), |outcomes| outcomes.outcomes)
}

/// Whether `value` says the tests ran unmutated, and how many mutants it
/// says were tested.
pub(super) fn tested(value: &Value) -> (bool, usize) {
    let scenarios = scenarios(value);
    let unmutated = scenarios
        .iter()
        .filter(|s| s.scenario == "Baseline")
        .count();
    (unmutated > 0, scenarios.len() - unmutated)
}

/// The first error the compiler gave in `log`, and where.
fn first_error(log: &str) -> Option<String> {
    let mut lines = log.lines();
    let error = lines
        .by_ref()
        .find(|line| line.starts_with("error") && !line.starts_with("error: could not compile"))?;
    Some(
        match lines.next().and_then(|at| at.trim().strip_prefix("--> ")) {
            Some(at) => format!("{error}, at {at}"),
            None => error.to_string(),
        },
    )
}

/// `text` without its ANSI colour sequences (`ESC [ … m`), as a log of a
/// cargo told `CARGO_TERM_COLOR=always` holds them.
fn uncoloured(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("\x1b[") {
        plain.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        rest = match after.find('m') {
            Some(end) => &after[end + 1..],
            None => "",
        };
    }
    plain.push_str(rest);
    plain
}

/// Refused, saying why, when `value`, cargo-mutants' outcomes in `dir`,
/// says the tests did not pass unmutated, as `policy` runs them.
pub(super) fn passed(value: &Value, dir: &Path, policy: &Policy) -> Result<()> {
    let scenarios = scenarios(value);
    let Some(unmutated) = scenarios.iter().find(|s| s.scenario == "Baseline") else {
        return Ok(());
    };
    if unmutated.summary == "Success" {
        return Ok(());
    }
    // Only a log inside the outcomes' directory is read.
    let log = unmutated
        .log_path
        .as_deref()
        .filter(|path| {
            Path::new(path)
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        })
        .map(|path| {
            path.split('/')
                .fold(dir.to_path_buf(), |at, part| at.join(part))
        });
    let text = log
        .as_ref()
        .and_then(|log| std::fs::read_to_string(log).ok())
        .map(|text| uncoloured(&text))
        .unwrap_or_default();
    let built = unmutated
        .phase_results
        .iter()
        .filter(|phase| phase.process_status != "Success")
        .all(|phase| phase.phase == "Test");
    let why = match (unmutated.summary.as_str(), policy.rust.timeout_secs) {
        ("Timeout", Some(secs)) => format!(
            "the tests ran past the policy's `rust.timeout_secs` of {secs} s unmutated, so no mutant was tested; raise it, or fix the test that does not end"
        ),
        ("Timeout", None) => "the tests ran past their time unmutated, so no mutant was tested".into(),
        _ if !built => format!(
            "the code does not build unmutated, so no mutant was tested{}",
            first_error(&text).map_or_else(String::new, |error| format!(": {error}"))
        ),
        _ => {
            let failed = named::failed(&text);
            format!(
                "the tests fail unmutated, so no mutant was tested{}",
                match failed.is_empty() {
                    true => String::new(),
                    false => format!(": {} failed", named::said(&failed)),
                }
            )
        }
    };
    match log {
        Some(log) => bail!("{why}; cargo-mutants' log of them is {}", log.display()),
        None => bail!("{why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cargo-mutants' outcomes with the unmutated run as `summary` says, its
    /// `phases` as they ended, and one mutant tested.
    fn outcomes(summary: &str, phases: &[(&str, Value)]) -> Value {
        let phases: Vec<Value> = phases
            .iter()
            .map(|(phase, status)| serde_json::json!({"phase": phase, "process_status": status}))
            .collect();
        serde_json::json!({"outcomes": [
            {"scenario": "Baseline", "summary": summary, "log_path": "log/baseline.log", "phase_results": phases},
            {"scenario": {"Mutant": {}}, "summary": "CaughtMutant"},
        ]})
    }

    #[test]
    fn the_tests_unmutated_say_why_no_mutant_was_tested_and_where_the_log_is() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("log")).unwrap();
        let log = dir.path().join("log").join("baseline.log");
        let policy = crate::core::gate::parse_policy("[rust]\ntimeout_secs = 7").unwrap();
        let why = |value: &Value| format!("{:#}", passed(value, dir.path(), &policy).unwrap_err());
        let ok = serde_json::json!("Success");
        let failed = serde_json::json!({"Failure": 101});

        std::fs::write(
            &log,
            "error[E0308]: mismatched types\n --> src/lib.rs:2:44\nerror: could not compile `a`\n",
        )
        .unwrap();
        let unbuilt = outcomes("Failure", &[("Build", failed.clone())]);
        assert_eq!(
            why(&unbuilt),
            format!("the code does not build unmutated, so no mutant was tested: error[E0308]: mismatched types, at src/lib.rs:2:44; cargo-mutants' log of them is {}", log.display())
        );
        // The same, as a cargo told to colour writes it.
        std::fs::write(
            &log,
            "\x1b[0m\x1b[1m\x1b[38;5;9merror[E0308]\x1b[0m\x1b[1m: mismatched types\x1b[0m\n \x1b[0m\x1b[1m\x1b[38;5;12m--> \x1b[0msrc/lib.rs:2:44\n",
        )
        .unwrap();
        assert!(
            why(&unbuilt).contains("tested: error[E0308]: mismatched types, at src/lib.rs:2:44; ")
        );

        std::fs::write(&log, "test a::b ... FAILED\ntest a::c ... ok\n").unwrap();
        let red = outcomes("Failure", &[("Build", ok.clone()), ("Test", failed)]);
        assert!(
            why(&red)
                .starts_with("the tests fail unmutated, so no mutant was tested: a::b failed; "),
            "{}",
            why(&red)
        );

        let slow = outcomes(
            "Timeout",
            &[
                ("Build", ok.clone()),
                ("Test", serde_json::json!("Timeout")),
            ],
        );
        assert!(
            why(&slow).starts_with("the tests ran past the policy's `rust.timeout_secs` of 7 s unmutated, so no mutant was tested; raise it"),
            "{}",
            why(&slow)
        );

        let passed_ = outcomes("Success", &[("Build", ok.clone()), ("Test", ok)]);
        assert!(passed(&passed_, dir.path(), &policy).is_ok());
        assert_eq!(tested(&passed_), (true, 1));
        assert_eq!(tested(&serde_json::json!({"outcomes": []})), (false, 0));
    }
}

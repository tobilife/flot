//! cargo-mutants' `outcomes.json`: what testing each mutant came to,
//! checked against the plan in `mutants.json` so that a run stopped short
//! is not read as complete.

use std::collections::BTreeSet;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use super::place::{span, Location};
use super::{Report, Survivor};
use crate::core::digest;

#[derive(Deserialize)]
struct CargoOutcomes {
    outcomes: Vec<CargoOutcome>,
}

#[derive(Deserialize)]
struct CargoOutcome {
    scenario: CargoScenario,
    summary: String,
    /// Its log, relative to the report's directory.
    #[serde(default)]
    log_path: Option<String>,
}

#[derive(Deserialize)]
enum CargoScenario {
    Baseline,
    Mutant(CargoMutant),
}

#[derive(Deserialize)]
struct CargoMutant {
    name: String,
    file: String,
    span: Location,
}

pub(super) fn cargo_mutants(
    value: serde_json::Value,
    planned: &[u8],
    source: &dyn Fn(&str) -> Option<String>,
    log: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Report> {
    let outcomes: CargoOutcomes =
        serde_json::from_value(value).context("cargo-mutants' outcomes.json is malformed")?;
    let planned: Vec<CargoMutant> =
        serde_json::from_slice(planned).context("cargo-mutants' mutants.json is malformed")?;
    let mut tested = BTreeSet::new();
    let mut tally = Report {
        caught: 0,
        untested: 0,
        survived: Vec::new(),
        timed_out: Vec::new(),
        out_of_memory: Vec::new(),
    };
    for outcome in outcomes.outcomes {
        let mutant = match outcome.scenario {
            CargoScenario::Baseline if outcome.summary == "Success" => continue,
            CargoScenario::Baseline => {
                bail!("the tests failed before any mutation, so no mutant was tested")
            }
            CargoScenario::Mutant(mutant) => mutant,
        };
        match outcome.summary.as_str() {
            "Timeout" => tally.timed_out.push(named(&mutant, source)?),
            // Past the memory a process may hold, a test fails as an
            // assertion would: told apart by what it printed.
            "CaughtMutant"
                if outcome
                    .log_path
                    .as_deref()
                    .and_then(log)
                    .is_some_and(|log| ran_out_of_memory(&log)) =>
            {
                tally.out_of_memory.push(named(&mutant, source)?)
            }
            "CaughtMutant" => tally.caught += 1,
            "Unviable" => tally.untested += 1,
            "MissedMutant" => tally.survived.push(named(&mutant, source)?),
            other => bail!("{} has the unknown outcome `{other}`", mutant.name),
        }
        tested.insert(mutant.name);
    }
    if let Some(untested) = planned.iter().find(|mutant| !tested.contains(&mutant.name)) {
        let more = planned
            .iter()
            .filter(|mutant| !tested.contains(&mutant.name))
            .count()
            - 1;
        bail!(
            "{} was never tested{}",
            untested.name,
            if more == 0 {
                String::new()
            } else {
                format!(", nor {more} more")
            }
        );
    }
    tally.survived.sort();
    tally.timed_out.sort();
    tally.out_of_memory.sort();
    Ok(tally)
}

/// `mutant` as an allow list entry names it.
fn named(mutant: &CargoMutant, source: &dyn Fn(&str) -> Option<String>) -> Result<Survivor> {
    let text = source(&mutant.file).with_context(|| {
        format!(
            "cannot read {}, which the report names; run cargo-mutants from the flow root",
            mutant.file
        )
    })?;
    let location = &mutant.span;
    let code = span(
        &text,
        (location.start.line, location.start.column),
        (location.end.line, location.end.column),
    )
    .with_context(|| format!("{} is placed outside {}", mutant.name, mutant.file))?;
    // The name leads with where the mutant is, which other code moves.
    let place = format!(
        "{}:{}:{}: ",
        mutant.file, location.start.line, location.start.column
    );
    Ok(Survivor {
        mutation: mutant
            .name
            .strip_prefix(&place)
            .unwrap_or(&mutant.name)
            .to_string(),
        file: mutant.file.clone(),
        code: digest::bytes(code.as_bytes()),
        line: location.start.line,
    })
}

/// Whether a log shows a process that ran out of memory: Rust's message
/// for an allocation that failed, or a kill the out-of-memory killer sends.
fn ran_out_of_memory(log: &[u8]) -> bool {
    let has = |text: &[u8]| log.windows(text.len()).any(|window| window == text);
    (has(b"memory allocation of ") && has(b" bytes failed")) || has(b"(signal: 9, SIGKILL: kill)")
}

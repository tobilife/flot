//! cargo-mutants' `outcomes.json`: what testing each mutant came to,
//! checked against the plan in `mutants.json` so that a run stopped short
//! is not read as complete.

use std::collections::BTreeSet;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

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
    /// The mutation as a diff, relative to the report's directory.
    #[serde(default)]
    diff_path: Option<String>,
}

#[derive(Deserialize)]
enum CargoScenario {
    Baseline,
    Mutant(CargoMutant),
}

/// A mutant as cargo-mutants names and places it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CargoMutant {
    /// Its description, led by where it is: `src/a.rs:1:6: replace ...`.
    pub name: String,
    /// The mutated file, relative to where cargo-mutants ran.
    pub file: String,
    span: Location,
    /// The package the file is in.
    #[serde(default)]
    pub package: Option<String>,
    /// The function it is in, whole, its attributes and comments too.
    #[serde(default)]
    function: Option<Function>,
    /// The code put in the place of its span.
    #[serde(default)]
    pub replacement: Option<String>,
}

/// The function a mutant is in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Function {
    span: Location,
}

/// A place in a file: from a 1-based line and column to another, the end
/// excluded; columns count characters.
pub type Place = ((u32, u32), (u32, u32));

fn place(location: &Location) -> Place {
    (
        (location.start.line, location.start.column),
        (location.end.line, location.end.column),
    )
}

impl CargoMutant {
    /// The line it starts on.
    pub fn line(&self) -> u32 {
        self.span.start.line
    }

    /// The code it replaces.
    pub fn place(&self) -> Place {
        place(&self.span)
    }

    /// Digest of the code it replaces in `text`, its file, which stays as
    /// other code moves; none when it is placed outside `text`.
    pub fn code(&self, text: &str) -> Option<String> {
        let (start, end) = self.place();
        span(text, start, end).map(|code| digest::bytes(code.as_bytes()))
    }

    /// The function it is in, when it is in one.
    pub fn function(&self) -> Option<Place> {
        self.function.as_ref().map(|function| place(&function.span))
    }

    /// What it does: its description without its place.
    pub fn mutation(&self) -> &str {
        let place = format!(
            "{}:{}:{}: ",
            self.file, self.span.start.line, self.span.start.column
        );
        self.name.strip_prefix(&place).unwrap_or(&self.name)
    }
}

/// What testing a mutant came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tested {
    /// A test failed on it.
    Caught,
    /// Every test passed on it: no test tells it from the code.
    Missed,
    /// Its tests ran past their time: none told it apart, one did not end.
    Timeout,
    /// Its tests ran out of the memory a process may hold: an allocation
    /// that failed caught it, no assertion did.
    OutOfMemory,
    /// It did not build, so it was not tested.
    Unviable,
}

/// One mutant cargo-mutants tested, and what that came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub mutant: CargoMutant,
    pub tested: Tested,
    /// The mutation as a diff, relative to the report's directory.
    pub diff_path: Option<String>,
}

/// What cargo-mutants' `outcomes.json`, `value`, says of each mutant the
/// `mutants.json` beside it, `planned`, lists: refused when the tests
/// failed unmutated, or a mutant planned was never tested. `log` reads a
/// log the outcomes name, relative to their directory.
pub fn outcomes(
    value: serde_json::Value,
    planned: &[u8],
    log: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Vec<Outcome>> {
    let found = outcomes_so_far(value, log)?;
    let planned: Vec<CargoMutant> =
        serde_json::from_slice(planned).context("cargo-mutants' mutants.json is malformed")?;
    let tested: BTreeSet<&str> = found.iter().map(|o| o.mutant.name.as_str()).collect();
    if let Some(untested) = planned
        .iter()
        .find(|mutant| !tested.contains(mutant.name.as_str()))
    {
        let more = planned
            .iter()
            .filter(|mutant| !tested.contains(mutant.name.as_str()))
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
    Ok(found)
}

/// What cargo-mutants' `outcomes.json`, `value`, says of each mutant it
/// has tested so far: refused when the tests failed unmutated. `log` reads
/// a log the outcomes name, relative to their directory.
pub fn outcomes_so_far(
    value: serde_json::Value,
    log: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Vec<Outcome>> {
    let outcomes: CargoOutcomes =
        serde_json::from_value(value).context("cargo-mutants' outcomes.json is malformed")?;
    let mut found = Vec::new();
    for outcome in outcomes.outcomes {
        let mutant = match outcome.scenario {
            CargoScenario::Baseline if outcome.summary == "Success" => continue,
            CargoScenario::Baseline => {
                bail!("the tests failed before any mutation, so no mutant was tested")
            }
            CargoScenario::Mutant(mutant) => mutant,
        };
        let result = match outcome.summary.as_str() {
            "Timeout" => Tested::Timeout,
            // Past the memory a process may hold, a test fails as an
            // assertion would: told apart by what it printed.
            "CaughtMutant"
                if outcome
                    .log_path
                    .as_deref()
                    .and_then(log)
                    .is_some_and(|log| ran_out_of_memory(&log)) =>
            {
                Tested::OutOfMemory
            }
            "CaughtMutant" => Tested::Caught,
            "Unviable" => Tested::Unviable,
            "MissedMutant" => Tested::Missed,
            other => bail!("{} has the unknown outcome `{other}`", mutant.name),
        };
        found.push(Outcome {
            mutant,
            tested: result,
            diff_path: outcome.diff_path,
        });
    }
    Ok(found)
}

pub(super) fn cargo_mutants(
    value: serde_json::Value,
    planned: &[u8],
    source: &dyn Fn(&str) -> Option<String>,
    log: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Report> {
    let mut tally = Report {
        caught: 0,
        untested: 0,
        survived: Vec::new(),
        timed_out: Vec::new(),
        out_of_memory: Vec::new(),
        left_out: None,
    };
    for outcome in outcomes(value, planned, log)? {
        match outcome.tested {
            Tested::Caught => tally.caught += 1,
            Tested::Unviable => tally.untested += 1,
            Tested::Missed => tally.survived.push(named(&outcome.mutant, source)?),
            Tested::Timeout => tally.timed_out.push(named(&outcome.mutant, source)?),
            Tested::OutOfMemory => tally.out_of_memory.push(named(&outcome.mutant, source)?),
        }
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
    let code = mutant
        .code(&text)
        .with_context(|| format!("{} is placed outside {}", mutant.name, mutant.file))?;
    // The name leads with where the mutant is, which other code moves.
    Ok(Survivor {
        mutation: mutant.mutation().to_string(),
        file: mutant.file.clone(),
        code,
        line: mutant.line(),
    })
}

/// Whether a log shows a process that ran out of memory: Rust's message
/// for an allocation that failed, or a kill the out-of-memory killer sends.
fn ran_out_of_memory(log: &[u8]) -> bool {
    let has = |text: &[u8]| log.windows(text.len()).any(|window| window == text);
    (has(b"memory allocation of ") && has(b" bytes failed")) || has(b"(signal: 9, SIGKILL: kill)")
}

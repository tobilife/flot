//! cargo-mutants testing the mutants of the change, by the policy, and
//! what it came to.

use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};

use crate::core::gate::Policy;
use crate::core::mutants::{self, Outcome};
use crate::engine::exec::{self, Limits, StopSignal};

use super::{command, environment, quoted, PRINTED};

/// How cargo-mutants tests the mutants.
pub struct Run<'a> {
    pub policy: &'a Policy,
    /// The diff whose mutants it tests.
    pub changes: &'a Path,
    /// Where it writes `mutants.out`, and its log.
    pub out: &'a Path,
    pub jobs: usize,
    /// The bytes each process may hold, on Linux.
    pub memory: u64,
    pub timeout: Duration,
    /// The names of the mutants to test; all, when empty.
    pub only: &'a [String],
    pub stop: &'a StopSignal,
}

/// `name` as a regular expression that matches it alone.
pub(super) fn exactly(name: &str) -> String {
    let mut pattern = String::from("^");
    for c in name.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern.push('$');
    pattern
}

/// What testing each mutant came to.
pub fn test(root: &Path, run: &Run) -> Result<Vec<Outcome>> {
    let mut args = run.policy.args();
    args.extend([
        "--in-diff".into(),
        run.changes.to_string_lossy().into_owned(),
        "--jobs".into(),
        run.jobs.to_string(),
        "--output".into(),
        run.out.to_string_lossy().into_owned(),
    ]);
    for name in run.only {
        args.extend(["--re".into(), exactly(name)]);
    }
    if !run.policy.rust.test_args.is_empty() {
        args.push("--".into());
        args.extend(run.policy.rust.test_args.iter().cloned());
    }
    let log = run.out.join("cargo-mutants.log");
    let script = format!(
        "{} > {} 2>&1",
        command(&args),
        quoted(&log.to_string_lossy())
    );
    let limits = Limits {
        timeout: run.timeout,
        max_output_bytes: PRINTED,
        memory: Some(run.memory),
    };
    let ran = exec::run_confined(
        &script,
        root,
        &environment(|key| std::env::var_os(key).is_some()),
        limits,
        run.stop,
        None,
        None,
    )?;
    let said = || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let tail: Vec<&str> = text.lines().rev().take(20).collect();
        tail.into_iter().rev().collect::<Vec<_>>().join("\n")
    };
    if ran.interrupted {
        bail!("the gate was stopped");
    }
    if ran.timed_out {
        let said = said();
        bail!(
            "the gate ran past its budget, the policy's `budget_secs`, while cargo-mutants tested the mutants{}{said}",
            if said.is_empty() { "" } else { ":\n" }
        );
    }
    let dir = run.out.join("mutants.out");
    let report = std::fs::read(dir.join("outcomes.json"))
        .with_context(|| format!("cargo-mutants wrote no outcomes: {}", said()))?;
    let planned = std::fs::read(dir.join("mutants.json"))
        .with_context(|| format!("cargo-mutants wrote no list of mutants: {}", said()))?;
    let value = serde_json::from_slice(&report).context("cargo-mutants' outcomes are not JSON")?;
    // Only a log inside the output is read.
    let read_log = |path: &str| {
        let inside = Path::new(path)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        inside.then(|| std::fs::read(dir.join(path)).ok()).flatten()
    };
    mutants::outcomes(value, &planned, &read_log)
}

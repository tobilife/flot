//! Testing the mutants listed: each a test catches found first on the
//! schemata, the rest by cargo-mutants as they always were.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Result};

use crate::core::gate::Policy;
use crate::core::mutants::{Outcome, Tested};
use crate::engine::exec::StopSignal;
use crate::engine::gate as run;

/// What to test, and how.
pub(super) struct Testing<'a> {
    pub(super) root: &'a Path,
    pub(super) policy: &'a Policy,
    pub(super) listed: &'a [run::Listed],
    pub(super) changes: &'a Path,
    pub(super) out: &'a Path,
    pub(super) jobs: usize,
    pub(super) memory: u64,
    /// The gate's cache for the work tree, when there is one.
    pub(super) cache: Result<PathBuf>,
    /// When the gate's budget runs out.
    pub(super) deadline: Instant,
    pub(super) stop: &'a StopSignal,
    /// Told each step, and each mutant tested.
    pub(super) tell: &'a run::Told<'a>,
}

/// What testing each mutant came to, and how many the schemata caught.
pub(super) fn tested(testing: &Testing) -> Result<(Vec<Outcome>, usize)> {
    let left = || testing.deadline.saturating_duration_since(Instant::now());
    let caught = match (&testing.cache, testing.policy.rust.schemata) {
        (Ok(cache), true) if !testing.listed.is_empty() => {
            let fast = run::Fast {
                policy: testing.policy,
                cache,
                jobs: testing.jobs,
                memory: testing.memory,
                deadline: testing.deadline,
                stop: testing.stop,
                tell: testing.tell,
            };
            let mutants: Vec<_> = testing.listed.iter().map(|l| l.mutant.clone()).collect();
            let mut notes = Vec::new();
            let caught = run::caught(testing.root, &fast, &mutants, &mut notes);
            // Not an error of the gate's: cargo-mutants tests what is left.
            if let Err(error) = &caught {
                notes.push(format!("failed: {error:#}"));
            }
            let log = testing.out.join("schemata.log");
            let _ = std::fs::write(&log, notes.join("\n") + "\n");
            if testing.stop.is_set() {
                bail!("the gate was stopped");
            }
            match caught {
                // The gate cannot go on, which cargo-mutants would only
                // find again.
                Err(error) if error.is::<run::OutOfTime>() => {
                    bail!("{error}; what each step took is in {}", log.display())
                }
                caught => caught.unwrap_or_default(),
            }
        }
        _ => Default::default(),
    };
    if testing.stop.is_set() {
        bail!("the gate was stopped");
    }
    if left().is_zero() {
        bail!(
            "the gate ran past its budget of {} s, the policy's `budget_secs`, before cargo-mutants tested the mutants",
            testing.policy.budget_secs,
        );
    }
    let mut outcomes: Vec<Outcome> = caught
        .iter()
        .map(|&index| Outcome {
            mutant: testing.listed[index].mutant.clone(),
            tested: Tested::Caught,
            diff_path: None,
        })
        .collect();
    let rest: Vec<String> = testing
        .listed
        .iter()
        .enumerate()
        .filter(|(index, _)| !caught.contains(index))
        .map(|(_, listed)| listed.mutant.name.clone())
        .collect();
    if !rest.is_empty() {
        let only = if caught.is_empty() {
            &[][..]
        } else {
            &rest[..]
        };
        let tested = run::Run {
            policy: testing.policy,
            changes: testing.changes,
            out: testing.out,
            jobs: testing.jobs.min(rest.len()),
            memory: testing.memory,
            timeout: left(),
            only,
            stop: testing.stop,
            tell: testing.tell,
        };
        (testing.tell)(&run::Step::CargoMutants {
            done: 0,
            of: rest.len(),
        });
        // cargo-mutants' `--re` does not leave out every kind of mutant:
        // one it tests again stays as the schemata found it.
        let again: Vec<Outcome> = run::test(testing.root, &tested)?
            .into_iter()
            .filter(|outcome| rest.contains(&outcome.mutant.name))
            .collect();
        if let Some(lost) = rest
            .iter()
            .find(|name| !again.iter().any(|outcome| outcome.mutant.name == **name))
        {
            bail!("cargo-mutants did not test {lost}");
        }
        outcomes.extend(again);
    }
    Ok((outcomes, caught.len()))
}

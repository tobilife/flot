//! Testing the mutants listed: each a test catches found first on the
//! schemata, the rest by cargo-mutants as they always were.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Result};

use crate::core::gate::{planned_digest, Policy, Shard, Sharded};
use crate::core::mutants::{Outcome, Tested};
use crate::engine::exec::StopSignal;
use crate::engine::gate as run;

/// What to test, and how.
pub(super) struct Testing<'a> {
    pub(super) root: &'a Path,
    pub(super) policy: &'a Policy,
    pub(super) listed: &'a [run::Listed],
    /// Whether `listed` is every mutant of the change, not a shard's.
    pub(super) whole: bool,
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

/// What testing the mutants came to.
pub(super) struct Found {
    pub(super) outcomes: Vec<Outcome>,
    /// How many the schemata decided: caught, or unviable.
    pub(super) fast: usize,
    /// The indexes of the mutants listed that the budget left untested.
    pub(super) untested: Vec<usize>,
    /// The files of the mutants listed that the tests here do not build,
    /// whose mutants are therefore not tested.
    pub(super) unbuilt: BTreeSet<String>,
    /// The indexes of the mutants listed in code the build left out of a
    /// file it compiled, which are therefore not tested.
    pub(super) uncompiled: BTreeSet<usize>,
}

/// What testing each mutant came to, and how many the schemata caught:
/// once one is tested, the budget leaves the rest untested rather than
/// ending the gate.
pub(super) fn tested(testing: &Testing) -> Result<Found> {
    let left = || testing.deadline.saturating_duration_since(Instant::now());
    let run::Caught {
        mutants: caught,
        unbuilt,
        unviable,
        uncompiled,
    } = match (&testing.cache, testing.policy.rust.schemata) {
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
    if left().is_zero() && caught.is_empty() && unviable.is_empty() {
        bail!(
            "the gate ran past its budget of {} s, the policy's `budget_secs`, before cargo-mutants tested the mutants",
            testing.policy.budget_secs,
        );
    }
    let decided = |indexes: &BTreeSet<usize>, tested: Tested| {
        indexes
            .iter()
            .map(|&index| Outcome {
                mutant: testing.listed[index].mutant.clone(),
                tested,
                diff_path: None,
            })
            .collect::<Vec<_>>()
    };
    let mut outcomes = decided(&caught, Tested::Caught);
    outcomes.extend(decided(&unviable, Tested::Unviable));
    // What cargo-mutants need not test again.
    let caught: BTreeSet<usize> = caught.union(&unviable).copied().collect();
    // No test here can catch a mutant of a file the tests do not build.
    let left_out: BTreeSet<usize> = (0..testing.listed.len())
        .filter(|&index| unbuilt.contains(&testing.listed[index].mutant.file))
        .chain(uncompiled.iter().copied())
        .collect();
    let rest: Vec<String> = testing
        .listed
        .iter()
        .enumerate()
        .filter(|(index, _)| !caught.contains(index) && !left_out.contains(index))
        .map(|(_, listed)| listed.mutant.name.clone())
        .collect();
    let mut untested = Vec::new();
    if left().is_zero() {
        untested = rest_of(testing.listed, &caught, &[]);
    } else if !rest.is_empty() {
        let only = if caught.is_empty() && left_out.is_empty() && testing.whole {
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
        let ran = run::test(testing.root, &tested)?;
        let (again, not_tested) = after(testing.listed, &caught, &rest, ran)?;
        outcomes.extend(again);
        untested = not_tested;
    }
    untested.retain(|index| !left_out.contains(index));
    Ok(Found {
        outcomes,
        fast: caught.len(),
        untested,
        unbuilt,
        uncompiled,
    })
}

/// The mutants of `listed` that `shard` tests, every one without a
/// shard, and what the receipt says of the shard.
pub(super) fn shard_of(
    listed: Vec<run::Listed>,
    shard: Option<Shard>,
) -> (Vec<run::Listed>, Option<Sharded>) {
    let Some(shard) = shard else {
        return (listed, None);
    };
    let names: Vec<&str> = listed.iter().map(|l| l.mutant.name.as_str()).collect();
    let sharded = Sharded {
        k: shard.k,
        n: shard.n,
        planned: listed.len(),
        planned_digest: planned_digest(&names),
    };
    let taken = listed
        .into_iter()
        .enumerate()
        .filter(|(index, _)| shard.takes(*index))
        .map(|(_, listed)| listed)
        .collect();
    (taken, Some(sharded))
}

/// What cargo-mutants' run of `rest`, the mutants `listed` the schemata
/// did not catch, came to: each it tested, and the indexes of those the
/// budget left untested. Refused when the budget cut it short before any
/// mutant was tested, which shows nothing, or it left one out unasked.
fn after(
    listed: &[run::Listed],
    caught: &BTreeSet<usize>,
    rest: &[String],
    ran: run::Ran,
) -> Result<(Vec<Outcome>, Vec<usize>)> {
    // cargo-mutants' `--re` does not leave out every kind of mutant: one
    // it tests again stays as the schemata found it.
    let again: Vec<Outcome> = ran
        .outcomes
        .into_iter()
        .filter(|outcome| rest.contains(&outcome.mutant.name))
        .collect();
    match ran.cut {
        Some(cut) if caught.is_empty() && again.is_empty() => Err(cut.into()),
        Some(_) => {
            let untested = rest_of(listed, caught, &again);
            Ok((again, untested))
        }
        None => match rest
            .iter()
            .find(|name| !again.iter().any(|outcome| outcome.mutant.name == **name))
        {
            Some(lost) => bail!("cargo-mutants did not test {lost}"),
            None => Ok((again, Vec::new())),
        },
    }
}

/// The indexes of the mutants `listed` that are neither `caught` by the
/// schemata nor `tested` by cargo-mutants.
fn rest_of(listed: &[run::Listed], caught: &BTreeSet<usize>, tested: &[Outcome]) -> Vec<usize> {
    (0..listed.len())
        .filter(|index| !caught.contains(index))
        .filter(|&index| {
            let name = &listed[index].mutant.name;
            !tested.iter().any(|outcome| outcome.mutant.name == *name)
        })
        .collect()
}

#[cfg(test)]
mod tests;

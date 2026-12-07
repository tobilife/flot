//! The tests near the change run first: those of the modules its mutants
//! are in. Most mutants a test catches, one of these does, so when they
//! catch every mutant, the whole of the tests never runs; when they do not,
//! the rest is tested as before, on all of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;

use crate::core::gate::schemata::{module_of, nearby};
use crate::core::mutants::CargoMutant;
use crate::core::words::counted;

use super::trace::{self, Reached, NAMED};
use super::{alone, Binary, Fast};

/// The least time the mutants are tried in on a binary, however short its
/// tests ran unmutated.
const TRIED_AT_LEAST: Duration = Duration::from_secs(2);

/// The indexes of `mutants`, each in the function `functions` places it,
/// that a test caught, and what testing each took: the tests near the
/// change run first, and the whole of them on the mutants those did not
/// catch, each step noted. Past the budget, what was caught stands.
pub(super) fn tested(
    fast: &Fast,
    copy: &Path,
    binaries: &[Binary],
    mutants: &[CargoMutant],
    functions: BTreeMap<u32, u32>,
    note: &mut impl FnMut(String),
) -> Result<(BTreeSet<usize>, Vec<String>)> {
    let (mut caught, mut each) = (BTreeSet::new(), Vec::new());
    let mut functions = functions;
    match first(fast, copy, binaries, mutants, &functions) {
        First::Ran {
            caught: by,
            each: took,
            said,
        } => {
            note(said);
            functions.retain(|&mutant, _| !by.contains(&(mutant as usize - 1)));
            (caught, each) = (by, took);
        }
        First::Not(said) => note(said),
    }
    if !functions.is_empty() {
        let mut reached = Reached::none(binaries.len());
        // Those a binary's try left open, cut short or not run: one every
        // binary that reached it ran to the end on, no test failing, tells
        // no more run again.
        let mut unsettled = BTreeSet::new();
        // One binary at a time, and the next only for what is left: a test
        // of a binary not run, that would fail, is not run, nor told.
        for at in order(fast, binaries) {
            if functions.is_empty() {
                break;
            }
            let spent = reached.took.iter().sum();
            let one = match trace::baseline(fast, binaries, None, (Some(at), spent)) {
                Ok(one) => one,
                // Past the budget, what was caught stands.
                Err(error) if !caught.is_empty() && fast.left().is_zero() => {
                    note(format!("{error:#}"));
                    return Ok((caught, each));
                }
                Err(error) => return Err(error),
            };
            let (by, took, open, said) = tried(fast, binaries, (at, &one), mutants, &functions);
            note(said);
            functions.retain(|&mutant, _| !by.contains(&(mutant as usize - 1)));
            unsettled.extend(open);
            caught.extend(by);
            each.extend(took);
            reached.add(at, one);
        }
        functions.retain(|mutant, _| unsettled.contains(mutant));
        if worth_alone(&reached, binaries, mutants, &functions) {
            let whole = alone::whole(&reached, binaries, mutants, &functions);
            let ran = alone::attribute(fast, binaries, &mut reached, &whole)?;
            note(format!("ran {} alone, unmutated", counted(ran, "test")));
        }
        if !functions.is_empty() {
            let (more, took, _) =
                trace::run_mutants(fast, binaries, &reached, mutants, (&functions, None));
            note(format!(
                "ran {}, {} caught",
                counted(functions.len(), "mutant"),
                more.len()
            ));
            caught.extend(more);
            each.extend(took);
        }
    }
    Ok((caught, each))
}

/// Whether running a binary's tests alone is worth it for `mutants`, each
/// in the function `functions` places it: [`alone::WORTH`] of them would
/// run it whole.
fn worth_alone(
    reached: &Reached,
    binaries: &[Binary],
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> bool {
    let whole = alone::whole(reached, binaries, mutants, functions);
    whole.values().any(|&mutants| mutants >= alone::WORTH)
}

/// The test binaries, those with the fewest tests first: the likeliest to
/// run soonest, as far as can be told before they run. One that cannot be
/// listed comes last, for its run unmutated to say why.
fn order(fast: &Fast, binaries: &[Binary]) -> Vec<usize> {
    let mut order: Vec<(usize, usize)> = binaries
        .iter()
        .enumerate()
        .map(|(at, binary)| {
            let listed = trace::listed(fast, binary, fast.left());
            (listed.map_or(usize::MAX, |(_, tests)| tests.len()), at)
        })
        .collect();
    order.sort();
    order.into_iter().map(|(_, at)| at).collect()
}

/// The mutants the `at`th binary reached, as `one`, its run unmutated,
/// has it, tried on it as its tests reached them, for as long as they took
/// unmutated: most that a test catches, one does at once. The indexes of
/// those caught, what testing each took, the numbers of those it did not
/// run to the end on, caught or cut short or not run, and what it came to.
fn tried(
    fast: &Fast,
    binaries: &[Binary],
    (at, one): (usize, &Reached),
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> (BTreeSet<usize>, Vec<String>, BTreeSet<u32>, String) {
    let reached: BTreeMap<u32, u32> = functions
        .iter()
        .filter(|(_, function)| one.by.contains_key(function))
        .map(|(&mutant, &function)| (mutant, function))
        .collect();
    let until = Instant::now() + one.took[at].max(TRIED_AT_LEAST);
    let (caught, each, settled) =
        trace::run_mutants(fast, binaries, one, mutants, (&reached, Some(until)));
    let open = reached
        .keys()
        .filter(|mutant| !settled.contains(mutant))
        .copied()
        .collect();
    let name = binaries[at].path.file_name().unwrap_or_default();
    let said = format!(
        "ran the {} of {} unmutated, then {} they reached, {} caught",
        counted(one.tests[at].len(), "test"),
        name.to_string_lossy(),
        counted(reached.len(), "mutant"),
        caught.len()
    );
    (caught, each, open, said)
}

/// What running the tests near the change first came to: the indexes of
/// the mutants they caught and what testing each took, or why they were not
/// run, for the log.
pub(super) enum First {
    Ran {
        caught: BTreeSet<usize>,
        each: Vec<String>,
        said: String,
    },
    Not(String),
}

/// The tests near `mutants`, each in the function `functions` places it,
/// of each binary built in `copy`: those of the modules they are in, but
/// its root. None for a binary all of whose tests, or more than [`NAMED`],
/// are near.
pub(super) fn picked(
    copy: &Path,
    binaries: &[Binary],
    tests: &[BTreeSet<String>],
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> Vec<BTreeSet<String>> {
    binaries
        .iter()
        .zip(tests)
        .map(|(binary, tests)| {
            // cargo names the root as the file system resolves it, as
            // `/private/var` for `/var` on macOS.
            let resolved = binary
                .root
                .canonicalize()
                .unwrap_or_else(|_| binary.root.clone());
            let Some(root) = resolved.strip_prefix(copy).ok().and_then(Path::to_str) else {
                return BTreeSet::new();
            };
            let modules: BTreeSet<String> = functions
                .keys()
                .map(|&mutant| &mutants[mutant as usize - 1])
                .filter(|m| m.package.as_ref().is_none_or(|p| *p == binary.package))
                .filter_map(|m| module_of(root, &m.file))
                // The root's tests are all of them: none is nearer.
                .filter(|module| !module.is_empty())
                .collect();
            let near = nearby(tests, &modules);
            match near.len() > NAMED || near.len() == tests.len() {
                true => BTreeSet::new(),
                false => near,
            }
        })
        .collect()
}

/// Run the tests near `mutants` first, unmutated and then on each mutant
/// they reach. When they fail unmutated, or cannot be run, nothing is
/// concluded, and the whole of the tests runs as before.
pub(super) fn first(
    fast: &Fast,
    copy: &Path,
    binaries: &[Binary],
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> First {
    match ran(fast, copy, binaries, mutants, functions) {
        Ok(first) => first,
        Err(error) => First::Not(format!(
            "ran the tests near the change, which failed: {error:#}"
        )),
    }
}

fn ran(
    fast: &Fast,
    copy: &Path,
    binaries: &[Binary],
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> Result<First> {
    let mut tests = Vec::new();
    for binary in binaries {
        let (listed, names) = trace::listed(fast, binary, fast.left())?;
        anyhow::ensure!(
            listed.succeeded(),
            "{} lists no tests",
            binary.path.display()
        );
        tests.push(names);
    }
    let copy = copy.canonicalize()?;
    let near = picked(&copy, binaries, &tests, mutants, functions);
    let count: usize = near.iter().map(BTreeSet::len).sum();
    if count == 0 {
        return Ok(First::Not("no test is near the change alone".into()));
    }
    let mut reached: Reached =
        trace::baseline(fast, binaries, Some(&near), (None, Duration::ZERO))?;
    // Only those tests ran: what a thread no test is named for reached,
    // one of them did.
    for by in reached.by.values_mut() {
        for (at, tests) in by.iter_mut() {
            tests.get_or_insert_with(|| near[*at].clone());
        }
    }
    reached.tests = near.into_iter().map(Arc::new).collect();
    let (caught, each, _) =
        trace::run_mutants(fast, binaries, &reached, mutants, (functions, None));
    let said = format!(
        "ran the {} near the change, which caught {}",
        counted(count, "test"),
        counted(caught.len(), "mutant")
    );
    Ok(First::Ran { caught, each, said })
}

#[cfg(test)]
mod tests;

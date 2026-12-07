//! Tests run alone, unmutated, for a binary whose functions a thread or a
//! process no test is named for reached in the run of all its tests: each
//! test then traces into a directory of its own, so whatever it started is
//! known to be its own, and a mutant runs on the tests that reached its
//! function instead of on the whole binary.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use anyhow::Result;

use crate::core::mutants::CargoMutant;

use super::trace::{env, hits, timeout, Reached, Tests};
use super::{command, test_args, watched, Binary, Fast, TRACE};

/// The fewest mutants that would run a binary whole for its tests to be
/// run alone first: running them so takes about as long as one run of all.
pub(super) const WORTH: usize = 2;

/// How many of `mutants`, each in the function `functions` places it,
/// would run each binary whole.
pub(super) fn whole(
    reached: &Reached,
    binaries: &[Binary],
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> BTreeMap<usize, usize> {
    let mut whole = BTreeMap::new();
    for (&mutant, &function) in functions {
        for at in wholly(reached, binaries, &mutants[mutant as usize - 1], function) {
            *whole.entry(at).or_default() += 1;
        }
    }
    whole
}

/// The binaries `mutant`, in `function`, would run whole: those of its
/// package that a thread or a process no test is named for reached it in.
pub(super) fn wholly<'a>(
    reached: &'a Reached,
    binaries: &'a [Binary],
    mutant: &'a CargoMutant,
    function: u32,
) -> impl Iterator<Item = usize> + 'a {
    let package = mutant.package.as_deref();
    reached
        .by
        .get(&function)
        .into_iter()
        .flatten()
        .filter(move |(&at, tests)| {
            tests.is_none() && package.is_none_or(|p| p == binaries[at].package)
        })
        .map(|(&at, _)| at)
}

/// What running one test alone came to: the functions it reached, or none
/// when it failed alone or did not end in time, as a test that passes only
/// beside others would fail on any mutant.
type Alone = (String, Option<BTreeSet<u32>>);

/// For each binary that `whole` names, by the number of mutants that
/// would run it whole, at least [`WORTH`]: each of its tests run alone,
/// and the functions only threads or processes no test is named for
/// reached named to the tests that reached them. A function stays the
/// whole binary's when a test that reached it failed alone, when none
/// reached it alone, or when the budget ran out before every test ran.
/// Returns how many tests ran alone.
pub(super) fn attribute(
    fast: &Fast,
    binaries: &[Binary],
    reached: &mut Reached,
    whole: &BTreeMap<usize, usize>,
) -> Result<usize> {
    let mut ran = 0;
    for (&at, _) in whole.iter().filter(|(_, &mutants)| mutants >= WORTH) {
        let tests: Vec<String> = reached.tests[at].iter().cloned().collect();
        let alone = run(fast, (at, &binaries[at]), reached, &tests)?;
        ran += alone.len();
        name(&mut reached.by, at, &alone, tests.len());
    }
    Ok(ran)
}

/// Each of `tests`, the `at`th binary's, run alone, as many at once as
/// libtest runs the binary's tests, and as the mutants run, at least;
/// those past the budget are not run.
fn run(
    fast: &Fast,
    (at, binary): (usize, &Binary),
    reached: &Reached,
    tests: &[String],
) -> Result<Vec<Alone>> {
    let dir = fast.cache.join("alone").join(at.to_string());
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let at_once = super::threads::of(binary, cores).max(fast.jobs);
    let timeout = timeout(fast.policy.rust.timeout_secs, reached.took[at]);
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..at_once {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::SeqCst);
                let Some(test) = tests.get(index) else {
                    break;
                };
                if fast.left().is_zero() || fast.stop.is_set() {
                    break;
                }
                let traces = dir.join(index.to_string());
                if std::fs::create_dir_all(&traces).is_err() {
                    break;
                }
                let mut env = env(binary);
                env.insert(TRACE.into(), traces.to_string_lossy().into());
                let mut args = vec!["--exact".to_string(), test.clone()];
                args.extend(test_args(fast.policy));
                let ran = watched(
                    &command(&binary.path, &args),
                    &binary.dir,
                    &env,
                    (timeout.min(fast.left()), Some(fast.memory)),
                    fast.stop,
                    None,
                );
                let passed = ran.is_ok_and(|ran| ran.succeeded() && !ran.timed_out);
                let functions = passed
                    .then(|| hits(&traces).ok())
                    .flatten()
                    .map(|hits| hits.into_iter().map(|(function, _)| function).collect());
                done.lock().unwrap().push((test.clone(), functions));
            });
        }
    });
    Ok(done.into_inner().unwrap())
}

/// Name to each function the `at`th binary had no tests named for the
/// tests that reached it alone, unless one of them failed alone or none
/// reached it, once all `tests` of the binary have run alone.
fn name(by: &mut BTreeMap<u32, BTreeMap<usize, Tests>>, at: usize, alone: &[Alone], tests: usize) {
    if alone.len() < tests {
        return;
    }
    for (function, binaries) in by.iter_mut() {
        let Some(tests @ None) = binaries.get_mut(&at) else {
            continue;
        };
        let mut named = BTreeSet::new();
        let mut failed = false;
        for (test, functions) in alone {
            match functions {
                Some(functions) if functions.contains(function) => {
                    named.insert(test.clone());
                }
                Some(_) => {}
                None => failed = true,
            }
        }
        if !failed && !named.is_empty() {
            *tests = Some(named);
        }
    }
}

#[cfg(test)]
mod tests;

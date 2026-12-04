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
/// would run each binary whole: one of its package that a thread or a
/// process no test is named for reached.
pub(super) fn whole(
    reached: &Reached,
    binaries: &[Binary],
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> BTreeMap<usize, usize> {
    let mut whole = BTreeMap::new();
    for (&mutant, function) in functions {
        let package = mutants[mutant as usize - 1].package.as_deref();
        for (&at, tests) in reached.by.get(function).into_iter().flatten() {
            if tests.is_none() && package.is_none_or(|p| p == binaries[at].package) {
                *whole.entry(at).or_default() += 1;
            }
        }
    }
    whole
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
        if alone.len() < tests.len() {
            continue;
        }
        name(&mut reached.by, at, &alone);
    }
    Ok(ran)
}

/// Each of `tests`, the `at`th binary's, run alone, at most as many at
/// once as the mutants' tests run threads; those past the budget are not
/// run.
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
    let timeout = timeout(fast.policy.rust.timeout_secs, reached.took[at]);
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..cores.max(fast.jobs) {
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
/// reached it.
fn name(by: &mut BTreeMap<u32, BTreeMap<usize, Tests>>, at: usize, alone: &[Alone]) {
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
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::name;

    fn set(names: &[&str]) -> Option<BTreeSet<String>> {
        Some(names.iter().map(|name| name.to_string()).collect())
    }

    #[test]
    fn a_function_no_named_test_reached_is_named_to_the_tests_that_reached_it_alone() {
        let mut by = BTreeMap::from([
            (1, BTreeMap::from([(0, None), (1, None)])),
            (2, BTreeMap::from([(0, set(&["t::a"]))])),
            (3, BTreeMap::from([(0, None)])),
        ]);
        let alone = [
            ("t::a".to_string(), Some(BTreeSet::from([1, 2]))),
            ("t::b".to_string(), Some(BTreeSet::from([1]))),
        ];
        name(&mut by, 0, &alone);
        assert_eq!(by[&1][&0], set(&["t::a", "t::b"]));
        // Another binary's is left as it was.
        assert_eq!(by[&1][&1], None);
        assert_eq!(by[&2][&0], set(&["t::a"]));
        // None reached it alone: the whole binary still runs.
        assert_eq!(by[&3][&0], None);
    }

    #[test]
    fn a_test_that_fails_alone_leaves_every_function_to_the_whole_binary() {
        let mut by = BTreeMap::from([(1, BTreeMap::from([(0, None)]))]);
        let alone = [
            ("t::a".to_string(), Some(BTreeSet::from([1]))),
            ("t::b".to_string(), None),
        ];
        name(&mut by, 0, &alone);
        assert_eq!(by[&1][&0], None);
    }
}

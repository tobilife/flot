//! Each mutant run on the tests that reached its function, the first that
//! fails stopping the rest.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::core::mutants::CargoMutant;
use crate::engine::exec::{self, Stream};

use super::super::super::Step;
use super::super::{command, test_args, threads, watched, Binary, Fast, MUTANT};
use super::{env, Reached, Tests, NAMED};

/// Whether a run shows a test failed: it exited other than 0, not by a
/// signal, in time, saying a test failed, and not for want of memory.
pub(in crate::engine::gate::schemata) fn failed(ran: &exec::Outcome) -> bool {
    let has = |text: &[u8]| {
        [&ran.stdout, &ran.stderr]
            .iter()
            .any(|out| out.windows(text.len()).any(|window| window == text))
    };
    !ran.timed_out
        && !ran.interrupted
        && !ran.output_overflow
        && ran.exit_code.is_some_and(|code| code != 0)
        && has(b"\ntest result: FAILED.")
        && !(has(b"memory allocation of ") && has(b" bytes failed"))
}

/// How long a mutant's tests may run: as the policy says, or five times
/// what they took unmutated, and 20 s at least.
pub(in crate::engine::gate::schemata) fn timeout(policy: Option<u64>, took: Duration) -> Duration {
    policy.map_or_else(
        || (took * 5).max(Duration::from_secs(20)),
        Duration::from_secs,
    )
}

/// Whether `line`, printed by a test binary, says one of its `tests`
/// failed, as libtest says it.
pub(in crate::engine::gate::schemata) fn failed_line(
    line: &[u8],
    tests: &BTreeSet<String>,
) -> bool {
    let line = String::from_utf8_lossy(line);
    line.strip_prefix("test ")
        .and_then(|rest| rest.strip_suffix(" ... FAILED"))
        .is_some_and(|name| tests.contains(name))
}

/// Whether a test of `binary`, the `at`th, run as `args` say, caught
/// `mutant` before `until`: the first that fails stops the rest. None when
/// the tests did not run to their end, cut short or not run at all.
fn catches(
    fast: &Fast,
    reached: &Reached,
    (at, binary): (usize, &Binary),
    (args, until): (&[String], Option<Instant>),
    mutant: u32,
) -> Option<bool> {
    let mut timeout = timeout(fast.policy.rust.timeout_secs, reached.took[at]).min(fast.left());
    if let Some(until) = until {
        timeout = timeout.min(until.saturating_duration_since(Instant::now()));
    }
    // With no time left, no test can say it failed in time.
    if timeout.is_zero() {
        return None;
    }
    let mut env = env(binary);
    env.insert(MUTANT.into(), mutant.to_string());
    let stop = fast.stop.part();
    let saw = Arc::new(AtomicBool::new(false));
    let lines: exec::Lines = {
        let (stop, saw) = (stop.clone(), saw.clone());
        let tests = reached.tests[at].clone();
        Arc::new(move |stream, line| {
            if matches!(stream, Stream::Stdout) && failed_line(line, &tests) {
                saw.store(true, Ordering::SeqCst);
                stop.stop();
            }
        })
    };
    let script = command(&binary.path, args);
    let ran = watched(
        &script,
        &binary.dir,
        &env,
        (timeout, Some(fast.memory)),
        &stop,
        Some(&lines),
    );
    if saw.load(Ordering::SeqCst) {
        return Some(true);
    }
    match ran {
        Ok(ran) if failed(&ran) => Some(true),
        Ok(ran) if !ran.timed_out && !ran.interrupted => Some(false),
        _ => None,
    }
}

/// The mutants a test caught, of those `functions` places, each mutant's
/// number by its function's, as indexes of `mutants`; what testing each
/// took; and the numbers of those every binary that reached them ran to
/// the end on without a test failing. Tried `until` a time, none is tested
/// past it, and only what was caught is told: the rest is left to test
/// again.
pub(in crate::engine::gate::schemata) fn run_mutants(
    fast: &Fast,
    binaries: &[Binary],
    reached: &Reached,
    mutants: &[CargoMutant],
    (functions, until): (&BTreeMap<u32, u32>, Option<Instant>),
) -> (BTreeSet<usize>, Vec<String>, BTreeSet<u32>) {
    let work: Vec<(u32, &BTreeMap<usize, Tests>)> = functions
        .iter()
        .filter_map(|(&mutant, function)| Some((mutant, reached.by.get(function)?)))
        .collect();
    let args = test_args(fast.policy);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..fast.jobs {
            scope.spawn(|| {
                while let Some(&(mutant, by)) = work.get(next.fetch_add(1, Ordering::SeqCst)) {
                    // Past the budget, what is left is not tested here.
                    if fast.left().is_zero() {
                        break;
                    }
                    let started = Instant::now();
                    let package = mutants[mutant as usize - 1].package.as_deref();
                    // The binary that took least unmutated first.
                    let mut by: Vec<(&usize, &Tests)> = by
                        .iter()
                        .filter(|(&at, _)| package.is_none_or(|p| p == binaries[at].package))
                        .collect();
                    by.sort_by_key(|&(&at, _)| (reached.took[at], at));
                    let (mut runs, mut whole, mut cut) = (0, 0, false);
                    let caught = by.into_iter().any(|(&at, tests)| {
                        runs += 1;
                        let mut words = Vec::new();
                        match tests.as_ref().filter(|names| names.len() <= NAMED) {
                            Some(names) => {
                                words.push("--exact".to_string());
                                words.extend(names.iter().cloned());
                            }
                            None => whole += 1,
                        }
                        let each = threads::each(&binaries[at], cores, fast.jobs);
                        words.extend(threads::bounded(&args, each));
                        let caught =
                            catches(fast, reached, (at, &binaries[at]), (&words, until), mutant);
                        cut |= caught.is_none();
                        caught == Some(true)
                    });
                    let note = format!(
                        "{:>7.1}s  mutant {mutant} {} in {runs} runs, {whole} of whole binaries",
                        started.elapsed().as_secs_f64(),
                        if caught { "caught" } else { "not caught" }
                    );
                    let mut done = done.lock().unwrap();
                    done.push((mutant, caught, cut, note));
                    (fast.tell)(&Step::Schemata {
                        done: done.len(),
                        of: work.len(),
                        caught: done.iter().filter(|d| d.1).count(),
                    });
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    let settled = done.iter().filter(|d| !d.1 && !d.2).map(|d| d.0).collect();
    done.retain(|d| d.1 || until.is_none());
    done.sort();
    let caught = done
        .iter()
        .filter(|d| d.1)
        .map(|d| d.0 as usize - 1)
        .collect();
    (caught, done.into_iter().map(|d| d.3).collect(), settled)
}

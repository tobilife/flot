//! The tests run on the schemata: once unmutated, noting which test reached
//! which function, then each mutant on the tests that reached its own.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{bail, Result};

use crate::core::mutants::CargoMutant;
use crate::engine::exec::{self, Stream};

use super::super::{named, past_budget, OutOfTime, Step};
use super::{command, test_args, watched, Binary, Fast, MUTANT, TRACE};

/// The tests of a binary that reached a function: some by name, or any, when
/// a thread or process no test is named for reached it.
pub(super) type Tests = Option<BTreeSet<String>>;

/// Which tests reached each function, by binary, and how long each binary
/// took unmutated.
pub(super) struct Reached {
    pub(super) by: BTreeMap<u32, BTreeMap<usize, Tests>>,
    pub(super) took: Vec<Duration>,
    /// The tests of each binary.
    pub(super) tests: Vec<Arc<BTreeSet<String>>>,
}

/// The most tests named to a binary; past it, it runs them all.
const NAMED: usize = 100;

/// What cargo sets when it runs a test binary of `binary`'s package: its
/// configuration's `[env]`, and the package's directory and name.
pub(super) fn env(binary: &Binary) -> BTreeMap<String, String> {
    let mut env = binary.env.clone();
    let dir = binary.dir.to_string_lossy().into();
    env.insert("CARGO_MANIFEST_DIR".into(), dir);
    env.insert("CARGO_PKG_NAME".into(), binary.package.clone());
    env
}

/// Run each binary unmutated, as the policy runs the tests, noting which
/// test reached which function: refused when one fails, and an
/// [`OutOfTime`] when they run past the policy's time for a mutant's tests,
/// or the budget.
pub(super) fn baseline(fast: &Fast, binaries: &[Binary]) -> Result<Reached> {
    let traces = fast.cache.join("trace");
    if traces.exists() {
        std::fs::remove_dir_all(&traces)?;
    }
    let mut reached = Reached {
        by: BTreeMap::new(),
        took: Vec::new(),
        tests: Vec::new(),
    };
    // Past the policy's time, every mutant no test catches would time out.
    let bound = fast
        .policy
        .rust
        .timeout_secs
        .map(|secs| Instant::now() + Duration::from_secs(secs))
        .filter(|bound| *bound < fast.deadline);
    let until = bound.unwrap_or(fast.deadline);
    let left = || until.saturating_duration_since(Instant::now());
    for (index, binary) in binaries.iter().enumerate() {
        let mut listing = vec!["--list".to_string(), "--format".into(), "terse".into()];
        listing.extend(test_args(fast.policy));
        let script = command(&binary.path, &listing);
        let listed = watched(
            &script,
            &binary.dir,
            &env(binary),
            (left(), None),
            fast.stop,
            None,
        )?;
        let listed_tests: BTreeSet<String> = String::from_utf8_lossy(&listed.stdout)
            .lines()
            .filter_map(|line| line.strip_suffix(": test").map(str::to_string))
            .collect();
        let dir = traces.join(index.to_string());
        std::fs::create_dir_all(&dir)?;
        let mut env = env(binary);
        env.insert(TRACE.into(), dir.to_string_lossy().into());
        let script = command(&binary.path, &test_args(fast.policy));
        let limits = (left(), Some(fast.memory));
        let ran = watched(&script, &binary.dir, &env, limits, fast.stop, None)?;
        if (listed.timed_out || ran.timed_out) && !fast.stop.is_set() {
            let printed = String::from_utf8_lossy(&ran.stdout);
            let named = named::unfinished(&listed_tests, &printed);
            let which = match named.is_empty() {
                true => format!("the tests of {}", file_name(&binary.path)),
                false => named::said(&named),
            };
            return Err(match (bound, fast.policy.rust.timeout_secs) {
                (Some(_), Some(secs)) => OutOfTime(format!(
                    "the tests ran past the policy's `rust.timeout_secs` of {secs} s unmutated, on the schemata, so no mutant was tested ({which} had not ended); raise it, or fix the test that does not end"
                )),
                _ => past_budget(
                    fast.policy,
                    &format!("the tests ran unmutated on the schemata ({which} had not ended); the policy's `rust.timeout_secs` bounds them"),
                ),
            }
            .into());
        }
        if !listed.succeeded() || !ran.succeeded() {
            bail!(
                "the tests of {} do not pass unmutated",
                binary.path.display()
            );
        }
        reached.took.push(Duration::from_millis(ran.duration_ms));
        reached.tests.push(Arc::new(listed_tests.clone()));
        for (function, thread) in hits(&dir)? {
            let known = listed_tests.contains(&thread);
            let tests = reached.by.entry(function).or_default().entry(index);
            let named = tests.or_insert_with(|| Some(BTreeSet::new()));
            match named {
                Some(names) if known => {
                    names.insert(thread);
                }
                _ => *named = None,
            }
        }
    }
    Ok(reached)
}

/// Each function the processes tracing into `dir` reached, with the name
/// of the thread that reached it.
pub(super) fn hits(dir: &std::path::Path) -> Result<Vec<(u32, String)>> {
    let mut hits = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        for line in std::fs::read_to_string(entry?.path())?.lines() {
            let (function, thread) = line.split_once(' ').unwrap_or((line, ""));
            if let Ok(function) = function.parse() {
                hits.push((function, thread.to_string()));
            }
        }
    }
    Ok(hits)
}

/// The name of the file at `path`.
fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Whether a run shows a test failed: it exited other than 0, not by a
/// signal, in time, saying a test failed, and not for want of memory.
pub(super) fn failed(ran: &exec::Outcome) -> bool {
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
pub(super) fn timeout(policy: Option<u64>, took: Duration) -> Duration {
    policy.map_or_else(
        || (took * 5).max(Duration::from_secs(20)),
        Duration::from_secs,
    )
}

/// Whether `line`, printed by a test binary, says one of its `tests`
/// failed, as libtest says it.
pub(super) fn failed_line(line: &[u8], tests: &BTreeSet<String>) -> bool {
    let line = String::from_utf8_lossy(line);
    line.strip_prefix("test ")
        .and_then(|rest| rest.strip_suffix(" ... FAILED"))
        .is_some_and(|name| tests.contains(name))
}

/// Whether a test of `binary`, the `at`th, run as `args` say, caught
/// `mutant`: the first that fails stops the rest.
fn catches(
    fast: &Fast,
    reached: &Reached,
    (at, binary): (usize, &Binary),
    args: &[String],
    mutant: u32,
) -> bool {
    let timeout = timeout(fast.policy.rust.timeout_secs, reached.took[at]).min(fast.left());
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
    saw.load(Ordering::SeqCst) || ran.is_ok_and(|ran| failed(&ran))
}

/// The indexes of `mutants` a test caught, of those `functions` places,
/// each mutant's number by its function's, and what testing each took.
pub(super) fn run_mutants(
    fast: &Fast,
    binaries: &[Binary],
    reached: &Reached,
    mutants: &[CargoMutant],
    functions: &BTreeMap<u32, u32>,
) -> (BTreeSet<usize>, Vec<String>) {
    let work: Vec<(u32, &BTreeMap<usize, Tests>)> = functions
        .iter()
        .filter_map(|(&mutant, function)| Some((mutant, reached.by.get(function)?)))
        .collect();
    let args = test_args(fast.policy);
    let threads = !args.iter().any(|arg| arg.starts_with("--test-threads"));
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
                    let (mut runs, mut whole) = (0, 0);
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
                        words.extend(args.iter().cloned());
                        if threads {
                            let each = super::threads::each(&binaries[at], cores, fast.jobs);
                            words.push(format!("--test-threads={each}"));
                        }
                        catches(fast, reached, (at, &binaries[at]), &words, mutant)
                    });
                    let note = format!(
                        "{:>7.1}s  mutant {mutant} {} in {runs} runs, {whole} of whole binaries",
                        started.elapsed().as_secs_f64(),
                        if caught { "caught" } else { "not caught" }
                    );
                    let mut done = done.lock().unwrap();
                    done.push((mutant, caught, note));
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
    done.sort();
    let caught = done
        .iter()
        .filter(|d| d.1)
        .map(|d| d.0 as usize - 1)
        .collect();
    (caught, done.into_iter().map(|d| d.2).collect())
}

//! The tests run on the schemata: once unmutated, noting which test reached
//! which function, then each mutant on the tests that reached its own.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};

use crate::engine::exec;

use super::super::{named, past_budget, OutOfTime};
use super::{command, test_args, watched, Binary, Fast, TRACE};

mod run;
#[cfg(test)]
mod tests;

#[cfg(all(test, unix))]
pub(super) use run::{failed, failed_line};
pub(super) use run::{run_mutants, timeout};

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

impl Reached {
    /// What `binaries` test binaries reached before any ran.
    pub(super) fn none(binaries: usize) -> Reached {
        Reached {
            by: BTreeMap::new(),
            took: vec![Duration::ZERO; binaries],
            tests: vec![Arc::default(); binaries],
        }
    }

    /// Add what the `at`th binary reached, as `one`, a baseline of it
    /// alone, has it.
    pub(super) fn add(&mut self, at: usize, one: Reached) {
        for (function, mut by) in one.by {
            if let Some(tests) = by.remove(&at) {
                self.by.entry(function).or_default().insert(at, tests);
            }
        }
        self.took[at] = one.took[at];
        self.tests[at] = one.tests[at].clone();
    }
}

/// The most tests named to a binary; past it, it runs them all.
pub(super) const NAMED: usize = 100;

/// What cargo sets when it runs a test binary of `binary`'s package: its
/// configuration's `[env]`, and the package's directory and name.
pub(super) fn env(binary: &Binary) -> BTreeMap<String, String> {
    let mut env = binary.env.clone();
    let dir = binary.dir.to_string_lossy().into();
    env.insert("CARGO_MANIFEST_DIR".into(), dir);
    env.insert("CARGO_PKG_NAME".into(), binary.package.clone());
    env
}

/// The tests of `binary` that run as the policy says, listed in `timeout`,
/// and what listing them came to.
pub(super) fn listed(
    fast: &Fast,
    binary: &Binary,
    timeout: Duration,
) -> Result<(exec::Outcome, BTreeSet<String>)> {
    let mut listing = vec!["--list".to_string(), "--format".into(), "terse".into()];
    listing.extend(test_args(fast.policy));
    let script = command(&binary.path, &listing);
    let listed = watched(
        &script,
        &binary.dir,
        &env(binary),
        (timeout, None),
        fast.stop,
        None,
    )?;
    let tests = String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test").map(str::to_string))
        .collect();
    Ok((listed, tests))
}

/// Run each binary unmutated, as the policy runs the tests, noting which
/// test reached which function: refused when one fails, and an
/// [`OutOfTime`] when they run past the policy's time for a mutant's tests,
/// less what `spent` runs unmutated took already, or the budget. With
/// `only`, each binary runs only those of its tests it names, and none when
/// it names none; with `at`, that binary alone runs.
pub(super) fn baseline(
    fast: &Fast,
    binaries: &[Binary],
    only: Option<&[BTreeSet<String>]>,
    (at, spent): (Option<usize>, Duration),
) -> Result<Reached> {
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
        .map(|secs| Instant::now() + Duration::from_secs(secs).saturating_sub(spent))
        .filter(|bound| *bound < fast.deadline);
    let until = bound.unwrap_or(fast.deadline);
    let left = || until.saturating_duration_since(Instant::now());
    for (index, binary) in binaries.iter().enumerate() {
        let picked = only.map(|only| &only[index]);
        if picked.is_some_and(BTreeSet::is_empty) || at.is_some_and(|at| at != index) {
            reached.took.push(Duration::ZERO);
            reached.tests.push(Arc::default());
            continue;
        }
        let (listed, listed_tests) = listed(fast, binary, left())?;
        let dir = traces.join(index.to_string());
        std::fs::create_dir_all(&dir)?;
        let mut env = env(binary);
        env.insert(TRACE.into(), dir.to_string_lossy().into());
        let mut args = Vec::new();
        if let Some(names) = picked {
            args.push("--exact".to_string());
            args.extend(names.iter().cloned());
        }
        args.extend(test_args(fast.policy));
        let script = command(&binary.path, &args);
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

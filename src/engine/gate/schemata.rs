//! The mutants a test catches, found fast: every mutant of the change
//! built once, as schemata, in a copy of the work tree kept between runs,
//! and each run on the tests that reached its function. A mutant this
//! finds no test catches, or cannot build or run so, is left to
//! cargo-mutants, which tests it as before: this only ever says a test
//! caught one.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use crate::core::gate::schemata::{self, Function};
use crate::core::gate::Policy;
use crate::core::mutants::CargoMutant;
use crate::core::words::{counted, counted_as};
use crate::engine::exec::{self, Limits, StopSignal};

use super::{past_budget, quoted, Step, Told, ITS_VARIABLES, PRINTED};

pub use built::Caught;

mod alone;
mod built;
mod configured;
mod threads;
mod trace;
mod work;

#[cfg(all(test, unix))]
mod tests;

/// The variable naming the mutant a process runs, by its number; none, or
/// 0, runs the code as it is.
pub(super) const MUTANT: &str = "FLOT_SCHEMATA_MUTANT";

/// The variable naming a directory where each process notes, in a file
/// named by its id, each function it reached once a thread: the function's
/// number, a space, and the thread's name (a test's, in a test).
pub(super) const TRACE: &str = "FLOT_SCHEMATA_TRACE";

/// The function each file built with mutants gains: which mutant runs,
/// noting, when asked, which thread reached which function.
pub(super) const CHOOSE: &str = r#"
#[doc(hidden)]
#[allow(dead_code, unused, clippy::all)]
fn __flot_schemata(function: u32) -> u32 {
    static ACTIVE: ::std::sync::OnceLock<u32> = ::std::sync::OnceLock::new();
    static TRACE: ::std::sync::OnceLock<Option<::std::path::PathBuf>> = ::std::sync::OnceLock::new();
    ::std::thread_local! {
        static SEEN: ::std::cell::RefCell<::std::collections::BTreeSet<u32>> =
            ::std::cell::RefCell::new(::std::collections::BTreeSet::new());
    }
    let trace = TRACE.get_or_init(|| ::std::env::var_os("FLOT_SCHEMATA_TRACE").map(::std::path::PathBuf::from));
    if let Some(dir) = trace {
        if SEEN.try_with(|seen| seen.borrow_mut().insert(function)).unwrap_or(false) {
            let thread = ::std::thread::current();
            let line = format!("{} {}\n", function, thread.name().unwrap_or(""));
            let path = dir.join(::std::process::id().to_string());
            if let Ok(mut file) = ::std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = ::std::io::Write::write_all(&mut file, line.as_bytes());
            }
        }
    }
    *ACTIVE.get_or_init(|| {
        ::std::env::var("FLOT_SCHEMATA_MUTANT").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
    })
}
"#;

/// How the schemata are built and run.
pub struct Fast<'a> {
    pub policy: &'a Policy,
    /// A directory of the gate's own for this work tree, kept between
    /// runs, so each builds on the last.
    pub cache: &'a Path,
    /// Mutants run at once.
    pub jobs: usize,
    /// The bytes each process may hold, on Linux.
    pub memory: u64,
    /// When the gate's budget runs out: nothing runs past it.
    pub deadline: Instant,
    pub stop: &'a StopSignal,
    /// Told each step, and each mutant tested.
    pub tell: &'a Told<'a>,
}

impl Fast<'_> {
    /// The time left before the deadline.
    fn left(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }
}

/// A test binary cargo built.
struct Binary {
    package: String,
    path: PathBuf,
    /// Where cargo runs it: its package's directory.
    dir: PathBuf,
    /// What cargo's configuration sets in its environment.
    env: BTreeMap<String, String>,
}

/// The indexes of `mutants`, as cargo-mutants listed them in the work tree
/// at `root`, that a test caught, the files of those the build did not
/// compile, and what each step took, for `notes`.
/// Only on Unix, and only when the policy passes nothing to cargo itself,
/// which the tests run here would not see. An [`super::OutOfTime`] when
/// the budget runs out before a mutant is tested, or the tests run past the
/// policy's time unmutated: the gate cannot go on. Once mutants are tested,
/// the budget ends the testing, and what was caught stands.
pub fn caught(
    root: &Path,
    fast: &Fast,
    mutants: &[CargoMutant],
    notes: &mut Vec<String>,
) -> Result<Caught> {
    let to_cargo = fast
        .policy
        .rust
        .test_args
        .first()
        .is_some_and(|arg| arg != "--");
    let (files, left) = schemata::plan(mutants);
    if !cfg!(unix) || to_cargo || files.is_empty() {
        notes.push(
            "not used: not on Unix, a policy passing cargo arguments, or no mutant in a function"
                .into(),
        );
        return Ok(Caught::default());
    }
    let started = Instant::now();
    let mut note =
        |what: String| notes.push(format!("{:>7.1}s  {what}", started.elapsed().as_secs_f64()));
    note(format!(
        "{}, {} in no function the schemata hold",
        counted(mutants.len(), "mutant"),
        left.len()
    ));
    std::fs::create_dir_all(fast.cache)
        .with_context(|| format!("cannot create {}", fast.cache.display()))?;
    let lock = File::create(fast.cache.join("lock"))?;
    in_time(
        fast,
        "another gate of this work tree held its cache",
        || locked(&lock, fast),
    )?;
    note("the cache is this gate's".into());
    let copy = fast.cache.join("work");
    work::copy(root, &copy)?;
    note("copied".into());
    (fast.tell)(&Step::Building {
        mutants: mutants.len() - left.len(),
    });
    let built = in_time(fast, "the schemata were built", || {
        work::build(root, &copy, fast, &files)
    })?;
    // The tests read the code as it is, not as built.
    work::copy(root, &copy)?;
    let unbuilt = built::unbuilt(fast, &copy, &built.binaries, mutants);
    note(format!(
        "built in {}, {} left out, {} unviable, {}",
        counted_as(built.tries, "try", "tries"),
        counted(built.left.len(), "mutant"),
        built.unviable.len(),
        counted_as(built.binaries.len(), "test binary", "test binaries")
    ));
    let functions: BTreeMap<u32, u32> = files
        .values()
        .flatten()
        .flat_map(|f: &Function| f.arms.iter().map(|arm| (arm.mutant, f.id)))
        .filter(|(mutant, _)| !built.left.contains(mutant))
        .collect();
    (fast.tell)(&Step::Unmutated);
    let mut reached = trace::baseline(fast, &built.binaries)?;
    note("ran the tests unmutated".into());
    let whole = alone::whole(&reached, &built.binaries, mutants, &functions);
    if whole.values().any(|&mutants| mutants >= alone::WORTH) {
        let ran = alone::attribute(fast, &built.binaries, &mut reached, &whole)?;
        note(format!("ran {} alone, unmutated", counted(ran, "test")));
    }
    // Past the budget, what it caught stands, and the rest is untested.
    let (caught, each) = trace::run_mutants(fast, &built.binaries, &reached, mutants, &functions);
    note(format!(
        "ran {}, {} caught",
        counted(functions.len(), "mutant"),
        caught.len()
    ));
    if fast.left().is_zero() {
        note(format!(
            "the budget ran out with {} of them tested",
            each.len()
        ));
    }
    notes.extend(each);
    if !unbuilt.is_empty() {
        notes.push(format!(
            "not built here, so left out: {}",
            unbuilt.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(Caught {
        mutants: caught,
        unbuilt,
        unviable: built.unviable.iter().map(|&m| m as usize - 1).collect(),
    })
}

/// What `step` came to, or, when the budget ran out, that it ran out
/// `while` it ran.
fn in_time<T>(fast: &Fast, while_: &str, step: impl FnOnce() -> Result<T>) -> Result<T> {
    let done = step();
    if fast.left().is_zero() && !fast.stop.is_set() {
        return Err(past_budget(fast.policy, while_).into());
    }
    done
}

/// What a command run in `dir` with `env` came to, in the time `fast`
/// gives and stopped by its signal, refused when it could not be run.
fn run(
    fast: &Fast,
    script: &str,
    dir: &Path,
    env: &BTreeMap<String, String>,
    memory: Option<u64>,
) -> Result<exec::Outcome> {
    watched(script, dir, env, (fast.left(), memory), fast.stop, None)
}

/// Hold `lock`, the cache's, once another gate of the same work tree lets
/// go of it; refused when the gate is stopped or its budget runs out
/// first.
fn locked(lock: &File, fast: &Fast) -> Result<()> {
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(std::fs::TryLockError::WouldBlock) => {}
            Err(std::fs::TryLockError::Error(error)) => {
                return Err(error).context("cannot lock the gate's cache")
            }
        }
        if fast.stop.is_set() {
            bail!("the gate was stopped");
        }
        if fast.left().is_zero() {
            bail!("the gate's budget ran out while another gate of this work tree held its cache");
        }
        std::thread::sleep(Duration::from_millis(100).min(fast.left()));
    }
}

/// [`run`], told each line it prints, and stopped by `stop`.
fn watched(
    script: &str,
    dir: &Path,
    env: &BTreeMap<String, String>,
    (timeout, memory): (Duration, Option<u64>),
    stop: &StopSignal,
    lines: Option<&exec::Lines>,
) -> Result<exec::Outcome> {
    let limits = Limits {
        timeout,
        max_output_bytes: PRINTED,
        memory,
    };
    // Set after the variables are unset: the schemata's own among them.
    let ours: String = [MUTANT, TRACE]
        .iter()
        .filter_map(|key| Some(format!("export {key}={}\n", quoted(env.get(*key)?))))
        .collect();
    exec::run_confined(
        &format!("{ITS_VARIABLES}\n{ours}{script}"),
        dir,
        env,
        limits,
        stop,
        None,
        lines,
    )
}

/// `program` and `args` as `sh` runs them.
fn command(program: &Path, args: &[String]) -> String {
    let mut words = vec![quoted(&program.to_string_lossy())];
    words.extend(args.iter().map(|arg| quoted(arg)));
    words.join(" ")
}

/// What the policy passes to the tests themselves, after `--`.
fn test_args(policy: &Policy) -> Vec<String> {
    policy.rust.test_args.iter().skip(1).cloned().collect()
}

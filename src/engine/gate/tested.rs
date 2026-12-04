//! cargo-mutants testing the mutants of the change, by the policy, and
//! what it came to.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{bail, Context, Result};

use crate::core::gate::Policy;
use crate::core::mutants::{self, Outcome};
use crate::engine::exec::{self, Limits, StopSignal};

use super::{command, environment, past_budget, quoted, OutOfTime, Step, Told, PRINTED};

mod unmutated;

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
    /// Told how many mutants it has tested, as it tests them.
    pub tell: &'a Told<'a>,
}

/// What cargo-mutants' testing came to: each mutant it tested, and, when
/// the budget ran out before it tested them all, that it did.
pub struct Ran {
    pub outcomes: Vec<Outcome>,
    pub cut: Option<OutOfTime>,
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

/// A directory of the gate's own that cargo-mutants makes its temporary
/// files in, the copy of the tree it builds in among them, removed when
/// dropped: cargo-mutants stopped at the budget removes nothing.
struct Scratch(PathBuf);

impl Scratch {
    /// A new one under `temp`, the system's directory for temporary files.
    fn new(temp: &Path) -> Result<Scratch> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();
        for _ in 0..1000 {
            let made = MADE.fetch_add(1, Ordering::SeqCst);
            let path = temp.join(format!("flot-gate-{pid}-{made}"));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Scratch(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => bail!("cannot create {}: {error}", path.display()),
            }
        }
        bail!("cannot create a directory in {}", temp.display())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// cargo-mutants' outcomes in `dir`, as JSON, when it has written them.
fn outcomes(dir: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&std::fs::read(dir.join("outcomes.json")).ok()?).ok()
}

/// How many mutants cargo-mutants plans to test, by what it wrote to `dir`.
fn planned(dir: &Path) -> Option<usize> {
    let planned = std::fs::read(dir.join("mutants.json")).ok()?;
    let planned: Vec<serde_json::Value> = serde_json::from_slice(&planned).ok()?;
    Some(planned.len())
}

/// Tell how many of the mutants it plans cargo-mutants has tested, by what
/// it wrote to `dir`, each time that grows, until it is `done`.
fn watch(dir: &Path, tell: &Told, done: &AtomicBool) {
    let mut told = 0;
    for tick in 1u64.. {
        let last = done.load(Ordering::SeqCst);
        if last || tick % 10 == 0 {
            let tested = outcomes(dir).map_or(0, |value| unmutated::tested(&value).1);
            if let (Some(of), true) = (planned(dir), tested > told) {
                told = tested;
                tell(&Step::CargoMutants { done: tested, of });
            }
        }
        if last {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// What testing each mutant came to, in the order they are in the source,
/// so a budget cuts the same ones short each time.
pub fn test(root: &Path, run: &Run) -> Result<Ran> {
    let mut args = run.policy.args();
    args.extend([
        "--no-shuffle".into(),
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
    let scratch = Scratch::new(&std::env::temp_dir())?;
    let mut env = environment(|key| std::env::var_os(key).is_some());
    for key in ["TMPDIR", "TMP", "TEMP"] {
        env.insert(key.into(), scratch.0.to_string_lossy().into_owned());
    }
    // Its logs are read, by people and by the gate, as text.
    env.insert("CARGO_TERM_COLOR".into(), "never".into());
    let dir = run.out.join("mutants.out");
    let done = AtomicBool::new(false);
    let ran = std::thread::scope(|scope| {
        scope.spawn(|| watch(&dir, run.tell, &done));
        let ran = exec::run_confined(&script, root, &env, limits, run.stop, None, None);
        done.store(true, Ordering::SeqCst);
        ran
    })?;
    drop(scratch);
    let said = || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let tail: Vec<&str> = text.lines().rev().take(20).collect();
        match tail.is_empty() {
            true => format!("; its log, {}, is empty", log.display()),
            false => format!(
                "; its log, {}, ends:\n{}",
                log.display(),
                tail.into_iter().rev().collect::<Vec<_>>().join("\n")
            ),
        }
    };
    if ran.interrupted {
        bail!("the gate was stopped");
    }
    // Only a log inside the output is read.
    let read_log = |path: &str| {
        let inside = Path::new(path)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        inside.then(|| std::fs::read(dir.join(path)).ok()).flatten()
    };
    if ran.timed_out {
        let value = outcomes(&dir);
        let while_ = match value.as_ref().map(unmutated::tested) {
            Some((true, tested)) => format!(
                "cargo-mutants tested the mutants, {tested} of {} tested",
                planned(&dir).unwrap_or(tested)
            ),
            _ => "cargo-mutants built and ran the tests unmutated, which the policy's `rust.timeout_secs` bounds".into(),
        };
        let past = past_budget(run.policy, &while_);
        let cut = OutOfTime(format!("{past}; cargo-mutants' log is {}", log.display()));
        // Once the tests passed unmutated, each mutant tested stands.
        return match value.filter(|value| unmutated::tested(value).0) {
            Some(value) => {
                unmutated::passed(&value, &dir, run.policy)?;
                Ok(Ran {
                    outcomes: mutants::outcomes_so_far(value, &read_log)?,
                    cut: Some(cut),
                })
            }
            None => Err(cut.into()),
        };
    }
    let report = std::fs::read(dir.join("outcomes.json"))
        .with_context(|| format!("cargo-mutants wrote no outcomes{}", said()))?;
    let planned = std::fs::read(dir.join("mutants.json"))
        .with_context(|| format!("cargo-mutants wrote no list of mutants{}", said()))?;
    let value = serde_json::from_slice(&report).context("cargo-mutants' outcomes are not JSON")?;
    unmutated::passed(&value, &dir, run.policy)?;
    Ok(Ran {
        outcomes: mutants::outcomes(value, &planned, &read_log)?,
        cut: None,
    })
}

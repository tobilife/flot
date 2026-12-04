//! What the gate reads of the repository and runs: the committed change
//! since a base, and cargo-mutants on it, by the policy's arguments alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::core::gate::Policy;
use crate::core::mutants::{self, CargoMutant, Outcome};
use crate::engine::exec::{self, Limits, StopSignal};
use crate::engine::git::Git;

/// The committed change the gate judges.
pub struct Change {
    pub head: String,
    pub tree: String,
    /// The revision it is judged since, as named or as found.
    pub rev: String,
    pub base: String,
    pub merge_base: String,
    /// The diff since the merge base, as git has it.
    pub whole: String,
    /// The diff as `git diff --raw` lists it, which the receipt binds.
    pub raw: Vec<u8>,
}

/// The change HEAD made since where it left `base`, or the base git has
/// when none is named, refused unless `root` is the top of a git work tree
/// that holds only HEAD.
pub fn change(root: &Path, base: Option<&str>) -> Result<Change> {
    let git = Git::open(root)?;
    let top = PathBuf::from(git.top()?);
    let same = |path: &Path| std::fs::canonicalize(path).ok();
    if same(&top).is_none() || same(&top) != same(root) {
        bail!(
            "the gate runs from the top of the work tree, {}",
            top.display()
        );
    }
    git.committed_only()?;
    let head = git.commit_of("HEAD")?;
    let rev = match base {
        Some(base) => base.to_string(),
        None => git.default_base()?,
    };
    let base_commit = git.commit_of(&rev)?;
    let merge_base = git.merge_base(&base_commit, &head)?;
    Ok(Change {
        tree: git.tree_of(&head)?,
        whole: git.diff_between(&merge_base, &head)?,
        raw: git.raw_between(&merge_base, &head)?,
        head,
        rev,
        base: base_commit,
        merge_base,
    })
}

/// cargo-mutants' variables, which would change what it does past the
/// policy, cargo's for one build directory, which would make the mutants
/// tested at once build over each other, and the schemata's, which a gate
/// run by a test of schemata would take for its own.
const ITS_VARIABLES: &str = "unset CARGO_MUTANTS_JOBS CARGO_MUTANTS_MINIMUM_TEST_TIMEOUT CARGO_MUTANTS_OUTPUT CARGO_MUTANTS_TRACE_LEVEL CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR FLOT_SCHEMATA_MUTANT FLOT_SCHEMATA_TRACE";

/// `text` as one word to `sh`.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// `cargo mutants` with `args`, as `sh` runs it.
fn command(args: &[String]) -> String {
    let args: Vec<String> = args.iter().map(|arg| quoted(arg)).collect();
    format!("{ITS_VARIABLES}\ncargo mutants {}", args.join(" "))
}

/// Builds without debug info: about a seventh faster, the same outcomes,
/// unless the environment, which `set` says a variable is set in, says
/// otherwise.
fn environment(set: impl Fn(&str) -> bool) -> BTreeMap<String, String> {
    ["CARGO_PROFILE_DEV_DEBUG", "CARGO_PROFILE_TEST_DEBUG"]
        .into_iter()
        .filter(|key| !set(key))
        .map(|key| (key.to_string(), "0".to_string()))
        .collect()
}

/// The most cargo-mutants may print to the gate; testing, it prints to its
/// log instead.
const PRINTED: usize = 256 << 20;

/// What `args` print, refused when cargo-mutants fails or `stop` stops it.
fn printed(root: &Path, args: &[String], timeout: Duration, stop: &StopSignal) -> Result<Vec<u8>> {
    let limits = Limits {
        timeout,
        max_output_bytes: PRINTED,
        memory: None,
    };
    let ran = exec::run_confined(
        &command(args),
        root,
        &environment(|key| std::env::var_os(key).is_some()),
        limits,
        stop,
        None,
        None,
    )?;
    if ran.interrupted {
        bail!("the gate was stopped");
    }
    // `sh` exits 127 when no command has the name it runs.
    if ran.exit_code == Some(127) {
        let said = "cargo was not found on PATH; install Rust with rustup, or put cargo on PATH";
        return Err(crate::core::fault::environment(said));
    }
    if !ran.succeeded() {
        bail!(
            "`cargo mutants {}` {}: {}",
            args.join(" "),
            match (ran.timed_out, ran.exit_code) {
                (true, _) => "ran past the gate's budget".to_string(),
                (false, Some(code)) => format!("exited {code}"),
                (false, None) => "was killed by a signal".to_string(),
            },
            String::from_utf8_lossy(&ran.stderr).trim()
        );
    }
    Ok(ran.stdout)
}

/// cargo-mutants' name and version, as `cargo-mutants 27.1.0`.
pub fn engine(root: &Path, stop: &StopSignal) -> Result<String> {
    let printed = match printed(root, &["--version".into()], Duration::from_secs(60), stop) {
        // No cargo, none to install cargo-mutants with.
        Err(error) if error.is::<crate::core::fault::Fault>() => return Err(error),
        printed => printed.context(
            "cannot run cargo-mutants; install it with `cargo install --locked cargo-mutants`",
        )?,
    };
    Ok(String::from_utf8_lossy(&printed).trim().to_string())
}

/// The files cargo-mutants mutates, by the policy.
pub fn visited(
    root: &Path,
    policy: &Policy,
    timeout: Duration,
    stop: &StopSignal,
) -> Result<BTreeSet<String>> {
    #[derive(Deserialize)]
    struct File {
        path: String,
    }
    let mut args = policy.args();
    args.extend(["--list-files".into(), "--json".into()]);
    let files: Vec<File> = serde_json::from_slice(&printed(root, &args, timeout, stop)?)
        .context("cargo-mutants listed its files in a form flot does not read")?;
    Ok(files.into_iter().map(|file| file.path).collect())
}

/// A mutant cargo-mutants would test, and the change it makes.
#[derive(Deserialize)]
pub struct Listed {
    #[serde(flatten)]
    pub mutant: CargoMutant,
    pub diff: String,
}

/// The mutants of `changes`, a diff, cargo-mutants would test by the
/// policy.
pub fn listed(
    root: &Path,
    policy: &Policy,
    changes: &Path,
    timeout: Duration,
    stop: &StopSignal,
) -> Result<Vec<Listed>> {
    let mut args = policy.args();
    args.extend([
        "--in-diff".into(),
        changes.to_string_lossy().into_owned(),
        "--list".into(),
        "--json".into(),
        "--diff".into(),
    ]);
    let printed = printed(root, &args, timeout, stop)?;
    // With `--in-diff` and no mutant in the diff, it prints nothing.
    if printed.trim_ascii().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&printed)
        .context("cargo-mutants listed its mutants in a form flot does not read")
}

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
}

/// `name` as a regular expression that matches it alone.
fn exactly(name: &str) -> String {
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

/// What testing each mutant came to.
pub fn test(root: &Path, run: &Run) -> Result<Vec<Outcome>> {
    let mut args = run.policy.args();
    args.extend([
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
    let ran = exec::run_confined(
        &script,
        root,
        &environment(|key| std::env::var_os(key).is_some()),
        limits,
        run.stop,
        None,
        None,
    )?;
    let said = || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let tail: Vec<&str> = text.lines().rev().take(20).collect();
        tail.into_iter().rev().collect::<Vec<_>>().join("\n")
    };
    if ran.interrupted {
        bail!("the gate was stopped");
    }
    if ran.timed_out {
        let said = said();
        bail!(
            "the gate ran past its budget, the policy's `budget_secs`, while cargo-mutants tested the mutants{}{said}",
            if said.is_empty() { "" } else { ":\n" }
        );
    }
    let dir = run.out.join("mutants.out");
    let report = std::fs::read(dir.join("outcomes.json"))
        .with_context(|| format!("cargo-mutants wrote no outcomes: {}", said()))?;
    let planned = std::fs::read(dir.join("mutants.json"))
        .with_context(|| format!("cargo-mutants wrote no list of mutants: {}", said()))?;
    let value = serde_json::from_slice(&report).context("cargo-mutants' outcomes are not JSON")?;
    // Only a log inside the output is read.
    let read_log = |path: &str| {
        let inside = Path::new(path)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        inside.then(|| std::fs::read(dir.join(path)).ok()).flatten()
    };
    mutants::outcomes(value, &planned, &read_log)
}

mod schemata;

pub use schemata::{caught, Fast};

#[cfg(test)]
mod tests;

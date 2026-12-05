//! What the gate reads of the repository and runs: the committed change
//! since a base, and cargo-mutants on it, by the policy's arguments alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::core::gate::Policy;
use crate::core::mutants::CargoMutant;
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
    let base_commit = base::commit(&git, &rev)?;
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

/// What `args` print, refused when cargo-mutants fails or `stop` stops it;
/// past `timeout`, the rest of the budget `budget` gives, as the gate
/// running past its budget `while` cargo-mutants did what it names.
fn printed(
    root: &Path,
    args: &[String],
    timeout: Duration,
    stop: &StopSignal,
    budget: Option<(&Policy, &str)>,
) -> Result<Vec<u8>> {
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
    if let (true, Some((policy, while_))) = (ran.timed_out, budget) {
        return Err(past_budget(policy, while_).into());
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
    let version = ["--version".into()];
    let printed = match printed(root, &version, Duration::from_secs(60), stop, None) {
        // No cargo, none to install cargo-mutants with.
        Err(error) if error.is::<crate::core::fault::Fault>() => return Err(error),
        printed => printed.context(
            "cannot run cargo-mutants; install it with `cargo install --locked cargo-mutants`",
        )?,
    };
    Ok(String::from_utf8_lossy(&printed).trim().to_string())
}

/// cargo-nextest's name and version, as `cargo-nextest 0.9.152`, for a
/// policy whose `rust.nextest` has cargo-mutants run the tests with it.
pub fn nextest(root: &Path, stop: &StopSignal) -> Result<String> {
    let limits = Limits {
        timeout: Duration::from_secs(60),
        max_output_bytes: PRINTED,
        memory: None,
    };
    let env = environment(|key| std::env::var_os(key).is_some());
    let ran = exec::run_confined(
        "cargo nextest --version",
        root,
        &env,
        limits,
        stop,
        None,
        None,
    )?;
    if ran.interrupted {
        bail!("the gate was stopped");
    }
    // What it printed says it is installed, whatever its exit.
    match versioned(&String::from_utf8_lossy(&ran.stdout)) {
        Some(named) => Ok(named),
        None => bail!("the policy's `rust.nextest` has cargo-mutants run the tests with cargo-nextest, which is not installed: `cargo install --locked cargo-nextest`, or a prebuilt one from https://nexte.st"),
    }
}

/// The name and version `cargo nextest --version` printed first, as
/// `cargo-nextest 0.9.152` of `cargo-nextest 0.9.152 (26ebeda79 2026-11-13)`.
fn versioned(printed: &str) -> Option<String> {
    let mut words = printed.lines().next()?.split_whitespace();
    match (words.next(), words.next()) {
        (Some(name @ "cargo-nextest"), Some(version)) => Some(format!("{name} {version}")),
        _ => None,
    }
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
    let listing = Some((policy, "cargo-mutants listed the files it mutates"));
    let files: Vec<File> =
        serde_json::from_slice(&printed(root, &args, timeout, stop, listing)?)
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
    let listing = Some((policy, "cargo-mutants listed the mutants of the change"));
    let printed = printed(root, &args, timeout, stop, listing)?;
    // With `--in-diff` and no mutant in the diff, it prints nothing.
    if printed.trim_ascii().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&printed)
        .context("cargo-mutants listed its mutants in a form flot does not read")
}

/// Why the gate cannot go on: its budget ran out, or the tests ran past
/// the policy's time for them unmutated, so no mutant can be told apart.
#[derive(Debug)]
pub struct OutOfTime(pub String);

impl std::fmt::Display for OutOfTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OutOfTime {}

/// That the gate ran past the budget `policy` gives it, `while` it did what
/// it names.
fn past_budget(policy: &Policy, while_: &str) -> OutOfTime {
    OutOfTime(format!(
        "the gate ran past its budget of {} s, the policy's `budget_secs`, while {while_}",
        policy.budget_secs
    ))
}

mod base;
mod gremlins;
mod mutmut;
mod named;
mod pit;
mod schemata;
mod scratch;
mod step;
mod stryker;
mod tested;

pub use gremlins::{test as test_go, version as gremlins_version, Gremlins};
pub use mutmut::{test as test_py, version as mutmut_version, Mutmut, Mutmutted};
pub use pit::{test as test_java, version as pit_version, Pit, Pitted};
pub use schemata::{caught, Caught, Fast};
pub use scratch::{checkout, install, Scratch};
pub use step::{Step, Told};
pub use stryker::{test as test_js, version as stryker_version, Stryker, Tested};
pub use tested::{test, Ran, Run};

#[cfg(test)]
mod tests;

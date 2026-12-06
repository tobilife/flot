//! A checkout of HEAD outside the work tree, where the testers of the
//! languages judged in their projects install each project and run, so
//! what the work tree has installed is not what is tested.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};

use crate::core::gate::Policy;
use crate::engine::exec::{self, Limits, Outcome, StopSignal};

use super::{past_budget, quoted, PRINTED};

/// HEAD's tree, outside the work tree, removed when dropped.
pub struct Scratch(pub(super) PathBuf);

impl Scratch {
    /// The directory `dir` of the checkout, `""` for its top.
    pub fn at(&self, dir: &str) -> PathBuf {
        match dir {
            "" => self.0.clone(),
            dir => self.0.join(dir),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

/// How many times removing a directory of the gate's own is tried, [`WAIT`]
/// apart: 5 s in all. On Windows a file a stopped process had open stays
/// open a moment after it is stopped, and the directory holding it cannot
/// be removed until then.
const TRIES: usize = 100;

/// How long to wait before trying again.
const WAIT: Duration = Duration::from_millis(50);

/// Remove `dir`, a directory of the gate's own, and all it holds, trying
/// again for a while when that fails.
pub(super) fn remove(dir: &Path) {
    removed(
        dir,
        TRIES,
        &mut |dir| std::fs::remove_dir_all(dir),
        &mut || std::thread::sleep(WAIT),
    );
}

/// Whether `remove` removed `dir`, or found it gone, in at most `tries`,
/// calling `wait` before each after the first.
fn removed(
    dir: &Path,
    tries: usize,
    remove: &mut dyn FnMut(&Path) -> std::io::Result<()>,
    wait: &mut dyn FnMut(),
) -> bool {
    (0..tries).any(|tried| {
        if tried > 0 {
            wait();
        }
        match remove(dir) {
            Ok(()) => true,
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        }
    })
}

/// The file of the output `out` named `name` for the project at
/// `project`: `name` for the top, `stryker.log` as `stryker-web.log` for
/// one in `web`.
pub fn named(out: &Path, project: &str, name: &str) -> PathBuf {
    if project.is_empty() {
        return out.join(name);
    }
    let slug = project.replace('/', "-");
    let (stem, rest) = name.split_at(name.find(['.', '-']).unwrap_or(name.len()));
    out.join(format!("{stem}-{slug}{rest}"))
}

/// What `script` came to in `dir`, in `timeout`, stopped by `stop`, its
/// output written to `log`.
pub(super) fn run(
    script: &str,
    dir: &Path,
    log: &Path,
    timeout: Duration,
    stop: &StopSignal,
) -> Result<Outcome> {
    let limits = Limits {
        timeout,
        max_output_bytes: PRINTED,
        memory: None,
    };
    let env = BTreeMap::from([
        ("CI".to_string(), "true".to_string()),
        ("NO_COLOR".to_string(), "1".to_string()),
        ("FORCE_COLOR".to_string(), "0".to_string()),
    ]);
    // A subshell, so all of a script of several commands is logged.
    let script = format!("(\n{script}\n) > {} 2>&1", quoted(&log.to_string_lossy()));
    let ran = exec::run_confined(&script, dir, &env, limits, stop, None, None)?;
    if ran.interrupted {
        bail!("the gate was stopped");
    }
    Ok(ran)
}

/// The last lines of the log at `log`, to say why a command failed.
pub(super) fn tail(log: &Path) -> String {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().rev().take(15).collect();
    let lines: Vec<&str> = lines.into_iter().rev().collect();
    format!("its log, {}, ends:\n{}", log.display(), lines.join("\n"))
}

/// HEAD of the work tree at `root`, checked out in `out/scratch`: a clone
/// that shares the repository's objects and writes nothing to it, so the
/// checkout is a repository as CI's is, whose tags a project's version may
/// come from (setuptools-scm, hatch-vcs).
pub fn checkout(root: &Path, out: &Path, timeout: Duration, stop: &StopSignal) -> Result<Scratch> {
    let scratch = Scratch(out.join("scratch"));
    std::fs::create_dir_all(&scratch.0)
        .with_context(|| format!("cannot create {}", scratch.0.display()))?;
    let at = quoted(&scratch.0.to_string_lossy());
    let checkout = format!(
        "head=$(git rev-parse --verify HEAD) && git clone -q --shared --no-checkout . {at} && git -C {at} -c advice.detachedHead=false checkout -q --detach \"$head\""
    );
    let log = out.join("checkout.log");
    if !run(&checkout, root, &log, timeout, stop)?.succeeded() {
        bail!(
            "cannot check HEAD out outside the work tree; {}",
            tail(&log)
        );
    }
    Ok(scratch)
}

/// The directory `dir` of the checkout installed by `command`, the
/// policy's `field`.
pub fn install(
    scratch: &Scratch,
    dir: &str,
    (command, field): (&str, &str),
    policy: &Policy,
    out: &Path,
    timeout: Duration,
    stop: &StopSignal,
) -> Result<()> {
    let log = named(out, dir, "install.log");
    let ran = run(command, &scratch.at(dir), &log, timeout, stop)?;
    if ran.timed_out {
        return Err(past_budget(policy, &format!("`{command}` installed the project")).into());
    }
    if !ran.succeeded() {
        let place = match dir {
            "" => "a checkout of HEAD".to_string(),
            dir => format!("{dir} of a checkout of HEAD"),
        };
        bail!(
            "`{command}`, the policy's `{field}`, failed in {place}; {}",
            tail(&log)
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;

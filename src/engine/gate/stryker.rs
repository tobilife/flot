//! StrykerJS testing the mutants of a change to JavaScript and TypeScript:
//! in a checkout of HEAD outside the work tree, the project installed there
//! by the policy's command, by a configuration the gate writes, not the
//! repository's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use crate::core::gate::Policy;
use crate::core::mutants::{each_of_report, Each};
use crate::engine::exec::{self, Limits, Outcome, StopSignal};

use super::{past_budget, quoted, Step, Told, PRINTED};

/// HEAD's tree, outside the work tree, removed when dropped.
pub struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// How StrykerJS tests the mutants.
pub struct Stryker<'a> {
    pub policy: &'a Policy,
    /// The lines of each file to mutate, as runs of first and last line.
    pub ranges: &'a BTreeMap<String, Vec<(u32, u32)>>,
    /// Where it writes its configuration, report and logs.
    pub out: &'a Path,
    pub jobs: usize,
    pub timeout: Duration,
    pub stop: &'a StopSignal,
    pub tell: &'a Told<'a>,
}

/// What `script` came to in `dir`, in `timeout`, stopped by `stop`, its
/// output written to `log`.
fn run(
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
fn tail(log: &Path) -> String {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().rev().take(15).collect();
    let lines: Vec<&str> = lines.into_iter().rev().collect();
    format!("its log, {}, ends:\n{}", log.display(), lines.join("\n"))
}

/// HEAD of the work tree at `root`, checked out in `out/scratch` and
/// installed there by the policy's `js.install`, and StrykerJS's name and
/// version there, as `StrykerJS 10.1.1`.
pub fn install(
    root: &Path,
    policy: &Policy,
    out: &Path,
    timeout: Duration,
    stop: &StopSignal,
) -> Result<(Scratch, String)> {
    let scratch = Scratch(out.join("scratch"));
    std::fs::create_dir_all(&scratch.0)
        .with_context(|| format!("cannot create {}", scratch.0.display()))?;
    let tar = out.join("head.tar");
    let checkout = format!(
        "git archive --format=tar -o {} HEAD && tar -xf {} -C {}",
        quoted(&tar.to_string_lossy()),
        quoted(&tar.to_string_lossy()),
        quoted(&scratch.0.to_string_lossy())
    );
    let log = out.join("checkout.log");
    if !run(&checkout, root, &log, timeout, stop)?.succeeded() {
        bail!(
            "cannot check HEAD out outside the work tree; {}",
            tail(&log)
        );
    }
    let _ = std::fs::remove_file(&tar);
    let log = out.join("install.log");
    let ran = run(&policy.js.install, &scratch.0, &log, timeout, stop)?;
    if ran.timed_out {
        return Err(past_budget(
            policy,
            &format!("`{}` installed the project", policy.js.install),
        )
        .into());
    }
    if !ran.succeeded() {
        bail!(
            "`{}`, the policy's `js.install`, failed in a checkout of HEAD; {}",
            policy.js.install,
            tail(&log)
        );
    }
    let log = out.join("stryker-version.log");
    let ran = run(
        "npx --no-install stryker --version",
        &scratch.0,
        &log,
        timeout,
        stop,
    )?;
    let version = std::fs::read_to_string(&log).unwrap_or_default();
    let version = version
        .lines()
        .last()
        .unwrap_or_default()
        .trim()
        .to_string();
    if !ran.succeeded() || version.is_empty() {
        bail!("StrykerJS is not installed in the project: add @stryker-mutator/core and its test runner's plugin, as @stryker-mutator/vitest-runner, to devDependencies");
    }
    Ok((scratch, format!("StrykerJS {version}")))
}

/// The test runner StrykerJS uses: the policy's, or the one whose plugin
/// `package` names, or `command`, which runs `npm test`.
pub fn runner(policy: &Policy, package: &Value) -> String {
    if let Some(runner) = &policy.js.runner {
        return runner.clone();
    }
    let named = |name: &str| {
        ["devDependencies", "dependencies"]
            .iter()
            .any(|key| package[key].get(name).is_some())
    };
    [
        "vitest", "jest", "mocha", "karma", "jasmine", "tap", "cucumber",
    ]
    .into_iter()
    .find(|runner| named(&format!("@stryker-mutator/{runner}-runner")))
    .unwrap_or("command")
    .to_string()
}

/// StrykerJS's configuration for `stryker`, testing with `runner`: only
/// the changed lines mutated, its report where the gate says.
pub fn config(stryker: &Stryker, runner: &str) -> Value {
    let mutate: Vec<String> = stryker
        .ranges
        .iter()
        .flat_map(|(file, runs)| runs.iter().map(move |(a, b)| format!("{file}:{a}-{b}")))
        .collect();
    let mut config = json!({
        "mutate": mutate,
        "testRunner": runner,
        "reporters": ["json"],
        "jsonReporter": { "fileName": stryker.out.join("stryker-report.json") },
        // The checkout is the gate's own, so mutated in place: no copy of
        // it, and no tsconfig rewritten through TypeScript's API, which
        // TypeScript 7 no longer has.
        "inPlace": true,
        "tempDirName": ".stryker-tmp",
        "cleanTempDir": "always",
        "incremental": false,
        "concurrency": stryker.jobs,
        "checkers": [],
        "coverageAnalysis": "perTest",
        "logLevel": "info",
    });
    if let Some(ms) = stryker.policy.js.timeout_ms {
        config["timeoutMS"] = ms.into();
    }
    config
}

/// What testing each mutant StrykerJS made of the changed lines came to.
pub fn test(stryker: &Stryker, scratch: &Scratch) -> Result<Vec<Each>> {
    let package: Value = std::fs::read(scratch.0.join("package.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);
    let config = config(stryker, &runner(stryker.policy, &package));
    let path = stryker.out.join("stryker.config.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&config)?)
        .with_context(|| format!("cannot write {}", path.display()))?;
    (stryker.tell)(&Step::Stryker {
        files: stryker.ranges.len(),
    });
    let log = stryker.out.join("stryker.log");
    let script = format!(
        "npx --no-install stryker run {}",
        quoted(&path.to_string_lossy())
    );
    let ran = run(&script, &scratch.0, &log, stryker.timeout, stryker.stop)?;
    if ran.timed_out {
        return Err(past_budget(
            stryker.policy,
            &format!("StrykerJS tested the mutants, which it reports only once it has tested them all; its log is {}", log.display()),
        )
        .into());
    }
    if !ran.succeeded() {
        bail!("StrykerJS failed; {}", tail(&log));
    }
    let report = stryker.out.join("stryker-report.json");
    let value = serde_json::from_slice(
        &std::fs::read(&report)
            .with_context(|| format!("StrykerJS wrote no report; {}", tail(&log)))?,
    )
    .context("StrykerJS's report is not JSON")?;
    each_of_report(value)
}

#[cfg(test)]
mod tests;

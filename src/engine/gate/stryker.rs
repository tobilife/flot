//! StrykerJS testing the mutants of a change to JavaScript and TypeScript:
//! in a checkout of HEAD outside the work tree, each project installed
//! there by the policy's command, by a configuration the gate writes, not
//! the repository's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::core::gate::Policy;
use crate::core::mutants::{each_of_report, Each};
use crate::engine::exec::{self, Limits, Outcome, StopSignal};

use super::{past_budget, quoted, Step, Told, PRINTED};

mod config;
mod events;

pub use config::{config, runner};

/// HEAD's tree, outside the work tree, removed when dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    /// The directory `dir` of the checkout, `""` for its top.
    fn at(&self, dir: &str) -> PathBuf {
        match dir {
            "" => self.0.clone(),
            dir => self.0.join(dir),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// How StrykerJS tests the mutants of one project.
pub struct Stryker<'a> {
    pub policy: &'a Policy,
    /// The project's directory, relative to the top of the work tree.
    pub project: &'a str,
    /// The lines of each file to mutate, as runs of first and last line,
    /// each file relative to the project.
    pub ranges: &'a BTreeMap<String, Vec<(u32, u32)>>,
    /// Where it writes its configuration, report and logs.
    pub out: &'a Path,
    pub jobs: usize,
    pub timeout: Duration,
    pub stop: &'a StopSignal,
    pub tell: &'a Told<'a>,
}

/// What StrykerJS's testing of a project came to: each mutant it tested,
/// and, when the budget stopped it, each it had not, as its file, relative
/// to the project, line and mutation.
pub struct Tested {
    pub each: Vec<Each>,
    pub untested: Vec<(String, u32, String)>,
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

/// HEAD of the work tree at `root`, checked out in `out/scratch`.
pub fn checkout(root: &Path, out: &Path, timeout: Duration, stop: &StopSignal) -> Result<Scratch> {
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
    Ok(scratch)
}

/// The directory `dir` of the checkout installed by the policy's
/// `js.install`.
pub fn install(
    scratch: &Scratch,
    dir: &str,
    policy: &Policy,
    out: &Path,
    timeout: Duration,
    stop: &StopSignal,
) -> Result<()> {
    let log = named(out, dir, "install.log");
    let ran = run(&policy.js.install, &scratch.at(dir), &log, timeout, stop)?;
    if ran.timed_out {
        return Err(past_budget(
            policy,
            &format!("`{}` installed the project", policy.js.install),
        )
        .into());
    }
    if !ran.succeeded() {
        let place = match dir {
            "" => "a checkout of HEAD".to_string(),
            dir => format!("{dir} of a checkout of HEAD"),
        };
        bail!(
            "`{}`, the policy's `js.install`, failed in {place}; {}",
            policy.js.install,
            tail(&log)
        );
    }
    Ok(())
}

/// StrykerJS's command in the project at `project` of the checkout: the
/// `stryker` of the nearest `node_modules/.bin` from it up to the top, as
/// Node finds a package. Not `npx`: npm 10's, in a package of a workspace,
/// looks in the workspace's `node_modules` alone.
fn command(scratch: &Scratch, project: &str) -> Result<String> {
    let found = crate::core::gate::ancestors(project)
        .iter()
        .map(|dir| scratch.at(dir).join("node_modules/.bin/stryker"))
        .find(|bin| bin.is_file());
    match found {
        Some(bin) => Ok(quoted(&bin.to_string_lossy())),
        None => bail!(not_installed(project)),
    }
}

/// That StrykerJS is not installed in the project at `project`.
fn not_installed(project: &str) -> String {
    let project = match project {
        "" => "the project".to_string(),
        project => format!("the project in {project}"),
    };
    format!("StrykerJS is not installed in {project}: add @stryker-mutator/core and its test runner's plugin, as @stryker-mutator/vitest-runner, to devDependencies")
}

/// StrykerJS's name and version in the project at `project` of the
/// checkout, as `StrykerJS 10.1.1`.
pub fn version(
    scratch: &Scratch,
    project: &str,
    out: &Path,
    timeout: Duration,
    stop: &StopSignal,
) -> Result<String> {
    let log = named(out, project, "stryker-version.log");
    let script = format!("{} --version", command(scratch, project)?);
    let ran = run(&script, &scratch.at(project), &log, timeout, stop)?;
    let version = std::fs::read_to_string(&log).unwrap_or_default();
    let version = version.lines().last().unwrap_or_default().trim();
    if !ran.succeeded() || version.is_empty() {
        bail!(not_installed(project));
    }
    Ok(format!("StrykerJS {version}"))
}

/// The `package.json` of each directory from `project` up to the top of
/// the checkout, nearest first.
fn packages(scratch: &Scratch, project: &str) -> Vec<Value> {
    crate::core::gate::ancestors(project)
        .iter()
        .filter_map(|dir| std::fs::read(scratch.at(dir).join("package.json")).ok())
        .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
        .collect()
}

/// What testing each mutant StrykerJS made of the changed lines came to,
/// in the checkout's project, whose sources are those of the work tree at
/// `root`: once the budget stops it, what its events say it had tested.
pub fn test(stryker: &Stryker, scratch: &Scratch, root: &Path) -> Result<Tested> {
    let (out, project) = (stryker.out, stryker.project);
    let report = named(out, project, "stryker-report.json");
    let events = named(out, project, "stryker-events");
    let runner = runner(stryker.policy, &packages(scratch, project));
    let config = config(stryker, &runner, &report, &events);
    let path = named(out, project, "stryker.config.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&config)?)
        .with_context(|| format!("cannot write {}", path.display()))?;
    (stryker.tell)(&Step::Stryker {
        files: stryker.ranges.len(),
    });
    let log = named(out, project, "stryker.log");
    let script = format!(
        "{} run {}",
        command(scratch, project)?,
        quoted(&path.to_string_lossy())
    );
    let dir = scratch.at(project);
    let ran = run(&script, &dir, &log, stryker.timeout, stryker.stop)?;
    if ran.timed_out {
        let sources = root.join(project);
        let past = || {
            past_budget(
                stryker.policy,
                &format!(
                    "StrykerJS tested the mutants, before it had tested any; its log is {}",
                    log.display()
                ),
            )
        };
        let Some(partial) = events::partial(&events, &dir, &sources)? else {
            return Err(past().into());
        };
        let each = each_of_report(partial.report)?;
        if each.is_empty() {
            return Err(past().into());
        }
        return Ok(Tested {
            each,
            untested: partial.untested,
        });
    }
    if !ran.succeeded() {
        bail!("StrykerJS failed; {}", tail(&log));
    }
    let value = serde_json::from_slice(
        &std::fs::read(&report)
            .with_context(|| format!("StrykerJS wrote no report; {}", tail(&log)))?,
    )
    .context("StrykerJS's report is not JSON")?;
    Ok(Tested {
        each: each_of_report(value)?,
        untested: Vec::new(),
    })
}

#[cfg(test)]
mod tests;

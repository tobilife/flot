//! mutmut testing the mutants of a change to Python: in a checkout of HEAD
//! outside the work tree, each project installed there by the policy's
//! command. mutmut takes no lines to mutate, so it is run twice: once to
//! make the mutants of every file, and run the tests unmutated, and once
//! to test those of the changed lines, by name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};

use crate::core::gate::{Policy, Shard};
use crate::core::mutants::mutmut::{self, Meta};
use crate::engine::exec::StopSignal;

use super::scratch::{named, run, tail, Scratch};
use super::stryker::Tested;
use super::{past_budget, quoted, Step, Told};

/// How mutmut tests the mutants of one project.
pub struct Mutmut<'a> {
    pub policy: &'a Policy,
    /// The project's directory, relative to the top of the work tree.
    pub project: &'a str,
    /// The lines of each file to mutate, as runs of first and last line,
    /// each file relative to the project.
    pub ranges: &'a BTreeMap<String, Vec<(u32, u32)>>,
    /// Where it writes its logs.
    pub out: &'a Path,
    pub jobs: usize,
    /// The shard of the change's mutants to test, and how many the
    /// projects before this one listed.
    pub shard: Option<(Shard, usize)>,
    /// When the gate's budget runs out.
    pub deadline: Instant,
    pub stop: &'a StopSignal,
    pub tell: &'a Told<'a>,
}

/// What mutmut's testing of a project came to.
pub struct Mutmutted {
    /// Each mutant tested of the shard, or of all, and each the budget left.
    pub tested: Tested,
    /// Each changed file mutmut did not mutate.
    pub unmutated: Vec<String>,
    /// The name of every mutant of the changed lines, in a shard too, as
    /// mutmut names them, in order.
    pub listed: Vec<String>,
}

impl Mutmut<'_> {
    fn left(&self) -> std::time::Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }
}

/// A name no mutant has: asked to test it, mutmut makes the mutants of
/// every file and runs the tests unmutated, then says nothing matches it.
const NONE: &str = "flot-gate-lists-the-mutants";

/// What mutmut says when no mutant has the name it was asked to test.
const NOTHING: &str = "Filtered for specific mutants, but nothing matches";

/// mutmut's name and version in the project at `project` of the checkout,
/// as `mutmut 3.10.0`.
pub fn version(
    scratch: &Scratch,
    project: &str,
    policy: &Policy,
    out: &Path,
    deadline: Instant,
    stop: &StopSignal,
) -> Result<String> {
    let log = named(out, project, "mutmut-version.log");
    let script = format!("{} --version", policy.python.mutmut);
    let left = deadline.saturating_duration_since(Instant::now());
    let ran = run(&script, &scratch.at(project), &log, left, stop)?;
    let printed = std::fs::read_to_string(&log).unwrap_or_default();
    let version = printed
        .lines()
        .find_map(|line| line.trim().strip_prefix("mutmut, version "));
    match version {
        Some(version) if ran.succeeded() => Ok(format!("mutmut {version}")),
        _ => {
            let project = match project {
                "" => "the project".to_string(),
                project => format!("the project in {project}"),
            };
            bail!("mutmut is not installed in {project}: add mutmut to its development dependencies, or name how to run it in the policy's `python.mutmut`");
        }
    }
}

/// mutmut's `.meta` of `file` in the project at `dir`, none when mutmut
/// did not mutate it.
fn meta_of(dir: &Path, file: &str) -> Result<Option<Meta>> {
    let path = mutated(dir, file).with_extension("py.meta");
    match std::fs::read(&path) {
        Ok(bytes) => Ok(Some(mutmut::meta(&bytes)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Where mutmut writes its mutants of `file` in the project at `dir`.
fn mutated(dir: &Path, file: &str) -> PathBuf {
    dir.join("mutants").join(file)
}

/// What testing each mutant of the changed lines, or of the shard of them,
/// came to, in the checkout's project, and each changed file mutmut did not
/// mutate: once the budget stops it, what it had tested.
pub fn test(mutmut: &Mutmut, scratch: &Scratch) -> Result<Mutmutted> {
    let (policy, out, project) = (mutmut.policy, mutmut.out, mutmut.project);
    let dir = scratch.at(project);
    (mutmut.tell)(&Step::Mutmut {
        files: mutmut.ranges.len(),
    });
    let log = named(out, project, "mutmut-list.log");
    let script = format!("{} run {}", policy.python.mutmut, quoted(NONE));
    let ran = run(&script, &dir, &log, mutmut.left(), mutmut.stop)?;
    if ran.timed_out {
        let while_ = "mutmut made the mutants and ran the tests unmutated";
        return Err(past_budget(policy, while_).into());
    }
    let printed = std::fs::read_to_string(&log).unwrap_or_default();
    if !printed.contains(NOTHING) {
        bail!(
            "mutmut failed making the mutants or running the tests unmutated; {}",
            tail(&log)
        );
    }
    let (mut chosen, mut unmutated) = (BTreeMap::new(), Vec::new());
    for (file, ranges) in mutmut.ranges {
        match meta_of(&dir, file)? {
            Some(meta) => {
                chosen.insert(file, mutmut::chosen(&meta, ranges));
            }
            None => unmutated.push(file.clone()),
        }
    }
    let listed: Vec<String> = chosen.values().flatten().cloned().collect();
    if let Some((shard, before)) = mutmut.shard {
        let mut index = before;
        for names in chosen.values_mut() {
            names.retain(|_| {
                let taken = shard.takes(index);
                index += 1;
                taken
            });
        }
    }
    let names: Vec<String> = chosen.values().flatten().map(|name| quoted(name)).collect();
    let mut tested = Tested {
        each: Vec::new(),
        untested: Vec::new(),
    };
    if names.is_empty() {
        return Ok(Mutmutted {
            tested,
            unmutated,
            listed,
        });
    }
    let log = named(out, project, "mutmut.log");
    let jobs = mutmut.jobs;
    let script = format!(
        "{} run --max-children {jobs} {}",
        policy.python.mutmut,
        names.join(" ")
    );
    let ran = run(&script, &dir, &log, mutmut.left(), mutmut.stop)?;
    if !ran.timed_out && !ran.succeeded() {
        bail!("mutmut failed; {}", tail(&log));
    }
    for (file, chosen) in &chosen {
        let read = |path: PathBuf| {
            std::fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))
        };
        let meta =
            meta_of(&dir, file)?.with_context(|| format!("mutmut lost its .meta of {file}"))?;
        let (source, mutants) = (read(dir.join(file))?, read(mutated(&dir, file))?);
        let (each, untested) = mutmut::each(file, &meta, chosen, &source, &mutants)?;
        tested.each.extend(each);
        tested.untested.extend(untested);
    }
    if ran.timed_out && tested.each.is_empty() {
        let while_ = format!(
            "mutmut tested the mutants, before it had tested any; its log is {}",
            log.display()
        );
        return Err(past_budget(policy, &while_).into());
    }
    if let (false, Some((file, line, mutation))) = (ran.timed_out, tested.untested.first()) {
        bail!(
            "mutmut never tested {file}:{line}: {mutation}; {}",
            tail(&log)
        );
    }
    Ok(Mutmutted {
        tested,
        unmutated,
        listed,
    })
}

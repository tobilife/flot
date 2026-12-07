//! PIT testing the mutants of a change to Java: in the Maven project's
//! directory of a checkout of HEAD outside the work tree. PIT takes the
//! classes to mutate, not lines, so the gate has it mutate the classes of
//! the changed files and judges the mutants of their changed lines. Its
//! settings are the gate's, in a profile the gate adds to the checkout's
//! POM, so the project's own PIT configuration is not read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};

use crate::core::gate::Policy;
use crate::core::mutants::pit::{self, Reported, Status};
use crate::engine::exec::{Outcome, StopSignal};

use super::scratch::{named, run, tail, Scratch};
use super::stryker::Tested;
use super::{past_budget, quoted, Step, Told};

mod profile;
mod statics;

use profile::profiled;

/// How PIT tests the mutants of one Maven project.
pub struct Pit<'a> {
    pub policy: &'a Policy,
    /// The project's directory, relative to the top of the work tree.
    pub project: &'a str,
    /// The lines of each file to mutate, as runs of first and last line,
    /// each file relative to the project.
    pub ranges: &'a BTreeMap<String, Vec<(u32, u32)>>,
    /// Where it writes its logs and PIT's report.
    pub out: &'a Path,
    pub jobs: usize,
    /// When the gate's budget runs out.
    pub deadline: Instant,
    pub stop: &'a StopSignal,
    pub tell: &'a Told<'a>,
}

/// What PIT's testing of a project came to.
pub struct Pitted {
    /// Each mutant of the changed lines tested, and each the budget left.
    pub tested: Tested,
    /// Each changed file PIT made no mutant of.
    pub unmutated: Vec<String>,
    /// Each changed file whose mutants prove nothing, with why.
    pub unproven: Vec<(String, String)>,
}

/// PIT's name and version, as the policy has the gate run it, once Maven
/// runs in the project at `project` of the checkout.
pub fn version(
    scratch: &Scratch,
    project: &str,
    policy: &Policy,
    out: &Path,
    deadline: Instant,
    stop: &StopSignal,
) -> Result<String> {
    let log = named(out, project, "maven-version.log");
    let script = format!("{} --version", policy.java.maven);
    let left = deadline.saturating_duration_since(Instant::now());
    let ran = run(&script, &scratch.at(project), &log, left, stop)?;
    let printed = std::fs::read_to_string(&log).unwrap_or_default();
    if !ran.succeeded() || !printed.contains("Apache Maven ") {
        let project = match project {
            "" => "the project".to_string(),
            project => format!("the project in {project}"),
        };
        bail!("Maven does not run for {project}: install it, or name how to run it in the policy's `java.maven`, as `./mvnw`");
    }
    Ok(format!("PIT {}", policy.java.pitest))
}

/// What testing each mutant of the changed lines came to, in the
/// checkout's project, and each changed file PIT made no mutant of.
pub fn test(pit: &Pit, scratch: &Scratch) -> Result<Pitted> {
    let (policy, project) = (pit.policy, pit.project);
    let dir = scratch.at(project);
    let mut pitted = Pitted {
        tested: Tested {
            each: Vec::new(),
            untested: Vec::new(),
        },
        unmutated: Vec::new(),
        unproven: Vec::new(),
    };
    let mut classes = BTreeMap::new();
    for file in pit.ranges.keys() {
        let path = dir.join(file);
        let source = std::fs::read_to_string(&path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        match pit::class_of(file, &source) {
            Some(class) => {
                classes.insert(file.clone(), (class, source));
            }
            // As `package-info.java`: no class, so none PIT mutates.
            None => pitted.unmutated.push(file.clone()),
        }
    }
    if classes.is_empty() {
        return Ok(pitted);
    }
    (pit.tell)(&Step::Pit {
        files: classes.len(),
    });
    let pom = dir.join("pom.xml");
    let text =
        std::fs::read_to_string(&pom).with_context(|| format!("cannot read {}", pom.display()))?;
    let targets: Vec<&str> = classes.values().map(|(class, _)| class.as_str()).collect();
    let profile = profiled(&text, &policy.java, &targets, pit.jobs, &[])?;
    std::fs::write(&pom, profile).with_context(|| format!("cannot write {}", pom.display()))?;
    let (ran, reports, log) = maven(pit, &dir, "pit")?;
    let xml = reports.join("mutations.xml");
    let read = match std::fs::read_to_string(&xml) {
        Ok(text) => text,
        // PIT writes no report when it made no mutant.
        Err(_) if ran.succeeded() => String::new(),
        Err(_) if ran.timed_out => {
            let while_ = format!("PIT tested the mutants; its log is {}", log.display());
            return Err(past_budget(policy, &while_).into());
        }
        Err(_) => bail!("PIT failed; {}", tail(&log)),
    };
    if !ran.timed_out && !ran.succeeded() {
        bail!("PIT failed; {}", tail(&log));
    }
    let reported = pit::reported(&read)?;
    let mut quiet = Vec::new();
    for (file, (class, source)) in &classes {
        let of: Vec<&Reported> = reported
            .iter()
            .filter(|r| pit::of_file(r, file, class))
            .collect();
        if of.is_empty() {
            pitted.unmutated.push(file.clone());
            continue;
        }
        let changed: Vec<&Reported> = of
            .into_iter()
            .filter(|mutant| changed(&pit.ranges[file], mutant.line))
            .collect();
        if changed.is_empty() {
            quiet.push(file);
        }
        for mutant in changed {
            match mutant.status {
                Status::Tested(result) => pitted
                    .tested
                    .each
                    .push(pit::each(file, mutant, result, source)?),
                Status::Survived => {
                    let missed = crate::core::mutants::Tested::Missed;
                    pitted
                        .tested
                        .each
                        .push(pit::each(file, mutant, missed, source)?);
                }
                Status::Untested if ran.timed_out => {
                    let untested = (file.clone(), mutant.line, pit::mutation(mutant));
                    pitted.tested.untested.push(untested);
                }
                Status::Untested => bail!(
                    "PIT never tested {file}:{}: {}",
                    mutant.line,
                    pit::mutation(mutant)
                ),
            }
        }
    }
    // A file PIT made no mutant of may hold what it does not mutate as it
    // runs only in a static initializer.
    quiet.extend(
        classes
            .keys()
            .filter(|file| pitted.unmutated.contains(file)),
    );
    if !quiet.is_empty() && !ran.timed_out {
        let quiet: BTreeMap<&String, &(String, String)> = quiet
            .into_iter()
            .map(|file| (file, &classes[file]))
            .collect();
        statics::again(pit, &dir, &text, &quiet, &mut pitted)?;
    }
    Ok(pitted)
}

/// Whether `line` is in one of `runs` of changed lines.
fn changed(runs: &[(u32, u32)], line: u32) -> bool {
    runs.iter().any(|(from, to)| (*from..=*to).contains(&line))
}

/// Maven run in the project at `dir` with the profile the POM holds, PIT
/// writing its report to the directory `name` of the gate's output and its
/// log to `name.log`: what came of it, and where they are.
fn maven(pit: &Pit, dir: &Path, name: &str) -> Result<(Outcome, PathBuf, PathBuf)> {
    let reports = named(pit.out, pit.project, name);
    let log = named(pit.out, pit.project, &format!("{name}.log"));
    let script = format!(
        "{} -B -Pflot-gate -Dflot.reports={} test-compile org.pitest:pitest-maven:mutationCoverage",
        pit.policy.java.maven,
        quoted(&reports.to_string_lossy())
    );
    let ran = run(&script, dir, &log, pit.left(), pit.stop)?;
    Ok((ran, reports, log))
}

impl Pit<'_> {
    fn left(&self) -> std::time::Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }
}

//! JavaScript and TypeScript's tester: the project's StrykerJS, in a
//! checkout of HEAD outside the work tree, run in each project the change
//! has files of.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{bail, Result};

use crate::core::gate::{self, Language, Package, LOCKFILES};
use crate::engine::gate as run;

use super::{Job, Made, Tester, Tried};

/// StrykerJS, as the project installs it.
pub(in super::super) struct StrykerJs;

/// What the `package.json` of the directory `dir` of the work tree at
/// `root` says of its project, when it has one.
pub(in super::super) fn js_package(root: &Path, dir: &str) -> Option<Package> {
    let bytes = std::fs::read(root.join(dir).join("package.json")).ok()?;
    let package: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let names = ["devDependencies", "dependencies"]
        .iter()
        .any(|key| package[key].get("@stryker-mutator/core").is_some());
    Some(if names {
        Package::Stryker
    } else {
        Package::Other
    })
}

impl Tester for StrykerJs {
    fn language(&self) -> Language {
        Language::JavaScript
    }

    fn test(&self, job: &Job) -> Result<Tried> {
        // StrykerJS takes no list of mutants to test.
        if job.shard.is_some() {
            bail!("--shard judges Rust alone for now, and the change has JavaScript or TypeScript the gate judges: run it whole");
        }
        // The lines of each file, by its project, the file named from it.
        let mut projects: BTreeMap<String, BTreeMap<String, Vec<(u32, u32)>>> = BTreeMap::new();
        for (path, ranges) in gate::ranges(job.changes) {
            if !job.files.contains(&&path) {
                continue;
            }
            // A judged file has a project.
            let Some(project) = gate::project_of(&path, |dir| js_package(job.root, dir)) else {
                continue;
            };
            let file = match project.as_str() {
                "" => path.clone(),
                project => path[project.len() + 1..].to_string(),
            };
            projects.entry(project).or_default().insert(file, ranges);
        }
        let scratch = run::checkout_js(job.root, job.out, job.left(), job.stop)?;
        let jobs = job.jobs.max(1);
        let (mut installed, mut engines) = (BTreeSet::new(), BTreeSet::new());
        let (mut mutants, mut untested) = (Vec::new(), Vec::new());
        let names: Vec<&String> = projects.keys().collect();
        for (at, (project, ranges)) in projects.iter().enumerate() {
            let dir = gate::installed_at(project, |dir| {
                LOCKFILES
                    .iter()
                    .any(|lockfile| job.root.join(dir).join(lockfile).is_file())
            });
            if installed.insert(dir.clone()) {
                run::install_js(&scratch, &dir, job.policy, job.out, job.left(), job.stop)?;
            }
            engines.insert(run::stryker_version(
                &scratch,
                project,
                job.out,
                job.left(),
                job.stop,
            )?);
            let stryker = run::Stryker {
                policy: job.policy,
                project,
                ranges,
                out: job.out,
                jobs,
                timeout: job.left(),
                stop: job.stop,
                tell: job.tell,
            };
            let tested = run::test_js(&stryker, &scratch, job.root)?;
            if !tested.untested.is_empty() && at + 1 < names.len() {
                let rest: Vec<&str> = names[at + 1..].iter().map(|name| name.as_str()).collect();
                bail!(
                    "the gate's budget of {} s, the policy's `budget_secs`, ran out before StrykerJS tested the projects in {}",
                    job.policy.budget_secs,
                    rest.join(", ")
                );
            }
            untested.extend(tested.untested.into_iter().map(|(file, line, mutation)| {
                format!("{}:{line}: {mutation}", gate::in_project(project, &file))
            }));
            mutants.extend(tested.each.into_iter().map(|each| {
                let diff = each.diff;
                let diff = move || Some(diff.clone());
                Made {
                    file: gate::in_project(project, &each.file),
                    line: each.line,
                    mutation: each.mutation,
                    code: each.code,
                    result: each.tested,
                    diff: &diff,
                }
                .mutant(Language::JavaScript, job.policy)
            }));
        }
        Ok(Tried {
            mutants,
            untested,
            engines: engines.into_iter().collect(),
            jobs,
            shard: None,
        })
    }
}

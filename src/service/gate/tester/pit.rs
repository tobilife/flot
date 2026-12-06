//! Java's tester: PIT, run by Maven in a checkout of HEAD outside the work
//! tree, in each project the change has files of.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{bail, Result};

use crate::core::gate::{self, Language, Package, Unproven};
use crate::engine::gate as run;

use super::{Job, Made, Tester, Tried};

/// PIT, as the policy has Maven run it.
pub(in super::super) struct Pit;

/// Whether the directory `dir` of the work tree at `root` is a Maven
/// project.
pub(in super::super) fn maven_project(root: &Path, dir: &str) -> Option<Package> {
    root.join(dir)
        .join("pom.xml")
        .is_file()
        .then_some(Package::Other)
}

impl Tester for Pit {
    fn language(&self) -> Language {
        Language::Java
    }

    fn test(&self, job: &Job) -> Result<Tried> {
        let projects = job.by_project(|dir| maven_project(job.root, dir));
        // PIT mutates whole classes: a shard is every `n`th run of changed
        // lines, which may leave it none.
        let (projects, shard) = match job.shard {
            Some(shard) => {
                let (taken, sharded) = gate::runs_of(projects, shard);
                (taken, Some(sharded))
            }
            None => (projects, None),
        };
        if projects.is_empty() {
            return Ok(Tried::none(shard));
        }
        let scratch = run::checkout(job.root, job.out, job.left(), job.stop)?;
        let jobs = job.jobs.max(1);
        let mut engines = BTreeSet::new();
        let (mut mutants, mut untested, mut unproven) = (Vec::new(), Vec::new(), Vec::new());
        let names: Vec<&String> = projects.keys().collect();
        for (at, (project, ranges)) in projects.iter().enumerate() {
            engines.insert(run::pit_version(
                &scratch,
                project,
                job.policy,
                job.out,
                job.deadline,
                job.stop,
            )?);
            let pit = run::Pit {
                policy: job.policy,
                project,
                ranges,
                out: job.out,
                jobs,
                deadline: job.deadline,
                stop: job.stop,
                tell: job.tell,
            };
            let run::Pitted {
                tested,
                unmutated,
                unproven: statics,
            } = run::test_java(&pit, &scratch)?;
            if !tested.untested.is_empty() && at + 1 < names.len() {
                let rest: Vec<&str> = names[at + 1..].iter().map(|name| name.as_str()).collect();
                bail!(
                    "the gate's budget of {} s, the policy's `budget_secs`, ran out before PIT tested the projects in {}",
                    job.policy.budget_secs,
                    rest.join(", ")
                );
            }
            unproven.extend(unmutated.iter().map(|file| Unproven {
                path: gate::in_project(project, file),
                reason: "PIT made no mutant of it: it is in none of the project's main classes, or holds no code PIT mutates".into(),
            }));
            unproven.extend(statics.into_iter().map(|(file, reason)| Unproven {
                path: gate::in_project(project, &file),
                reason,
            }));
            untested.extend(tested.untested.into_iter().map(|(file, line, mutation)| {
                format!("{}:{line}: {mutation}", gate::in_project(project, &file))
            }));
            mutants.extend(tested.each.into_iter().map(|each| {
                Made {
                    file: gate::in_project(project, &each.file),
                    line: each.line,
                    mutation: each.mutation,
                    code: each.code,
                    result: each.tested,
                    diff: &|| None,
                }
                .mutant(Language::Java, job.policy)
            }));
        }
        Ok(Tried {
            mutants,
            untested,
            engines: engines.into_iter().collect(),
            jobs,
            shard,
            unproven,
        })
    }
}

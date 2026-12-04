//! Python's tester: the project's mutmut, in a checkout of HEAD outside the
//! work tree, run in each project the change has files of.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{bail, Result};

use crate::core::gate::{self, Language, Package, Sharded, Unproven, PY_LOCKFILES, PY_PROJECT};
use crate::engine::gate as run;

use super::{Job, Made, Tester, Tried};

/// mutmut, as the project installs it.
pub(in super::super) struct Mutmut;

/// Whether the directory `dir` of the work tree at `root` is a Python
/// project.
pub(in super::super) fn python_project(root: &Path, dir: &str) -> Option<Package> {
    PY_PROJECT
        .iter()
        .any(|name| root.join(dir).join(name).is_file())
        .then_some(Package::Other)
}

impl Tester for Mutmut {
    fn language(&self) -> Language {
        Language::Python
    }

    fn test(&self, job: &Job) -> Result<Tried> {
        let projects = job.by_project(|dir| python_project(job.root, dir));
        let scratch = run::checkout(job.root, job.out, job.left(), job.stop)?;
        let jobs = job.jobs.max(1);
        let (mut installed, mut engines) = (BTreeSet::new(), BTreeSet::new());
        let (mut mutants, mut untested, mut unproven) = (Vec::new(), Vec::new(), Vec::new());
        // Every mutant of the changed lines, as `project/name`, for a shard.
        let mut listed = Vec::new();
        let names: Vec<&String> = projects.keys().collect();
        for (at, (project, ranges)) in projects.iter().enumerate() {
            let dir = gate::installed_at(project, |dir| {
                PY_LOCKFILES
                    .iter()
                    .any(|lockfile| job.root.join(dir).join(lockfile).is_file())
            });
            if installed.insert(dir.clone()) {
                let install = (job.policy.python.install.as_str(), "python.install");
                run::install(
                    &scratch,
                    &dir,
                    install,
                    job.policy,
                    job.out,
                    job.left(),
                    job.stop,
                )?;
            }
            engines.insert(run::mutmut_version(
                &scratch,
                project,
                job.policy,
                job.out,
                job.deadline,
                job.stop,
            )?);
            let mutmut = run::Mutmut {
                policy: job.policy,
                project,
                ranges,
                out: job.out,
                jobs,
                shard: job.shard.map(|shard| (shard, listed.len())),
                deadline: job.deadline,
                stop: job.stop,
                tell: job.tell,
            };
            let run::Mutmutted {
                tested,
                unmutated,
                listed: names_of,
            } = run::test_py(&mutmut, &scratch)?;
            listed.extend(names_of.iter().map(|name| gate::in_project(project, name)));
            if !tested.untested.is_empty() && at + 1 < names.len() {
                let rest: Vec<&str> = names[at + 1..].iter().map(|name| name.as_str()).collect();
                bail!(
                    "the gate's budget of {} s, the policy's `budget_secs`, ran out before mutmut tested the projects in {}",
                    job.policy.budget_secs,
                    rest.join(", ")
                );
            }
            unproven.extend(unmutated.iter().map(|file| Unproven {
                path: gate::in_project(project, file),
                reason: "mutmut does not mutate it: it is outside the project's mutmut `source_paths`, or mutmut cannot parse it".into(),
            }));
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
                .mutant(Language::Python, job.policy)
            }));
        }
        Ok(Tried {
            mutants,
            untested,
            engines: engines.into_iter().collect(),
            jobs,
            shard: job.shard.map(|shard| {
                let names: Vec<&str> = listed.iter().map(String::as_str).collect();
                Sharded {
                    k: shard.k,
                    n: shard.n,
                    planned: listed.len(),
                    planned_digest: gate::planned_digest(&names),
                }
            }),
            unproven,
        })
    }
}

//! Go's tester: gremlins, in a checkout of HEAD outside the work tree, run
//! in each module the change has files of.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{bail, Result};

use crate::core::gate::{self, Language, Package};
use crate::engine::gate as run;

use super::{Job, Made, Tester, Tried};

/// gremlins, as the policy runs it.
pub(in super::super) struct Gremlins;

/// Whether the directory `dir` of the work tree at `root` is a Go module.
pub(in super::super) fn go_module(root: &Path, dir: &str) -> Option<Package> {
    root.join(dir)
        .join("go.mod")
        .is_file()
        .then_some(Package::Other)
}

impl Tester for Gremlins {
    fn language(&self) -> Language {
        Language::Go
    }

    fn test(&self, job: &Job) -> Result<Tried> {
        let modules = job.by_project(|dir| go_module(job.root, dir));
        // gremlins mutates the lines it is given, and lists no mutants
        // before: a shard is every `n`th run of changed lines, which may
        // leave it none.
        let (modules, shard) = match job.shard {
            Some(shard) => {
                let (taken, sharded) = gate::runs_of(modules, shard);
                (taken, Some(sharded))
            }
            None => (modules, None),
        };
        if modules.is_empty() {
            return Ok(Tried::none(shard));
        }
        let scratch = run::checkout(job.root, job.out, job.left(), job.stop)?;
        let jobs = job.jobs.max(1);
        let mut engines = BTreeSet::new();
        let (mut mutants, mut untested) = (Vec::new(), Vec::new());
        let names: Vec<&String> = modules.keys().collect();
        for (at, (module, ranges)) in modules.iter().enumerate() {
            engines.insert(run::gremlins_version(
                &scratch,
                module,
                job.policy,
                job.out,
                job.deadline,
                job.stop,
            )?);
            let gremlins = run::Gremlins {
                policy: job.policy,
                module,
                ranges,
                out: job.out,
                jobs,
                deadline: job.deadline,
                stop: job.stop,
                tell: job.tell,
            };
            let tested = run::test_go(&gremlins, &scratch)?;
            if !tested.untested.is_empty() && at + 1 < names.len() {
                let rest: Vec<&str> = names[at + 1..].iter().map(|name| name.as_str()).collect();
                bail!(
                    "the gate's budget of {} s, the policy's `budget_secs`, ran out before gremlins tested the modules in {}",
                    job.policy.budget_secs,
                    rest.join(", ")
                );
            }
            untested.extend(tested.untested.into_iter().map(|(file, line, mutation)| {
                format!("{}:{line}: {mutation}", gate::in_project(module, &file))
            }));
            mutants.extend(tested.each.into_iter().map(|each| {
                let diff = each.diff;
                let diff = move || Some(diff.clone());
                Made {
                    file: gate::in_project(module, &each.file),
                    line: each.line,
                    mutation: each.mutation,
                    code: each.code,
                    result: each.tested,
                    diff: &diff,
                }
                .mutant(Language::Go, job.policy)
            }));
        }
        Ok(Tried {
            mutants,
            untested,
            engines: engines.into_iter().collect(),
            jobs,
            shard,
            unproven: Vec::new(),
        })
    }
}

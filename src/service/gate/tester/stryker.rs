//! JavaScript and TypeScript's tester: the project's StrykerJS, in a
//! checkout of HEAD outside the work tree.

use std::collections::BTreeMap;

use anyhow::{bail, Result};

use crate::core::gate::{self, Language};
use crate::engine::gate as run;

use super::{Job, Made, Tester, Tried};

/// StrykerJS, as the project installs it.
pub(in super::super) struct StrykerJs;

impl Tester for StrykerJs {
    fn language(&self) -> Language {
        Language::JavaScript
    }

    fn test(&self, job: &Job) -> Result<Tried> {
        // StrykerJS takes no list of mutants to test, nor reports before it
        // has tested them all.
        if job.shard.is_some() {
            bail!("--shard judges Rust alone for now, and the change has JavaScript or TypeScript the gate judges: run it whole");
        }
        let ranges: BTreeMap<String, Vec<(u32, u32)>> = gate::ranges(job.changes)
            .into_iter()
            .filter(|(path, _)| job.files.contains(&path))
            .collect();
        let (scratch, engine) =
            run::install_js(job.root, job.policy, job.out, job.left(), job.stop)?;
        let jobs = job.jobs.max(1);
        let stryker = run::Stryker {
            policy: job.policy,
            ranges: &ranges,
            out: job.out,
            jobs,
            timeout: job.left(),
            stop: job.stop,
            tell: job.tell,
        };
        let mutants = run::test_js(&stryker, &scratch)?
            .into_iter()
            .map(|each| {
                let diff = each.diff;
                let diff = move || Some(diff.clone());
                Made {
                    file: each.file,
                    line: each.line,
                    mutation: each.mutation,
                    code: each.code,
                    result: each.tested,
                    diff: &diff,
                }
                .mutant(Language::JavaScript, job.policy)
            })
            .collect();
        Ok(Tried {
            mutants,
            untested: Vec::new(),
            engines: vec![engine],
            jobs,
            shard: None,
        })
    }
}

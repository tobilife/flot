//! Rust's tester: cargo-mutants lists the mutants of the change, the
//! schemata test them first, and cargo-mutants each they did not catch.

use std::collections::BTreeMap;

use anyhow::{Context, Result};

use crate::core::gate::{Language, Policy, Unproven};
use crate::engine::gate::{self as run, Step};

use super::super::{out, tested};
use super::{Job, Made, Tester, Tried};

/// Why a file `cargo test` does not build here proves nothing.
const UNBUILT: &str = "`cargo test` does not build it here: a `cfg` leaves it out on this platform or with the policy's features, so no test here runs its code; gate it where it is built";

/// cargo-mutants, by its name and version, and cargo-nextest's, when
/// the policy has cargo-mutants run the tests with it.
pub(in super::super) struct CargoMutants {
    pub(in super::super) engine: String,
    pub(in super::super) nextest: Option<String>,
}

impl Tester for CargoMutants {
    fn language(&self) -> Language {
        Language::Rust
    }

    fn test(&self, job: &Job) -> Result<Tried> {
        let listed = run::listed(job.root, job.policy, job.changes_path, job.left(), job.stop)?;
        let (listed, shard) = tested::shard_of(listed, job.shard);
        (job.tell)(&Step::Listed {
            mutants: listed.len(),
            files: job.files.len(),
        });
        let jobs = job.jobs.min(listed.len()).max(1);
        let cache = match job.cache {
            Some(cache) => Ok(cache.to_path_buf()),
            None => std::fs::canonicalize(job.root)
                .map_err(anyhow::Error::from)
                .and_then(|top| out::cache(|name| std::env::var_os(name), cfg!(windows), &top)),
        };
        let found = tested::tested(&tested::Testing {
            root: job.root,
            policy: job.policy,
            listed: &listed,
            whole: shard.is_none(),
            changes: job.changes_path,
            out: job.out,
            jobs,
            memory: job.memory,
            cache,
            deadline: job.deadline,
            stop: job.stop,
            tell: job.tell,
        })?;
        let mut engines = vec![self.engine.clone()];
        engines.extend(self.nextest.clone());
        if found.fast > 0 {
            engines.push("flot schemata".to_string());
        }
        Ok(Tried {
            mutants: mutants(job.root, job.policy, &listed, found.outcomes)?,
            untested: found
                .untested
                .iter()
                .map(|&index| {
                    let mutant = &listed[index].mutant;
                    format!("{}:{}: {}", mutant.file, mutant.line(), mutant.mutation())
                })
                .collect(),
            engines,
            jobs,
            shard,
            unproven: found
                .unbuilt
                .into_iter()
                .map(|path| Unproven {
                    path,
                    reason: UNBUILT.into(),
                })
                .chain(uncompiled(&listed, &found.uncompiled))
                .collect(),
        })
    }
}

/// The files of the mutants `listed` at `indexes`, which are in code
/// no test here can run, though `cargo test` compiles their file: a `cfg`
/// leaves it out, or `cfg!` never runs it. Each with the lines of those
/// mutants.
fn uncompiled(
    listed: &[run::Listed],
    indexes: &std::collections::BTreeSet<usize>,
) -> Vec<Unproven> {
    let mut lines: BTreeMap<&str, std::collections::BTreeSet<u32>> = BTreeMap::new();
    for &index in indexes {
        let mutant = &listed[index].mutant;
        lines.entry(&mutant.file).or_default().insert(mutant.line());
    }
    lines
        .into_iter()
        .map(|(path, lines)| {
            let lines: Vec<String> = lines.iter().map(u32::to_string).collect();
            let (noun, lines) = match lines.len() {
                1 => ("line", lines.join("")),
                _ => ("lines", lines.join(", ")),
            };
            Unproven {
                path: path.to_string(),
                reason: format!("no test here can run the code of its mutants on {noun} {lines}: a `cfg` leaves it out, or `cfg!` never runs it, on this platform or with the policy's features; gate it where it is built"),
            }
        })
        .collect()
}

/// Each of `outcomes` as the receipt holds it, the code it replaces read
/// from the work tree at `root`.
fn mutants(
    root: &std::path::Path,
    policy: &Policy,
    listed: &[run::Listed],
    outcomes: Vec<crate::core::mutants::Outcome>,
) -> Result<Vec<crate::core::gate::Mutant>> {
    let mut texts = BTreeMap::new();
    let mut found = Vec::new();
    for outcome in outcomes {
        let file = &outcome.mutant.file;
        if !texts.contains_key(file) {
            let text = std::fs::read_to_string(root.join(file))
                .with_context(|| format!("cannot read {file}, which a mutant is of"))?;
            texts.insert(file.clone(), text);
        }
        let code = outcome
            .mutant
            .code(&texts[file])
            .with_context(|| format!("{} is placed outside {file}", outcome.mutant.name))?;
        let name = &outcome.mutant.name;
        let diff = || {
            listed
                .iter()
                .find(|l| l.mutant.name == *name)
                .map(|l| l.diff.clone())
        };
        let made = Made {
            file: file.clone(),
            line: outcome.mutant.line(),
            mutation: outcome.mutant.mutation().to_string(),
            code,
            result: outcome.tested,
            diff: &diff,
        };
        found.push(made.mutant(Language::Rust, policy));
    }
    Ok(found)
}

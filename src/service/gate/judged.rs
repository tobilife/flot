//! Judging a change into the output directory the gate took: what of it
//! each tester judges, testing their mutants, and the receipt.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::core::gate::{self, Language, Policy};
use crate::core::mutants;
use crate::engine::capacity;
use crate::engine::gate::{self as run, Step};

use super::tester::{
    go_module, js_package, maven_project, python_project, CargoMutants, Gremlins, Job, Mutmut, Pit,
    StrykerJs, Tester,
};
use super::told::Teller;
use super::{keys, receipt, tested, Gated, Request};

/// What the gate read before it took its output directory, and that
/// directory.
pub(super) struct Taken<'a> {
    pub(super) started: Instant,
    pub(super) policy: Policy,
    pub(super) policy_digest: String,
    pub(super) key: Option<keys::SigningKeyFile>,
    pub(super) change: run::Change,
    pub(super) out: &'a Path,
}

/// Judge the change into the output directory `taken` names, whose
/// `changes.diff` is `claimed`, telling `teller` each step.
pub(super) fn judged(
    request: &Request,
    taken: Taken,
    mut claimed: std::fs::File,
    teller: &Teller,
) -> Result<Gated> {
    let Taken {
        started,
        policy,
        policy_digest,
        key,
        change,
        out,
    } = taken;
    let root = request.root;
    teller.tell(&Step::Started {
        head: change.head.clone(),
        rev: change.rev.clone(),
        merge_base: change.merge_base.clone(),
        budget_secs: policy.budget_secs,
        out: out.to_path_buf(),
    });
    let budget = Duration::from_secs(policy.budget_secs);
    let left = || budget.saturating_sub(started.elapsed());
    let stop = request.stop;
    let rust = root.join("Cargo.toml").is_file();
    let project = |language: Language, path: &str| match language {
        Language::Python => gate::project_of(path, |dir| python_project(root, dir)).is_some(),
        Language::Go => gate::project_of(path, |dir| go_module(root, dir)).is_some(),
        Language::Java => gate::project_of(path, |dir| maven_project(root, dir)).is_some(),
        _ => gate::project_of(path, |dir| js_package(root, dir)).is_some(),
    };
    let cargo = match rust {
        true => Some(run::engine(root, stop)?),
        false => None,
    };
    let nextest = match rust && policy.rust.nextest {
        true => Some(run::nextest(root, stop)?),
        false => None,
    };

    let whole = mutants::files(&change.whole).context("cannot read the change git gives")?;
    let changes = mutants::changes(&change.whole).context("cannot read the change git gives")?;
    let changes_path = out.join("changes.diff");
    std::io::Write::write_all(&mut claimed, mutants::in_diff(&changes).as_bytes())
        .with_context(|| format!("cannot write {}", changes_path.display()))?;
    drop(claimed);
    let left_in = mutants::files(&changes)?;
    let visited = match rust {
        true => run::visited(root, &policy, left(), stop)?,
        false => BTreeSet::new(),
    };
    let marked: BTreeSet<String> = left_in
        .iter()
        .filter(|file| visited.contains(&file.path))
        .filter(|file| {
            std::fs::read_to_string(root.join(&file.path))
                .is_ok_and(|text| gate::hides_mutants(&text))
        })
        .map(|file| file.path.clone())
        .collect();
    let scope = gate::scope(&whole, &left_in, (&visited, &marked), &project, &policy);
    let memory = policy
        .memory_mb
        .map_or(capacity::MEMORY, |mib| mib.saturating_mul(1 << 20));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let most = policy
        .jobs
        .unwrap_or_else(|| capacity::jobs(cores, capacity::available(), memory))
        .min(capacity::MOST_JOBS);
    let mut testers: Vec<Box<dyn Tester>> = vec![
        Box::new(StrykerJs),
        Box::new(Mutmut),
        Box::new(Gremlins),
        Box::new(Pit),
    ];
    if let Some(engine) = cargo {
        testers.push(Box::new(CargoMutants { engine, nextest }));
    }
    let mut tried = Vec::new();
    for tester in &testers {
        let files: Vec<&String> = scope
            .judged
            .iter()
            .filter(|path| Language::of(path) == Some(tester.language()))
            .collect();
        if files.is_empty() {
            continue;
        }
        tried.push(tester.test(&Job {
            root,
            policy: &policy,
            changes: &changes,
            changes_path: &changes_path,
            files: &files,
            out,
            shard: request.shard,
            jobs: most,
            memory,
            cache: request.cache,
            deadline: started + budget,
            stop,
            tell: &|step| teller.tell(step),
        })?);
    }
    if tried.is_empty() {
        teller.tell(&Step::Listed {
            mutants: 0,
            files: 0,
        });
    }
    let shard = match request.shard {
        Some(_) => gate::combined(tried.iter().filter_map(|t| t.shard.clone()).collect())
            .or_else(|| tested::shard_of(Vec::new(), request.shard).1),
        None => None,
    };
    receipt::written(receipt::Judged {
        policy: &policy,
        policy_digest,
        key: key.as_ref(),
        change,
        tried,
        scope,
        shard,
        started,
        out,
    })
}

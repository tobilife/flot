//! Judging a change into the output directory the gate took: what of it
//! each tester judges, testing their mutants, and the receipt.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use crate::core::gate::{self, Language, Policy};
use crate::core::mutants;
use crate::engine::capacity;
use crate::engine::gate::{self as run, Step};

use super::told::Teller;
use super::{keys, out, receipt, tested, Gated, Request};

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
    let (rust, js) = (
        root.join("Cargo.toml").is_file(),
        root.join("package.json").is_file(),
    );
    let mut engines = Vec::new();
    if rust {
        engines.push(run::engine(root, stop)?);
    }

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
    let scope = gate::scope(&whole, &left_in, (&visited, &marked), js, &policy);
    let of = |language: Language| -> Vec<&String> {
        let judged = scope.judged.iter();
        judged
            .filter(|path| Language::of(path) == Some(language))
            .collect()
    };
    let scripts = of(Language::JavaScript);
    if request.shard.is_some() && !scripts.is_empty() {
        bail!("--shard judges Rust alone for now, and the change has JavaScript or TypeScript the gate judges: run it whole");
    }

    let listed = if of(Language::Rust).is_empty() {
        Vec::new()
    } else {
        run::listed(root, &policy, &changes_path, left(), stop)?
    };
    let (listed, shard) = tested::shard_of(listed, request.shard);
    // StrykerJS lists its mutants only as it tests them.
    let rusts = of(Language::Rust).len();
    if rusts > 0 || scripts.is_empty() {
        teller.tell(&Step::Listed {
            mutants: listed.len(),
            files: rusts,
        });
    }
    let memory = policy
        .memory_mb
        .map_or(capacity::MEMORY, |mib| mib.saturating_mul(1 << 20));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let most = policy
        .jobs
        .unwrap_or_else(|| capacity::jobs(cores, capacity::available(), memory))
        .min(capacity::MOST_JOBS);
    let jobs = most.min(listed.len()).max(1);
    let cache = match request.cache {
        Some(cache) => Ok(cache.to_path_buf()),
        None => std::fs::canonicalize(root)
            .map_err(anyhow::Error::from)
            .and_then(|top| out::cache(|name| std::env::var_os(name), cfg!(windows), &top)),
    };
    let found = tested::tested(&tested::Testing {
        root,
        policy: &policy,
        listed: &listed,
        whole: shard.is_none(),
        changes: &changes_path,
        out,
        jobs,
        memory,
        cache,
        deadline: started + budget,
        stop,
        tell: &|step| teller.tell(step),
    })?;
    let ranges: BTreeMap<String, Vec<(u32, u32)>> = gate::ranges(&changes)
        .into_iter()
        .filter(|(path, _)| scripts.contains(&path))
        .collect();
    let scripts = match ranges.is_empty() {
        true => Vec::new(),
        false => {
            let (scratch, engine) = run::install_js(root, &policy, out, left(), stop)?;
            engines.push(engine);
            let stryker = run::Stryker {
                policy: &policy,
                ranges: &ranges,
                out,
                jobs: most.max(1),
                timeout: left(),
                stop,
                tell: &|step| teller.tell(step),
            };
            run::test_js(&stryker, &scratch)?
        }
    };
    receipt::written(receipt::Judged {
        root,
        policy: &policy,
        policy_digest,
        key: key.as_ref(),
        change,
        engines,
        found,
        scripts,
        listed: &listed,
        scope,
        shard,
        jobs,
        started,
        out,
    })
}

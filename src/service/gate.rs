//! `flot gate`: judge a commit's change by whether its tests catch the
//! mutants of it, by a policy and into a place outside the work, and
//! write a receipt that binds the verdict to what it judged.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use crate::core::digest;
use crate::core::gate::{self, Base, Envelope, Head, Mutant, Policy, Receipt, SCHEMA};
use crate::core::mutants::{self, Tested};
use crate::engine::capacity;
use crate::engine::gate as run;

use super::keys;

mod verify;

pub use verify::{verify, Checked};

/// What to judge, by what, and where to write it.
pub struct Request<'a> {
    /// The top of the work tree whose HEAD is judged.
    pub root: &'a Path,
    /// The revision the change is judged since.
    pub base: &'a str,
    pub policy: &'a Path,
    /// A directory outside the work tree, empty or not there yet.
    pub out: &'a Path,
    /// The key that signs the receipt, outside the work tree.
    pub key: Option<&'a Path>,
}

/// The receipt the gate wrote, and where.
pub struct Gated {
    pub envelope: Envelope,
    pub path: PathBuf,
}

/// `path` resolved through each link of the part of it that is there.
fn resolved(path: &Path) -> Result<PathBuf> {
    let absolute =
        std::path::absolute(path).with_context(|| format!("cannot resolve {}", path.display()))?;
    let mut there = absolute.as_path();
    let mut rest = Vec::new();
    while !there.exists() {
        let (Some(parent), Some(name)) = (there.parent(), there.file_name()) else {
            break;
        };
        rest.push(name.to_owned());
        there = parent;
    }
    let mut resolved = std::fs::canonicalize(there).unwrap_or_else(|_| there.to_path_buf());
    resolved.extend(rest.iter().rev());
    Ok(resolved)
}

/// Refused when `path` is inside `root`, where the work it judges could
/// change it.
pub(crate) fn outside(root: &Path, path: &Path, what: &str) -> Result<()> {
    if resolved(path)?.starts_with(resolved(root)?) {
        bail!(
            "{what} {} is inside the work tree; the gate keeps it outside, where the work it judges cannot change it",
            path.display()
        );
    }
    Ok(())
}

/// The policy at `path`, and the digest of its bytes.
pub(crate) fn policy(path: &Path) -> Result<(Policy, String)> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("cannot read the policy {}", path.display()))?;
    let text = std::str::from_utf8(&bytes).context("the policy is not UTF-8")?;
    let policy = gate::parse_policy(text).with_context(|| format!("in {}", path.display()))?;
    Ok((policy, digest::bytes(&bytes)))
}

/// Judge HEAD's change since `request.base`.
pub fn gate(request: &Request) -> Result<Gated> {
    let started = Instant::now();
    let root = request.root;
    outside(root, request.policy, "the policy")?;
    outside(root, request.out, "the output directory")?;
    let (policy, policy_digest) = policy(request.policy)?;
    let key = match request.key {
        Some(path) => {
            outside(root, path, "the signing key")?;
            Some(keys::load(path)?)
        }
        None => None,
    };
    let change = run::change(root, request.base)?;
    let out = request.out;
    if out.exists() && std::fs::read_dir(out)?.next().is_some() {
        bail!(
            "{} is not empty; the gate writes into a directory of its own",
            out.display()
        );
    }
    std::fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;
    let budget = Duration::from_secs(policy.budget_secs);
    let left = || budget.saturating_sub(started.elapsed());
    let engine = run::engine(root)?;

    let whole = mutants::files(&change.whole).context("cannot read the change git gives")?;
    let changes = mutants::changes(&change.whole).context("cannot read the change git gives")?;
    let changes_path = out.join("changes.diff");
    std::fs::write(&changes_path, &changes)
        .with_context(|| format!("cannot write {}", changes_path.display()))?;
    let left_in = mutants::files(&changes)?;
    let visited = run::visited(root, &policy, left())?;
    let marked: BTreeSet<String> = left_in
        .iter()
        .filter(|file| visited.contains(&file.path))
        .filter(|file| {
            std::fs::read_to_string(root.join(&file.path))
                .is_ok_and(|text| gate::hides_mutants(&text))
        })
        .map(|file| file.path.clone())
        .collect();
    let scope = gate::scope(&whole, &left_in, &visited, &marked, &policy);

    let listed = if scope.judged.is_empty() {
        Vec::new()
    } else {
        run::listed(root, &policy, &changes_path, left())?
    };
    let memory = policy
        .memory_mb
        .map_or(capacity::MEMORY, |mib| mib.saturating_mul(1 << 20));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let jobs = policy
        .jobs
        .unwrap_or_else(|| capacity::jobs(cores, capacity::available(), memory))
        .min(capacity::MOST_JOBS)
        .min(listed.len())
        .max(1);
    let outcomes = if listed.is_empty() {
        Vec::new()
    } else {
        let tested = run::Run {
            policy: &policy,
            changes: &changes_path,
            out,
            jobs,
            memory,
            timeout: left(),
        };
        run::test(root, &tested)?
    };
    let mut found: Vec<Mutant> = outcomes
        .into_iter()
        .map(|outcome| {
            let unproved = !matches!(outcome.tested, Tested::Caught | Tested::Unviable);
            Mutant {
                file: outcome.mutant.file.clone(),
                line: outcome.mutant.line(),
                mutation: outcome.mutant.mutation().to_string(),
                result: outcome.tested,
                diff: unproved
                    .then(|| listed.iter().find(|l| l.mutant.name == outcome.mutant.name))
                    .flatten()
                    .map(|listed| listed.diff.clone()),
            }
        })
        .collect();
    found.sort();
    let (verdict, reasons) = gate::judge(&found, &scope, policy.allow_timeouts);
    let named = |results: &[Tested]| -> Vec<String> {
        found
            .iter()
            .filter(|m| results.contains(&m.result))
            .map(|m| format!("{}:{}: {}", m.file, m.line, m.mutation))
            .collect()
    };
    let receipt = Receipt {
        schema: SCHEMA.into(),
        tool: format!("flot {}", env!("CARGO_PKG_VERSION")),
        engine,
        base: Base {
            rev: request.base.to_string(),
            commit: change.base,
            merge_base: change.merge_base,
        },
        head: Head {
            commit: change.head,
            tree: change.tree,
        },
        diff_digest: digest::bytes(&change.raw),
        policy_digest,
        verdict,
        reasons,
        timed_out: named(&[Tested::Timeout, Tested::OutOfMemory]),
        unviable: named(&[Tested::Unviable]),
        mutants: found,
        scope,
        jobs,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    };
    let envelope = match &key {
        Some(key) => key.sign_gate(receipt),
        None => receipt.unsigned(),
    };
    let path = out.join("receipt.json");
    let text = serde_json::to_string_pretty(&envelope)?;
    std::fs::write(&path, text + "\n")
        .with_context(|| format!("cannot write {}", path.display()))?;
    Ok(Gated { envelope, path })
}

/// A new signing key at `path`, outside any work tree it signs for, and its
/// public key.
pub fn new_key(path: &Path) -> Result<String> {
    Ok(keys::generate(path)?.public_key())
}

#[cfg(test)]
mod tests;

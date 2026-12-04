//! `flot gate`: judge a commit's change by whether its tests catch the
//! mutants of it, by a policy and into a place outside the work, and
//! write a receipt that binds the verdict to what it judged.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};

use crate::core::digest;
use crate::core::gate::{self, Base, Envelope, Head, Language, Mutant, Policy, Receipt, SCHEMA};
use crate::core::mutants::{self, Tested};
use crate::engine::capacity;
use crate::engine::exec::StopSignal;
use crate::engine::gate as run;

use super::keys;

mod out;
mod tested;
mod verify;

use out::outside;
pub use verify::{verify, Checked};

/// What to judge, by what, and where to write it.
pub struct Request<'a> {
    /// The top of the work tree whose HEAD is judged.
    pub root: &'a Path,
    /// The revision the change is judged since; without it, the first of
    /// the names [`crate::engine::git::Git::default_base`] tries.
    pub base: Option<&'a str>,
    /// The policy, outside the work tree; without it, the policy an empty
    /// file is.
    pub policy: Option<&'a Path>,
    /// A directory outside the work tree, empty or not there yet; without
    /// it, a new one under the user's state directory.
    pub out: Option<&'a Path>,
    /// The key that signs the receipt, outside the work tree.
    pub key: Option<&'a Path>,
    /// The gate's cache for the work tree, kept between runs; without it,
    /// one under the user's cache directory.
    pub cache: Option<&'a Path>,
    /// Stops the commands the gate runs, and so the gate, with an error.
    pub stop: &'a StopSignal,
}

/// The receipt the gate wrote, and where.
pub struct Gated {
    pub envelope: Envelope,
    pub path: PathBuf,
}

/// The policy at `path`, or the one an empty file is, and the digest of
/// its bytes.
pub(crate) fn policy(path: Option<&Path>) -> Result<(Policy, String)> {
    let bytes = match path {
        Some(path) => std::fs::read(path)
            .with_context(|| format!("cannot read the policy {}", path.display()))?,
        None => Vec::new(),
    };
    let text = std::str::from_utf8(&bytes).context("the policy is not UTF-8")?;
    let policy = gate::parse_policy(text).with_context(|| match path {
        Some(path) => format!("in {}", path.display()),
        None => "in the policy an empty file is".to_string(),
    })?;
    Ok((policy, digest::bytes(&bytes)))
}

/// Judge HEAD's change since `request.base`.
pub fn gate(request: &Request) -> Result<Gated> {
    let started = Instant::now();
    let root = request.root;
    if let Some(path) = request.policy {
        outside(root, path, "the policy")?;
    }
    if let Some(path) = request.out {
        outside(root, path, "the output directory")?;
    }
    let (policy, policy_digest) = policy(request.policy)?;
    let key = match request.key {
        Some(path) => {
            outside(root, path, "the signing key")?;
            Some(keys::load(path)?)
        }
        None => None,
    };
    let change = run::change(root, request.base)?;
    if !root.join("Cargo.toml").is_file() {
        bail!("flot gate judges Rust for now: no Cargo.toml at the top of the work tree");
    }
    let out = match request.out {
        Some(out) => out.to_path_buf(),
        None => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_millis());
            let top = std::fs::canonicalize(root)?;
            let out = out::dir(
                |name| std::env::var_os(name),
                cfg!(windows),
                &top,
                &change.head,
                now,
            )?;
            outside(root, &out, "the output directory")?;
            out
        }
    };
    let out = out.as_path();
    if out.exists() && std::fs::read_dir(out)?.next().is_some() {
        bail!(
            "{} is not empty; the gate writes into a directory of its own",
            out.display()
        );
    }
    std::fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;
    let budget = Duration::from_secs(policy.budget_secs);
    let left = || budget.saturating_sub(started.elapsed());
    let stop = request.stop;
    let engine = run::engine(root, stop)?;

    let whole = mutants::files(&change.whole).context("cannot read the change git gives")?;
    let changes = mutants::changes(&change.whole).context("cannot read the change git gives")?;
    let changes_path = out.join("changes.diff");
    std::fs::write(&changes_path, &changes)
        .with_context(|| format!("cannot write {}", changes_path.display()))?;
    let left_in = mutants::files(&changes)?;
    let visited = run::visited(root, &policy, left(), stop)?;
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
        run::listed(root, &policy, &changes_path, left(), stop)?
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
    let cache = match request.cache {
        Some(cache) => Ok(cache.to_path_buf()),
        None => std::fs::canonicalize(root)
            .map_err(anyhow::Error::from)
            .and_then(|top| out::cache(|name| std::env::var_os(name), cfg!(windows), &top)),
    };
    let (outcomes, fast) = tested::tested(&tested::Testing {
        root,
        policy: &policy,
        listed: &listed,
        changes: &changes_path,
        out,
        jobs,
        memory,
        cache,
        deadline: started + budget,
        stop,
    })?;
    let mut texts = std::collections::BTreeMap::new();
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
        let unproved = !matches!(outcome.tested, Tested::Caught | Tested::Unviable);
        let mutation = outcome.mutant.mutation();
        found.push(Mutant {
            file: file.clone(),
            line: outcome.mutant.line(),
            mutation: mutation.to_string(),
            language: Language::Rust,
            result: outcome.tested,
            diff: unproved
                .then(|| listed.iter().find(|l| l.mutant.name == outcome.mutant.name))
                .flatten()
                .map(|listed| listed.diff.clone()),
            allowed: unproved
                .then(|| policy.allowed(file, mutation, &code))
                .flatten()
                .map(String::from),
            code,
        });
    }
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
        engines: match fast {
            0 => vec![engine],
            _ => vec![engine, "flot schemata".to_string()],
        },
        base: Base {
            rev: change.rev,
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

/// The top of the git work tree that holds `dir`, where the gate runs.
pub fn top(dir: &Path) -> Result<PathBuf> {
    Ok(PathBuf::from(crate::engine::git::Git::open(dir)?.top()?))
}

/// A new signing key at `path`, outside any work tree it signs for, and its
/// public key.
pub fn new_key(path: &Path) -> Result<String> {
    Ok(keys::generate(path)?.public_key())
}

#[cfg(test)]
mod tests;

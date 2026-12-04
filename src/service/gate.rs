//! `flot gate`: judge a commit's change by whether its tests catch the
//! mutants of it, by a policy and into a place outside the work, and
//! write a receipt that binds the verdict to what it judged.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};

use crate::core::digest;
use crate::core::gate::{self, Envelope, Policy};
use crate::core::mutants;
use crate::engine::capacity;
use crate::engine::exec::StopSignal;
use crate::engine::gate as run;

use super::keys;

mod merge;
mod out;
mod receipt;
mod tested;
mod told;
mod verify;

pub use crate::engine::gate::{Step, Told};
pub use merge::{merge, Merging};
use out::outside;
use told::Teller;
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
    /// The shard of the change's mutants to test, when it is judged in
    /// shards.
    pub shard: Option<gate::Shard>,
    /// Told each step of the gate as it comes to it, how many mutants are
    /// tested every few seconds, and, once it is quiet for a minute, the
    /// step it is at.
    pub progress: Option<&'a Told<'a>>,
}

/// The receipt the gate wrote, and where.
pub struct Gated {
    pub envelope: Envelope,
    pub path: PathBuf,
}

/// An error of a gate that had taken its output directory, `out`, which
/// holds what it wrote before it failed: the change, and the logs of what
/// it ran. It reads as `error` does.
#[derive(Debug)]
pub struct Failed {
    pub out: PathBuf,
    pub error: anyhow::Error,
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:#}", self.error)
    }
}

impl std::error::Error for Failed {}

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

/// Judge HEAD's change since `request.base`. Once the gate has taken its
/// output directory, an error is a [`Failed`], which names it.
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
            out::fresh(&out)?
        }
    };
    let claimed = out::claim(&out)?;
    let taken = Taken {
        started,
        policy,
        policy_digest,
        key,
        change,
        out: &out,
    };
    let teller = Teller::new(request.progress, started);
    let judged = teller.beating(|| judged(request, taken, claimed, &teller));
    judged.map_err(|error| {
        anyhow::Error::new(Failed {
            out: out.clone(),
            error,
        })
    })
}

/// What the gate read before it took its output directory, and that
/// directory.
struct Taken<'a> {
    started: Instant,
    policy: Policy,
    policy_digest: String,
    key: Option<keys::SigningKeyFile>,
    change: run::Change,
    out: &'a Path,
}

/// Judge the change into the output directory `taken` names, whose
/// `changes.diff` is `claimed`, telling `teller` each step.
fn judged(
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
    let engine = run::engine(root, stop)?;

    let whole = mutants::files(&change.whole).context("cannot read the change git gives")?;
    let changes = mutants::changes(&change.whole).context("cannot read the change git gives")?;
    let changes_path = out.join("changes.diff");
    std::io::Write::write_all(&mut claimed, mutants::in_diff(&changes).as_bytes())
        .with_context(|| format!("cannot write {}", changes_path.display()))?;
    drop(claimed);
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
    let (listed, shard) = tested::shard_of(listed, request.shard);
    teller.tell(&Step::Listed {
        mutants: listed.len(),
        files: scope.judged.len(),
    });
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
    receipt::written(receipt::Judged {
        root,
        policy: &policy,
        policy_digest,
        key: key.as_ref(),
        change,
        engine,
        found,
        listed: &listed,
        scope,
        shard,
        jobs,
        started,
        out,
    })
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

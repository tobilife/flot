//! `flot gate`: judge a commit's change by whether its tests catch the
//! mutants of it, by a policy and into a place outside the work, and
//! write a receipt that binds the verdict to what it judged.

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};

use crate::core::digest;
use crate::core::gate::{self, Envelope, Policy};
use crate::engine::exec::StopSignal;
use crate::engine::gate as run;

use super::keys;

mod judged;
mod merge;
mod out;
mod receipt;
mod tested;
mod tester;
mod told;
mod verify;

pub use crate::engine::gate::{Step, Told};
use judged::Taken;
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
    // A project of JavaScript, TypeScript, Python, Go or Java may be a
    // directory below the top.
    let projects = || {
        crate::core::mutants::files(&change.whole).is_ok_and(|files| {
            files
                .iter()
                .any(|file| match gate::Language::of(&file.path) {
                    Some(gate::Language::JavaScript) => {
                        gate::project_of(&file.path, |dir| tester::js_package(root, dir)).is_some()
                    }
                    Some(gate::Language::Python) => {
                        gate::project_of(&file.path, |dir| tester::python_project(root, dir))
                            .is_some()
                    }
                    Some(gate::Language::Go) => {
                        gate::project_of(&file.path, |dir| tester::go_module(root, dir)).is_some()
                    }
                    Some(gate::Language::Java) => {
                        gate::project_of(&file.path, |dir| tester::maven_project(root, dir))
                            .is_some()
                    }
                    _ => false,
                })
        })
    };
    let tops = ["Cargo.toml", "package.json", "go.mod", "pom.xml"]
        .iter()
        .chain(&gate::PY_PROJECT)
        .any(|name| root.join(name).is_file());
    if !tops && !projects() {
        bail!("flot gate judges Rust, JavaScript or TypeScript, Python, Go, and Java: the work tree has no Cargo.toml, package.json, pyproject.toml, setup.py, setup.cfg, go.mod or pom.xml at its top, nor above a changed JavaScript, TypeScript, Python, Go or Java file");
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
    let judged = teller.beating(|| judged::judged(request, taken, claimed, &teller));
    judged.map_err(|error| {
        anyhow::Error::new(Failed {
            out: out.clone(),
            error,
        })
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

//! Putting a bundle on a remote's runs ref while other pushes put theirs: a
//! push that loses the race fetches what won and tries again, after a wait
//! that grows from try to try and differs from push to push.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Result;

use crate::core::fault;
use crate::engine::git::Git;

use super::{fetch, RUNS_REF};

/// How many times a push tries in all before it gives up.
const PUSH_TRIES: u32 = 12;

/// Where the remote's runs ref points once the bundle is there.
pub(super) struct Landed {
    pub(super) commit: String,
    /// The remote already held the bundle; nothing was pushed.
    pub(super) unchanged: bool,
}

/// Put `blob` at `path` under `remote`'s runs ref, keeping every file
/// already there. When git refuses because another push changed the ref
/// first, or holds it, wait the next of `waits`, then fetch what is there
/// now and build on it; with no wait left, give up.
pub(super) fn land(
    git: &Git,
    remote: &str,
    path: &str,
    blob: &str,
    message: &str,
    waits: impl IntoIterator<Item = Duration>,
) -> Result<Landed> {
    let mut waits = waits.into_iter();
    let mut tries = 1;
    loop {
        let tip = fetch(git, remote)?;
        let mut tree = match &tip {
            Some(tip) => git.tree(tip)?,
            None => BTreeMap::new(),
        };
        if let Some(tip) = &tip {
            if tree.get(path).is_some_and(|held| held == blob) {
                return Ok(Landed {
                    commit: tip.clone(),
                    unchanged: true,
                });
            }
        }
        tree.insert(path.to_string(), blob.to_string());
        let tree = git.make_tree(&tree)?;
        let mut args = vec!["commit-tree", tree.as_str(), "-m", message];
        if let Some(tip) = &tip {
            args.extend(["-p", tip.as_str()]);
        }
        let commit = git.commit_tree(&args)?;
        let refspec = format!("{commit}:{RUNS_REF}");
        let refused = match git.network(&["push", "--quiet", remote, &refspec]) {
            Ok(_) => {
                return Ok(Landed {
                    commit,
                    unchanged: false,
                })
            }
            Err(refused) => refused,
        };
        if !(contended(&refused) || fetch(git, remote)? != tip) {
            return Err(refused);
        }
        let Some(wait) = waits.next() else {
            return Err(fault::environment(format!(
                "gave up after {tries} tries: other pushes kept changing {RUNS_REF} on `{remote}`, or holding it, so the run is not there; run `flot push` again"
            )));
        };
        std::thread::sleep(wait);
        tries += 1;
    }
}

/// The waits before each try after the first: twice as long each time,
/// from 50 ms up to 4 s, each drawn at random from the upper half of its
/// span, so pushes that collided try again apart.
pub(super) fn backoff() -> impl Iterator<Item = Duration> {
    (0..PUSH_TRIES - 1).map(|retry| {
        let most = (50u64 << retry).min(4_000);
        let spread = getrandom::u64().map_or(0, |random| random % (most / 2 + 1));
        Duration::from_millis(most - spread)
    })
}

/// Whether git refused the push because the remote's ref moved under it, or
/// was being moved: by a push that landed first, or one still landing.
fn contended(refused: &anyhow::Error) -> bool {
    let said = format!("{refused:#}");
    [
        // The ref is not where the push found it, or another push holds it.
        "cannot lock ref",
        "failed to update ref",
        "incorrect old value",
        // It moved before the push started.
        "(fetch first)",
        "(non-fast-forward)",
    ]
    .iter()
    .any(|sign| said.contains(sign))
}

#[cfg(test)]
mod tests;

//! The commit a base names, and, when it names none, the branches that
//! could have been meant.

use anyhow::{anyhow, Result};

use crate::engine::git::Git;

/// At most this many branches are named when a base names no commit.
const NAMED: usize = 10;

/// The commit `rev` names. When it names none, the error names the
/// branches here, local and fetched, and says to fetch a base that is not
/// here.
pub(super) fn commit(git: &Git, rev: &str) -> Result<String> {
    git.commit_of(rev).map_err(|error| {
        let listed = git
            .run(
                &[
                    "for-each-ref",
                    "--format=%(refname)",
                    "refs/heads",
                    "refs/remotes",
                ],
                None,
            )
            .unwrap_or_default();
        let branches: Vec<&str> = listed
            .lines()
            .filter_map(|name| {
                name.strip_prefix("refs/heads/")
                    .or_else(|| name.strip_prefix("refs/remotes/"))
            })
            .filter(|name| !name.ends_with("/HEAD"))
            .collect();
        anyhow!("{error:#}; {}", candidates(&branches))
    })
}

/// What to name instead of a base that names no commit: one of
/// `branches`, or a base fetched first.
fn candidates(branches: &[&str]) -> String {
    let fetch = "`git fetch` the base first";
    match branches.len() {
        0 => format!("no branch is here: {fetch}"),
        count if count <= NAMED => {
            format!(
                "the branches here are {}: name one, or {fetch}",
                branches.join(", ")
            )
        }
        count => format!(
            "the branches here include {} and {} more: name one, or {fetch}",
            branches[..NAMED].join(", "),
            count - NAMED
        ),
    }
}

#[cfg(test)]
mod tests;

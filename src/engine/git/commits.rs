//! A committed change as the gate judges it: the commits and tree it is
//! between, whether the work tree holds anything else, and the diff.

use anyhow::{bail, Result};

use super::{Git, DIFF};

/// What a clone with too little history to judge a change in can do.
const FETCH_MORE: &str =
    "fetch more history, as with `git fetch --unshallow`, or `fetch-depth: 0` in actions/checkout";

impl Git<'_> {
    /// The commit `rev` names.
    pub fn commit_of(&self, rev: &str) -> Result<String> {
        self.named(rev).ok_or_else(|| match self.shallow() {
            true => anyhow::anyhow!(
                "`{rev}` names no commit here; this clone is shallow: fetch it, or {FETCH_MORE}"
            ),
            false => anyhow::anyhow!("`{rev}` names no commit here"),
        })
    }

    /// The commit `rev` names, if it names one.
    fn named(&self, rev: &str) -> Option<String> {
        let spec = format!("{rev}^{{commit}}");
        self.run(&["rev-parse", "--verify", "--quiet", &spec], None)
            .ok()
    }

    /// Whether this is a shallow clone, which lacks the history before
    /// where it was cut.
    fn shallow(&self) -> bool {
        self.run(&["rev-parse", "--is-shallow-repository"], None)
            .is_ok_and(|said| said == "true")
    }

    /// The base a change is judged since when none is named: the first of
    /// the branch `origin/HEAD` names, `origin/main`, `origin/master`,
    /// `main` and `master` that names a commit other than HEAD's.
    pub fn default_base(&self) -> Result<String> {
        let head = self.commit_of("HEAD")?;
        let remote = self
            .run(
                &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
                None,
            )
            .ok()
            .and_then(|name| name.strip_prefix("refs/remotes/").map(str::to_string));
        let mut tried = Vec::new();
        if remote.is_none() {
            tried.push("origin/HEAD".to_string());
        }
        let names = ["origin/main", "origin/master", "main", "master"].map(String::from);
        for name in remote.into_iter().chain(names) {
            if tried.contains(&name) {
                continue;
            }
            if self.named(&name).is_some_and(|commit| commit != head) {
                return Ok(name);
            }
            tried.push(name);
        }
        let tried = tried.join(", ");
        match self.shallow() {
            true => bail!(
                "no base to judge HEAD's change since: {tried} each name no commit here or HEAD's own; this clone is shallow: {FETCH_MORE}, or name a base with --base"
            ),
            false => bail!(
                "no base to judge HEAD's change since: {tried} each name no commit here or HEAD's own; name one with --base"
            ),
        }
    }

    /// The tree of `commit`.
    pub fn tree_of(&self, commit: &str) -> Result<String> {
        self.run(
            &["rev-parse", "--verify", &format!("{commit}^{{tree}}")],
            None,
        )
    }

    /// Where `a` and `b` last were the same.
    pub fn merge_base(&self, a: &str, b: &str) -> Result<String> {
        self.run(&["merge-base", a, b], None)
            .map_err(|_| match self.shallow() {
                true => anyhow::anyhow!(
                    "{a} and {b} share no history this shallow clone holds; {FETCH_MORE}"
                ),
                false => anyhow::anyhow!("{a} and {b} share no history"),
            })
    }

    /// The top of the work tree, as git spells it.
    pub fn top(&self) -> Result<String> {
        self.run(&["rev-parse", "--show-toplevel"], None)
    }

    /// The paths the work tree holds other than the commit it has: changed,
    /// staged, or not tracked and not ignored.
    pub fn uncommitted(&self) -> Result<Vec<String>> {
        let listed = self.output(
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
            None,
            false,
        )?;
        // Each entry is `XY path`; a rename or copy is followed by the path
        // it was.
        let mut entries = listed.split(|&byte| byte == 0).filter(|e| !e.is_empty());
        let mut paths = Vec::new();
        while let Some(entry) = entries.next() {
            let Some(path) = entry.get(3..) else {
                bail!(
                    "unexpected `git status` entry: {}",
                    String::from_utf8_lossy(entry)
                );
            };
            if entry[..2]
                .iter()
                .any(|&status| status == b'R' || status == b'C')
            {
                entries.next();
            }
            paths.push(String::from_utf8_lossy(path).into_owned());
        }
        Ok(paths)
    }

    /// What `to` changed since `from`, as [`Git::diff_since`] spells it.
    pub fn diff_between(&self, from: &str, to: &str) -> Result<String> {
        let mut args = DIFF.to_vec();
        args.extend([from, to, "--"]);
        let bytes = self.output(&args, None, false)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// What `to` changed since `from`, each file by its mode and blob, the
    /// same whatever git is configured to show.
    pub fn raw_between(&self, from: &str, to: &str) -> Result<Vec<u8>> {
        self.output(
            &[
                "diff",
                "--raw",
                "-z",
                "--no-abbrev",
                "--no-renames",
                from,
                to,
                "--",
            ],
            None,
            false,
        )
    }

    /// Refused unless the work tree holds only its commit, for the gate to
    /// judge.
    pub fn committed_only(&self) -> Result<()> {
        self.only_head("commit it, or remove it, so what is judged is a commit")
    }

    /// Refused unless the work tree holds only its commit, with `remedy`,
    /// what to do with what else it holds.
    pub fn only_head(&self, remedy: &str) -> Result<()> {
        let uncommitted = self.uncommitted()?;
        if let Some(first) = uncommitted.first() {
            bail!(
                "the work tree holds what HEAD does not: {first}{}; {remedy}",
                match uncommitted.len() - 1 {
                    0 => String::new(),
                    more => format!(" and {more} more"),
                }
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

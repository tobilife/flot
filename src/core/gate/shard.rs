//! Judging a change in shards, each on its own runner, and merging their
//! receipts into one: which mutants a shard tests, and what makes shards
//! of the same judgment.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::core::digest;
use crate::core::words::counted;

use super::{in_project, judge, Language, Policy, Receipt, SCHEMA};

/// One of `n` shards, the `k`th, counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shard {
    pub k: usize,
    pub n: usize,
}

impl FromStr for Shard {
    type Err = anyhow::Error;

    /// `k/n`, as `0/4` for the first of four.
    fn from_str(text: &str) -> Result<Shard> {
        let parsed = text
            .split_once('/')
            .and_then(|(k, n)| Some((k.parse().ok()?, n.parse().ok()?)));
        match parsed {
            Some((k, n)) if k < n => Ok(Shard { k, n }),
            _ => bail!("a shard is k/n, k counted from 0 and below n, as 0/4: not {text}"),
        }
    }
}

impl fmt::Display for Shard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.k, self.n)
    }
}

impl Shard {
    /// Whether the shard tests the `index`th mutant of the change: every
    /// `n`th, so each shard has mutants of every file.
    pub fn takes(self, index: usize) -> bool {
        index % self.n == self.k
    }
}

/// The shard a receipt judged, of all the mutants of the change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sharded {
    pub k: usize,
    pub n: usize,
    /// How many mutants of Rust and Python the change has, in every
    /// shard. StrykerJS lists none before it tests them, gremlins none but
    /// of the lines it is given, and PIT none but of whole classes, so a
    /// shard of JavaScript, TypeScript, Go and Java is every `n`th run of
    /// changed lines, and their mutants are not counted.
    pub planned: usize,
    /// Digest of their names, as cargo-mutants and mutmut listed them, and
    /// of the runs of changed lines of the other languages.
    pub planned_digest: String,
}

/// The changed lines a tester runs on, by project, then file in it, as
/// runs of first and last line.
pub type Runs = BTreeMap<String, BTreeMap<String, Vec<(u32, u32)>>>;

/// The runs of changed lines of `projects` that `shard` tests: every `n`th
/// of them all, from the `k`th, and what the receipt says of the shard: no
/// mutant counted, and the digest of every run's name, as `web/a.ts:2-4`.
pub fn runs_of(projects: Runs, shard: Shard) -> (Runs, Sharded) {
    let (mut names, mut taken) = (Vec::new(), Runs::new());
    for (project, files) in projects {
        for (file, runs) in files {
            for (from, to) in runs {
                if shard.takes(names.len()) {
                    let file_runs = taken.entry(project.clone()).or_default();
                    file_runs.entry(file.clone()).or_default().push((from, to));
                }
                names.push(format!("{}:{from}-{to}", in_project(&project, &file)));
            }
        }
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let sharded = Sharded {
        k: shard.k,
        n: shard.n,
        planned: 0,
        planned_digest: planned_digest(&names),
    };
    (taken, sharded)
}

/// What the receipt says of a shard whose testers each said what their
/// language's shard is: one's as it said; of more, the mutants they listed
/// summed and the digest of their digests, in turn.
pub fn combined(each: Vec<Sharded>) -> Option<Sharded> {
    if each.len() < 2 {
        return each.into_iter().next();
    }
    let digests: Vec<&str> = each.iter().map(|s| s.planned_digest.as_str()).collect();
    Some(Sharded {
        k: each[0].k,
        n: each[0].n,
        planned: each.iter().map(|s| s.planned).sum(),
        planned_digest: planned_digest(&digests),
    })
}

/// The digest of the names of a change's mutants, in the order listed.
pub fn planned_digest(names: &[&str]) -> String {
    digest::bytes(names.join("\n").as_bytes())
}

/// One receipt of the `receipts` of every shard of one judgment, the
/// digest of each as `digests` gives it, and its verdict anew by `policy`.
/// Refused when one is not a shard, they are not shards of the same change
/// by the same policy and flot, or a shard is missing or given twice.
pub fn merge(receipts: &[Receipt], digests: &[String], policy: &Policy) -> Result<Receipt> {
    let Some(first) = receipts.first() else {
        bail!("no receipt to merge");
    };
    let sharded = |at: usize| match &receipts[at].shard {
        Some(sharded) => Ok(sharded),
        None => bail!(
            "receipt {} of the {} is not a shard",
            at + 1,
            receipts.len()
        ),
    };
    let one = sharded(0)?;
    let mut seen = BTreeSet::new();
    for (at, receipt) in receipts.iter().enumerate() {
        let shard = sharded(at)?;
        let differs = [
            ("HEAD", first.head != receipt.head),
            ("base", first.base != receipt.base),
            ("change", first.diff_digest != receipt.diff_digest),
            ("policy", first.policy_digest != receipt.policy_digest),
            ("flot", first.tool != receipt.tool),
            ("scope", first.scope != receipt.scope),
            (
                "mutants of the change",
                (one.planned, &one.planned_digest) != (shard.planned, &shard.planned_digest),
            ),
            ("number of shards", one.n != shard.n),
        ];
        if let Some((what, _)) = differs.iter().find(|(_, differs)| *differs) {
            bail!(
                "shard {}/{} and shard {}/{} judged another {what}: they are not shards of one judgment",
                one.k,
                one.n,
                shard.k,
                shard.n
            );
        }
        if !seen.insert(shard.k) {
            bail!("shard {}/{} is given twice", shard.k, shard.n);
        }
    }
    if let Some(missing) = (0..one.n).find(|k| !seen.contains(k)) {
        bail!(
            "shard {missing}/{} is missing: merge every shard of the judgment",
            one.n
        );
    }
    let all = |of: fn(&Receipt) -> &Vec<String>| -> Vec<String> {
        let mut all: Vec<String> = receipts.iter().flat_map(|r| of(r).clone()).collect();
        all.sort();
        all
    };
    let mut mutants: Vec<_> = receipts.iter().flat_map(|r| r.mutants.clone()).collect();
    mutants.sort();
    let untested = all(|r| &r.untested);
    // The mutants of the other languages are sharded by runs of changed
    // lines, not one by one: not counted.
    let listable =
        |file: &str| matches!(Language::of(file), Some(Language::Rust | Language::Python));
    let listed = mutants.iter().filter(|m| listable(&m.file)).count()
        + untested
            .iter()
            .filter(|u| listable(u.split_once(':').map_or(u.as_str(), |(file, _)| file)))
            .count();
    if listed != one.planned {
        bail!(
            "the shards hold {} of Rust and Python, tested or not, but the change has {}",
            counted(listed, "mutant"),
            one.planned
        );
    }
    let mut engines: Vec<String> = receipts.iter().flat_map(|r| r.engines.clone()).collect();
    engines.sort();
    engines.dedup();
    let (verdict, reasons) = judge(&mutants, untested.len(), &first.scope, policy);
    let mut order: Vec<(usize, &String)> = receipts
        .iter()
        .zip(digests)
        .map(|(receipt, digest)| (receipt.shard.as_ref().map_or(0, |s| s.k), digest))
        .collect();
    order.sort();
    Ok(Receipt {
        schema: SCHEMA.into(),
        tool: first.tool.clone(),
        engines,
        base: first.base.clone(),
        head: first.head.clone(),
        diff_digest: first.diff_digest.clone(),
        policy_digest: first.policy_digest.clone(),
        verdict,
        reasons,
        timed_out: all(|r| &r.timed_out),
        unviable: all(|r| &r.unviable),
        untested,
        mutants,
        budget_secs: first.budget_secs,
        scope: first.scope.clone(),
        jobs: receipts.iter().map(|r| r.jobs).sum(),
        duration_ms: receipts.iter().map(|r| r.duration_ms).max().unwrap_or(0),
        shard: None,
        merged_from: order.into_iter().map(|(_, d)| d.clone()).collect(),
    })
}

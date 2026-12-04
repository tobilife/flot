//! Judging a change in shards, each on its own runner, and merging their
//! receipts into one: which mutants a shard tests, and what makes shards
//! of the same judgment.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::core::digest;

use super::{judge, Policy, Receipt, SCHEMA};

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
    /// How many mutants the change has, in every shard.
    pub planned: usize,
    /// Digest of their names, as cargo-mutants listed them.
    pub planned_digest: String,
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
    if mutants.len() + untested.len() != one.planned {
        bail!(
            "the shards hold {} mutants, tested or not, but the change has {}",
            mutants.len() + untested.len(),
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

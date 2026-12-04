//! The receipt a gate writes: each mutant tested as the receipt holds it,
//! the verdict on them, and what it judged, signed when a key is given.

use std::path::Path;
use std::time::Instant;

use anyhow::Result;

use crate::core::digest;
use crate::core::gate::{self, Base, Head, Policy, Receipt, Scope, Sharded, SCHEMA};
use crate::core::mutants::Tested;
use crate::engine::gate as run;

use super::tester::Tried;
use super::{keys, Gated};

/// What the gate judged, and what each tester's run came to.
pub(super) struct Judged<'a> {
    pub(super) policy: &'a Policy,
    pub(super) policy_digest: String,
    pub(super) key: Option<&'a keys::SigningKeyFile>,
    pub(super) change: run::Change,
    pub(super) tried: Vec<Tried>,
    pub(super) scope: Scope,
    pub(super) shard: Option<Sharded>,
    pub(super) started: Instant,
    pub(super) out: &'a Path,
}

/// The receipt of `judged`, written to `receipt.json` in its output.
pub(super) fn written(judged: Judged) -> Result<Gated> {
    let Judged {
        policy,
        policy_digest,
        key,
        change,
        tried,
        mut scope,
        shard,
        started,
        out,
    } = judged;
    let jobs = tried.iter().map(|tried| tried.jobs).max().unwrap_or(1);
    let (mut found, mut untested, mut engines) = (Vec::new(), Vec::new(), Vec::new());
    for tried in tried {
        found.extend(tried.mutants);
        untested.extend(tried.untested);
        engines.extend(tried.engines);
        for unproven in tried.unproven {
            scope.judged.retain(|path| *path != unproven.path);
            scope.unproven.push(unproven);
        }
    }
    found.sort();
    untested.sort();
    engines.sort();
    let (verdict, reasons) = gate::judge(&found, untested.len(), &scope, policy);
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
        engines,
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
        untested,
        budget_secs: policy.budget_secs,
        mutants: found,
        scope,
        jobs,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        shard,
        merged_from: Vec::new(),
    };
    let envelope = match key {
        Some(key) => key.sign_gate(receipt),
        None => receipt.unsigned(),
    };
    let path = out.join("receipt.json");
    let text = serde_json::to_string_pretty(&envelope)?;
    // Whole or not there: a receipt cut short by a full disk is none.
    crate::store::write_atomic(&path, (text + "\n").as_bytes())?;
    Ok(Gated { envelope, path })
}

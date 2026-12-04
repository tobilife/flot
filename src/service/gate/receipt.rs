//! The receipt a gate writes: each mutant tested as the receipt holds it,
//! the verdict on them, and what it judged, signed when a key is given.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};

use crate::core::digest;
use crate::core::gate::{
    self, Base, Head, Language, Mutant, Policy, Receipt, Scope, Sharded, SCHEMA,
};
use crate::core::mutants::{Each, Tested};
use crate::engine::gate as run;

use super::tested::Found;
use super::{keys, Gated};

/// What the gate judged, and what testing its mutants came to.
pub(super) struct Judged<'a> {
    pub(super) root: &'a Path,
    pub(super) policy: &'a Policy,
    pub(super) policy_digest: String,
    pub(super) key: Option<&'a keys::SigningKeyFile>,
    pub(super) change: run::Change,
    /// The name and version of each tester that ran, as `cargo-mutants
    /// 27.1.0`.
    pub(super) engines: Vec<String>,
    pub(super) found: Found,
    /// Each mutant StrykerJS made of the JavaScript and TypeScript.
    pub(super) scripts: Vec<Each>,
    pub(super) listed: &'a [run::Listed],
    pub(super) scope: Scope,
    pub(super) shard: Option<Sharded>,
    pub(super) jobs: usize,
    pub(super) started: Instant,
    pub(super) out: &'a Path,
}

/// The receipt of `judged`, written to `receipt.json` in its output.
pub(super) fn written(judged: Judged) -> Result<Gated> {
    let Judged {
        root,
        policy,
        policy_digest,
        key,
        change,
        mut engines,
        found,
        scripts,
        listed,
        scope,
        shard,
        jobs,
        started,
        out,
    } = judged;
    let Found {
        outcomes,
        fast,
        untested,
    } = found;
    let mut texts = BTreeMap::new();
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
    for each in scripts {
        let unproved = !matches!(each.tested, Tested::Caught | Tested::Unviable);
        found.push(Mutant {
            allowed: unproved
                .then(|| policy.allowed(&each.file, &each.mutation, &each.code))
                .flatten()
                .map(String::from),
            diff: unproved.then_some(each.diff),
            file: each.file,
            line: each.line,
            mutation: each.mutation,
            language: Language::JavaScript,
            code: each.code,
            result: each.tested,
        });
    }
    found.sort();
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
        engines: {
            if fast > 0 {
                engines.push("flot schemata".to_string());
            }
            engines.sort();
            engines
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
        untested: untested
            .iter()
            .map(|&index| {
                let mutant = &listed[index].mutant;
                format!("{}:{}: {}", mutant.file, mutant.line(), mutant.mutation())
            })
            .collect(),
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

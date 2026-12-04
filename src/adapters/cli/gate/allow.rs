//! `flot gate allow`: the policy's entry that lets a mutant of a receipt no
//! test caught stand, and, for a name the receipt does not have, the
//! mutants it has that one could be for.

use anyhow::{bail, Result};
use serde::Serialize;

use crate::core::gate::Envelope;
use crate::core::mutants::{Allowed, Tested};

use super::text::name;

/// The policy's `[[allow]]` entry that lets `named`, a mutant of the
/// receipt no test caught, as `file:line: mutation`, stand for `reason`.
pub(super) fn entry(envelope: &Envelope, named: &str, reason: &str) -> Result<Allowed> {
    if reason.trim().is_empty() {
        bail!("--reason is empty; say why no test can tell `{named}` apart from the code");
    }
    let mutants = &envelope.receipt.mutants;
    let Some(mutant) = mutants.iter().find(|m| name(m) == named) else {
        bail!("{}", unknown(envelope, named));
    };
    if matches!(mutant.result, Tested::Caught | Tested::Unviable) {
        bail!("a test caught `{named}`, or it did not build: there is nothing to allow");
    }
    Ok(Allowed {
        file: mutant.file.clone(),
        mutation: mutant.mutation.clone(),
        code: mutant.code.clone(),
        reason: reason.to_string(),
    })
}

/// `entry` as the policy holds it, in TOML.
pub(super) fn toml(entry: &Allowed) -> Result<String> {
    #[derive(Serialize)]
    struct Entries<'a> {
        allow: Vec<&'a Allowed>,
    }
    Ok(toml::to_string(&Entries { allow: vec![entry] })?)
}

/// Why the receipt has no mutant `named` to allow: the mutants of it no
/// test caught, and the one nearest that name.
fn unknown(envelope: &Envelope, named: &str) -> String {
    let standing: Vec<String> = envelope
        .receipt
        .mutants
        .iter()
        .filter(|m| !matches!(m.result, Tested::Caught | Tested::Unviable))
        .map(name)
        .collect();
    let Some(nearest) = standing.iter().min_by_key(|n| distance(named, n)) else {
        return format!(
            "the receipt has no mutant `{named}`, nor any other that no test caught: there is nothing to allow"
        );
    };
    if standing.len() == 1 {
        return format!(
            "the receipt has no mutant `{named}`; did you mean `{nearest}`, the one mutant of it no test caught?"
        );
    }
    let listed: Vec<String> = standing.iter().map(|n| format!("`{n}`")).collect();
    format!(
        "the receipt has no mutant `{named}`; did you mean `{nearest}`? the mutants of it no test caught are {}",
        listed.join(", ")
    )
}

/// How many characters to insert, delete or replace to make `a` into `b`.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, from) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, to) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(from != *to));
            diagonal = above;
        }
    }
    row[b.len()]
}

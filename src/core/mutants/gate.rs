//! A `flot gate` receipt read as a mutation report: each mutant the gate
//! tested of the change, as it came out. A change it could not prove
//! whole, a file of it no mutant can prove or mutants its budget left
//! untested, shows nothing of the rest, so the receipt is then refused,
//! saying why.

use anyhow::{bail, Context, Result};

use super::{Report, Survivor, Tested};
use crate::core::gate::{Envelope, Mutant, Verdict};

/// Whether `value` is a gate receipt, as `flot gate` writes it.
pub(super) fn is_receipt(value: &serde_json::Value) -> bool {
    value
        .pointer("/receipt/schema")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|schema| schema.starts_with("flot-gate-receipt"))
}

/// The report the receipt `value` makes.
pub(super) fn gate(value: serde_json::Value) -> Result<Report> {
    let envelope: Envelope =
        serde_json::from_value(value).context("the flot gate receipt does not read as one")?;
    let receipt = envelope.receipt;
    if receipt.verdict == Verdict::Error {
        bail!("flot gate said ERROR: {}", receipt.reasons.join("; "));
    }
    let mut unproven: Vec<String> = receipt
        .scope
        .unproven
        .iter()
        .map(|file| format!("{}: {}", file.path, file.reason))
        .collect();
    let untested = receipt.untested.len();
    if untested > 0 {
        let noun = if untested == 1 { "mutant" } else { "mutants" };
        unproven.push(format!("{untested} {noun} its budget left untested"));
    }
    if !unproven.is_empty() {
        let missed: Vec<String> = receipt
            .mutants
            .iter()
            .filter(|mutant| mutant.result == Tested::Missed)
            .map(|mutant| format!("{}:{}: {}", mutant.file, mutant.line, mutant.mutation))
            .collect();
        bail!(
            "flot gate proved not all of the change: {}{}",
            unproven.join("; "),
            match missed.len() {
                0 => String::new(),
                _ => format!("; and no test catches {}", missed.join(", ")),
            }
        );
    }
    let mut report = Report {
        caught: 0,
        untested: 0,
        survived: Vec::new(),
        timed_out: Vec::new(),
        out_of_memory: Vec::new(),
        left_out: None,
    };
    let scope = &receipt.scope;
    if receipt.mutants.is_empty()
        && scope.judged.is_empty()
        && scope.deleted.is_empty()
        && scope.excluded.is_empty()
        && !scope.left_out.is_empty()
    {
        report.left_out = Some(scope.left_out.clone());
    }
    for mutant in &receipt.mutants {
        match mutant.result {
            Tested::Caught => report.caught += 1,
            Tested::Unviable => report.untested += 1,
            Tested::Missed => report.survived.push(named(mutant)),
            Tested::Timeout => report.timed_out.push(named(mutant)),
            Tested::OutOfMemory => report.out_of_memory.push(named(mutant)),
        }
    }
    report.survived.sort();
    report.timed_out.sort();
    report.out_of_memory.sort();
    Ok(report)
}

/// `mutant` as an allow list entry names it: the gate's mutation and code
/// digest are cargo-mutants' own.
fn named(mutant: &Mutant) -> Survivor {
    Survivor {
        file: mutant.file.clone(),
        mutation: mutant.mutation.clone(),
        code: mutant.code.clone(),
        line: mutant.line,
    }
}

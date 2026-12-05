//! What `flot gate` tells a reader: a verdict and why, each mutant no test
//! caught, where the output is and what to do next; and a receipt checked.

use std::path::Path;

use crate::core::gate::{Envelope, Mutant, Signature, Verdict};
use crate::core::mutants::Tested;
use crate::core::words::counted;
use crate::service::gate::Checked;

/// The lines of `diff` a mutation removes and adds.
pub(super) fn changed(diff: &str) -> impl Iterator<Item = &str> {
    diff.lines().filter(|line| {
        (line.starts_with('-') || line.starts_with('+'))
            && !line.starts_with("---")
            && !line.starts_with("+++")
    })
}

/// `verdict` as the summary leads with it.
pub(super) fn word(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Pass => "PASS",
        Verdict::Fail => "FAIL",
        Verdict::Unproven => "UNPROVEN",
        Verdict::Error => "ERROR",
    }
}

/// How many mutants came to each result, and how many the policy allows.
pub(super) fn tally(mutants: &[Mutant]) -> String {
    let count = |result| {
        mutants
            .iter()
            .filter(|m| m.result == result && m.allowed.is_none())
            .count()
    };
    let mut said = counted(mutants.len(), "mutant");
    for (result, what) in [
        (Tested::Caught, "caught"),
        (Tested::Missed, "missed"),
        (Tested::Timeout, "timed out"),
        (Tested::OutOfMemory, "out of memory"),
        (Tested::Unviable, "unviable"),
    ] {
        if count(result) > 0 {
            said.push_str(&format!(", {} {what}", count(result)));
        }
    }
    let allowed = mutants.iter().filter(|m| m.allowed.is_some()).count();
    if allowed > 0 {
        said.push_str(&format!(", {allowed} allowed"));
    }
    said
}

/// Why `mutant`, one no test caught, stands, as a reader is told.
pub(super) fn why(mutant: &Mutant) -> String {
    if let Some(reason) = &mutant.allowed {
        return format!("the policy allows it: {reason}");
    }
    match mutant.result {
        Tested::Missed => "no test catches this mutation",
        Tested::Timeout => "its tests timed out, which no test caught",
        _ => "its tests ran out of memory, which no test caught",
    }
    .to_string()
}

/// `mutant` as the gate names it, and as `flot gate allow` reads it.
pub(super) fn name(mutant: &Mutant) -> String {
    format!("{}:{}: {}", mutant.file, mutant.line, mutant.mutation)
}

/// HEAD and where it left the base, as a summary says it, with `code`
/// around each name.
pub(super) fn since(envelope: &Envelope, code: impl Fn(&str) -> String) -> String {
    let receipt = &envelope.receipt;
    let short = |commit: &str| commit[..commit.len().min(12)].to_string();
    format!(
        "HEAD {} since it left {} at {}",
        code(&short(&receipt.head.commit)),
        code(&receipt.base.rev),
        code(&short(&receipt.base.merge_base))
    )
}

/// What a reader is told of the receipt at `path`: the verdict, why, each
/// mutant no test caught with the lines it changes, each file of the change
/// the gate did not judge, where its output is, and, on a FAIL, what to do.
pub(super) fn gated(envelope: &Envelope, path: &Path) -> String {
    let receipt = &envelope.receipt;
    let mut text = Vec::new();
    // A shard's verdict is on its mutants alone.
    let shard = receipt
        .shard
        .as_ref()
        .map_or_else(String::new, |s| format!("SHARD {}/{}  ", s.k, s.n));
    text.push(format!(
        "{shard}{}  {}  ({})",
        word(receipt.verdict),
        tally(&receipt.mutants),
        since(envelope, str::to_string)
    ));
    for reason in &receipt.reasons {
        text.push(format!("  - {reason}"));
    }
    for mutant in receipt.mutants.iter().filter(|m| m.unproved()) {
        text.push(String::new());
        text.push(name(mutant));
        // The lines it changes; the receipt holds the whole diff.
        for line in mutant.diff.iter().flat_map(|diff| changed(diff)) {
            text.push(format!("    {line}"));
        }
        text.push(format!("  {}", why(mutant)));
    }
    let scope = &receipt.scope;
    if !scope.unproven.is_empty() {
        text.push(String::new());
    }
    for unproven in &scope.unproven {
        text.push(format!("unproven  {}: {}", unproven.path, unproven.reason));
    }
    for (what, paths) in [
        ("deleted", &scope.deleted),
        ("left out", &scope.left_out),
        ("excluded", &scope.excluded),
        ("other", &scope.other),
    ] {
        if !paths.is_empty() {
            text.push(format!("{what}  {}", paths.join(", ")));
        }
    }
    text.push(String::new());
    text.push(format!("output  {}", out(path).display()));
    text.push(format!(
        "receipt  {}  ({})",
        path.display(),
        signed(envelope)
    ));
    text.extend(next(envelope, path));
    text.join("\n")
}

/// The directory the receipt at `path` was written to, with the rest of
/// the gate's output.
/// An error, and the directory the gate wrote into when it had taken one.
pub(super) fn failed(said: &str, out: Option<&Path>) -> String {
    match out {
        Some(out) => format!("ERROR  {said}\n\noutput  {}", out.display()),
        None => format!("ERROR  {said}"),
    }
}

pub(super) fn out(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

/// What to do on a FAIL: catch each mutant no test caught, or, for one no
/// test can tell apart, have a person allow it; on an UNPROVEN the budget
/// cut short, give the gate more of it.
fn next(envelope: &Envelope, path: &Path) -> Option<String> {
    let receipt = &envelope.receipt;
    if let Some(shard) = &receipt.shard {
        return Some(format!(
            "next  this is shard {}/{}, of {} in all: merge it with the other shards' receipts, flot gate merge --out DIR {} …",
            shard.k,
            shard.n,
            counted(shard.planned, "mutant"),
            quoted(&path.display().to_string())
        ));
    }
    if receipt.verdict == Verdict::Unproven && !receipt.untested.is_empty() {
        return Some(format!(
            "next  the receipt lists {} untested; raise the policy's `budget_secs` so the gate can test them all",
            counted(receipt.untested.len(), "mutant")
        ));
    }
    let first = envelope
        .receipt
        .mutants
        .iter()
        .find(|m| m.unproved() && m.allowed.is_none())
        .filter(|_| envelope.receipt.verdict == Verdict::Fail)?;
    Some(format!(
        "next  write or tighten a test that fails on each mutation above and passes on the code as committed, and commit it\n      a mutant no test can tell apart from the code is a person's to allow: flot gate allow {} {} --reason '…'",
        quoted(&path.display().to_string()),
        quoted(&name(first))
    ))
}

/// `text` as one word to a POSIX shell: as it is when nothing in it is
/// special, else in single quotes.
fn quoted(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-:=+,@%".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        return text.to_string();
    }
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Who signed `envelope`, as a reader is told.
pub(super) fn signed(envelope: &Envelope) -> String {
    match &envelope.signature {
        Signature::Signed(signed) => {
            format!(
                "signed by {}",
                crate::core::attest::fingerprint(&signed.key)
            )
        }
        Signature::Unsigned(_) => "unsigned".to_string(),
    }
}

/// What a reader is told of a receipt checked.
pub(super) fn verified(checked: &Checked, path: &Path) -> String {
    let receipt = &checked.envelope.receipt;
    if checked.refusals.is_empty() {
        return format!(
            "VERIFIED  {}  {}  {}",
            word(receipt.verdict),
            path.display(),
            match &checked.signer {
                Some(key) => format!("signed by {}", crate::core::attest::fingerprint(key)),
                None => "unsigned: whoever can write the file could have written it".to_string(),
            }
        );
    }
    let mut text = vec![format!("REFUSED  {}", path.display())];
    for refusal in &checked.refusals {
        text.push(format!("  - {refusal}"));
    }
    text.join("\n")
}

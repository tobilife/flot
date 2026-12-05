//! `flot gate report`: a receipt as a pull request comment in Markdown, or
//! as GitHub workflow commands that mark each mutant no test caught on its
//! line of the diff.

use crate::core::attest::fingerprint;
use crate::core::gate::{Envelope, Signature};

use super::text::{changed, since, tally, why, word};

/// What a comment the gate wrote starts with, so a later run finds it.
pub(super) const MARKER: &str = "<!-- flot-gate -->";

/// `text` as Markdown code: in backticks more than any run of them in it.
fn code(text: &str) -> String {
    let fence = "`".repeat(longest_run(text, '`') + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// The most `c` in a row in `text`.
fn longest_run(text: &str, c: char) -> usize {
    text.split(|other| other != c)
        .map(str::len)
        .max()
        .unwrap_or(0)
}

/// The receipt as a pull request comment, saying who signed it, since
/// whoever can write an unsigned one could have written it.
pub(super) fn markdown(envelope: &Envelope) -> String {
    let receipt = &envelope.receipt;
    let mut text = vec![
        MARKER.to_string(),
        format!(
            "### flot gate: **{}** · {}",
            word(receipt.verdict),
            tally(&receipt.mutants)
        ),
        String::new(),
        format!(
            "{} · {}",
            since(envelope, code),
            match &envelope.signature {
                Signature::Signed(signed) =>
                    format!("signed by {}", code(&fingerprint(&signed.key))),
                Signature::Unsigned(_) =>
                    "unsigned: whoever can write the receipt could have written it".to_string(),
            }
        ),
    ];
    if !receipt.reasons.is_empty() {
        text.push(String::new());
        text.extend(receipt.reasons.iter().map(|reason| format!("- {reason}")));
    }
    for mutant in receipt.mutants.iter().filter(|m| m.unproved()) {
        let lines: Vec<&str> = mutant.diff.iter().flat_map(|diff| changed(diff)).collect();
        let fence = "`".repeat(
            lines
                .iter()
                .map(|l| longest_run(l, '`'))
                .max()
                .unwrap_or(0)
                .max(2)
                + 1,
        );
        text.push(String::new());
        text.push(format!(
            "{} {}",
            code(&format!("{}:{}", mutant.file, mutant.line)),
            code(&mutant.mutation)
        ));
        // PIT gives no diff: the mutation names what it changes.
        if !lines.is_empty() {
            text.push(format!("{fence}diff"));
            text.extend(lines.iter().map(|line| line.to_string()));
            text.push(fence);
        }
        text.push(why(mutant));
    }
    let scope = &receipt.scope;
    if !scope.unproven.is_empty() {
        text.push(String::new());
        for unproven in &scope.unproven {
            text.push(format!(
                "- unproven {}: {}",
                code(&unproven.path),
                unproven.reason
            ));
        }
    }
    text.push(String::new());
    text.push(
        "This shows the tests catch changes to the changed code, not that the code is right."
            .to_string(),
    );
    text.join("\n")
}

/// `text` as a workflow command's message: `%`, CR and LF escaped, as
/// `escapeData` in actions/toolkit's `command.ts` does.
fn data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// `text` as a workflow command's property: also `:` and `,`, as
/// `escapeProperty` does.
fn property(text: &str) -> String {
    data(text).replace(':', "%3A").replace(',', "%2C")
}

/// The receipt as workflow commands: an error on the line of each mutant
/// no test caught, a notice where the policy allows it, and a warning on
/// each file no mutant can prove.
pub(super) fn annotations(envelope: &Envelope) -> String {
    let receipt = &envelope.receipt;
    let mut lines = Vec::new();
    for mutant in receipt.mutants.iter().filter(|m| m.unproved()) {
        lines.push(format!(
            "::{} file={},line={},title={}::{}",
            if mutant.allowed.is_some() {
                "notice"
            } else {
                "error"
            },
            property(&mutant.file),
            mutant.line,
            property(&format!("flot gate: {}", why(mutant))),
            data(&mutant.mutation)
        ));
    }
    for unproven in &receipt.scope.unproven {
        lines.push(format!(
            "::warning file={},title={}::{}",
            property(&unproven.path),
            property("flot gate: unproven"),
            data(&unproven.reason)
        ));
    }
    lines.join("\n")
}

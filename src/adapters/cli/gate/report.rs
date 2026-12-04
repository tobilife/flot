//! `flot gate report`: a receipt as a pull request comment in Markdown, or
//! as GitHub workflow commands that mark each mutant no test caught on its
//! line of the diff; and `flot gate allow`, the policy's entry for one.

use anyhow::{bail, Result};
use serde::Serialize;

use crate::core::gate::Envelope;
use crate::core::mutants::{reasoned, Allowed, Tested};

use super::{changed, tally, why, word};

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

/// The receipt as a pull request comment.
pub(super) fn markdown(envelope: &Envelope) -> String {
    let receipt = &envelope.receipt;
    let short = |commit: &str| commit[..commit.len().min(12)].to_string();
    let mut text = vec![
        MARKER.to_string(),
        format!(
            "### flot gate: **{}** · {}",
            word(receipt.verdict),
            tally(&receipt.mutants)
        ),
        String::new(),
        format!(
            "HEAD {} since {} at {}",
            code(&short(&receipt.head.commit)),
            code(&receipt.base.rev),
            code(&short(&receipt.base.merge_base))
        ),
    ];
    if !receipt.reasons.is_empty() {
        text.push(String::new());
        text.extend(receipt.reasons.iter().map(|reason| format!("- {reason}")));
    }
    for mutant in receipt.mutants.iter().filter(|m| m.diff.is_some()) {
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
        text.push(format!("{fence}diff"));
        text.extend(lines.iter().map(|line| line.to_string()));
        text.push(fence);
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
    for mutant in receipt.mutants.iter().filter(|m| m.diff.is_some()) {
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

/// The policy's `[[allow]]` entry that lets `named`, a mutant of the
/// receipt no test caught, as `file:line: mutation`, stand for `reason`.
pub(super) fn allow(envelope: &Envelope, named: &str, reason: &str) -> Result<String> {
    let Some(mutant) = envelope
        .receipt
        .mutants
        .iter()
        .find(|m| format!("{}:{}: {}", m.file, m.line, m.mutation) == named)
    else {
        bail!("the receipt has no mutant `{named}`; name it as `file:line: mutation`");
    };
    if matches!(mutant.result, Tested::Caught | Tested::Unviable) {
        bail!("a test caught `{named}`, or it did not build: there is nothing to allow");
    }
    #[derive(Serialize)]
    struct Entries {
        allow: Vec<Allowed>,
    }
    let allow = vec![Allowed {
        file: mutant.file.clone(),
        mutation: mutant.mutation.clone(),
        code: mutant.code.clone(),
        reason: reason.to_string(),
    }];
    reasoned(&allow)?;
    Ok(toml::to_string(&Entries { allow })?)
}

//! `flot gate`: a verdict on HEAD's change, a receipt checked, a key made,
//! a mutant allowed.
//! It needs no flow: it runs before one is looked for.

use std::path::Path;
use std::process::ExitCode;

use crate::core::gate::{Envelope, Mutant, Signature, Verdict};
use crate::core::mutants::Tested;
use crate::service::gate::{self, Checked, Request};

use super::args::{GateAction, GateArgs};
use super::terminal_safe;

/// The exit code of a receipt that does not hold.
const REFUSED: u8 = 4;

pub(super) fn main(args: &GateArgs, json: bool, cwd: &Path) -> ExitCode {
    let done = match &args.action {
        Some(GateAction::Verify {
            receipt,
            policy,
            trust,
        }) => gate::verify(cwd, receipt, policy.as_deref(), trust.as_deref()).map(|checked| {
            if json {
                println!("{}", verified_json(&checked));
            } else {
                say!("{}", verified_text(&checked, receipt));
            }
            match checked.refusals.is_empty() {
                true => checked.envelope.receipt.verdict.exit_code(),
                false => REFUSED,
            }
        }),
        Some(GateAction::Key { path }) => gate::new_key(path).map(|key| {
            say!("{key}");
            0
        }),
        Some(GateAction::Report {
            receipt,
            annotations,
            ..
        }) => read(receipt).map(|envelope| {
            match annotations {
                true => println!("{}", report::annotations(&envelope)),
                false => println!("{}", report::markdown(&envelope)),
            }
            0
        }),
        Some(GateAction::Allow {
            receipt,
            mutant,
            reason,
        }) => read(receipt)
            .and_then(|envelope| report::allow(&envelope, mutant, reason))
            .map(|entry| {
                print!("{entry}");
                0
            }),
        None => {
            let request = Request {
                root: cwd,
                base: args.base.as_deref(),
                policy: args.policy.as_deref(),
                out: args.out.as_deref(),
                key: args.key.as_deref(),
                cache: None,
                stop: &Default::default(),
                progress: Some(&|step| eprintln!("{}", terminal_safe(&step.to_string()))),
            };
            gate::gate(&request).map(|gated| {
                if json {
                    println!("{}", serde_json::to_string_pretty(&gated.envelope).unwrap());
                } else {
                    say!("{}", gated_text(&gated.envelope, &gated.path));
                }
                gated.envelope.receipt.verdict.exit_code()
            })
        }
    };
    match done {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            let said = format!("{error:#}");
            if json {
                let value = serde_json::json!({"verdict": Verdict::Error, "error": said});
                println!("{value}");
            } else {
                say!("ERROR  {said}");
            }
            ExitCode::from(Verdict::Error.exit_code())
        }
    }
}

/// The receipt at `path`, as written.
fn read(path: &Path) -> anyhow::Result<Envelope> {
    let text = std::fs::read(path)
        .map_err(|error| anyhow::anyhow!("cannot read the receipt {}: {error}", path.display()))?;
    let envelope = Envelope::parse(&text)
        .map_err(|error| anyhow::anyhow!("{} is not a gate receipt: {error:#}", path.display()))?;
    // Not checked against the repository, but not shown as the gate's
    // when it is not as the gate wrote it.
    envelope
        .signer()
        .map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))?;
    Ok(envelope)
}

/// The lines of `diff` a mutation removes and adds.
fn changed(diff: &str) -> impl Iterator<Item = &str> {
    diff.lines().filter(|line| {
        (line.starts_with('-') || line.starts_with('+'))
            && !line.starts_with("---")
            && !line.starts_with("+++")
    })
}

/// `verdict` as the summary leads with it.
fn word(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Pass => "PASS",
        Verdict::Fail => "FAIL",
        Verdict::Unproven => "UNPROVEN",
        Verdict::Error => "ERROR",
    }
}

/// How many mutants came to each result, and how many the policy allows.
fn tally(mutants: &[Mutant]) -> String {
    let count = |result| {
        mutants
            .iter()
            .filter(|m| m.result == result && m.allowed.is_none())
            .count()
    };
    let mut said = format!("{} mutants", mutants.len());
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
fn why(mutant: &Mutant) -> String {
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

/// What a reader is told of the receipt at `path`: the verdict, why, each
/// mutant no test caught with the lines it changes, and each file no mutant
/// can prove.
fn gated_text(envelope: &Envelope, path: &Path) -> String {
    let receipt = &envelope.receipt;
    let mut text = Vec::new();
    text.push(format!(
        "{}  {}  (HEAD {} since {} at {})",
        word(receipt.verdict),
        tally(&receipt.mutants),
        &receipt.head.commit[..receipt.head.commit.len().min(12)],
        receipt.base.rev,
        &receipt.base.merge_base[..receipt.base.merge_base.len().min(12)]
    ));
    for reason in &receipt.reasons {
        text.push(format!("  - {reason}"));
    }
    for mutant in receipt.mutants.iter().filter(|m| m.diff.is_some()) {
        text.push(String::new());
        text.push(format!(
            "{}:{}: {}",
            mutant.file, mutant.line, mutant.mutation
        ));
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
    ] {
        if !paths.is_empty() {
            text.push(format!("{what}  {}", paths.join(", ")));
        }
    }
    text.push(String::new());
    text.push(format!(
        "receipt  {}  ({})",
        path.display(),
        signed(envelope)
    ));
    text.join("\n")
}

/// Who signed `envelope`, as a reader is told.
fn signed(envelope: &Envelope) -> String {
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
fn verified_text(checked: &Checked, path: &Path) -> String {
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

fn verified_json(checked: &Checked) -> String {
    serde_json::to_string(&checked.verified()).expect("a checked receipt serializes")
}

mod report;

#[cfg(test)]
mod tests;

//! `flot gate`: a verdict on HEAD's change, a receipt checked, a key made,
//! a mutant allowed.
//! It needs no flow: it runs before one is looked for.

use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;

use crate::core::gate::{Envelope, Verdict};
use crate::service::gate::{self, Request};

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
                println!("{}", json::verified(&checked));
            } else {
                say!("{}", text::verified(&checked, receipt));
            }
            match checked.refusals.is_empty() {
                true => checked.envelope.receipt.verdict.exit_code(),
                false => REFUSED,
            }
        }),
        Some(GateAction::Key { path }) => gate::new_key(path).map(|key| {
            if json {
                println!("{}", json::key(path, &key));
            } else {
                say!("{key}");
            }
            0
        }),
        Some(GateAction::Merge {
            receipts,
            policy,
            out,
            key,
            trust,
        }) => gate::merge(&gate::Merging {
            receipts,
            policy: policy.as_deref(),
            out,
            key: key.as_deref(),
            trust: trust.as_deref(),
        })
        .map(|gated| {
            if json {
                println!("{}", json::gated(&gated.envelope, &gated.path));
            } else {
                say!("{}", text::gated(&gated.envelope, &gated.path));
            }
            gated.envelope.receipt.verdict.exit_code()
        }),
        Some(GateAction::Report {
            receipt,
            annotations,
            ..
        }) => report(receipt, *annotations, json),
        Some(GateAction::Allow {
            receipt,
            mutant,
            reason,
        }) => read(receipt)
            .and_then(|envelope| allow::entry(&envelope, mutant, reason))
            .and_then(|entry| {
                match json {
                    true => println!("{}", json::allowed(&entry)),
                    false => print!("{}", allow::toml(&entry)?),
                }
                Ok(0)
            }),
        None => {
            let request = Request {
                root: cwd,
                base: args.base.as_deref(),
                policy: args.policy.as_deref(),
                out: args.out.as_deref(),
                key: args.key.as_deref(),
                cache: None,
                shard: args.shard,
                stop: &Default::default(),
                progress: Some(&|step| eprintln!("{}", terminal_safe(&step.to_string()))),
            };
            gate::gate(&request).map(|gated| {
                if json {
                    println!("{}", json::gated(&gated.envelope, &gated.path));
                } else {
                    say!("{}", text::gated(&gated.envelope, &gated.path));
                }
                // A shard is no verdict on the change: merging them is.
                match gated.envelope.receipt.shard {
                    Some(_) => 0,
                    None => gated.envelope.receipt.verdict.exit_code(),
                }
            })
        }
    };
    match done {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            let said = format!("{error:#}");
            // Once the gate took its directory, what it wrote is there.
            let out = error
                .downcast_ref::<gate::Failed>()
                .map(|f| f.out.as_path());
            match json {
                true => println!("{}", json::failed(&said, out)),
                false => say!("{}", text::failed(&said, out)),
            }
            ExitCode::from(Verdict::Error.exit_code())
        }
    }
}

/// The receipt at `receipt` for a pull request: a comment, or workflow
/// commands with `annotations`. Each is its own format, so not with `json`.
fn report(receipt: &Path, annotations: bool, json: bool) -> anyhow::Result<u8> {
    let chosen = match annotations {
        true => "--annotations",
        false => "--markdown",
    };
    if json {
        bail!("{chosen} and --json each choose the output; name one");
    }
    let envelope = read(receipt)?;
    match annotations {
        true => println!("{}", report::annotations(&envelope)),
        false => println!("{}", report::markdown(&envelope)),
    }
    Ok(0)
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

mod allow;
mod json;
mod report;
mod text;

#[cfg(test)]
mod tests;

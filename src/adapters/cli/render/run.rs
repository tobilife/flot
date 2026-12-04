//! A flow's plan, and a run as it ends: each step, what the run spent, its
//! limitations, what the guard refused, and last its verdict.

use crate::core::digest;
use crate::core::receipt::{RunManifest, StepStatus};
use crate::service::audit::Outcome;
use crate::service::{Plan, RunReport, SignReport};

use super::super::terminal_safe;
use super::audit::{render_signed, vouched_of, vouched_suffix};

pub(in super::super) fn render_plan(plan: &Plan) {
    say!("flow {} ({})", plan.flow, digest::short(&plan.flow_digest));
    for entry in &plan.steps {
        let reuse = if entry.cached { "reuse" } else { "run" };
        let proof = match &entry.verified_by {
            Some(command) => format!("verify `{command}`"),
            None if entry.claims > 0 => "NO PROOF".to_string(),
            None => "no claims".to_string(),
        };
        say!(
            "  {reuse:<5} {:<20} inputs {:<3} claims {:<3} {proof}",
            entry.step_id,
            entry.inputs,
            entry.claims
        );
        if !entry.outputs.is_empty() {
            say!("        > produces {}", entry.outputs.join(", "));
        }
        if entry.cached && !entry.assumes.is_empty() {
            say!(
                "        ? reused if {} come{} out as last time",
                entry.assumes.join(", "),
                if entry.assumes.len() == 1 { "s" } else { "" }
            );
        }
        for limitation in &entry.limitations {
            say!("        ! {limitation}");
        }
    }
}

/// A run as it ended, and the signature `signed` gave it. The verdict comes
/// last, where the tail of a CI log shows it.
pub(in super::super) fn render_run(report: &RunReport, signed: Option<&SignReport>) {
    for step in &report.steps {
        let mode = if step.cached {
            "cached"
        } else if step.status == StepStatus::Cancelled {
            "skipped"
        } else {
            "ran"
        };
        say!(
            "{:<8} {:<20} {:<9} {}ms  claims {}v/{}u/{}r  receipt {}{}{}{}",
            mode,
            step.step_id,
            step.status.label(),
            step.duration_ms,
            step.claims.verified,
            step.claims.unverified,
            step.claims.refuted,
            digest::short(&step.receipt_id),
            step.candidate
                .as_ref()
                .map(|name| format!("  candidate {name}"))
                .unwrap_or_default(),
            if step.attempts > 1 {
                format!("  attempt {}", step.attempts)
            } else {
                String::new()
            },
            vouched_of(&report.vouched, &step.step_id)
                .map(vouched_suffix)
                .unwrap_or_default()
        );
        for output in &step.outputs {
            say!("    > {}  {}", output.path, digest::short(&output.digest));
        }
        // A reused step's output was shown when it ran; `flot show` and
        // `flot cat` still have it.
        if step.cached {
            continue;
        }
        if !step.stdout_inline.trim().is_empty() {
            for line in step.stdout_inline.lines() {
                say!("    | {line}");
            }
        }
        if !step.stderr_inline.trim().is_empty() {
            for line in step.stderr_inline.lines() {
                say!("    ! {line}");
            }
        }
        if step.claims.refuted > 0 {
            say!(
                "    proof output: flot log {} --proof {}",
                step.step_id,
                report.manifest.run_id
            );
        }
        // Where the inline view left something out, every stream it showed
        // is one command away.
        if step.stdout_truncated || step.stderr_truncated {
            let run = &report.manifest.run_id;
            if !step.stdout_inline.is_empty() {
                say!("    complete output: flot log {} {run}", step.step_id);
            }
            if !step.stderr_inline.is_empty() {
                say!(
                    "    complete stderr: flot log {} --stderr {run}",
                    step.step_id
                );
            }
        }
    }
    let manifest = &report.manifest;
    say!();
    if spends(manifest) || !manifest.limitations.is_empty() || !manifest.refusals.is_empty() {
        render_spend(manifest);
        render_limitations(manifest);
        render_refusals(manifest);
        say!();
    }
    if let Some(signed) = signed {
        render_signed(signed);
    }
    let outcome = Outcome::of_run(manifest);
    if outcome != Outcome::Passed {
        say!("why: flot explain {}", manifest.run_id);
    }
    say!(
        "{} {}  root {}  {}ms",
        outcome.label().to_uppercase(),
        manifest.run_id,
        digest::short(&manifest.root_digest),
        manifest.duration_ms
    );
}

/// Whether [`render_spend`] has anything to say of `manifest`.
fn spends(manifest: &RunManifest) -> bool {
    let spend = &manifest.spend;
    spend.reporting_steps > 0
        || spend.reused_cost_micro_usd > 0
        || manifest.max_cost_micro_usd.is_some()
}

pub(super) fn render_spend(manifest: &RunManifest) {
    if !spends(manifest) {
        return;
    }
    let spend = &manifest.spend;
    let mut line = format!(
        "spent {} (in {} / out {} tokens, {} reporting step(s)",
        crate::core::metrics::format_usd(spend.cost_micro_usd),
        spend.input_tokens,
        spend.output_tokens,
        spend.reporting_steps
    );
    if spend.silent_steps > 0 {
        line.push_str(&format!(", {} silent", spend.silent_steps));
    }
    if spend.unpriced_steps > 0 {
        line.push_str(&format!(", {} without cost", spend.unpriced_steps));
    }
    line.push(')');
    if spend.reused_cost_micro_usd > 0 {
        line.push_str(&format!(
            "  reused {} of earlier spend",
            crate::core::metrics::format_usd(spend.reused_cost_micro_usd)
        ));
    }
    if let Some(ceiling) = manifest.max_cost_micro_usd {
        line.push_str(&format!(
            "  ceiling {}",
            crate::core::metrics::format_usd(ceiling)
        ));
    }
    say!("{line}");
}

/// The run's limitations, with one line for a message several steps share
/// ("a, b: step declares no inputs; …") rather than one line per step.
pub(in super::super) fn render_limitations(manifest: &RunManifest) {
    if manifest.limitations.is_empty() {
        return;
    }
    let mut lines: Vec<(Vec<&str>, &str)> = Vec::new();
    for limitation in &manifest.limitations {
        let by_step = limitation
            .split_once(": ")
            .filter(|(step, _)| manifest.steps.iter().any(|entry| entry.step_id == *step));
        match by_step {
            Some((step, message)) => {
                match lines
                    .iter_mut()
                    .find(|(steps, seen)| !steps.is_empty() && *seen == message)
                {
                    Some((steps, _)) => steps.push(step),
                    None => lines.push((vec![step], message)),
                }
            }
            None => lines.push((Vec::new(), limitation)),
        }
    }
    say!("limitations:");
    for (steps, message) in lines {
        if steps.is_empty() {
            say!("  - {message}");
        } else {
            say!("  - {}: {message}", steps.join(", "));
        }
    }
}

/// At most this many refusals are listed one by one.
pub(super) const REFUSALS_SHOWN: usize = 20;

/// What the guard refused agents while the run's evidence was being made.
pub(super) fn render_refusals(manifest: &RunManifest) {
    if manifest.refusals.is_empty() {
        return;
    }
    say!("refused by the guard since the previous run:");
    for refusal in manifest.refusals.iter().take(REFUSALS_SHOWN) {
        say!("  - {}: {}", refusal.tool, refusal.reasons.join("; "));
    }
    if manifest.refusals.len() > REFUSALS_SHOWN {
        say!("  - and {} more", manifest.refusals.len() - REFUSALS_SHOWN);
    }
}

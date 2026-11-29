//! Whether a recorded run still stands for the workspace as it is now: what
//! each step read, the flow that defined it and the files it left must be as
//! the run recorded them, or a run now would not reuse its receipt.

use std::collections::BTreeSet;

use anyhow::Result;
use serde::Serialize;

use crate::core::receipt::{FileDigest, Receipt, ToolIdentity};
use crate::engine::keying;

use super::reuse::Revision;
use super::Runner;

/// A step of a recorded run that no longer matches the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StaleStep {
    pub step_id: String,
    pub reasons: Vec<String>,
}

/// How many changed files a reason names before it counts the rest.
const NAMED: usize = 5;

impl Runner<'_> {
    /// The steps of a recorded run that a run now would not reuse, each with
    /// why: what it read changed, the flow defines it differently, or a file
    /// it left is no longer as it left it. `receipts` are the run's, one per
    /// step; `whole` says the run selected every step of its flow, so a step
    /// the flow has now and the run does not is stale too.
    ///
    /// Each step is keyed with the receipts it followed in the run, so a step
    /// is stale for what changed under it, and its dependents for what
    /// changed under them. An output a step recorded and that is not on disk
    /// is read as recorded: a run now puts it back. `revision` says which
    /// checks against the revision proofs are held to count.
    pub fn stale(
        &self,
        receipts: &[Receipt],
        whole: bool,
        revision: Revision,
    ) -> Result<Vec<StaleStep>> {
        let pending: Vec<FileDigest> = receipts
            .iter()
            .flat_map(|receipt| &receipt.identity.outputs)
            .filter(|output| !self.root.join(&output.path).exists())
            .cloned()
            .collect();
        let mut stale = Vec::new();
        for receipt in receipts {
            let identity = &receipt.identity;
            let reasons = match self.flow.step(&identity.step_id) {
                None => vec!["the flow no longer has this step".to_string()],
                Some(step) => {
                    let step = match &identity.candidate {
                        Some(name) if !step.candidates.contains(name) => {
                            stale.push(StaleStep {
                                step_id: identity.step_id.clone(),
                                reasons: vec![format!(
                                    "{name} is no longer one of the step's candidates"
                                )],
                            });
                            continue;
                        }
                        Some(name) => step.as_candidate(name),
                        None => step.clone(),
                    };
                    let facts = keying::facts_with(&self.root, &step, &pending, &self.digests);
                    let mut reasons = Vec::new();
                    if self.step_key(&step, &facts, &identity.deps) != identity.step_key {
                        reasons = rekeyed(receipt, &facts);
                    } else {
                        self.stands(&step, receipt, revision, &mut reasons)?;
                    }
                    reasons
                }
            };
            if !reasons.is_empty() {
                stale.push(StaleStep {
                    step_id: identity.step_id.clone(),
                    reasons,
                });
            }
        }
        if whole {
            let recorded: BTreeSet<&str> = receipts
                .iter()
                .map(|receipt| receipt.identity.step_id.as_str())
                .collect();
            for step in &self.flow.steps {
                if !recorded.contains(step.id.as_str()) {
                    stale.push(StaleStep {
                        step_id: step.id.clone(),
                        reasons: vec![
                            "the flow has this step now; the run did not record it".into()
                        ],
                    });
                }
            }
        }
        Ok(stale)
    }
}

/// Why `receipt`'s key is not the one its step has now with `facts`.
fn rekeyed(receipt: &Receipt, facts: &keying::Facts) -> Vec<String> {
    let identity = &receipt.identity;
    let mut reasons = Vec::new();
    for (what, before, now) in [
        ("inputs", &identity.inputs, &facts.inputs),
        (
            "proof inputs",
            &identity.verify_inputs,
            &facts.verify_inputs,
        ),
    ] {
        let changed = keying::changed_paths(before, now);
        if !changed.is_empty() {
            reasons.push(format!("{what} changed: {}", named(&changed)));
        }
    }
    let tool = ToolIdentity::default();
    if identity.tool != tool {
        reasons.push(format!(
            "recorded by flot {}; this is flot {}",
            identity.tool.version, tool.version
        ));
    }
    if reasons.is_empty() {
        reasons.push("the flow defines the step differently now".into());
    }
    reasons
}

/// Up to [`NAMED`] paths, and how many more there are.
fn named(paths: &[String]) -> String {
    let mut text = paths[..paths.len().min(NAMED)].join(", ");
    if paths.len() > NAMED {
        text.push_str(&format!(" and {} more", paths.len() - NAMED));
    }
    text
}

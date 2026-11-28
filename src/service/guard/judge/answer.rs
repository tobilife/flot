//! The answer the guard gives a call: the reasons it is refused, the
//! denial the agent is shown, and the flows the refusal is noted in.

use std::path::Path;

use anyhow::Result;

use crate::service::Workspace;

use super::super::rules::Guard;
use super::Judged;

impl Judged {
    /// Each refusal in a sentence: the protected files first, then the
    /// refused commands, then the secrets.
    fn reasons(&self) -> Vec<String> {
        self.guarded
            .iter()
            .map(|found| format!("{} is protected: {}", found.path, found.reason))
            .chain(self.refused.iter().map(|refused| refused.said.clone()))
            .chain(
                self.secrets
                    .iter()
                    .map(|found| format!("{} must not be read: {}", found.path, found.reason)),
            )
            .collect()
    }

    /// The denial Claude Code shows the agent.
    fn denial(&self) -> String {
        let reasons = self.reasons();
        let mut said: Vec<String> = Vec::new();
        if !self.guarded.is_empty() {
            said.push(format!(
                "{}. Changing it would void the evidence; fix the work under test instead, or ask the user to change the check",
                reasons[..self.guarded.len()].join("; ")
            ));
        }
        for refused in &self.refused {
            said.push(format!("{}{}", refused.said, refused.instead));
        }
        if !self.secrets.is_empty() {
            said.push(format!(
                "{}. `flot key show` prints the public key; ask the user for anything that needs the key itself",
                reasons[reasons.len() - self.secrets.len()..].join("; ")
            ));
        }
        format!("flot: {}.", said.join(". "))
    }
}

/// A call the guard could not judge, as a reason to refuse it.
fn cannot_judge(error: &anyhow::Error) -> String {
    format!("this call cannot be judged ({error:#}), and a flow is here, so it is refused")
}

/// What the guard answers a call: why it is refused, none when it is not;
/// the denial Claude Code shows the agent; and the flows to note it in.
#[derive(Default)]
pub struct Answer {
    pub reasons: Vec<String>,
    pub denial: String,
    pub flows: Vec<Workspace>,
}

/// The answer to a call `judged` as it was. A call flot cannot judge (an
/// input that lacks what its tool always names, or a failure of the guard
/// itself) is refused where a flow is, found from `workspace` and each of
/// `places`, since otherwise the agent's own input could switch the guard
/// off; elsewhere it is left alone.
pub fn answer(workspace: &Workspace, places: &[&Path], judged: Result<Judged>) -> Answer {
    match judged {
        Ok(judged) => Answer {
            reasons: judged.reasons(),
            denial: judged.denial(),
            flows: judged.flows,
        },
        Err(error) => {
            let mut guard = Guard::new(workspace);
            for place in places {
                guard.consult(place);
            }
            if !guard.active() {
                return Answer::default();
            }
            let reason = cannot_judge(&error);
            Answer {
                denial: format!("flot: {reason}; ask the user to make it."),
                reasons: vec![reason],
                flows: guard.workspaces().cloned().collect(),
            }
        }
    }
}

impl Answer {
    /// Note the refusal in each flow's store, for the next run to record.
    /// The denial stands even when it cannot be noted. A flow reached
    /// through a link too, such as macOS's /var, is noted in once.
    pub fn note(&self, tool: &str) {
        let mut noted = std::collections::HashSet::new();
        for flow in &self.flows {
            let root =
                std::fs::canonicalize(flow.root()).unwrap_or_else(|_| flow.root().to_path_buf());
            if noted.insert(root) {
                let _ = flow.note_refusal(tool, &self.reasons);
            }
        }
    }
}

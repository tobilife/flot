//! A repository whose pull requests the gate action judges: its harness
//! and the policy its workflows give the action are guarded as a flow's
//! are, though it has no flow.

use std::path::{Path, PathBuf};

use super::super::paths::{folded, spellings};

/// What a workflow uses to have the gate judge a pull request.
const ACTION: &str = "tobilife/flot/gate";

/// A workflow larger than this is not read.
const LARGEST: u64 = 1 << 20;

pub(super) struct Gated {
    /// The repository's top, as named and as resolved.
    pub(super) tops: Vec<PathBuf>,
    /// The policy each workflow gives the action, relative to the top.
    policies: Vec<String>,
}

impl Gated {
    /// `top`, if a workflow of its uses the gate action.
    pub(super) fn at(top: &Path) -> Option<Gated> {
        let entries = std::fs::read_dir(top.join(".github").join("workflows")).ok()?;
        let mut used = false;
        let mut policies = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let workflow = path
                .extension()
                .is_some_and(|extension| extension == "yml" || extension == "yaml");
            if !workflow || entry.metadata().map_or(true, |meta| meta.len() > LARGEST) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if text.contains(ACTION) {
                used = true;
                policies.extend(text.lines().filter_map(policy_of));
            }
        }
        used.then(|| Gated {
            tops: spellings(top),
            policies,
        })
    }

    /// Why `relative` (to the top) is the gate's policy, if it is.
    pub(super) fn policy(&self, relative: &str) -> Option<String> {
        let relative = folded(relative);
        self.policies
            .iter()
            .any(|policy| folded(policy) == relative)
            .then(|| "it is the gate's policy, which says what the gate judges and which mutants it allows".to_string())
    }
}

/// The path a workflow's `policy: PATH` line gives the action, if any.
fn policy_of(line: &str) -> Option<String> {
    let value = line.trim_start().strip_prefix("policy:")?;
    let value = value.split(" #").next()?.trim().trim_matches(['"', '\'']);
    let value = value.strip_prefix("./").unwrap_or(value);
    (!value.is_empty() && !value.contains("${{")).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_whose_workflow_uses_the_gate_action_is_gated_with_its_policy() {
        let top = tempfile::tempdir().unwrap();
        assert!(Gated::at(top.path()).is_none());
        let workflows = top.path().join(".github").join("workflows");
        std::fs::create_dir_all(&workflows).unwrap();
        std::fs::write(workflows.join("ci.yml"), "steps:\n  - run: cargo test\n").unwrap();
        // Not a workflow, though it names the action.
        std::fs::write(
            workflows.join("notes.md"),
            "tobilife/flot/gate\npolicy: notes.toml\n",
        )
        .unwrap();
        assert!(Gated::at(top.path()).is_none());
        // A workflow past the largest read is not read; one as large is.
        let sized = |size: u64| {
            let mut text = String::from("uses: tobilife/flot/gate\n");
            text.push_str(&"#".repeat(size as usize - text.len()));
            text
        };
        std::fs::write(workflows.join("big.yml"), sized(LARGEST + 1)).unwrap();
        assert!(Gated::at(top.path()).is_none());
        std::fs::write(workflows.join("big.yml"), sized(LARGEST)).unwrap();
        assert!(Gated::at(top.path()).is_some());

        let top = tempfile::tempdir().unwrap();
        let workflows = top.path().join(".github").join("workflows");
        std::fs::create_dir_all(&workflows).unwrap();
        std::fs::write(
            workflows.join("gate.yaml"),
            "steps:\n  - uses: tobilife/flot/gate@v0.3.0\n    with:\n      policy: \"./.github/flot-gate.toml\"   # optional\n      base: ${{ github.base_ref }}\n",
        )
        .unwrap();
        let gated = Gated::at(top.path()).unwrap();
        assert!(gated.policy(".github/flot-gate.toml").is_some());
        assert!(gated.policy(".github/other.toml").is_none());
        assert_eq!(policy_of("      policy: ${{ inputs.policy }}"), None);
        assert_eq!(policy_of("      policy:"), None);
        assert_eq!(policy_of("policy: 'gate.toml'"), Some("gate.toml".into()));
    }
}

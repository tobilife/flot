//! The policy's `[go]` table: which files are Go code, and how the gate
//! runs gremlins on its module.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Go {
    /// The files that are Go code: a change to one is proved by the
    /// mutants gremlins makes of it, or unproven.
    pub code: Vec<String>,
    /// The command that runs gremlins, in the module's directory of a
    /// checkout of HEAD outside the work tree.
    pub gremlins: String,
}

impl Default for Go {
    fn default() -> Self {
        Go {
            code: vec!["**/*.go".into()],
            gremlins: "gremlins".into(),
        }
    }
}

/// Go's build files: a change to one changes what is built or tested, or
/// how, as gremlins' own configuration changes which mutants it makes.
pub(super) fn review() -> Vec<String> {
    [
        "go.mod",
        "go.sum",
        "go.work",
        "go.work.sum",
        ".gremlins.yaml",
        ".gremlins.yml",
    ]
    .iter()
    .flat_map(|name| [name.to_string(), format!("**/{name}")])
    .collect()
}

impl Go {
    /// Refused when its settings cannot hold together.
    pub(super) fn check(&self) -> Result<()> {
        if self.gremlins.trim().is_empty() {
            bail!("the policy's `go.gremlins` is a command");
        }
        Ok(())
    }
}

//! The policy's `[python]` table: which files are Python code, and how the
//! gate installs the project and runs mutmut on it.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Python {
    /// The files that are Python code: a change to one is proved by the
    /// mutants mutmut makes of it, or unproven.
    pub code: Vec<String>,
    /// The command that installs the project, run in a checkout of HEAD
    /// outside the work tree, so the work tree's environment is not what is
    /// tested.
    pub install: String,
    /// The command that runs the project's mutmut, in that checkout.
    pub mutmut: String,
}

impl Default for Python {
    fn default() -> Self {
        Python {
            code: vec!["**/*.py".into()],
            install: "uv sync".into(),
            mutmut: "uv run --no-sync mutmut".into(),
        }
    }
}

/// Python's build files: a change to one changes what is installed or
/// tested, or how.
pub(super) fn review() -> Vec<String> {
    [
        "pyproject.toml",
        "setup.py",
        "setup.cfg",
        "requirements*.txt",
        "conftest.py",
        "pytest.ini",
        "tox.ini",
        "noxfile.py",
    ]
    .iter()
    .flat_map(|name| [name.to_string(), format!("**/{name}")])
    .chain(
        [
            "uv.lock",
            "poetry.lock",
            "pdm.lock",
            "Pipfile",
            "Pipfile.lock",
            ".python-version",
        ]
        .map(String::from),
    )
    .collect()
}

impl Python {
    /// Refused when its settings cannot hold together.
    pub(super) fn check(&self) -> Result<()> {
        if self.install.trim().is_empty() || self.mutmut.trim().is_empty() {
            bail!("the policy's `python.install` and `python.mutmut` are each a command");
        }
        Ok(())
    }
}

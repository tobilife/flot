//! The policy's `[js]` table: which files are JavaScript and TypeScript
//! code, and how the gate installs the project and runs StrykerJS on it.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Js {
    /// The files that are JavaScript or TypeScript code: a change to one is
    /// proved by the mutants StrykerJS makes of it, or unproven.
    pub code: Vec<String>,
    /// The command that installs the project, run in a checkout of HEAD
    /// outside the work tree, so the work tree's `node_modules` is not
    /// what is tested.
    pub install: String,
    /// StrykerJS's test runner, as `vitest` or `jest`; else the one whose
    /// plugin the project's `package.json` names, or `command`, which runs
    /// `npm test`.
    pub runner: Option<String>,
    /// The milliseconds each mutant's tests may take past what they took
    /// unmutated, as StrykerJS's `timeoutMS`.
    pub timeout_ms: Option<u64>,
}

impl Default for Js {
    fn default() -> Self {
        Js {
            code: ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"]
                .map(|extension| format!("**/*.{extension}"))
                .to_vec(),
            install: "npm ci".into(),
            runner: None,
            timeout_ms: None,
        }
    }
}

/// JavaScript's build files: a change to one changes what is installed,
/// built or tested, or how.
pub(super) fn review() -> Vec<String> {
    [
        "package.json",
        "**/package.json",
        "package-lock.json",
        "npm-shrinkwrap.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "bun.lock",
        "bun.lockb",
        ".npmrc",
        "tsconfig*.json",
        "**/tsconfig*.json",
        "stryker.conf*",
        "stryker.config*",
        ".stryker.conf*",
        ".stryker.config*",
        "vitest.config.*",
        "vite.config.*",
        "jest.config.*",
        ".mocharc*",
        "babel.config.*",
        ".babelrc*",
    ]
    .map(String::from)
    .to_vec()
}

impl Js {
    /// Refused when its settings cannot hold together.
    pub(super) fn check(&self) -> Result<()> {
        if self.install.trim().is_empty() {
            bail!("the policy's `js.install` is empty; the gate installs the project before StrykerJS runs");
        }
        if self.timeout_ms == Some(0) {
            bail!("the policy's `js.timeout_ms` is more than 0");
        }
        Ok(())
    }
}

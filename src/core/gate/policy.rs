//! The gate's policy: which changed files are code a mutant must prove,
//! which are build files no mutant can, and how the gate and each
//! language's tester run. It is read from a file the orchestrator names,
//! outside the work it judges, and nothing in the repository widens it.
//!
//! What holds for every language sits at the top; what holds for one sits
//! in that language's table, as `[rust]`.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::core::mutants::{reasoned, Allowed};

mod go;
mod java;
mod js;
mod python;
mod rust;

pub use go::Go;
pub use java::Java;
pub use js::Js;
pub use python::Python;
pub use rust::Rust;

/// The time a gate may take, unless its policy says otherwise.
pub const BUDGET_SECS: u64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// Files whose change alters what is built or how, which no mutant
    /// shows the tests catch: a change to one is unproven. By default each
    /// language's build files.
    #[serde(default = "review")]
    pub review: Vec<String>,
    /// Code files the policy leaves unjudged.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// How many mutants to test at once; else as many as fit, at most
    /// eight.
    #[serde(default)]
    pub jobs: Option<usize>,
    /// The MiB each process may hold, on Linux; else 3 GiB.
    #[serde(default)]
    pub memory_mb: Option<u64>,
    /// Whether a mutant whose tests timed out or ran out of memory may
    /// stand: no test caught it.
    #[serde(default)]
    pub allow_timeouts: bool,
    /// The seconds the whole gate may take.
    #[serde(default = "budget")]
    pub budget_secs: u64,
    /// Mutants no test caught that a person accepts, each with why: one
    /// no test could tell apart from the code.
    #[serde(default)]
    pub allow: Vec<Allowed>,
    /// Rust, and how cargo-mutants runs.
    #[serde(default)]
    pub rust: Rust,
    /// JavaScript and TypeScript, and how StrykerJS runs.
    #[serde(default)]
    pub js: Js,
    /// Python, and how mutmut runs.
    #[serde(default)]
    pub python: Python,
    /// Go, and how gremlins runs.
    #[serde(default)]
    pub go: Go,
    /// Java, and how PIT runs.
    #[serde(default)]
    pub java: Java,
}

fn review() -> Vec<String> {
    let mut review = rust::review();
    review.extend(js::review());
    review.extend(python::review());
    review.extend(go::review());
    review.extend(java::review());
    review
}

fn budget() -> u64 {
    BUDGET_SECS
}

/// Read a policy, refusing one that names a key it does not have, a
/// pattern that is not one, or settings that cannot hold together.
pub fn parse(text: &str) -> Result<Policy> {
    let policy: Policy = toml::from_str(text).map_err(|error| {
        // A key of Rust's at the top, as policies had them before `[rust]`.
        let moved = rust::KEYS
            .iter()
            .find(|key| error.message().contains(&format!("unknown field `{key}`")));
        let error = anyhow::Error::new(error).context("the policy is not a gate policy");
        match moved {
            Some(key) => error.context(format!("`{key}` is Rust's: move it under `[rust]`")),
            None => error,
        }
    })?;
    for pattern in policy
        .review
        .iter()
        .chain(&policy.exclude)
        .chain(&policy.rust.code)
        .chain(&policy.js.code)
        .chain(&policy.python.code)
        .chain(&policy.go.code)
        .chain(&policy.java.code)
    {
        glob::Pattern::new(pattern)
            .with_context(|| format!("the policy's `{pattern}` is not a glob"))?;
    }
    policy.rust.check()?;
    policy.js.check()?;
    policy.python.check()?;
    policy.go.check()?;
    policy.java.check()?;
    reasoned(&policy.allow).context("the policy's `allow`")?;
    if policy.jobs == Some(0) || policy.memory_mb == Some(0) || policy.budget_secs == 0 {
        bail!("the policy's `jobs`, `memory_mb` and `budget_secs` are each more than 0");
    }
    Ok(policy)
}

impl Policy {
    /// Whether `path` matches one of `patterns`.
    pub fn matches(patterns: &[String], path: &str) -> bool {
        let options = glob::MatchOptions {
            require_literal_separator: true,
            ..glob::MatchOptions::new()
        };
        patterns.iter().any(|pattern| {
            glob::Pattern::new(pattern).is_ok_and(|pattern| pattern.matches_with(path, options))
        })
    }

    /// Why the policy allows the mutation `mutation` of `file` that
    /// replaces the code whose digest is `code` to stand, when it does.
    pub fn allowed(&self, file: &str, mutation: &str, code: &str) -> Option<&str> {
        self.allow
            .iter()
            .find(|entry| entry.allows(file, mutation, code))
            .map(|entry| entry.reason.as_str())
    }

    /// cargo-mutants' arguments for what the policy says, its own config
    /// file in the repository not read.
    pub fn args(&self) -> Vec<String> {
        self.rust.args(&self.exclude)
    }
}

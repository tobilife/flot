//! The gate's policy: which changed files are code a mutant must prove,
//! which are build files no mutant can, and how cargo-mutants runs. It is
//! read from a file the orchestrator names, outside the work it judges, and
//! nothing in the repository widens it.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// The time a gate may take, unless its policy says otherwise.
pub const BUDGET_SECS: u64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// The files that are code: a change to one is proved by the mutants
    /// cargo-mutants makes of it, or unproven.
    #[serde(default = "code")]
    pub code: Vec<String>,
    /// Files whose change alters what is built or how, which no mutant
    /// shows the tests catch: a change to one is unproven.
    #[serde(default = "review")]
    pub review: Vec<String>,
    /// Code files the policy leaves unjudged, as cargo-mutants' `--exclude`.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Mutants the policy leaves untested, as cargo-mutants'
    /// `--exclude-re`.
    #[serde(default)]
    pub exclude_re: Vec<String>,
    /// Build with every feature, so code behind one is built and tested.
    #[serde(default = "yes")]
    pub all_features: bool,
    /// The features to build with, when not all.
    #[serde(default)]
    pub features: Vec<String>,
    /// Let a mutant that only warns build, as `--cap-lints=true`.
    #[serde(default = "yes")]
    pub cap_lints: bool,
    /// The seconds each mutant's tests may take; else five times what they
    /// took unmutated, at least 20.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    /// The seconds each mutant may take to build.
    #[serde(default)]
    pub build_timeout_secs: Option<u64>,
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
    /// What cargo-mutants passes on to `cargo test`, after `--`.
    #[serde(default)]
    pub test_args: Vec<String>,
    /// Build every mutant at once, as schemata, and test each on the tests
    /// that reach it first, leaving to cargo-mutants each no test caught so.
    #[serde(default = "yes")]
    pub schemata: bool,
}

fn code() -> Vec<String> {
    vec!["**/*.rs".into()]
}

fn review() -> Vec<String> {
    [
        "build.rs",
        "**/build.rs",
        ".cargo/**",
        "**/.cargo/**",
        "rust-toolchain",
        "rust-toolchain.toml",
    ]
    .map(String::from)
    .to_vec()
}

fn yes() -> bool {
    true
}

fn budget() -> u64 {
    BUDGET_SECS
}

/// Read a policy, refusing one that names a key it does not have, a
/// pattern that is not one, or settings that cannot hold together.
pub fn parse(text: &str) -> Result<Policy> {
    let policy: Policy = toml::from_str(text).context("the policy is not a gate policy")?;
    for pattern in policy
        .code
        .iter()
        .chain(&policy.review)
        .chain(&policy.exclude)
    {
        glob::Pattern::new(pattern)
            .with_context(|| format!("the policy's `{pattern}` is not a glob"))?;
    }
    if policy.code.is_empty() {
        bail!("the policy's `code` is empty, so the gate would judge nothing");
    }
    if policy.all_features && !policy.features.is_empty() {
        bail!("the policy sets `features` and `all_features`; set `all_features = false` to build with only some");
    }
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

    /// cargo-mutants' arguments for what the policy says, its own config
    /// file in the repository not read.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec!["--no-config".to_string()];
        for pattern in &self.exclude {
            args.extend(["--exclude".into(), pattern.clone()]);
        }
        for pattern in &self.exclude_re {
            args.extend(["--exclude-re".into(), pattern.clone()]);
        }
        if self.all_features {
            args.push("--all-features".into());
        } else if !self.features.is_empty() {
            args.extend(["--features".into(), self.features.join(",")]);
        }
        if self.cap_lints {
            args.push("--cap-lints=true".into());
        }
        if let Some(secs) = self.timeout_secs {
            args.extend(["--timeout".into(), secs.to_string()]);
        }
        if let Some(secs) = self.build_timeout_secs {
            args.extend(["--build-timeout".into(), secs.to_string()]);
        }
        args
    }
}

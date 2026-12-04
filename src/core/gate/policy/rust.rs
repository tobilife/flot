//! The policy's `[rust]` table: which files are Rust code, and how
//! cargo-mutants builds and tests their mutants.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rust {
    /// The files that are Rust code: a change to one is proved by the
    /// mutants cargo-mutants makes of it, or unproven.
    pub code: Vec<String>,
    /// Mutants the policy leaves untested, as cargo-mutants'
    /// `--exclude-re`.
    pub exclude_re: Vec<String>,
    /// Build with every feature, so code behind one is built and tested.
    pub all_features: bool,
    /// The features to build with, when not all.
    pub features: Vec<String>,
    /// Let a mutant that only warns build, as `--cap-lints=true`.
    pub cap_lints: bool,
    /// The seconds each mutant's tests may take; else five times what they
    /// took unmutated, at least 20.
    pub timeout_secs: Option<u64>,
    /// The seconds each mutant may take to build.
    pub build_timeout_secs: Option<u64>,
    /// What cargo-mutants passes on to `cargo test`, after `--`.
    pub test_args: Vec<String>,
    /// Build every mutant at once, as schemata, and test each on the tests
    /// that reach it first, leaving to cargo-mutants each no test caught so.
    pub schemata: bool,
    /// cargo-mutants runs each mutant's tests with cargo-nextest, as
    /// `--test-tool=nextest`, each test in a process of its own.
    pub nextest: bool,
}

impl Default for Rust {
    fn default() -> Self {
        Rust {
            code: vec!["**/*.rs".into()],
            exclude_re: Vec::new(),
            all_features: true,
            features: Vec::new(),
            cap_lints: true,
            timeout_secs: None,
            build_timeout_secs: None,
            test_args: Vec::new(),
            schemata: true,
            nextest: false,
        }
    }
}

/// The keys of the `[rust]` table.
pub(super) const KEYS: [&str; 10] = [
    "code",
    "exclude_re",
    "all_features",
    "features",
    "cap_lints",
    "timeout_secs",
    "build_timeout_secs",
    "test_args",
    "schemata",
    "nextest",
];

/// Rust's build files: a change to one changes what is built or how.
pub(super) fn review() -> Vec<String> {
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

impl Rust {
    /// Refused when its settings cannot hold together.
    pub(super) fn check(&self) -> Result<()> {
        if self.code.is_empty() {
            bail!("the policy's `rust.code` is empty, so the gate would judge no Rust");
        }
        if self.all_features && !self.features.is_empty() {
            bail!("the policy sets `rust.features` and `rust.all_features`; set `all_features = false` to build with only some");
        }
        Ok(())
    }

    /// cargo-mutants' arguments, leaving out the files `exclude` names.
    pub(super) fn args(&self, exclude: &[String]) -> Vec<String> {
        let mut args = vec!["--no-config".to_string()];
        for pattern in exclude {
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
        if self.nextest {
            args.push("--test-tool=nextest".into());
        }
        args
    }
}

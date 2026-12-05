//! The policy's `[java]` table: which files are Java code, and how the gate
//! runs PIT on its Maven project.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Java {
    /// The files that are Java code: a change to one is proved by the
    /// mutants PIT makes of it, or unproven.
    pub code: Vec<String>,
    /// The command that runs Maven in the project's directory of a
    /// checkout of HEAD outside the work tree, as `./mvnw`.
    pub maven: String,
    /// The version of PIT's Maven plugin the gate runs.
    pub pitest: String,
    /// The version of PIT's JUnit 5 plugin it runs the tests with.
    pub junit5: String,
}

impl Default for Java {
    fn default() -> Self {
        Java {
            code: vec!["**/*.java".into()],
            maven: "mvn".into(),
            pitest: "1.30.2".into(),
            junit5: "1.2.3".into(),
        }
    }
}

/// Java's build files: a change to one changes what is built or tested,
/// or how.
pub(super) fn review() -> Vec<String> {
    [
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "settings.gradle",
        "settings.gradle.kts",
        "gradle.properties",
    ]
    .iter()
    .flat_map(|name| [name.to_string(), format!("**/{name}")])
    .chain(
        [
            ".mvn/**",
            "**/.mvn/**",
            "mvnw",
            "mvnw.cmd",
            "gradle/**",
            "gradlew",
            "gradlew.bat",
        ]
        .map(String::from),
    )
    .collect()
}

/// Whether `version` is one Maven reads as a version, and the gate can
/// write into the project's POM as it is.
fn plain(version: &str) -> bool {
    !version.is_empty()
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

impl Java {
    /// Refused when its settings cannot hold together.
    pub(super) fn check(&self) -> Result<()> {
        if self.maven.trim().is_empty() {
            bail!("the policy's `java.maven` is a command");
        }
        if !plain(&self.pitest) || !plain(&self.junit5) {
            bail!("the policy's `java.pitest` and `java.junit5` are each a version, as `1.30.2`");
        }
        Ok(())
    }
}

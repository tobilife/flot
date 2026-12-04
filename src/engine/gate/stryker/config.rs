//! StrykerJS's test runner and configuration, as the gate chooses them.

use std::path::Path;

use serde_json::{json, Value};

use crate::core::gate::Policy;

use super::Stryker;

/// The test runner StrykerJS uses: the policy's, or the one whose plugin
/// the nearest of `packages` that names one names, or `command`, which
/// runs `npm test`.
pub fn runner(policy: &Policy, packages: &[Value]) -> String {
    if let Some(runner) = &policy.js.runner {
        return runner.clone();
    }
    let named = |package: &Value, name: &str| {
        ["devDependencies", "dependencies"]
            .iter()
            .any(|key| package[key].get(name).is_some())
    };
    packages
        .iter()
        .find_map(|package| {
            [
                "vitest", "jest", "mocha", "karma", "jasmine", "tap", "cucumber",
            ]
            .into_iter()
            .find(|runner| named(package, &format!("@stryker-mutator/{runner}-runner")))
        })
        .unwrap_or("command")
        .to_string()
}

/// StrykerJS's configuration for `stryker`, testing with `runner`: only
/// the changed lines mutated, its report written to `report` and each
/// event as it comes to `events`, both outside the checkout.
pub fn config(stryker: &Stryker, runner: &str, report: &Path, events: &Path) -> Value {
    let mutate: Vec<String> = stryker
        .ranges
        .iter()
        .flat_map(|(file, runs)| runs.iter().map(move |(a, b)| format!("{file}:{a}-{b}")))
        .collect();
    let mut config = json!({
        "mutate": mutate,
        "testRunner": runner,
        // The events, each written as it comes, tell what was tested when
        // the budget stops StrykerJS before its report.
        "reporters": ["json", "event-recorder"],
        "jsonReporter": { "fileName": report },
        "eventReporter": { "baseDir": events },
        // The checkout is the gate's own, so mutated in place: no copy of
        // it, and no tsconfig rewritten through TypeScript's API, which
        // TypeScript 7 no longer has.
        "inPlace": true,
        "tempDirName": ".stryker-tmp",
        "cleanTempDir": "always",
        "incremental": false,
        "concurrency": stryker.jobs,
        "checkers": [],
        "coverageAnalysis": "perTest",
        "logLevel": "info",
    });
    if let Some(ms) = stryker.policy.js.timeout_ms {
        config["timeoutMS"] = ms.into();
    }
    config
}

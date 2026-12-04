//! StrykerJS's runner and configuration, as the gate chooses them.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use crate::core::gate::parse_policy;

use super::{config, runner, Stryker};

#[test]
fn the_runner_is_the_policys_or_the_one_whose_plugin_the_package_names() {
    let policy = parse_policy("").unwrap();
    let package = json!({"devDependencies": {"@stryker-mutator/jest-runner": "9"}});
    assert_eq!(runner(&policy, &package), "jest");
    let package = json!({"dependencies": {"@stryker-mutator/vitest-runner": "9"}});
    assert_eq!(runner(&policy, &package), "vitest");
    assert_eq!(
        runner(&policy, &json!({"devDependencies": {"vitest": "3"}})),
        "command"
    );
    assert_eq!(runner(&policy, &serde_json::Value::Null), "command");
    let named = parse_policy("[js]\nrunner = \"mocha\"").unwrap();
    assert_eq!(runner(&named, &package), "mocha");
}

#[test]
fn the_configuration_mutates_the_changed_lines_and_reports_outside() {
    let policy = parse_policy("[js]\ntimeout_ms = 900").unwrap();
    let ranges = BTreeMap::from([
        ("src/a.ts".to_string(), vec![(2, 3), (9, 9)]),
        ("web/b.js".to_string(), vec![(1, 1)]),
    ]);
    let stryker = Stryker {
        policy: &policy,
        ranges: &ranges,
        out: Path::new("/out"),
        jobs: 3,
        timeout: std::time::Duration::from_secs(9),
        stop: &Default::default(),
        tell: &|_| {},
    };
    let config = config(&stryker, "vitest");
    assert_eq!(
        config["mutate"],
        json!(["src/a.ts:2-3", "src/a.ts:9-9", "web/b.js:1-1"])
    );
    assert_eq!(config["testRunner"], "vitest");
    assert_eq!(config["reporters"], json!(["json"]));
    assert_eq!(
        config["jsonReporter"]["fileName"],
        json!(Path::new("/out").join("stryker-report.json"))
    );
    assert_eq!(
        (config["concurrency"].clone(), config["timeoutMS"].clone()),
        (json!(3), json!(900))
    );
    assert_eq!(config["incremental"], false);
    let default = parse_policy("").unwrap();
    let stryker = Stryker {
        policy: &default,
        ..stryker
    };
    assert!(config_of(&stryker).get("timeoutMS").is_none());
}

fn config_of(stryker: &Stryker) -> serde_json::Value {
    config(stryker, "command")
}

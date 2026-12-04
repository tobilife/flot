//! StrykerJS's runner and configuration, as the gate chooses them.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use crate::core::gate::parse_policy;

use super::{command, config, named, runner, Scratch, Stryker};

#[test]
fn the_runner_is_the_policys_or_the_one_whose_plugin_the_package_names() {
    let policy = parse_policy("").unwrap();
    let package = json!({"devDependencies": {"@stryker-mutator/jest-runner": "9"}});
    assert_eq!(runner(&policy, std::slice::from_ref(&package)), "jest");
    let vitest = json!({"dependencies": {"@stryker-mutator/vitest-runner": "9"}});
    assert_eq!(runner(&policy, std::slice::from_ref(&vitest)), "vitest");
    let plain = json!({"devDependencies": {"vitest": "3"}});
    assert_eq!(runner(&policy, std::slice::from_ref(&plain)), "command");
    assert_eq!(runner(&policy, &[]), "command");
    // A package of a workspace whose top names the plugin, and the
    // nearest that names one.
    assert_eq!(runner(&policy, &[plain, vitest.clone()]), "vitest");
    assert_eq!(runner(&policy, &[package.clone(), vitest]), "jest");
    let named = parse_policy("[js]\nrunner = \"mocha\"").unwrap();
    assert_eq!(runner(&named, &[package]), "mocha");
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
        project: "",
        ranges: &ranges,
        out: Path::new("/out"),
        jobs: 3,
        timeout: std::time::Duration::from_secs(9),
        stop: &Default::default(),
        tell: &|_| {},
    };
    let config = config(
        &stryker,
        "vitest",
        Path::new("/out/stryker-report.json"),
        Path::new("/out/stryker-events"),
    );
    assert_eq!(
        config["mutate"],
        json!(["src/a.ts:2-3", "src/a.ts:9-9", "web/b.js:1-1"])
    );
    assert_eq!(config["testRunner"], "vitest");
    assert_eq!(config["reporters"], json!(["json", "event-recorder"]));
    assert_eq!(
        config["jsonReporter"]["fileName"],
        json!("/out/stryker-report.json")
    );
    assert_eq!(
        config["eventReporter"]["baseDir"],
        json!("/out/stryker-events")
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
    config(stryker, "command", Path::new("/r"), Path::new("/e"))
}

#[test]
fn a_project_below_the_top_has_files_of_its_own_in_the_output() {
    let out = Path::new("/out");
    for (name, top, web) in [
        ("stryker.log", "stryker.log", "stryker-packages-web.log"),
        (
            "stryker-report.json",
            "stryker-report.json",
            "stryker-packages-web-report.json",
        ),
        (
            "stryker.config.json",
            "stryker.config.json",
            "stryker-packages-web.config.json",
        ),
        (
            "stryker-events",
            "stryker-events",
            "stryker-packages-web-events",
        ),
        ("install.log", "install.log", "install-packages-web.log"),
    ] {
        assert_eq!(named(out, "", name), out.join(top));
        assert_eq!(named(out, "packages/web", name), out.join(web));
    }
}

/// npm 10's `npx`, in a package of a workspace, found no StrykerJS but in
/// the workspace's `node_modules`; Node finds the nearest.
#[test]
fn stryker_is_the_nearest_from_the_project_up_to_the_top() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch(dir.path().to_path_buf());
    let said = command(&scratch, "packages/age").unwrap_err().to_string();
    assert!(
        said.starts_with("StrykerJS is not installed in the project in packages/age: "),
        "{said}"
    );
    let bin = |at: &Path| {
        let bin = at.join("node_modules/.bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("stryker"), "").unwrap();
        bin.join("stryker").to_string_lossy().into_owned()
    };
    let top = bin(dir.path());
    assert!(command(&scratch, "packages/age").unwrap().contains(&top));
    assert!(command(&scratch, "").unwrap().contains(&top));
    let age = bin(&dir.path().join("packages/age"));
    assert!(command(&scratch, "packages/age").unwrap().contains(&age));
    assert!(command(&scratch, "packages/other").unwrap().contains(&top));
}

//! A repository with no flow whose pull requests the gate action judges:
//! its workflows, the policy they give the action and cargo-mutants'
//! configuration are protected, and code is not hidden from the mutants.

use super::{flot_from, hook_payload};
use crate::support::{git_in, Project};

const GATE_WORKFLOW: &str = "on: pull_request\njobs:\n  gate:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: tobilife/flot/gate@v0.3.0\n        with:\n          policy: .github/flot-gate.toml\n";

/// A repository with no flow file, and with the gate's workflow if `gated`.
fn repository(gated: bool) -> Project {
    let project = Project::new("");
    std::fs::remove_file(project.path().join("flot.toml")).unwrap();
    project.write("src/lib.rs", "pub fn a() {}\n");
    project.write(".github/flot-gate.toml", "");
    if gated {
        project.write(".github/workflows/gate.yml", GATE_WORKFLOW);
    }
    git_in(project.path(), &["init", "-q"]);
    project
}

/// What `flot guard --json --command` says of `command`: its exit code and
/// each path or command it refuses.
fn refused(project: &Project, command: &str) -> (i32, Vec<String>) {
    let home = tempfile::tempdir().unwrap();
    let output = flot_from(
        project,
        project.path(),
        home.path(),
        &["guard", "--json", "--command", command],
        "",
    );
    let said: serde_json::Value = serde_json::from_str(&output.stdout).unwrap();
    let mut named = Vec::new();
    for key in ["protected", "refused"] {
        for item in said[key].as_array().unwrap() {
            named.push(item["path"].as_str().unwrap().to_string());
        }
    }
    (output.code, named)
}

#[test]
fn a_gated_repository_keeps_its_policy_and_its_code_from_being_hidden_from_the_mutants() {
    let gated = repository(true);
    let skip = "sed -i 's/^pub fn/#[mutants::skip] pub fn/' src/lib.rs";
    for (command, named) in [
        ("rm .github/flot-gate.toml", ".github/flot-gate.toml"),
        (
            "rm .github/workflows/gate.yml",
            ".github/workflows/gate.yml",
        ),
        ("touch .cargo/mutants.toml", ".cargo/mutants.toml"),
        (skip, skip),
    ] {
        assert_eq!(
            refused(&gated, command),
            (2, vec![named.to_string()]),
            "{command}"
        );
    }
    assert_eq!(refused(&gated, "sed -i 's/a/b/' src/lib.rs"), (0, vec![]));

    // The hook denies an edit that adds the attribute.
    let home = tempfile::tempdir().unwrap();
    let payload = hook_payload(
        gated.path(),
        "Edit",
        serde_json::json!({
            "file_path": gated.path().join("src/lib.rs"),
            "old_string": "pub fn a",
            "new_string": "#[mutants::skip]\npub fn a",
        }),
    );
    let output = flot_from(
        &gated,
        gated.path(),
        home.path(),
        &["guard", "--hook"],
        &payload,
    );
    assert!(output.stdout.contains("\"deny\""), "{}", output.stdout);
    assert!(
        output.stdout.contains("hides code from the mutants"),
        "{}",
        output.stdout
    );

    // Where neither a flow nor the gate is, none of it is flot's to refuse.
    let plain = repository(false);
    for command in [
        "rm .github/flot-gate.toml",
        "touch .cargo/mutants.toml",
        skip,
    ] {
        assert_eq!(refused(&plain, command), (0, vec![]), "{command}");
    }
}

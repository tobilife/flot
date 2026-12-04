//! The gate over MCP, with no flow: its verdict, receipt and next step, a
//! receipt checked, and what it could not judge as a tool error.

use std::path::Path;

use serde_json::{json, Value};

use crate::core::gate::Verdict;
use crate::service::Workspace;

use super::super::gate::{next, UNCHECKED};
use super::super::Server;
use super::call;

/// A crate committed on `main` with nothing changed since, with no flow,
/// and a directory outside it.
fn repository() -> (tempfile::TempDir, tempfile::TempDir) {
    let repo = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::create_dir_all(root.join("src/deep")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"asked\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/lib.rs"), "pub fn one() -> u32 {\n    1\n}\n").unwrap();
    std::fs::write(root.join("src/deep/notes.txt"), "kept\n").unwrap();
    std::fs::write(root.join(".gitignore"), "target\n").unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "-A"],
        &["commit", "-q", "-m", "base"],
    ] {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", outside.path().join("no-gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .unwrap();
        assert!(status.success());
    }
    (repo, outside)
}

/// The server in `dir`, where no flow is.
fn server(dir: &Path) -> Server {
    Server::new(Workspace::at(dir, &dir.join("flot.toml")))
}

#[test]
fn the_gate_judges_from_the_top_of_the_work_tree_and_its_receipt_is_checked() {
    let (repo, outside) = repository();
    // Started below the top, as a host may start it.
    let server = server(&repo.path().join("src/deep"));
    let out = outside.path().join("out");
    let gated = call(
        &server,
        "flot_gate",
        json!({ "base": "main", "out": out.to_str().unwrap() }),
    );
    assert_eq!(gated["isError"], false, "{gated}");
    let gated = &gated["structuredContent"];
    assert_eq!(gated["verdict"], "UNPROVEN", "{gated}");
    assert_eq!(gated["receipt"]["verdict"], "UNPROVEN");
    assert_eq!(gated["next"], next(Verdict::Unproven));
    let receipt = out.join("receipt.json");
    assert_eq!(gated["receipt_path"], receipt.to_str().unwrap());
    assert_eq!(gated["out"], out.to_str().unwrap());

    let checked = call(
        &server,
        "flot_gate_verify",
        json!({ "receipt": receipt.to_str().unwrap() }),
    );
    assert_eq!(checked["isError"], false, "{checked}");
    let checked = &checked["structuredContent"];
    assert_eq!(checked["verified"], true, "{checked}");
    assert_eq!(checked["verdict"], "UNPROVEN");
    assert_eq!(checked["signer"], "unsigned");

    let edited = outside.path().join("edited.json");
    let text = std::fs::read_to_string(&receipt).unwrap();
    std::fs::write(&edited, text.replace("UNPROVEN", "PASS")).unwrap();
    let refused = call(
        &server,
        "flot_gate_verify",
        json!({ "receipt": edited.to_str().unwrap() }),
    );
    assert_eq!(refused["isError"], true, "{refused}");
    let refused = &refused["structuredContent"];
    assert_eq!(refused["verified"], false);
    assert_eq!(refused["verdict"], "REFUSED");
    assert!(
        !refused["refusals"].as_array().unwrap().is_empty(),
        "{refused}"
    );
}

#[test]
fn what_the_gate_cannot_judge_is_an_error_it_names_not_a_protocol_error() {
    let erred = |server: &Server, name: &str, arguments: Value| -> String {
        let result = call(server, name, arguments);
        assert_eq!(result["isError"], true, "{result}");
        let said = &result["structuredContent"];
        assert_eq!(said["verdict"], "ERROR", "{said}");
        if name == "flot_gate_verify" {
            // A receipt that could not be checked does not hold, and what
            // to do is about the receipt, not about what is uncommitted.
            assert_eq!(said["verified"], false, "{said}");
            assert_eq!(said["next"], UNCHECKED);
        } else {
            assert_eq!(said.get("verified"), None, "{said}");
            assert_eq!(said["next"], next(Verdict::Error));
        }
        said["error"].as_str().unwrap().to_string()
    };
    let nowhere = tempfile::tempdir().unwrap();
    let said = erred(&server(nowhere.path()), "flot_gate", json!({}));
    assert!(said.contains("not in a git repository"), "{said}");

    let (repo, outside) = repository();
    let server = server(repo.path());
    // A path is from the top of the work tree, not where the server runs.
    let said = erred(&server, "flot_gate", json!({ "policy": "policy.toml" }));
    assert!(said.contains("inside the work tree"), "{said}");
    let said = erred(
        &server,
        "flot_gate_verify",
        json!({ "receipt": "../no-receipt.json" }),
    );
    assert!(said.contains("cannot read the receipt"), "{said}");
    let old = outside.path().join("old-receipt.json");
    std::fs::write(&old, r#"{"schema": "flot-gate-receipt-v1"}"#).unwrap();
    let said = erred(
        &server,
        "flot_gate_verify",
        json!({ "receipt": old.to_str().unwrap() }),
    );
    assert!(said.contains("is not a gate receipt"), "{said}");
    std::fs::write(repo.path().join("loose.rs"), "").unwrap();
    let said = erred(&server, "flot_gate", json!({}));
    assert!(said.contains("loose.rs"), "{said}");
}

#[test]
fn each_verdict_tells_the_agent_what_to_act_on() {
    let pass = next(Verdict::Pass);
    assert!(pass.contains("not say the code is right"), "{pass}");
    let fail = next(Verdict::Fail);
    for named in [
        "`receipt.mutants`",
        "`diff`",
        "call flot_gate again",
        "`#[mutants::skip]`",
    ] {
        assert!(fail.contains(named), "{named}: {fail}");
    }
    assert!(next(Verdict::Unproven).contains("`receipt.reasons`"));
    assert!(next(Verdict::Error).contains("`error`"));
}

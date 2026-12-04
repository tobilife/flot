//! The receipt and the error as `--json` gives them, and what it is
//! refused with.

use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use serde_json::Value;

use crate::core::gate::Verdict;
use crate::core::mutants::Allowed;

use super::super::super::args::{Cli, GateAction};
use super::super::{json, main, text};
use super::gate_args;
use super::said::{envelope, missed};

#[test]
fn every_verdict_and_an_error_put_the_verdict_at_the_top() {
    let failed = envelope(Verdict::Fail, vec![missed("replace a with b", None)]);
    let said = json::gated(&failed, Path::new("/out/receipt.json"));
    let value: Value = serde_json::from_str(&said).unwrap();
    let keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "verdict",
            "out",
            "receipt_path",
            "receipt",
            "digest",
            "signature"
        ]
    );
    assert_eq!(value["verdict"], "FAIL");
    assert_eq!(value["out"], "/out");
    assert_eq!(value["receipt_path"], "/out/receipt.json");
    assert_eq!(
        value["receipt"],
        serde_json::to_value(&failed.receipt).unwrap()
    );
    assert_eq!(value["digest"], failed.digest.as_str());
    assert_eq!(value["signature"], "unsigned");
    assert_eq!(
        json::failed("the work tree holds what HEAD does not", None),
        r#"{"verdict":"ERROR","error":"the work tree holds what HEAD does not"}"#
    );
    // Once the gate took its directory, an error names it as a verdict does.
    let out = Some(Path::new("/out"));
    assert_eq!(
        json::failed("the tests fail unmutated", out),
        r#"{"verdict":"ERROR","error":"the tests fail unmutated","out":"/out"}"#
    );
    assert_eq!(
        text::failed("the tests fail unmutated", out),
        "ERROR  the tests fail unmutated\n\noutput  /out"
    );
    assert_eq!(text::failed("no base", None), "ERROR  no base");
}

#[test]
fn a_key_and_an_allow_entry_are_json_when_asked() {
    assert_eq!(
        json::key(Path::new("/keys/gate.key"), "ed25519:ab"),
        r#"{"path":"/keys/gate.key","public_key":"ed25519:ab"}"#
    );
    let entry = Allowed {
        file: "src/lib.rs".into(),
        mutation: "replace a with b".into(),
        code: "sha256:code".into(),
        reason: "equal".into(),
    };
    assert_eq!(
        json::allowed(&entry),
        r#"{"allow":[{"file":"src/lib.rs","mutation":"replace a with b","code":"sha256:code","reason":"equal"}]}"#
    );
}

#[test]
fn a_report_is_markdown_or_annotations_and_refuses_json() {
    let outside = tempfile::tempdir().unwrap();
    let receipt = outside.path().join("receipt.json");
    let text = serde_json::to_string(&envelope(Verdict::Pass, Vec::new())).unwrap();
    std::fs::write(&receipt, text).unwrap();
    let report = |annotations: bool, json: bool| {
        let action = GateAction::Report {
            receipt: receipt.clone(),
            markdown: !annotations,
            annotations,
        };
        let args = gate_args(&receipt, outside.path(), Some(action));
        main(&args, json, outside.path())
    };
    for annotations in [false, true] {
        assert_eq!(report(annotations, false), ExitCode::SUCCESS);
        assert_eq!(report(annotations, true), ExitCode::from(3));
    }
    let refused = super::super::report(&receipt, true, true).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "--annotations and --json each choose the output; name one"
    );

    // Neither format named: both are offered.
    let parsed = |args: &[&str]| Cli::try_parse_from(["flot", "gate", "report"].iter().chain(args));
    let error = parsed(&["r.json"]).unwrap_err().to_string();
    assert!(error.contains("<--markdown|--annotations>"), "{error}");
    assert!(parsed(&["r.json", "--markdown", "--annotations"]).is_err());
    assert!(parsed(&["r.json", "--annotations"]).is_ok());
}

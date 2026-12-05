//! A `flot gate` receipt as a report: its mutants as the gate found them,
//! and a change it could not prove whole refused.

use serde_json::{json, Value};

use super::*;

/// A receipt of `mutants`, with `unproven` files and `untested` mutants.
fn receipt(verdict: &str, mutants: Value, unproven: Value, untested: Value) -> Vec<u8> {
    let receipt = json!({
        "receipt": {
            "schema": "flot-gate-receipt-v3",
            "tool": "flot 0.6.0",
            "engines": ["cargo-mutants 27.1.0"],
            "base": {"rev": "main", "commit": "a", "merge_base": "a"},
            "head": {"commit": "b", "tree": "c"},
            "diff_digest": "sha256:d",
            "policy_digest": "sha256:e",
            "verdict": verdict,
            "reasons": [],
            "mutants": mutants,
            "timed_out": [],
            "unviable": [],
            "untested": untested,
            "budget_secs": 1100,
            "scope": {
                "judged": ["src/lib.rs"],
                "unproven": unproven,
                "deleted": [],
                "left_out": [],
                "excluded": [],
                "other": []
            },
            "jobs": 2,
            "duration_ms": 1000
        },
        "digest": "sha256:f",
        "signature": "unsigned"
    });
    serde_json::to_vec(&receipt).unwrap()
}

fn mutant(line: u32, mutation: &str, result: &str) -> Value {
    json!({
        "file": "src/lib.rs",
        "line": line,
        "mutation": mutation,
        "language": "rust",
        "code": format!("sha256:{line}"),
        "result": result
    })
}

fn read(report: &[u8]) -> Result<Report> {
    read_report(
        report,
        None,
        &|_| None,
        &|_| None,
        std::path::Path::new("."),
    )
}

#[test]
fn a_receipt_reports_each_mutant_as_the_gate_found_it() {
    let mutants = json!([
        mutant(1, "replace + with - in add", "caught"),
        mutant(2, "replace add -> u32 with 1", "missed"),
        mutant(3, "replace * with / in triple", "unviable"),
        mutant(4, "replace < with <= in loop", "timeout"),
        mutant(5, "replace grow -> Vec<u8> with vec![]", "out_of_memory"),
    ]);
    let report = read(&receipt("FAIL", mutants, json!([]), json!([]))).unwrap();
    let survivor = |line: u32, mutation: &str| Survivor {
        file: "src/lib.rs".into(),
        mutation: mutation.into(),
        code: format!("sha256:{line}"),
        line,
    };
    assert_eq!(
        report,
        Report {
            caught: 1,
            untested: 1,
            survived: vec![survivor(2, "replace add -> u32 with 1")],
            timed_out: vec![survivor(4, "replace < with <= in loop")],
            out_of_memory: vec![survivor(5, "replace grow -> Vec<u8> with vec![]")],
            left_out: None,
        }
    );
    let none = read(&receipt("UNPROVEN", json!([]), json!([]), json!([]))).unwrap();
    assert_eq!((none.caught, none.untested, none.survived.len()), (0, 0, 0));
}

#[test]
fn a_receipt_that_proved_not_all_of_the_change_is_refused_saying_why() {
    let unproven = json!([{"path": "src/macos.rs", "reason": "it is not built here"}]);
    let missed = json!([mutant(2, "replace add -> u32 with 1", "missed")]);
    let error = format!(
        "{:#}",
        read(&receipt("FAIL", missed, unproven.clone(), json!([]))).unwrap_err()
    );
    assert_eq!(
        error,
        "flot gate proved not all of the change: src/macos.rs: it is not built here; and no test catches src/lib.rs:2: replace add -> u32 with 1"
    );

    let caught = json!([mutant(1, "replace + with - in add", "caught")]);
    for (untested, said) in [
        (
            json!(["src/lib.rs:3: replace * with / in triple"]),
            "1 mutant its budget left untested",
        ),
        (
            json!([
                "src/lib.rs:3: replace * with / in triple",
                "src/lib.rs:4: replace < with > in loop"
            ]),
            "2 mutants its budget left untested",
        ),
    ] {
        let error = format!(
            "{:#}",
            read(&receipt("UNPROVEN", caught.clone(), json!([]), untested)).unwrap_err()
        );
        assert_eq!(
            error,
            format!("flot gate proved not all of the change: {said}")
        );
    }

    let error = format!(
        "{:#}",
        read(&receipt("UNPROVEN", caught, unproven, json!([]))).unwrap_err()
    );
    assert_eq!(
        error,
        "flot gate proved not all of the change: src/macos.rs: it is not built here"
    );
}

#[test]
fn a_receipt_of_an_error_or_of_another_schema_is_not_read_as_one() {
    let error = format!(
        "{:#}",
        read(&receipt("ERROR", json!([]), json!([]), json!([]))).unwrap_err()
    );
    assert!(error.starts_with("flot gate said ERROR"), "{error}");
    let other = br#"{"receipt": {"schema": "another-receipt"}}"#;
    let error = format!("{:#}", read(other).unwrap_err());
    assert!(error.contains("nor a flot gate receipt"), "{error}");
    let broken = br#"{"receipt": {"schema": "flot-gate-receipt-v3"}}"#;
    let error = format!("{:#}", read(broken).unwrap_err());
    assert!(
        error.starts_with("the flot gate receipt does not read as one"),
        "{error}"
    );
}

#[test]
fn a_change_whose_code_is_only_left_out_names_those_files() {
    let scoped = |scope: [&str; 4], mutants: Value| {
        let mut value: Value =
            serde_json::from_slice(&receipt("UNPROVEN", mutants, json!([]), json!([]))).unwrap();
        for (field, file) in ["judged", "deleted", "excluded", "left_out"]
            .iter()
            .zip(scope)
        {
            value["receipt"]["scope"][field] = match file {
                "" => json!([]),
                file => json!([file]),
            };
        }
        read(&serde_json::to_vec(&value).unwrap()).unwrap().left_out
    };
    let tests = "src/a/tests.rs";
    assert_eq!(
        scoped(["", "", "", tests], json!([])),
        Some(vec![tests.into()])
    );
    // Code judged, deleted or excluded changed too, of which what is left
    // out tells nothing; nor does a change with a mutant made, nor one with
    // nothing left out.
    for scope in [
        ["src/lib.rs", "", "", tests],
        ["", "src/b.rs", "", tests],
        ["", "", "src/c.rs", tests],
        ["", "", "", ""],
    ] {
        assert_eq!(scoped(scope, json!([])), None, "{scope:?}");
    }
    let made = json!([mutant(1, "replace a with b", "unviable")]);
    assert_eq!(scoped(["", "", "", tests], made), None);
}

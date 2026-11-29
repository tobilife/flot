//! A run the workspace changed under since, as `verify`, `show` and
//! `explain` say it.

use super::proofs::{committed, git};
use super::workspace;
use crate::service::audit::Outcome;
use crate::service::explain::{Cause, Kind};
use crate::service::{RunOptions, StaleStep};

fn stale(step_id: &str, reason: &str) -> StaleStep {
    StaleStep {
        step_id: step_id.into(),
        reasons: vec![reason.into()],
    }
}

const FLOW: &str = "[flow]\nname = \"t\"\n\n[[step]]\nid = \"a\"\nrun = \"true\"\ninputs = [\"a.txt\"]\nclaims = [\"it holds\"]\nverify = \"true\"\n\n[[step]]\nid = \"b\"\nrun = \"true\"\nclaims = [\"it holds\"]\nverify = \"true\"\n";

#[test]
fn a_run_the_workspace_changed_under_is_stale_wherever_it_is_read() {
    let (dir, workspace) = workspace(FLOW);
    std::fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    workspace.run(&RunOptions::default()).unwrap();
    assert_eq!(
        workspace.verify("latest", None).unwrap().result(),
        Outcome::Passed
    );
    assert_eq!(workspace.show("latest").unwrap().result, Outcome::Passed);

    std::fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
    let audit = workspace.verify("latest", None).unwrap();
    assert_eq!(audit.result(), Outcome::Stale);
    let reasons: Vec<(&str, &[String])> = audit
        .stale()
        .iter()
        .map(|step| (step.step_id.as_str(), step.reasons.as_slice()))
        .collect();
    assert_eq!(reasons, [("a", &["inputs changed: a.txt".to_string()][..])]);
    let detail = workspace.show("latest").unwrap();
    assert_eq!(detail.result, Outcome::Stale);
    assert_eq!(detail.stale, audit.stale());
    let explanation = workspace.explain("latest", None).unwrap();
    assert_eq!(explanation.result, Outcome::Stale);
    assert_eq!(
        explanation.causes,
        [Cause::new(
            Kind::Stale,
            "the workspace changed since the run, so what it proved is not what is here now: a (inputs changed: a.txt)",
            "flot run",
        )]
    );
    // Of one step, only what changed under it.
    let a = workspace.explain("latest", Some("a")).unwrap();
    assert_eq!(a.causes, explanation.causes);
    let b = workspace.explain("latest", Some("b")).unwrap();
    assert_eq!(b.result, Outcome::Stale);
    assert!(b.causes.is_empty(), "{:?}", b.causes);
}

#[test]
fn a_run_of_another_flow_is_not_held_to_this_one() {
    let (dir, workspace) = workspace(FLOW);
    std::fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    workspace.run(&RunOptions::default()).unwrap();
    std::fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
    std::fs::write(
        dir.path().join("flot.toml"),
        FLOW.replace("name = \"t\"", "name = \"other\""),
    )
    .unwrap();
    let audit = workspace.verify("latest", None).unwrap();
    assert_eq!(audit.result(), Outcome::Passed);
    assert!(audit.stale().is_empty());
}

#[test]
fn a_run_checked_against_a_revision_is_stale_once_the_revision_moves() {
    let flow = "[flow]\nname = \"t\"\nproofs_from = \"main\"\n\n[[step]]\nid = \"before\"\nrun = \"true\"\nclaims = [\"kept.txt is there\"]\nverify = \"test -f kept.txt\"\nfails_before = true\n";
    let (dir, workspace) = committed(flow, &[]);
    std::fs::write(dir.path().join("kept.txt"), "kept\n").unwrap();
    workspace.run(&RunOptions::default()).unwrap();
    assert_eq!(
        workspace.verify("latest", None).unwrap().result(),
        Outcome::Passed
    );

    // The same files, but the revision the proof failed at before is gone.
    git(dir.path(), &["add", "kept.txt"]);
    git(dir.path(), &["commit", "-qm", "kept"]);
    // Held to the revision, the proof differs too, which is worse; that is
    // not all that keeps the run from passing.
    let audit = workspace.verify("latest", None).unwrap();
    assert_eq!(audit.result(), Outcome::Unverified);
    assert!(!audit.only_proofs_differ());
    assert_eq!(
        audit.stale(),
        [stale(
            "before",
            "cached receipt was not checked against this revision before the change; the step runs again"
        )]
    );
}

/// A mutation tester whose one mutant of `app.sh` the proof catches.
const CAUGHT: &str = r#"cat > "$FLOT_MUTANTS_DIR/report.json" <<'EOF'
{"schemaVersion": "1", "thresholds": {"high": 80, "low": 60}, "files": {"app.sh": {"language": "shell",
"source": "echo hello\n", "mutants": [{"id": "1", "mutatorName": "StringLiteral", "replacement": "hell",
"status": "Killed", "location": {"start": {"line": 1, "column": 6}, "end": {"line": 1, "column": 11}}}]}}}
EOF
"#;

#[test]
fn held_files_and_mutants_are_stale_once_the_revision_they_were_proven_at_moves() {
    let flow = r#"
[flow]
name = "t"
proofs_from = "base"

[[step]]
id = "held"
run = "true"
claims = ["app.txt is fixed"]
verify = "sh tests/t.sh"
held = ["tests/**"]

[[step]]
id = "mutated"
run = "true"
claims = ["app.sh says hello"]
verify = "true"
mutants = { run = "sh mutate.sh", report = "report.json" }
"#;
    let (dir, workspace) = committed(
        flow,
        &[
            ("tests/t.sh", "grep -q fixed app.txt\n"),
            ("app.txt", "fixed\n"),
            ("app.sh", "echo hello\n"),
            ("mutate.sh", CAUGHT),
        ],
    );
    let root = dir.path();
    git(root, &["branch", "base"]);
    workspace.run(&RunOptions::default()).unwrap();
    let audit = workspace.verify("latest", None).unwrap();
    assert!(audit.stale().is_empty(), "{:?}", audit.stale());

    // The revision moves on, with other tests; the tree here is as it was.
    git(root, &["checkout", "-q", "-b", "moved"]);
    std::fs::write(root.join("tests/t.sh"), "grep -q fixed app.txt # moved\n").unwrap();
    git(root, &["commit", "-qam", "moved"]);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["branch", "-f", "base", "moved"]);
    assert_eq!(
        workspace.verify("latest", None).unwrap().stale(),
        [
            stale(
                "held",
                "cached receipt was not proven with the held files as this revision has them; the step runs again"
            ),
            stale(
                "mutated",
                "cached receipt was not tested against mutants with this revision; the step runs again"
            )
        ]
    );
}

#[test]
fn show_reads_a_run_whose_revision_is_not_here_and_leaves_only_those_checks_out() {
    let flow = "[flow]\nname = \"t\"\nproofs_from = \"main\"\n\n[[step]]\nid = \"before\"\nrun = \"true\"\ninputs = [\"kept.txt\"]\nclaims = [\"kept.txt is there\"]\nverify = \"test -f kept.txt\"\nfails_before = true\n";
    let (dir, workspace) = committed(flow, &[]);
    std::fs::write(dir.path().join("kept.txt"), "kept\n").unwrap();
    workspace.run(&RunOptions::default()).unwrap();
    // As a CI checkout that did not fetch the revision proofs are held to.
    git(dir.path(), &["branch", "-m", "main", "work"]);
    assert!(workspace.verify("latest", None).is_err());
    let detail = workspace.show("latest").unwrap();
    assert_eq!(detail.result, Outcome::Passed);
    assert!(detail.stale.is_empty(), "{:?}", detail.stale);
    std::fs::write(dir.path().join("kept.txt"), "changed\n").unwrap();
    assert_eq!(
        workspace.show("latest").unwrap().stale,
        [stale("before", "inputs changed: kept.txt")]
    );
}

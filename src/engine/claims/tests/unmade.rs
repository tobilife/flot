//! Tests of a mutation run that made no mutant: a change with no source
//! among the files the step reads, or whose code the report tells changed
//! only where no mutant can be made, leaves its claims standing, named so;
//! another change to source that made none still proves nothing.

use crate::core::receipt::{ClaimStatus, StepStatus};

use super::super::{hold_mutants, settle, Judged, Mutation, Proof, ProofOutcome};
use super::{proof, statuses, step};

#[test]
fn no_mutant_of_a_change_to_no_source_leaves_the_claims_standing() {
    let step = step("claims = [\"x\"]\nverify = \"true\"");
    let verified = || {
        settle(
            &step,
            StepStatus::Ok,
            false,
            ProofOutcome::Ran(proof(Some(0), false)),
            &mut Vec::new(),
        )
    };
    let ran = |untested: u32, read: Option<&[&str]>| Mutation::Ran {
        command: "m".into(),
        commit: Some("0123456789abcdef".into()),
        run: Proof {
            exit_code: Some(0),
            timed_out: false,
            output_digest: "sha256:mutants".into(),
        },
        report_digest: Some("sha256:report".into()),
        judged: Ok(Box::new(Judged {
            untested,
            ..Judged::default()
        })),
        changed: vec![],
        read: read.map(|read| read.iter().map(|path| path.to_string()).collect()),
    };
    let release: &[&str] = &["Cargo.toml", "Cargo.lock", "README.md", "plugin.json"];
    let mut limitations = Vec::new();
    let held = hold_mutants(
        "s",
        verified(),
        ran(0, Some(release)),
        false,
        &mut limitations,
    );
    assert_eq!(statuses(&held), vec![ClaimStatus::Verified]);
    assert_eq!(
        limitations,
        ["no mutant was made: of the files the step reads, only Cargo.toml, Cargo.lock, README.md and 1 more changed since 0123456789ab, none of them source code, so its claims stand on the proof alone"]
    );
    let record = held[0].mutants.as_ref().unwrap();
    assert!(!record.unchanged && record.caught == 0 && record.exit_code == Some(0));
    // Three are all named, with none more.
    let mut limitations = Vec::new();
    let three: &[&str] = &["Cargo.toml", "Cargo.lock", "README.md"];
    hold_mutants(
        "s",
        verified(),
        ran(0, Some(three)),
        false,
        &mut limitations,
    );
    assert_eq!(
        limitations,
        ["no mutant was made: of the files the step reads, only Cargo.toml, Cargo.lock, README.md changed since 0123456789ab, none of them source code, so its claims stand on the proof alone"]
    );

    // Source among them, mutants made that did not build, or nothing known
    // of what changed: nothing shows the tests catch the change.
    for mutation in [
        ran(0, Some(&["Cargo.toml", "src/lib.rs"])),
        ran(0, Some(&["web/app.ts"])),
        ran(2, Some(&["Cargo.toml"])),
        ran(0, None),
        ran(0, Some(&[])),
    ] {
        let mut limitations = Vec::new();
        let held = hold_mutants("s", verified(), mutation, false, &mut limitations);
        assert_eq!(statuses(&held), vec![ClaimStatus::Unverified]);
        assert!(
            limitations[0].ends_with("claims stay unverified"),
            "{limitations:?}"
        );
    }
}

#[test]
fn no_mutant_of_code_the_report_left_out_leaves_the_claims_standing() {
    let step = step("claims = [\"x\"]\nverify = \"true\"");
    let ran = |untested: u32, left_out: &[&str]| Mutation::Ran {
        command: "m".into(),
        commit: Some("0123456789abcdef".into()),
        run: Proof {
            exit_code: Some(0),
            timed_out: false,
            output_digest: "sha256:mutants".into(),
        },
        report_digest: Some("sha256:report".into()),
        judged: Ok(Box::new(Judged {
            untested,
            left_out: Some(left_out.iter().map(|path| path.to_string()).collect()),
            ..Judged::default()
        })),
        changed: vec![],
        read: Some(vec!["src/a/tests.rs".into(), "src/b.rs".into()]),
    };
    let hold = |mutation| {
        let verified = settle(
            &step,
            StepStatus::Ok,
            false,
            ProofOutcome::Ran(proof(Some(0), false)),
            &mut Vec::new(),
        );
        let mut limitations = Vec::new();
        let held = hold_mutants("s", verified, mutation, false, &mut limitations);
        (statuses(&held), limitations)
    };
    let (held, limitations) = hold(ran(0, &["src/a/tests.rs", "src/b.rs"]));
    assert_eq!(held, vec![ClaimStatus::Verified]);
    assert_eq!(
        limitations,
        ["no mutant was made: the code that changed since 0123456789ab (src/a/tests.rs, src/b.rs) changed only in moved lines, comments, layout or tests, so its claims stand on the proof alone"]
    );
    // Mutants made, though none built: they show nothing.
    let (held, _) = hold(ran(2, &["src/a/tests.rs"]));
    assert_eq!(held, vec![ClaimStatus::Unverified]);
}

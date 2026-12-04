//! What a reader is told of a verdict: where the change left the base,
//! where the output is, and what to do on a FAIL.

use std::path::Path;

use crate::core::gate::{Base, Envelope, Head, Language, Mutant, Receipt, Scope, Verdict, SCHEMA};
use crate::core::mutants::Tested;

use super::super::text;

/// A receipt of `verdict` on `mutants`, of a change that left `main` at
/// `aaaa…`, main having moved on to `bbbb…` since.
pub(super) fn envelope(verdict: Verdict, mutants: Vec<Mutant>) -> Envelope {
    Receipt {
        schema: SCHEMA.into(),
        tool: "flot 0.0.0".into(),
        engines: vec!["cargo-mutants 27.1.0".into()],
        base: Base {
            rev: "main".into(),
            commit: "b".repeat(40),
            merge_base: "a".repeat(40),
        },
        head: Head {
            commit: "c".repeat(40),
            tree: "d".repeat(40),
        },
        diff_digest: "sha256:diff".into(),
        policy_digest: "sha256:policy".into(),
        verdict,
        reasons: Vec::new(),
        mutants,
        timed_out: Vec::new(),
        unviable: Vec::new(),
        untested: Vec::new(),
        budget_secs: 3600,
        scope: Scope::default(),
        jobs: 1,
        duration_ms: 1,
    }
    .unsigned()
}

/// A mutant of line 3 of `src/lib.rs` no test caught.
pub(super) fn missed(mutation: &str, allowed: Option<&str>) -> Mutant {
    Mutant {
        file: "src/lib.rs".into(),
        line: 3,
        mutation: mutation.into(),
        language: Language::Rust,
        code: "sha256:code".into(),
        result: Tested::Missed,
        diff: Some("-    a\n+    b\n".into()),
        allowed: allowed.map(String::from),
    }
}

#[test]
fn the_header_names_where_head_left_the_base_not_where_the_base_is_now() {
    let said = text::gated(
        &envelope(Verdict::Pass, Vec::new()),
        Path::new("/out/receipt.json"),
    );
    assert_eq!(
        said.lines().next().unwrap(),
        "PASS  0 mutants  (HEAD cccccccccccc since it left main at aaaaaaaaaaaa)"
    );
    assert_eq!(
        said.lines().last().unwrap(),
        "receipt  /out/receipt.json  (unsigned)"
    );
    assert!(said.contains("\n\noutput  /out\nreceipt  "), "{said}");
}

#[test]
fn a_fail_says_what_to_do_next_and_how_a_person_allows_a_mutant() {
    let mutants = vec![
        missed("replace a with b", Some("equal")),
        missed("replace name -> &'static str with \"\"", None),
        missed("replace c with d", None),
    ];
    let failed = envelope(Verdict::Fail, mutants.clone());
    let next = |path: &str| {
        let said = text::gated(&failed, Path::new(path));
        let lines: Vec<String> = said.lines().map(String::from).collect();
        assert_eq!(
            lines[lines.len() - 2],
            "next  write or tighten a test that fails on each mutation above and passes on the code as committed, and commit it",
            "{said}"
        );
        lines[lines.len() - 1].clone()
    };
    // The first mutant the policy does not allow, each word quoted for a
    // shell where it needs to be.
    assert_eq!(
        next("/my out/receipt.json"),
        r#"      a mutant no test can tell apart from the code is a person's to allow: flot gate allow '/my out/receipt.json' 'src/lib.rs:3: replace name -> &'\''static str with ""' --reason '…'"#
    );
    assert!(next("/out/receipt.json")
        .contains(": flot gate allow /out/receipt.json 'src/lib.rs:3: replace name"));
    // Nothing to do next on another verdict.
    for verdict in [Verdict::Pass, Verdict::Unproven] {
        let said = text::gated(
            &envelope(verdict, mutants.clone()),
            Path::new("/out/receipt.json"),
        );
        assert!(!said.contains("next  "), "{said}");
    }
}

#[test]
fn an_unproven_the_budget_cut_short_says_to_give_it_more() {
    let mut cut = envelope(Verdict::Unproven, Vec::new());
    cut.receipt.untested = vec!["src/lib.rs:3: replace a with b".into(); 2];
    let said = text::gated(&cut, Path::new("/out/receipt.json"));
    assert_eq!(
        said.lines().last().unwrap(),
        "next  the receipt lists the 2 mutants untested; raise the policy's `budget_secs` so the gate can test them all"
    );
    // A FAIL is still to be caught first.
    cut.receipt.verdict = Verdict::Fail;
    let said = text::gated(&cut, Path::new("/out/receipt.json"));
    assert!(!said.contains("budget_secs"), "{said}");
}

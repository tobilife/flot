//! A receipt as a pull request comment and as workflow commands, and a
//! policy's allow entry.

use std::process::ExitCode;

use crate::core::gate::{Envelope, Language, Mutant, Unproven, Verdict};
use crate::core::mutants::Tested;

use super::super::super::args::GateAction;
use super::super::allow;
use super::super::main;
use super::super::report::{annotations, markdown};
use super::{gate_args, repository};

/// A receipt the gate wrote, then given a missed mutant, one that timed
/// out, one caught, one the policy allows, one that did not build, one PIT
/// missed, which has no diff, and a file unproven, with names that need
/// escaping.
pub(super) fn receipt() -> (Envelope, tempfile::TempDir, tempfile::TempDir) {
    let (repo, outside, policy) = repository();
    let out = outside.path().join("out");
    let gated = main(&gate_args(&policy, &out, None), false, repo.path());
    assert_eq!(gated, ExitCode::from(2));
    let path = out.join("receipt.json");
    let mut envelope: Envelope = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mutant = |file: &str, mutation: &str, result, diff: Option<&str>| Mutant {
        file: file.into(),
        line: 7,
        mutation: mutation.into(),
        language: Language::Rust,
        code: "sha256:code".into(),
        result,
        diff: diff.map(String::from),
        allowed: None,
    };
    let receipt = &mut envelope.receipt;
    receipt.verdict = Verdict::Fail;
    receipt.reasons = vec!["1 of 3 mutants no test catches".into()];
    receipt.mutants = vec![
        mutant("src/lib.rs", "replace a with b", Tested::Caught, None),
        mutant(
            "src/a,b:c%.rs",
            "replace `x` -> u8 with 0\n::stop-commands::",
            Tested::Missed,
            Some("--- src/lib.rs\n+++ replace\n@@ -7 +7 @@\n-    x ```\n+    0\n"),
        ),
        mutant(
            "src/lib.rs",
            "`a` += 1 as *=",
            Tested::Timeout,
            Some("-a\n+b\n"),
        ),
        Mutant {
            allowed: Some("equal, either way".into()),
            ..mutant(
                "src/lib.rs",
                "replace > with >= in larger",
                Tested::Missed,
                Some("-a > b\n+a >= b\n"),
            )
        },
        mutant("src/lib.rs", "replace f with g", Tested::Unviable, None),
        Mutant {
            language: Language::Java,
            ..mutant(
                "src/main/java/a/Age.java",
                "changed conditional boundary in Age.isAdult",
                Tested::Missed,
                None,
            )
        },
    ];
    receipt.scope.unproven = vec![Unproven {
        path: "build.rs".into(),
        reason: "a build script, 1%".into(),
    }];
    (envelope, repo, outside)
}

#[test]
fn a_comment_leads_with_its_marker_and_verdict_and_shows_each_mutant_no_test_caught() {
    let (envelope, _repo, _outside) = receipt();
    let said = markdown(&envelope);
    let head = &envelope.receipt.head.commit[..12];
    let expected = format!(
        "<!-- flot-gate -->
### flot gate: **FAIL** · 6 mutants, 1 caught, 2 missed, 1 timed out, 1 unviable, 1 allowed

HEAD `{head}` since it left `main` at `{head}` · unsigned: whoever can write the receipt could have written it

- 1 of 3 mutants no test catches

`src/a,b:c%.rs:7` ``replace `x` -> u8 with 0
::stop-commands::``
````diff
-    x ```
+    0
````
no test catches this mutation

`src/lib.rs:7` `` `a` += 1 as *= ``
```diff
-a
+b
```
its tests timed out, which no test caught

`src/lib.rs:7` `replace > with >= in larger`
```diff
-a > b
+a >= b
```
the policy allows it: equal, either way

`src/main/java/a/Age.java:7` `changed conditional boundary in Age.isAdult`
no test catches this mutation

- unproven `build.rs`: a build script, 1%

This shows the tests catch changes to the changed code, not that the code is right."
    );
    assert_eq!(said, expected);
}

#[test]
fn each_mutant_no_test_caught_is_one_escaped_workflow_command_on_its_line() {
    let (envelope, _repo, _outside) = receipt();
    assert_eq!(
        annotations(&envelope),
        "::error file=src/a%2Cb%3Ac%25.rs,line=7,title=flot gate%3A no test catches this mutation::replace `x` -> u8 with 0%0A::stop-commands::
::error file=src/lib.rs,line=7,title=flot gate%3A its tests timed out%2C which no test caught::`a` += 1 as *=
::notice file=src/lib.rs,line=7,title=flot gate%3A the policy allows it%3A equal%2C either way::replace > with >= in larger
::error file=src/main/java/a/Age.java,line=7,title=flot gate%3A no test catches this mutation::changed conditional boundary in Age.isAdult
::warning file=build.rs,title=flot gate%3A unproven::a build script, 1%25"
    );
}

#[test]
fn a_report_is_of_a_receipt_read_and_an_unreadable_one_is_an_error() {
    let (repo, outside, policy) = repository();
    let out = outside.path().join("out");
    let gated = main(&gate_args(&policy, &out, None), false, repo.path());
    assert_eq!(gated, ExitCode::from(2));
    let report = |receipt: &std::path::Path, annotations: bool| {
        let action = GateAction::Report {
            receipt: receipt.to_path_buf(),
            markdown: !annotations,
            annotations,
        };
        main(&gate_args(&policy, &out, Some(action)), false, repo.path())
    };
    let receipt = out.join("receipt.json");
    assert_eq!(report(&receipt, false), ExitCode::SUCCESS);
    assert_eq!(report(&receipt, true), ExitCode::SUCCESS);
    assert_eq!(
        report(&outside.path().join("none.json"), false),
        ExitCode::from(3)
    );
    assert_eq!(report(&policy, true), ExitCode::from(3));
    // Edited since the gate wrote it, it is not shown as the gate's.
    let text = std::fs::read_to_string(&receipt).unwrap();
    let edited = outside.path().join("edited.json");
    std::fs::write(&edited, text.replacen("\"UNPROVEN\"", "\"PASS\"", 1)).unwrap();
    assert_eq!(report(&edited, false), ExitCode::from(3));
}

#[test]
fn a_comment_names_the_key_that_signed_its_receipt() {
    let (envelope, _repo, _outside) = receipt();
    let signed = envelope.receipt.clone().sign(&[7; 32]);
    let crate::core::gate::Signature::Signed(signature) = &signed.signature else {
        panic!("signed");
    };
    let key = crate::core::attest::fingerprint(&signature.key);
    let said = markdown(&signed);
    let line = said.lines().nth(3).unwrap();
    assert!(line.ends_with(&format!(" · signed by `{key}`")), "{said}");
    assert!(!said.contains("unsigned"), "{said}");
}

#[test]
fn an_allow_entry_names_a_mutant_no_test_caught_and_reads_back_as_a_policy() {
    let (envelope, _repo, _outside) = receipt();
    let named = "src/lib.rs:7: `a` += 1 as *=";
    let entry = allow::entry(&envelope, named, "it only loops longer").unwrap();
    let text = allow::toml(&entry).unwrap();
    assert_eq!(
        text,
        "[[allow]]\nfile = \"src/lib.rs\"\nmutation = \"`a` += 1 as *=\"\ncode = \"sha256:code\"\nreason = \"it only loops longer\"\n"
    );
    let policy = crate::core::gate::parse_policy(&text).unwrap();
    assert_eq!(
        policy.allowed("src/lib.rs", "`a` += 1 as *=", "sha256:code"),
        Some("it only loops longer")
    );
    let refused = |named: &str, reason: &str| {
        format!("{:#}", allow::entry(&envelope, named, reason).unwrap_err())
    };
    assert_eq!(
        refused("src/lib.rs:7: replace a with b", "r"),
        "a test caught `src/lib.rs:7: replace a with b`, or it did not build: there is nothing to allow"
    );
    // An empty reason is the flag's, not an allow list's.
    for reason in ["", " "] {
        assert_eq!(
            refused(named, reason),
            format!("--reason is empty; say why no test can tell `{named}` apart from the code")
        );
    }
}

#[test]
fn a_mutant_the_receipt_does_not_have_is_answered_with_the_nearest_it_has() {
    let (mut envelope, _repo, _outside) = receipt();
    let refused = |envelope: &Envelope, named: &str| {
        format!("{:#}", allow::entry(envelope, named, "r").unwrap_err())
    };
    // One line off, then one letter short: the nearest of the three no
    // test caught, all of them named.
    let standing = "the mutants of it no test caught are `src/a,b:c%.rs:7: replace `x` -> u8 with 0\n::stop-commands::`, `src/lib.rs:7: `a` += 1 as *=`, `src/lib.rs:7: replace > with >= in larger`, `src/main/java/a/Age.java:7: changed conditional boundary in Age.isAdult`";
    assert_eq!(
        refused(&envelope, "src/lib.rs:8: `a` += 1 as *="),
        format!("the receipt has no mutant `src/lib.rs:8: `a` += 1 as *=`; did you mean `src/lib.rs:7: `a` += 1 as *=`? {standing}")
    );
    assert_eq!(
        refused(&envelope, "src/lib.rs:7: replace > with >= in large"),
        format!("the receipt has no mutant `src/lib.rs:7: replace > with >= in large`; did you mean `src/lib.rs:7: replace > with >= in larger`? {standing}")
    );
    // The one there is; then none.
    envelope.receipt.mutants.drain(1..3);
    envelope.receipt.mutants.truncate(3);
    assert_eq!(
        refused(&envelope, "x"),
        "the receipt has no mutant `x`; did you mean `src/lib.rs:7: replace > with >= in larger`, the one mutant of it no test caught?"
    );
    envelope.receipt.mutants.truncate(1);
    assert_eq!(
        refused(&envelope, "x"),
        "the receipt has no mutant `x`, nor any other that no test caught: there is nothing to allow"
    );
}

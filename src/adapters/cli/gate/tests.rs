//! What `flot gate` exits with and tells a reader: a verdict, a receipt
//! checked or refused, a key made, and an error.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::core::gate::{Envelope, Language, Mutant, Unproven, Verdict};
use crate::core::mutants::Tested;
use crate::service::gate::Checked;

use super::super::args::{GateAction, GateArgs};
use super::*;

/// The receipt and the error as `--json` gives them, and what it is
/// refused with.
mod answers;
/// A receipt as a pull request comment and as workflow commands, and a
/// policy's allow entry.
mod report;
/// What a reader is told of a verdict: where the change left the base,
/// where the output is, and what to do on a FAIL.
mod said;

/// A crate committed on `main` with nothing changed since, and a policy
/// outside it.
fn repository() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
    let repo = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"said\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/lib.rs"), "pub fn one() -> u32 {\n    1\n}\n").unwrap();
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
    let policy = outside.path().join("policy.toml");
    std::fs::write(&policy, "jobs = 1\n").unwrap();
    (repo, outside, policy)
}

fn gate_args(policy: &Path, out: &Path, action: Option<GateAction>) -> GateArgs {
    GateArgs {
        base: Some("main".into()),
        policy: Some(policy.to_path_buf()),
        out: Some(out.to_path_buf()),
        key: None,
        shard: None,
        action,
    }
}

/// 0.4.0: a shard's receipt is no verdict on the change, so its run exits
/// 0 once it is written; the shards merged exit as their verdict.
#[test]
fn a_shard_exits_0_and_the_shards_merged_exit_as_their_verdict() {
    let (repo, outside, policy) = repository();
    let out = outside.path().join("shard");
    let mut args = gate_args(&policy, &out, None);
    args.shard = Some("0/1".parse().unwrap());
    assert_eq!(main(&args, false, repo.path()), ExitCode::SUCCESS);
    let merged = outside.path().join("merged");
    let merge = GateAction::Merge {
        receipts: vec![out.join("receipt.json")],
        policy: Some(policy.clone()),
        out: merged.clone(),
        key: None,
        trust: None,
    };
    let args = gate_args(&policy, &out, Some(merge));
    assert_eq!(main(&args, true, repo.path()), ExitCode::from(2));
    // Into a directory that holds the merged receipt already: an ERROR.
    assert_eq!(main(&args, false, repo.path()), ExitCode::from(3));
    let text = std::fs::read_to_string(merged.join("receipt.json")).unwrap();
    assert!(!text.contains("\"shard\""), "{text}");
}

#[test]
fn the_gate_exits_as_its_verdict_and_a_receipt_that_does_not_hold_exits_4() {
    let (repo, outside, policy) = repository();
    let out = outside.path().join("out");
    let gated = main(&gate_args(&policy, &out, None), false, repo.path());
    assert_eq!(gated, ExitCode::from(2));
    let receipt = out.join("receipt.json");
    let verify = |receipt: &Path, json| {
        let action = GateAction::Verify {
            receipt: receipt.to_path_buf(),
            policy: Some(policy.clone()),
            trust: None,
        };
        main(&gate_args(&policy, &out, Some(action)), json, repo.path())
    };
    assert_eq!(verify(&receipt, false), ExitCode::from(2));
    assert_eq!(verify(&receipt, true), ExitCode::from(2));
    let edited = outside.path().join("edited.json");
    let text = std::fs::read_to_string(&receipt).unwrap();
    std::fs::write(&edited, text.replace("UNPROVEN", "PASS")).unwrap();
    assert_eq!(verify(&edited, false), ExitCode::from(4));
    assert_eq!(verify(&edited, true), ExitCode::from(4));

    // A key made once, and refused a second time; an error is an ERROR.
    let key = |path: &Path| {
        let action = GateAction::Key {
            path: path.to_path_buf(),
        };
        main(&gate_args(&policy, &out, Some(action)), false, repo.path())
    };
    let path = outside.path().join("gate.key");
    assert_eq!(key(&path), ExitCode::SUCCESS);
    assert_eq!(key(&path), ExitCode::from(3));
    let missing = outside.path().join("missing.toml");
    let again = outside.path().join("again");
    assert_eq!(
        main(&gate_args(&missing, &again, None), true, repo.path()),
        ExitCode::from(3)
    );
    assert_eq!(
        main(&gate_args(&missing, &again, None), false, repo.path()),
        ExitCode::from(3)
    );

    // What a reader is told.
    let envelope: Envelope = serde_json::from_str(&text).unwrap();
    let said = text::gated(&envelope, &receipt);
    let head = &envelope.receipt.head.commit[..12];
    assert!(
        said.starts_with(&format!("UNPROVEN  0 mutants  (HEAD {head} since it left main at {head})\n  - no code changed since the base\n")),
        "{said}"
    );
    assert!(
        said.ends_with(&format!(
            "\n\noutput  {}\nreceipt  {}  (unsigned)",
            out.display(),
            receipt.display()
        )),
        "{said}"
    );
    let checked = |refusals: Vec<String>, signer: Option<String>| Checked {
        envelope: envelope.clone(),
        signer,
        refusals,
    };
    let key = format!("ed25519:{}", "ab".repeat(32));
    assert_eq!(
        text::verified(&checked(vec![], Some(key.clone())), &receipt),
        format!(
            "VERIFIED  UNPROVEN  {}  signed by ed25519:abababababababab",
            receipt.display()
        )
    );
    assert!(text::verified(&checked(vec![], None), &receipt)
        .ends_with("  unsigned: whoever can write the file could have written it"));
    let refused = checked(vec!["a".into(), "b".into()], None);
    assert_eq!(
        text::verified(&refused, &receipt),
        format!("REFUSED  {}\n  - a\n  - b", receipt.display())
    );
    // Whatever the receipt says, one that does not hold is no PASS.
    assert_eq!(
        json::verified(&refused),
        r#"{"verified":false,"verdict":"REFUSED","signer":"unsigned","refusals":["a","b"]}"#
    );
    assert_eq!(
        json::verified(&checked(vec![], Some(key))),
        format!(
            r#"{{"verified":true,"verdict":"UNPROVEN","signer":"ed25519:{}","refusals":[]}}"#,
            "ab".repeat(32)
        )
    );
}

#[test]
fn a_reader_is_told_each_mutant_no_test_caught_and_each_file_unproven() {
    let (repo, outside, policy) = repository();
    let out = outside.path().join("out");
    assert_eq!(
        main(&gate_args(&policy, &out, None), false, repo.path()),
        ExitCode::from(2)
    );
    let receipt = out.join("receipt.json");
    let mut envelope: Envelope = serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap();
    let mutant = |result, diff: Option<&str>| Mutant {
        file: "src/lib.rs".into(),
        line: 2,
        mutation: "replace one -> u32 with 0".into(),
        language: Language::Rust,
        code: "sha256:code".into(),
        result,
        diff: diff.map(String::from),
        allowed: None,
    };
    let diff = "--- src/lib.rs\n+++ replace one -> u32 with 0\n@@ -1,3 +1,3 @@\n pub fn one() -> u32 {\n-    1\n+    0\n }\n";
    let receipt_of = &mut envelope.receipt;
    receipt_of.verdict = Verdict::Fail;
    receipt_of.reasons = vec!["1 of 5 mutants no test catches".into()];
    receipt_of.mutants = vec![
        mutant(Tested::Caught, None),
        mutant(Tested::Missed, Some(diff)),
        mutant(Tested::Timeout, Some(diff)),
        mutant(Tested::OutOfMemory, Some(diff)),
        mutant(Tested::Unviable, None),
        Mutant {
            allowed: Some("equal".into()),
            ..mutant(Tested::Missed, Some(diff))
        },
    ];
    receipt_of.scope.unproven = vec![Unproven {
        path: "build.rs".into(),
        reason: "why".into(),
    }];
    receipt_of.scope.deleted = vec!["a.rs".into(), "b.rs".into()];
    receipt_of.scope.left_out = vec!["c.rs".into()];
    receipt_of.scope.excluded = vec!["d.rs".into()];
    receipt_of.scope.other = vec!["e.rs".into(), "f.md".into()];
    let said = text::gated(&envelope, &receipt);
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].starts_with(
            "FAIL  6 mutants, 1 caught, 1 missed, 1 timed out, 1 out of memory, 1 unviable, 1 allowed  (HEAD "
        ),
        "{said}"
    );
    let shown = |what: &str| {
        format!("\nsrc/lib.rs:2: replace one -> u32 with 0\n    -    1\n    +    0\n  {what}\n")
    };
    for what in [
        "no test catches this mutation",
        "its tests timed out, which no test caught",
        "its tests ran out of memory, which no test caught",
        "the policy allows it: equal",
    ] {
        assert!(said.contains(&shown(what)), "{said}");
    }
    assert!(said.contains("\n\nunproven  build.rs: why\ndeleted  a.rs, b.rs\nleft out  c.rs\nexcluded  d.rs\nother  e.rs, f.md\n\noutput  "), "{said}");
    for verdict in [
        Verdict::Pass,
        Verdict::Fail,
        Verdict::Unproven,
        Verdict::Error,
    ] {
        assert_eq!(text::word(verdict), serde_json::to_value(verdict).unwrap());
    }
}

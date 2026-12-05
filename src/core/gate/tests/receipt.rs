//! A receipt signed covers every field of it, and one not signed says so.

use crate::core::mutants::Tested;

use super::judging::mutant;
use super::*;

pub(crate) fn receipt() -> Receipt {
    Receipt {
        schema: SCHEMA.into(),
        tool: "flot 0.0.0".into(),
        engines: vec!["cargo-mutants 27.1.0".into()],
        base: Base {
            rev: "main".into(),
            commit: "b".repeat(40),
            merge_base: "b".repeat(40),
        },
        head: Head {
            commit: "c".repeat(40),
            tree: "t".repeat(40),
        },
        diff_digest: "sha256:diff".into(),
        policy_digest: "sha256:policy".into(),
        verdict: Verdict::Pass,
        reasons: vec![],
        mutants: vec![mutant(Tested::Caught)],
        timed_out: vec![],
        unviable: vec![],
        untested: Vec::new(),
        budget_secs: 3600,
        scope: Scope::default(),
        jobs: 1,
        duration_ms: 5,
        shard: None,
        merged_from: Vec::new(),
    }
}

#[test]
fn a_signed_receipt_names_its_signer_until_any_field_of_it_changes() {
    let secret = [7u8; 32];
    let signed = receipt().sign(&secret);
    assert_eq!(
        signed.signer().unwrap(),
        Some(crate::core::attest::public_key_of(&secret).as_str())
    );
    let text = serde_json::to_string(&signed).unwrap();
    let read: Envelope = serde_json::from_str(&text).unwrap();
    assert_eq!(read, signed);

    let edits: [fn(&mut Receipt); 5] = [
        |r| r.verdict = Verdict::Fail,
        |r| r.head.commit = "d".repeat(40),
        |r| r.mutants[0].result = Tested::Missed,
        |r| r.reasons.push("x".into()),
        |r| r.scope.other.push("x".into()),
    ];
    for edit in edits {
        let mut edited = signed.clone();
        edit(&mut edited.receipt);
        let error = edited.signer().unwrap_err();
        assert!(
            error.starts_with("the receipt changed since it was written"),
            "{error}"
        );
    }
    // A digest that follows the edit does not carry the signature with it.
    let mut forged = signed.clone();
    forged.receipt.verdict = Verdict::Fail;
    forged.digest = forged.receipt.digest();
    let error = forged.signer().unwrap_err();
    assert_eq!(error, "its signature: signature does not verify");
}

#[test]
fn a_receipt_not_signed_says_unsigned() {
    let unsigned = receipt().unsigned();
    let value = serde_json::to_value(&unsigned).unwrap();
    assert_eq!(value["signature"], "unsigned");
    assert_eq!(value["receipt"]["verdict"], "PASS");
    assert_eq!(value["receipt"]["mutants"][0]["result"], "caught");
    let read: Envelope = serde_json::from_value(value).unwrap();
    assert_eq!(read.signer(), Ok(None));
    // An edit shows, unless it writes the digest anew: unsigned, anyone
    // who can write the receipt can.
    let mut edited = unsigned.clone();
    edited.receipt.verdict = Verdict::Fail;
    let error = edited.signer().unwrap_err();
    assert!(
        error.starts_with("the receipt changed since it was written: written "),
        "{error}"
    );
    edited.digest = edited.receipt.digest();
    assert_eq!(edited.signer(), Ok(None));
}

#[test]
fn a_receipt_of_another_format_is_not_read() {
    let written = serde_json::to_vec(&receipt().unsigned()).unwrap();
    assert_eq!(Envelope::parse(&written).unwrap(), receipt().unsigned());
    let mut value: serde_json::Value = serde_json::from_slice(&written).unwrap();
    value["receipt"]["schema"] = "flot-gate-receipt-v2".into();
    let error = Envelope::parse(&serde_json::to_vec(&value).unwrap()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "its schema flot-gate-receipt-v2 is not read by this flot, which reads flot-gate-receipt-v3; run the gate again"
    );
    // One that says it is of this format still has to be.
    value["receipt"]["schema"] = SCHEMA.into();
    value["receipt"].as_object_mut().unwrap().remove("engines");
    assert!(Envelope::parse(&serde_json::to_vec(&value).unwrap()).is_err());
    assert!(Envelope::parse(b"{}").is_err());
}

/// The receipt docs/trust.md publishes as a test vector: a FAIL of every
/// kind of mutant, an allowed one among them, and a scope of every kind of
/// file, signed with a secret of 32 bytes of 7.
fn vector() -> Receipt {
    let mutant = |line, mutation: &str, result, diff: Option<&str>, allowed: Option<&str>| Mutant {
        file: "src/lib.rs".into(),
        line,
        mutation: mutation.into(),
        language: Language::Rust,
        code: crate::core::digest::bytes(b"age >= 18"),
        result,
        diff: diff.map(Into::into),
        allowed: allowed.map(Into::into),
    };
    Receipt {
        tool: "flot 0.7.0".into(),
        base: Base {
            rev: "main".into(),
            commit: "230a34d0e8937b3f4e4c2a7a0b1fb2d0f4c1e6a9".into(),
            merge_base: "230a34d0e8937b3f4e4c2a7a0b1fb2d0f4c1e6a9".into(),
        },
        head: Head {
            commit: "c0f66b89390d2e7c5a8f0b1d4e6a9c2b3f5d7e8a".into(),
            tree: "103a7626ed6743af0a7e96ff6a787c8c022728b7".into(),
        },
        diff_digest: crate::core::digest::bytes(b"diff"),
        policy_digest: crate::core::digest::bytes(b""),
        verdict: Verdict::Fail,
        reasons: vec!["1 of 4 mutants no test catches".into()],
        mutants: vec![
            mutant(
                3,
                "replace >= with < in is_adult",
                Tested::Caught,
                None,
                None,
            ),
            mutant(
                3,
                "replace is_adult -> bool with true",
                Tested::Missed,
                Some("-    age >= 18\n+    true\n"),
                None,
            ),
            mutant(
                3,
                "replace >= with > in is_adult",
                Tested::Missed,
                None,
                Some("18 is the same either way here"),
            ),
            mutant(
                3,
                "replace is_adult -> bool with Default::default()",
                Tested::Unviable,
                None,
                None,
            ),
        ],
        unviable: vec!["src/lib.rs:3: replace is_adult -> bool with Default::default()".into()],
        scope: Scope {
            judged: vec!["src/lib.rs".into()],
            unproven: vec![Unproven {
                path: "build.rs".into(),
                reason: "the policy names it for review".into(),
            }],
            deleted: vec!["src/old.rs".into()],
            left_out: vec!["tests/age.rs".into()],
            excluded: vec!["src/generated.rs".into()],
            other: vec!["README.md".into()],
        },
        jobs: 3,
        duration_ms: 919,
        ..receipt()
    }
}

#[test]
fn a_receipt_s_bytes_digest_and_signature_are_those_docs_trust_md_publishes() {
    let signed = vector().sign(&[7u8; 32]);
    // A change to these is a change of the format: a new `SCHEMA`, which
    // the flot before it does not read. No receipt is migrated.
    assert_eq!(
        signed.digest,
        "sha256:c4f4dc5b710a43b8d27e0ccce5ba1e6d932215244458fc4b5f0d7bde8ab92ed8"
    );
    let Signature::Signed(signature) = &signed.signature else {
        panic!("signed");
    };
    assert_eq!(signature.signature, "ecc83420f0211189916d985d48c2a769afa475ee174569c292e41a59dfa6ef11965b46f672666cbce5896ae0ca3a3076a5403aa30e2f332ba701b283898cca0a");
    let published = include_str!("../../../../docs/trust.md");
    let envelope = serde_json::to_string_pretty(&signed).unwrap();
    assert!(
        published.contains(&envelope),
        "docs/trust.md does not publish\n{envelope}"
    );
    // The fields a receipt has only when sharded or merged.
    let mut sharded = vector();
    sharded.shard = Some(Sharded {
        k: 1,
        n: 2,
        planned: 4,
        planned_digest: crate::core::digest::bytes(b"planned"),
    });
    sharded.merged_from = vec![crate::core::digest::bytes(b"shard")];
    assert_eq!(
        sharded.digest(),
        "sha256:eb7f1ba9c469dcabf58375379ff6bf81da090e978d2725a6d2eeb344ee0ab603"
    );
}

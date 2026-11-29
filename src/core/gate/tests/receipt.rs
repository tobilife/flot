//! A receipt signed covers every field of it, and one not signed says so.

use crate::core::mutants::Tested;

use super::judging::mutant;
use super::*;

pub(crate) fn receipt() -> Receipt {
    Receipt {
        schema: SCHEMA.into(),
        tool: "flot 0.0.0".into(),
        engine: "cargo-mutants 27.1.0".into(),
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
        scope: Scope::default(),
        jobs: 1,
        duration_ms: 5,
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

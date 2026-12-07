//! A test that lets a mutant through fails the gate, naming the mutant; the
//! test that catches it passes, and the receipt signed of it holds until
//! a commit, the work tree, the policy or any field of it changes.

use crate::core::gate::{Signature, Verdict};
use crate::core::mutants::Tested;
use crate::service::gate::verify;

use super::Fixture;

const ADULT: &str = "/// Whether someone `age` years old may sign alone.
pub fn is_adult(age: u32) -> bool {
    age >= 18
}

#[cfg(test)]";

const WEAK: &str = "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn an_adult_is_one() {
        assert!(super::is_adult(30));
    }";

#[test]
fn a_weak_test_fails_and_one_that_catches_every_mutant_passes_with_a_receipt() {
    // cargo-mutants' own config in the repository, which would test
    // nothing, is not read.
    let fixture = Fixture::with(&[(
        ".cargo/mutants.toml",
        "exclude_globs = [\"src/**\"]\nexclude_re = [\".*\"]\n",
    )]);
    fixture.edit("#[cfg(test)]", ADULT);
    fixture.edit("        assert_eq!(super::add(2, 3), 5);\n    }", WEAK);
    fixture.commit("is_adult, with a test");
    let policy = fixture.policy("");
    let failed = fixture.gate(&policy, None).unwrap();
    let receipt = &failed.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.reasons, ["1 of 3 mutants no test catches"]);
    let missed: Vec<_> = receipt
        .mutants
        .iter()
        .filter(|mutant| mutant.result == Tested::Missed)
        .collect();
    let [missed] = &missed[..] else {
        panic!("{receipt:#?}");
    };
    assert_eq!(
        (missed.file.as_str(), missed.line, missed.mutation.as_str()),
        ("src/lib.rs", 7, "replace is_adult -> bool with true")
    );
    assert!(
        missed.diff.as_deref().unwrap().contains("+    true"),
        "{missed:?}"
    );
    assert_eq!(receipt.scope.judged, ["src/lib.rs"]);
    assert_eq!(
        failed.envelope.signature,
        Signature::Unsigned(crate::core::gate::Unsigned::Unsigned)
    );
    assert_eq!(receipt.head.commit, fixture.git(&["rev-parse", "HEAD"]));
    assert_eq!(receipt.base.merge_base, fixture.git(&["rev-parse", "main"]));
    let out = failed.path.parent().unwrap();
    let log = std::fs::read_to_string(out.join("schemata.log")).unwrap();
    let planned = std::fs::read_to_string(out.join("mutants.out/mutants.json")).unwrap();
    if cfg!(unix) {
        // The schemata caught two; cargo-mutants found the third lives.
        assert_eq!(receipt.engines[1..], ["flot schemata"]);
        assert!(
            log.contains(" unmutated, then 3 mutants they reached, 2 caught\n"),
            "{log}"
        );
        assert!(
            planned.contains("with true") && !planned.contains("with false"),
            "{planned}"
        );
    } else {
        assert_eq!(receipt.engines.len(), 1, "{:?}", receipt.engines);
        assert!(log.starts_with("not used: not on Unix"), "{log}");
        assert!(planned.contains("with false"), "{planned}");
    }
    assert!(
        receipt.engines[0].starts_with("cargo-mutants "),
        "{:?}",
        receipt.engines
    );
    // Each mutant holds the digest of the code it replaces.
    let compared = receipt
        .mutants
        .iter()
        .find(|mutant| mutant.mutation == "replace >= with < in is_adult")
        .unwrap();
    assert_eq!(compared.code, crate::core::digest::bytes(b">="));
    assert_eq!(compared.language, crate::core::gate::Language::Rust);
    let written: crate::core::gate::Envelope =
        serde_json::from_slice(&std::fs::read(&failed.path).unwrap()).unwrap();
    assert_eq!(written, failed.envelope);

    // The test that catches each mutant.
    fixture.edit(
        "assert!(super::is_adult(30));",
        "assert!(super::is_adult(18));\n        assert!(!super::is_adult(17));",
    );
    fixture.commit("test is_adult at 17 and 18");
    let key_path = fixture.outside("gate.key");
    let key = super::super::new_key(&key_path).unwrap();
    let passed = fixture.gate(&policy, Some(&key_path)).unwrap();
    let receipt = &passed.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert!(receipt.reasons.is_empty());
    assert_eq!(receipt.mutants.len(), 3);
    assert!(receipt
        .mutants
        .iter()
        .all(|m| m.result == Tested::Caught && m.diff.is_none()));
    assert_eq!(receipt.jobs, 1);
    // Every mutant caught on the schemata: cargo-mutants tests none.
    let tested = passed.path.with_file_name("mutants.out").exists();
    assert_eq!(tested, !cfg!(unix));
    let plain = fixture.policy("[rust]\nschemata = false");
    let plain = fixture.gate(&plain, None).unwrap().envelope.receipt;
    assert_eq!((plain.verdict, plain.mutants.len()), (Verdict::Pass, 3));
    assert_eq!(plain.engines.len(), 1, "{:?}", plain.engines);
    // cargo-nextest runs the tests when the policy says so.
    let nextest = fixture.policy("[rust]\nschemata = false\nnextest = true");
    let nextest = fixture.gate(&nextest, None).unwrap();
    let out = nextest.path.parent().unwrap();
    let baseline = std::fs::read_to_string(out.join("mutants.out/log/baseline.log")).unwrap();
    // `cargo nextest run`, or `cargo.exe nextest run` on Windows.
    assert!(baseline.contains(" nextest run "), "{baseline}");
    let nextest = nextest.envelope.receipt;
    assert_eq!((nextest.verdict, nextest.mutants.len()), (Verdict::Pass, 3));
    assert!(
        nextest.engines[1].starts_with("cargo-nextest "),
        "{:?}",
        nextest.engines
    );
    assert_eq!(
        receipt.head.tree,
        fixture.git(&["rev-parse", "HEAD^{tree}"])
    );

    // The tests the policy runs are the ones that judge it.
    let skipping = fixture.policy("[rust]\ntest_args = [\"--\", \"--skip\", \"an_adult_is_one\"]");
    let skipped = fixture.gate(&skipping, None).unwrap().envelope.receipt;
    assert_eq!(skipped.verdict, Verdict::Fail, "{skipped:#?}");
    assert_eq!(skipped.reasons, ["3 of 3 mutants no test catches"]);

    // Checked here as it is: it holds, signed by the key trusted.
    let check = |path: &std::path::Path, policy: &std::path::Path, trust: Option<&str>| {
        verify(fixture.root(), path, Some(policy), trust).unwrap()
    };
    let held = check(&passed.path, &policy, Some(&key));
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.signer.as_deref(), Some(key.as_str()));
    assert_eq!(held.envelope.receipt.verdict, Verdict::Pass);

    // Not by another key, nor unsigned where a key is trusted.
    let other = super::super::new_key(&fixture.outside("other.key")).unwrap();
    let refused = check(&passed.path, &policy, Some(&other)).refusals;
    assert!(
        refused[0].starts_with("it is signed by ed25519:"),
        "{refused:?}"
    );
    let refused = check(&failed.path, &policy, Some(&key)).refusals;
    assert!(
        refused[0].starts_with("it is not signed by the key trusted"),
        "{refused:?}"
    );

    // One field of it edited.
    let edited = fixture.outside("edited.json");
    let text = std::fs::read_to_string(&passed.path).unwrap();
    std::fs::write(&edited, text.replacen("\"PASS\"", "\"FAIL\"", 1)).unwrap();
    let refused = check(&edited, &policy, None).refusals;
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(
        refused[0].starts_with("the receipt changed since it was written"),
        "{refused:?}"
    );
    assert!(
        refused[1].contains("its verdict is FAIL, but its mutants and scope come to PASS"),
        "{refused:?}"
    );

    // Another policy.
    let refused = check(&passed.path, &fixture.policy("allow_timeouts = true"), None).refusals;
    assert!(refused[0].starts_with("the policy differs"), "{refused:?}");

    // A file the commit does not hold.
    fixture.write("notes.txt", "later\n");
    let refused = check(&passed.path, &policy, None).refusals;
    assert!(
        refused[0].starts_with("the work tree holds what HEAD does not: notes.txt"),
        "{refused:?}"
    );
    let error = format!("{:#}", fixture.gate(&policy, None).err().unwrap());
    assert!(
        error.starts_with("the work tree holds what HEAD does not: notes.txt"),
        "{error}"
    );

    // One commit more, even one that changes nothing.
    std::fs::remove_file(fixture.root().join("notes.txt")).unwrap();
    fixture.commit("nothing");
    let refused = check(&passed.path, &policy, None).refusals;
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].starts_with("HEAD differs: the receipt judged "),
        "{refused:?}"
    );
}

#[test]
fn a_mutant_whose_tests_do_not_end_fails_unless_the_policy_allows_it() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "/// Counts to `n`.
pub fn count_to(n: u64) -> u64 {
    let mut i = 0;
    while i < n {
        i += 1;
    }
    i
}

#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);
    }

    #[test]
    fn counts_to_nine() {
        assert_eq!(super::count_to(9), 9);
    }",
    );
    fixture.commit("count_to");
    // `i *= 1` leaves `i` at 0, and the loop never ends.
    let strict = fixture
        .gate(&fixture.policy("[rust]\ntimeout_secs = 3"), None)
        .unwrap();
    let receipt = &strict.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(
        receipt.timed_out,
        ["src/lib.rs:9: replace += with *= in count_to"]
    );
    assert!(
        receipt.reasons[0].starts_with("1 mutant whose tests timed out"),
        "{:?}",
        receipt.reasons
    );

    let allowing = fixture.policy("allow_timeouts = true\n[rust]\ntimeout_secs = 3");
    let allowed = fixture.gate(&allowing, None).unwrap();
    assert_eq!(
        allowed.envelope.receipt.verdict,
        Verdict::Pass,
        "{:#?}",
        allowed.envelope.receipt
    );
}

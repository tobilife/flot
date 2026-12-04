//! What QA found the gate got wrong, each as it is now: a file under a
//! directory `b`, a change cargo-mutants makes no mutant of, an output
//! directory two gates take at once, the budget while the schemata test,
//! a receipt whose verdict or reasons its own mutants do not bear out, and
//! what verify says to do with a work tree that holds more than HEAD.

use crate::core::gate::Verdict;
use crate::service::gate::verify;

use super::super::{gate, out, Failed, Request};
use super::Fixture;

#[test]
fn code_under_a_directory_b_is_mutated_and_a_change_with_no_mutant_is_unproven() {
    // A workspace whose member is under `b/`, as `b/src/lib.rs`; the
    // crate at the top is no member of it, so not built.
    let fixture = Fixture::with(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"b\"]\nresolver = \"2\"\n",
        ),
        (
            "b/Cargo.toml",
            "[package]\nname = \"bee\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        (
            "b/src/lib.rs",
            "pub fn one() -> u32 {\n    1\n}\n\n#[test]\nfn is_one() {\n    assert_eq!(one(), 1);\n}\n",
        ),
    ]);
    // cargo-mutants 27.1.0 took `b/` off its path twice and so never
    // mutated it: the gate said PASS of an untested function.
    fixture.write(
        "b/src/lib.rs",
        "pub fn one() -> u32 {\n    1\n}\n\npub fn twice(a: u32) -> u32 {\n    a * 2\n}\n\n#[test]\nfn is_one() {\n    assert_eq!(one(), 1);\n}\n",
    );
    fixture.commit("twice, untested, under b/");
    let gated = fixture.gate(&fixture.policy(""), None).unwrap();
    let receipt = gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    let files: Vec<&str> = receipt.mutants.iter().map(|m| m.file.as_str()).collect();
    assert_eq!(files, ["b/src/lib.rs"; 4]);
    assert_eq!(receipt.scope.judged, ["b/src/lib.rs"]);

    // A constant: code, but nothing cargo-mutants mutates. It printed no
    // list at all, which the gate took for an error.
    let fixture = Fixture::new();
    fixture.edit("pub fn add", "pub const LIMIT: u32 = 5;\n\npub fn add");
    fixture.commit("a constant");
    let receipt = fixture
        .gate(&fixture.policy(""), None)
        .unwrap()
        .envelope
        .receipt;
    assert_eq!(
        (receipt.verdict, receipt.reasons),
        (
            Verdict::Unproven,
            vec!["the changed lines hold no code the mutation testers mutate".into()]
        )
    );
}

#[test]
fn an_output_directory_is_one_gate_s_alone() {
    let outside = tempfile::tempdir().unwrap();
    let named = outside.path().join("out");
    let taken = |out: &std::path::Path| {
        let error = out::claim(out).unwrap_err().to_string();
        assert!(error.ends_with("is not empty; the gate writes into a directory of its own"));
    };
    let _first = out::claim(&named).unwrap();
    taken(&named);
    // Holding something else, it is refused and left as it was.
    let other = outside.path().join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join("notes"), "").unwrap();
    taken(&other);
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 1);
    // Unnamed, a second gate of the same commit in the same millisecond
    // gets a directory of its own.
    let unnamed = outside.path().join("state/abc-42");
    let made: Vec<_> = (0..3).map(|_| out::fresh(&unnamed).unwrap()).collect();
    let names: Vec<_> = made
        .iter()
        .map(|p| p.file_name().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["abc-42", "abc-42-1", "abc-42-2"]);
    assert!(made.iter().all(|path| out::claim(path).is_ok()));
    // Where none can be made, the error is why.
    let error = out::fresh(&outside.path().join("x".repeat(300))).unwrap_err();
    assert!(error.to_string().starts_with("cannot create "), "{error}");
}

#[test]
fn an_error_once_the_gate_took_its_output_directory_names_it() {
    let fixture = Fixture::new();
    fixture.write("Cargo.toml", "[package\n");
    fixture.commit("a manifest cargo cannot read");
    let gated = |out: &std::path::Path| {
        gate(&Request {
            root: fixture.root(),
            base: Some("main"),
            policy: None,
            out: Some(out),
            key: None,
            cache: Some(&fixture.outside("cache")),
            stop: &Default::default(),
            shard: None,
            progress: None,
        })
        .err()
        .expect("cargo-mutants cannot list the files of a crate cargo cannot read")
    };
    let out = fixture.outside("out");
    let error = gated(&out);
    let failed = error.downcast_ref::<Failed>().expect("{error:#}");
    assert_eq!(failed.out, out);
    assert!(out.join("changes.diff").is_file());
    // It reads as the error it holds, with nothing added.
    assert_eq!(format!("{error:#}"), format!("{:#}", failed.error));
    assert!(
        format!("{error:#}").starts_with("`cargo mutants "),
        "{error:#}"
    );
    // Refused before it took one, it names none.
    let error = gated(&fixture.root().join("out"));
    assert!(error.downcast_ref::<Failed>().is_none(), "{error:#}");
}

#[cfg(unix)]
#[test]
fn the_budget_holds_while_the_schemata_test_the_mutants() {
    let fixture = Fixture::new();
    fixture.edit(
        "    a + b\n",
        "    std::thread::sleep(std::time::Duration::from_secs(4));\n    a + b\n",
    );
    fixture.commit("slow");
    let gated = fixture.gate(&fixture.policy("budget_secs = 3"), None);
    let error = match gated {
        Ok(gated) => panic!("{:#?}", gated.envelope.receipt),
        Err(error) => error,
    };
    let error = format!("{error:#}");
    assert!(error.starts_with("the gate ran past its budget"), "{error}");
}

#[test]
fn a_receipt_whose_mutants_do_not_bear_out_its_verdict_is_refused() {
    let fixture = Fixture::new();
    fixture.edit(
        "pub fn add",
        "pub fn one() -> u32 {\n    1\n}\n\npub fn add",
    );
    fixture.commit("one, untested");
    let policy = fixture.policy("");
    let gated = fixture.gate(&policy, None).unwrap();
    let mut forged = gated.envelope.receipt.clone();
    assert_eq!(forged.verdict, Verdict::Fail);
    // An unsigned receipt made to pass: no mutant left, the digest anew.
    forged.verdict = Verdict::Pass;
    forged.reasons.clear();
    forged.mutants.clear();
    let path = gated.path.with_file_name("forged.json");
    let text = serde_json::to_string(&forged.unsigned()).unwrap();
    std::fs::write(&path, text).unwrap();
    let refused = verify(fixture.root(), &path, Some(&policy), None)
        .unwrap()
        .refusals;
    assert_eq!(
        refused,
        ["its verdict is PASS, but its mutants and scope come to UNPROVEN"]
    );
    // One that says it had another budget than the policy gave it.
    let mut budget = gated.envelope.receipt.clone();
    budget.budget_secs = 60;
    let text = serde_json::to_string(&budget.unsigned()).unwrap();
    std::fs::write(&path, text).unwrap();
    let refused = verify(fixture.root(), &path, Some(&policy), None)
        .unwrap()
        .refusals;
    assert_eq!(
        refused,
        ["its budget is 60 s, but the policy's `budget_secs` is 3600"]
    );
    let held = verify(fixture.root(), &gated.path, Some(&policy), None).unwrap();
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    let unnamed = verify(fixture.root(), &gated.path, None, None)
        .unwrap()
        .refusals;
    assert!(
        unnamed[0].ends_with("name the policy it was judged by with --policy"),
        "{unnamed:?}"
    );
}

#[test]
fn verify_says_how_to_clear_the_work_tree_without_another_head() {
    let fixture = Fixture::new();
    let policy = fixture.policy("");
    let gated = fixture.gate(&policy, None).unwrap();
    fixture.write("notes.txt", "later\n");
    let refused = verify(fixture.root(), &gated.path, Some(&policy), None)
        .unwrap()
        .refusals;
    assert_eq!(
        refused,
        ["the work tree holds what HEAD does not: notes.txt; stash it with `git stash --include-untracked`, or remove it, or verify in a clean checkout of the receipt's HEAD"]
    );
    // The gate, which judges a commit, says to commit it.
    let error = format!("{:#}", fixture.gate(&policy, None).err().unwrap());
    assert!(error.ends_with("; commit it, or remove it, so what is judged is a commit"));
    // As it says, and the receipt holds.
    fixture.git(&["stash", "-q", "--include-untracked"]);
    let held = verify(fixture.root(), &gated.path, Some(&policy), None).unwrap();
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
}

#[test]
fn a_receipt_with_its_verdict_for_other_reasons_is_refused_by_them() {
    let fixture = Fixture::new();
    let policy = fixture.policy("");
    let gated = fixture.gate(&policy, None).unwrap();
    // As a gate of another version wrote it, unsigned, its digest anew.
    let mut earlier = gated.envelope.receipt.clone();
    earlier.reasons = vec!["nothing to judge".into()];
    let path = gated.path.with_file_name("earlier.json");
    let text = serde_json::to_string(&earlier.unsigned()).unwrap();
    std::fs::write(&path, text).unwrap();
    let refused = verify(fixture.root(), &path, Some(&policy), None)
        .unwrap()
        .refusals;
    assert_eq!(
        refused,
        ["its reasons are not those its mutants and scope come to, no code changed since the base; run the gate again"]
    );
}

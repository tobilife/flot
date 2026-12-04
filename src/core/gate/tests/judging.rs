//! What the gate makes of each file a change changed, and the verdict on
//! the mutants of it.

use std::collections::BTreeSet;

use crate::core::mutants::{Changed, Tested};

use super::*;

fn changed(path: &str, deleted: bool, added: usize) -> Changed {
    Changed {
        path: path.into(),
        deleted,
        added,
    }
}

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

pub(super) fn mutant(result: Tested) -> Mutant {
    Mutant {
        file: "src/a.rs".into(),
        line: 3,
        mutation: "replace a -> u32 with 0".into(),
        language: Language::Rust,
        code: "sha256:code".into(),
        result,
        diff: None,
        allowed: None,
    }
}

fn judged() -> Scope {
    Scope {
        judged: vec!["src/a.rs".into()],
        ..Scope::default()
    }
}

#[test]
fn each_changed_file_is_judged_proved_by_nothing_or_left_with_why() {
    let policy = parse_policy("").unwrap();
    let whole = [
        changed("src/a.rs", false, 2),
        changed("build.rs", false, 1),
        changed(".cargo/mutants.toml", false, 1),
        changed("README.md", false, 1),
        changed("src/gone.rs", true, 0),
        changed("src/cut.rs", false, 0),
        changed("src/moved.rs", false, 4),
        changed("examples/demo.rs", false, 1),
        changed("src/skipped.rs", false, 1),
    ];
    let left = [
        changed("src/a.rs", false, 2),
        changed("build.rs", false, 1),
        changed("src/cut.rs", false, 0),
        changed("examples/demo.rs", false, 1),
        changed("src/skipped.rs", false, 1),
    ];
    let visited = set(&["src/a.rs", "src/cut.rs", "src/moved.rs", "src/skipped.rs"]);
    let scope = scope(&whole, &left, &visited, &set(&["src/skipped.rs"]), &policy);
    assert_eq!(scope.judged, ["src/a.rs"]);
    assert_eq!(scope.deleted, ["src/gone.rs", "src/cut.rs"]);
    assert_eq!(scope.left_out, ["src/moved.rs"]);
    assert_eq!(scope.other, ["README.md"]);
    let unproven: Vec<(&str, &str)> = scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), &u.reason[..20]))
        .collect();
    assert_eq!(
        unproven,
        [
            ("build.rs", "the policy names it "),
            (".cargo/mutants.toml", "the policy names it "),
            ("examples/demo.rs", "cargo-mutants does n"),
            ("src/skipped.rs", "it has `#[mutants::s"),
        ]
    );

    let excluding = parse_policy("exclude = [\"src/a.rs\"]").unwrap();
    let scope = scope_of(&whole[..1], &left[..1], &visited, &excluding);
    assert_eq!(
        (scope.judged.len(), scope.excluded),
        (0, vec!["src/a.rs".to_string()])
    );
    assert!(hides_mutants("#[cfg_attr(test, mutants::skip)]\nfn a() {}"));
    assert!(!hides_mutants("fn a() {}"));
}

#[test]
fn code_in_a_language_with_no_tester_is_unproven_by_name() {
    let policy =
        parse_policy("exclude = [\"web/gen/**\"]\n[rust]\ncode = [\"src/**/*.rs\"]").unwrap();
    let whole = [
        changed("web/app.ts", false, 3),
        changed("tools/gen.py", false, 1),
        changed("native/a.h", false, 1),
        changed("web/old.js", true, 0),
        changed("web/gen/api.ts", false, 9),
        // Rust the policy does not name as code, and files no language
        // has: not code.
        changed("tests/it.rs", false, 1),
        changed("Makefile", false, 1),
        changed(".ts", false, 1),
        changed("web/style.css", false, 1),
    ];
    let scope = scope_of(&whole, &[], &BTreeSet::new(), &policy);
    let unproven: Vec<(&str, &str)> = scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), u.reason.as_str()))
        .collect();
    assert_eq!(
        unproven,
        [
            (
                "web/app.ts",
                "flot gate has no mutation tester for JavaScript and TypeScript yet"
            ),
            (
                "tools/gen.py",
                "flot gate has no mutation tester for Python yet"
            ),
            ("native/a.h", "flot gate has no mutation tester for C yet"),
        ]
    );
    assert_eq!(scope.deleted, ["web/old.js"]);
    assert_eq!(scope.excluded, ["web/gen/api.ts"]);
    assert_eq!(
        scope.other,
        ["tests/it.rs", "Makefile", ".ts", "web/style.css"]
    );
    assert!(scope.judged.is_empty() && scope.left_out.is_empty());
}

fn scope_of(
    whole: &[Changed],
    left: &[Changed],
    visited: &BTreeSet<String>,
    policy: &Policy,
) -> Scope {
    scope(whole, left, visited, &BTreeSet::new(), policy)
}

#[test]
fn a_change_whose_mutants_were_all_caught_passes() {
    let mutants = [mutant(Tested::Caught), mutant(Tested::Unviable)];
    assert_eq!(
        judge(&mutants, 0, &judged(), &timeouts(false)),
        (Verdict::Pass, vec![])
    );
}

#[test]
fn a_mutant_the_policy_allows_neither_fails_the_change_nor_counts_as_caught() {
    let allowed = |result| Mutant {
        allowed: Some("equal either way".into()),
        ..mutant(result)
    };
    for result in [Tested::Missed, Tested::Timeout, Tested::OutOfMemory] {
        let mutants = [mutant(Tested::Caught), allowed(result)];
        assert_eq!(
            judge(&mutants, 0, &judged(), &timeouts(false)),
            (Verdict::Pass, vec![])
        );
    }
    let missed = [allowed(Tested::Missed), mutant(Tested::Missed)];
    let (verdict, reasons) = judge(&missed, 0, &judged(), &timeouts(false));
    assert_eq!(
        (verdict, reasons),
        (Verdict::Fail, vec!["1 of 2 mutants no test catches".into()])
    );
    let (verdict, reasons) = judge(&[allowed(Tested::Missed)], 0, &judged(), &timeouts(false));
    assert_eq!(
        (verdict, reasons),
        (
            Verdict::Unproven,
            vec!["the tests caught no mutant of the change".into()]
        )
    );
}

#[test]
fn a_mutant_no_test_catches_fails_before_anything_unproven() {
    let scope = Scope {
        unproven: vec![Unproven {
            path: "build.rs".into(),
            reason: "r".into(),
        }],
        ..judged()
    };
    let mutants = [mutant(Tested::Caught), mutant(Tested::Missed)];
    let (verdict, reasons) = judge(&mutants, 0, &scope, &timeouts(false));
    assert_eq!(verdict, Verdict::Fail);
    assert_eq!(reasons, ["1 of 2 mutants no test catches"]);
}

#[test]
fn a_mutant_that_did_not_end_fails_unless_the_policy_allows_it() {
    for unfinished in [Tested::Timeout, Tested::OutOfMemory] {
        let mutants = [mutant(Tested::Caught), mutant(unfinished)];
        let (verdict, reasons) = judge(&mutants, 0, &judged(), &timeouts(false));
        assert_eq!(verdict, Verdict::Fail);
        assert!(
            reasons[0].starts_with("1 mutants whose tests timed out"),
            "{reasons:?}"
        );
        assert_eq!(
            judge(&mutants, 0, &judged(), &timeouts(true)).0,
            Verdict::Pass
        );
    }
}

#[test]
fn a_change_nothing_shows_the_tests_catch_is_unproven() {
    let unproven = |mutants: &[Mutant], scope: Scope| {
        let (verdict, reasons) = judge(mutants, 0, &scope, &timeouts(true));
        assert_eq!(verdict, Verdict::Unproven, "{reasons:?}");
        reasons
    };
    assert_eq!(
        unproven(&[], Scope::default()),
        ["no code changed since the base"]
    );
    let left_out = Scope {
        left_out: vec!["src/a.rs".into()],
        ..Scope::default()
    };
    assert!(
        unproven(&[], left_out)[0].starts_with("the change only moves code, or changes comments")
    );
    let deleted = Scope {
        deleted: vec!["src/a.rs".into()],
        ..Scope::default()
    };
    assert!(unproven(&[], deleted)[0].starts_with("the change only deletes code"));
    assert_eq!(
        unproven(&[], judged()),
        ["the changed lines hold no code cargo-mutants mutates"]
    );
    assert_eq!(
        unproven(
            &[mutant(Tested::Unviable), mutant(Tested::Unviable)],
            judged()
        ),
        ["none of the 2 mutants made of the change built, so none was tested"]
    );
    assert_eq!(
        unproven(&[mutant(Tested::Timeout)], judged()),
        ["the tests caught no mutant of the change"]
    );
    let with_build = Scope {
        unproven: vec![
            Unproven {
                path: "build.rs".into(),
                reason: "r".into(),
            },
            Unproven {
                path: "src/x.rs".into(),
                reason: "r".into(),
            },
        ],
        ..judged()
    };
    assert_eq!(
        unproven(&[mutant(Tested::Caught)], with_build),
        ["2 changed files no mutant can prove: build.rs, src/x.rs"]
    );
}

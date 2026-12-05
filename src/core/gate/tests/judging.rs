//! What the gate makes of each file a change changed, and the verdict on
//! the mutants of it.

use std::collections::BTreeSet;

use crate::core::mutants::{Changed, Tested};

use super::*;

pub(super) fn changed(path: &str, deleted: bool, added: usize) -> Changed {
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
    let marked = set(&["src/skipped.rs"]);
    let scope = scope(
        &whole,
        &left,
        (&visited, &marked),
        &|_, _: &str| false,
        &policy,
    );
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
    // Named in a comment or a string, it hides nothing.
    assert!(!hides_mutants(
        "/// `#[mutants::skip]` hides code.\nfn a() -> &'static str {\n    \"#[mutants::skip]\"\n}"
    ));
    assert!(hides_mutants("// x\n#[mutants::skip]\nfn a() {}"));
    // flot's own files that name it, in doc comments and messages.
    for text in [
        include_str!("../scope.rs"),
        include_str!("../../../adapters/mcp/gate.rs"),
        include_str!("../../../service/guard/judge/refused.rs"),
        include_str!("../../../service/guard/judge/hidden.rs"),
    ] {
        assert!(!hides_mutants(text));
    }
}

pub(super) fn scope_of(
    whole: &[Changed],
    left: &[Changed],
    visited: &BTreeSet<String>,
    policy: &Policy,
) -> Scope {
    scope(
        whole,
        left,
        (visited, &BTreeSet::new()),
        &|_, _: &str| false,
        policy,
    )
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
        ["the changed lines hold no code the mutation testers mutate"]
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

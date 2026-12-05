//! What the gate says of a change none of whose code the policy judges,
//! and of one with a file it cannot judge.

use crate::core::mutants::Tested;

use super::*;

#[test]
fn code_the_policy_does_not_judge_is_named_not_said_unchanged() {
    let reasons = |scope: Scope| judge(&[], 0, &scope, &timeouts(false));
    let paths = |paths: &[&str]| paths.iter().map(|path| path.to_string()).collect();
    let outside = Scope {
        other: paths(&["README.md", "src/lib.rs"]),
        ..Scope::default()
    };
    let judges = "no changed file is code the policy judges: ";
    assert_eq!(
        reasons(outside),
        (
            Verdict::Unproven,
            vec![format!("{judges}src/lib.rs is outside rust.code")]
        )
    );
    let both = Scope {
        other: paths(&["src/a.rs"]),
        excluded: paths(&["src/b.rs", "web/c.ts", "src/d.rs"]),
        ..Scope::default()
    };
    assert_eq!(
        reasons(both).1,
        [format!(
            "{judges}src/a.rs is outside rust.code; src/b.rs and 2 more are excluded"
        )]
    );
    // Docs change no code, and a file no mutant can prove says why itself.
    let docs = Scope {
        other: paths(&["README.md"]),
        ..Scope::default()
    };
    assert_eq!(reasons(docs).1, ["no code changed since the base"]);
    let build = Scope {
        unproven: vec![Unproven {
            path: "build.rs".into(),
            reason: "r".into(),
        }],
        ..Scope::default()
    };
    assert_eq!(
        reasons(build),
        (
            Verdict::Unproven,
            vec!["1 changed file no mutant can prove: build.rs".into()]
        )
    );
}

proptest::proptest! {
    /// A changed file the gate cannot judge keeps the change from a pass,
    /// whatever its mutants came to: what it cannot judge never passes.
    #[test]
    fn no_verdict_passes_a_change_with_a_file_it_cannot_judge(
        results in proptest::collection::vec(
            proptest::sample::select(vec![
                Tested::Caught,
                Tested::Missed,
                Tested::Timeout,
                Tested::OutOfMemory,
                Tested::Unviable,
            ]),
            0..8,
        ),
        unproven in 1usize..3,
        untested in 0usize..2,
        allow_timeouts in proptest::bool::ANY,
    ) {
        let mutants: Vec<Mutant> = results.into_iter().map(super::judging::mutant).collect();
        let scope = Scope {
            judged: vec!["src/a.rs".into()],
            unproven: (0..unproven)
                .map(|at| Unproven { path: format!("build{at}.rs"), reason: "review".into() })
                .collect(),
            ..Scope::default()
        };
        let policy = parse_policy(if allow_timeouts { "allow_timeouts = true" } else { "" }).unwrap();
        let (verdict, reasons) = judge(&mutants, untested, &scope, &policy);
        proptest::prop_assert_ne!(verdict, Verdict::Pass);
        proptest::prop_assert!(!reasons.is_empty());
    }
}

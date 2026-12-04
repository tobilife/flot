//! What the gate says of a change none of whose code the policy judges.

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
            vec!["1 changed files no mutant can prove: build.rs".into()]
        )
    );
}

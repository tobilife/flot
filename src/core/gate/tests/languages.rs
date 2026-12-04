//! A change to code in each language: one a tester judges, and one none
//! does yet, named.

use std::collections::BTreeSet;

use super::judging::{changed, scope_of};
use super::*;

#[test]
fn code_in_a_language_with_no_tester_is_unproven_by_name() {
    let policy = parse_policy(
        "exclude = [\"web/gen/**\"]\n[rust]\ncode = [\"src/**/*.rs\"]\n[js]\ncode = [\"web/**/*.ts\"]",
    )
    .unwrap();
    let whole = [
        changed("web/app.ts", false, 3),
        changed("tools/gen.py", false, 1),
        changed("native/a.h", false, 1),
        changed("web/old.ts", true, 0),
        changed("web/gen/api.ts", false, 9),
        // Rust, JavaScript or TypeScript the policy does not name as code,
        // and files no language has: not code.
        changed("tests/it.rs", false, 1),
        changed("lib/a.js", false, 1),
        changed("Makefile", false, 1),
        changed(".ts", false, 1),
        changed("web/style.css", false, 1),
    ];
    let left = [changed("web/app.ts", false, 3)];
    let reasons = |js: bool| -> (Scope, Vec<(String, String)>) {
        let scope = scope(
            &whole,
            &left,
            (&BTreeSet::new(), &BTreeSet::new()),
            &|_: &str| js,
            &policy,
        );
        let unproven = scope
            .unproven
            .iter()
            .map(|u| (u.path.clone(), u.reason.clone()))
            .collect();
        (scope, unproven)
    };
    let (scope, unproven) = reasons(false);
    let named = |path: &str, reason: &str| (path.to_string(), reason.to_string());
    assert_eq!(
        unproven,
        [
            named(
                "web/app.ts",
                "no directory above it in the work tree has a package.json, where the gate runs StrykerJS"
            ),
            named(
                "tools/gen.py",
                "flot gate has no mutation tester for Python yet"
            ),
            named("native/a.h", "flot gate has no mutation tester for C yet"),
        ]
    );
    assert_eq!(scope.deleted, ["web/old.ts"]);
    assert_eq!(scope.excluded, ["web/gen/api.ts"]);
    assert_eq!(
        scope.other,
        [
            "tests/it.rs",
            "lib/a.js",
            "Makefile",
            ".ts",
            "web/style.css"
        ]
    );
    assert!(scope.judged.is_empty() && scope.left_out.is_empty());
    // With a package.json above it, StrykerJS judges it.
    let (scope, unproven) = reasons(true);
    assert_eq!(scope.judged, ["web/app.ts"]);
    assert_eq!(unproven.len(), 2);
    // Its tests, or a change to only its layout, are left out.
    let scope = scope_of(&whole[..1], &[], &BTreeSet::new(), &policy);
    assert_eq!(scope.left_out, ["web/app.ts"]);
}

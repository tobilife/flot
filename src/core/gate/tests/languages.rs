//! A change to code in each language: one a tester judges, and one none
//! does yet, named.

use std::collections::BTreeSet;

use super::judging::{changed, scope_of};
use super::*;

#[test]
fn code_in_a_language_with_no_tester_is_unproven_by_name() {
    let policy = parse_policy(
        "exclude = [\"web/gen/**\"]\n[rust]\ncode = [\"src/**/*.rs\"]\n[js]\ncode = [\"web/**/*.ts\"]\n[python]\ncode = [\"tools/**/*.py\"]\n[go]\ncode = [\"cmd/**/*.go\"]\n[java]\ncode = [\"app/**/*.java\"]",
    )
    .unwrap();
    let whole = [
        changed("web/app.ts", false, 3),
        changed("tools/gen.py", false, 1),
        changed("cmd/main.go", false, 1),
        changed("app/A.java", false, 1),
        changed("native/a.h", false, 1),
        changed("web/old.ts", true, 0),
        changed("web/gen/api.ts", false, 9),
        // Rust, JavaScript, TypeScript, Python, Go or Java the policy does not
        // name as code, and files no language has: not code.
        changed("tests/it.rs", false, 1),
        changed("lib/b.go", false, 1),
        changed("lib/B.java", false, 1),
        changed("lib/a.js", false, 1),
        changed("scripts/x.py", false, 1),
        changed("Makefile", false, 1),
        changed(".ts", false, 1),
        changed("web/style.css", false, 1),
    ];
    let left = [
        changed("web/app.ts", false, 3),
        changed("tools/gen.py", false, 1),
        changed("cmd/main.go", false, 1),
        changed("app/A.java", false, 1),
    ];
    let reasons = |js: bool, py: bool, go: bool, java: bool| -> (Scope, Vec<(String, String)>) {
        let project = |language: Language, _: &str| match language {
            Language::JavaScript => js,
            Language::Python => py,
            Language::Go => go,
            Language::Java => java,
            _ => unreachable!("{language:?} has no project"),
        };
        let scope = scope(
            &whole,
            &left,
            (&BTreeSet::new(), &BTreeSet::new()),
            &project,
            &policy,
        );
        let unproven = scope
            .unproven
            .iter()
            .map(|u| (u.path.clone(), u.reason.clone()))
            .collect();
        (scope, unproven)
    };
    let (scope, unproven) = reasons(false, false, false, false);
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
                "no directory above it in the work tree has a pyproject.toml, setup.py or setup.cfg, where the gate runs mutmut"
            ),
            named(
                "cmd/main.go",
                "no directory above it in the work tree has a go.mod, where the gate runs gremlins"
            ),
            named(
                "app/A.java",
                "no directory above it in the work tree has a pom.xml, where the gate runs PIT"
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
            "lib/b.go",
            "lib/B.java",
            "lib/a.js",
            "scripts/x.py",
            "Makefile",
            ".ts",
            "web/style.css"
        ]
    );
    assert!(scope.judged.is_empty() && scope.left_out.is_empty());
    // With a project above each, StrykerJS, mutmut, gremlins and PIT
    // judge them.
    let (scope, unproven) = reasons(true, true, true, true);
    assert_eq!(
        scope.judged,
        ["web/app.ts", "tools/gen.py", "cmd/main.go", "app/A.java"]
    );
    assert_eq!(unproven.len(), 1);
    let (scope, _) = reasons(true, false, false, false);
    assert_eq!(scope.judged, ["web/app.ts"]);
    // Its tests, or a change to only its layout, are left out.
    let scope = scope_of(&whole[..1], &[], &BTreeSet::new(), &policy);
    assert_eq!(scope.left_out, ["web/app.ts"]);
}

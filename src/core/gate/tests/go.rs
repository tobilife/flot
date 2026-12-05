//! The policy's `[go]` table.

use super::*;

#[test]
fn a_policy_left_empty_judges_go_with_gremlins_and_reviews_its_build_files() {
    let policy = parse_policy("").unwrap();
    for file in [
        "go.mod",
        "api/go.mod",
        "go.sum",
        "go.work",
        "go.work.sum",
        "svc/.gremlins.yaml",
        ".gremlins.yml",
    ] {
        assert!(Policy::matches(&policy.review, file), "{file}");
    }
    assert!(!Policy::matches(&policy.review, "cmd/gomod.go"));
    assert!(Policy::matches(&policy.go.code, "cmd/a/main.go"));
    assert!(Policy::matches(&policy.go.code, "a.go"));
    assert_eq!(policy.go.gremlins, "gremlins");
    let tool = parse_policy("[go]\ngremlins = \"go tool gremlins\"").unwrap();
    assert_eq!(tool.go.gremlins, "go tool gremlins");
    for (text, said) in [
        (
            "[go]\ngremlins = \" \"",
            "the policy's `go.gremlins` is a command",
        ),
        ("[go]\ncode = [\"[\"]", "`[` is not a glob"),
        ("[go]\nskip = true", "not a gate policy"),
    ] {
        let error = format!("{:#}", parse_policy(text).unwrap_err());
        assert!(error.contains(said), "{text}: {error}");
    }
}

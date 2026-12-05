//! StrykerJS stopped by the budget, and run in a project below the top of
//! the work tree.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::super::Fixture;
use super::{fixture, installing, FAKE};

#[test]
fn what_stryker_tested_before_the_budget_stopped_it_is_judged() {
    let fixture = fixture();
    // A package alone: cargo-mutants listing the crate's mutants would
    // spend the 8 s, on a busy runner all of them.
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("no crate");
    let gated = fixture.gate(&fixture.policy(&installing("partial")), None);
    let receipt = gated.unwrap().envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    let said: Vec<(&str, u32, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.result))
        .collect();
    assert_eq!(said, [("src/age.ts", 2, Tested::Caught)]);
    assert_eq!(receipt.untested, ["src/age.ts:2: Fake: true"]);
}

#[test]
fn a_file_is_judged_in_the_nearest_project_above_it_that_names_stryker() {
    let package =
        "{ \"name\": \"web\", \"devDependencies\": { \"@stryker-mutator/core\": \"9\", \"@stryker-mutator/vitest-runner\": \"9\" } }\n";
    let fixture = Fixture::with(&[
        ("package.json", "{ \"name\": \"top\", \"private\": true }\n"),
        ("web/package.json", package),
        ("web/fake.cjs", FAKE),
        ("web/src/age.ts", "export const ADULT = 18;\n"),
    ]);
    fixture.write(
        "web/src/age.ts",
        "export const ADULT = 18;\nexport function isAdult(age: number): boolean {\n  return age >= ADULT;\n}\n",
    );
    fixture.commit("isAdult");
    let gated = fixture
        .gate(&fixture.policy(&installing("report")), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, ["web/src/age.ts"]);
    let said: Vec<(&str, u32, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.result))
        .collect();
    assert_eq!(
        said,
        [
            ("web/src/age.ts", 2, Tested::Caught),
            ("web/src/age.ts", 2, Tested::Missed)
        ]
    );
    // StrykerJS ran in web, given its files from there, and installed
    // there, which has the nearest lockfile, or none.
    let out = gated.path.parent().unwrap();
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("stryker-web-report.json")).unwrap())
            .unwrap();
    assert_eq!(
        report["config"]["mutate"],
        serde_json::json!(["src/age.ts:2-4"])
    );
    // Its runner is the one its own package.json names.
    assert_eq!(report["config"]["testRunner"], "vitest");
    assert!(out.join("install-web.log").is_file());
}

/// A fake StrykerJS that does as `fakemode`, committed in its project,
/// says: an install of each project.
const EACH: &str = "budget_secs = 6\n[js]\ninstall = \"mkdir -p node_modules/.bin && cp ../fake.cjs node_modules/.bin/stryker && chmod +x node_modules/.bin/stryker && cp fakemode mode\"\n";

/// A work tree with no Cargo.toml and no package.json at its top, and the
/// projects `api` and `web`, whose StrykerJS does as `modes` say; its
/// commit adds `isAdult` to each.
fn two(modes: [&str; 2]) -> Fixture {
    let fixture = Fixture::with(&[
        ("fake.cjs", FAKE),
        ("api/package.json", "{ \"name\": \"api\" }\n"),
        ("api/fakemode", modes[0]),
        ("api/src/age.ts", "export const ADULT = 18;\n"),
        ("web/package.json", "{ \"name\": \"web\" }\n"),
        ("web/fakemode", modes[1]),
        ("web/src/age.ts", "export const ADULT = 18;\n"),
    ]);
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    for project in ["api", "web"] {
        fixture.write(
            &format!("{project}/src/age.ts"),
            "export const ADULT = 18;\nexport function isAdult(age: number): boolean {\n  return age >= ADULT;\n}\n",
        );
    }
    fixture.commit("isAdult");
    fixture
}

#[test]
fn each_project_is_judged_and_the_last_one_the_budget_stopped_is_judged_in_part() {
    let fixture = two(["report", "partial"]);
    let gated = fixture.gate(&fixture.policy(EACH), None);
    let receipt = gated.unwrap().envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    let said: Vec<(&str, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.result))
        .collect();
    assert_eq!(
        said,
        [
            ("api/src/age.ts", Tested::Caught),
            ("api/src/age.ts", Tested::Missed),
            ("web/src/age.ts", Tested::Caught)
        ]
    );
    assert_eq!(receipt.untested, ["web/src/age.ts:2: Fake: true"]);
}

#[test]
fn a_project_the_budget_left_unstarted_is_an_error() {
    let fixture = two(["partial", "report"]);
    let failed = fixture.gate(&fixture.policy(EACH), None).err().unwrap();
    assert!(
        format!("{failed:#}").ends_with("ran out before StrykerJS tested the projects in web"),
        "{failed:#}"
    );
}

#[test]
fn only_a_change_to_javascript_with_a_project_above_it_needs_no_crate_or_package_at_the_top() {
    let fixture = two(["report", "report"]);
    assert!(fixture.gate(&fixture.policy(EACH), None).is_ok());
    // A change to another file of a project, with neither at the top.
    let fixture = Fixture::with(&[("web/package.json", "{ \"name\": \"web\" }\n")]);
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.write("web/notes.md", "notes\n");
    fixture.commit("notes");
    let failed = fixture.gate(&fixture.policy(EACH), None).err().unwrap();
    assert!(
        format!("{failed:#}").contains(
            "at its top, nor above a changed JavaScript, TypeScript, Python, Go or Java file"
        ),
        "{failed:#}"
    );
}

/// StrykerJS takes no list of mutants: a shard is every `n`th run of
/// changed lines, which may leave one none, and the shards merged come to
/// what one gate comes to.
#[test]
fn javascript_is_judged_in_shards_of_its_runs_of_changed_lines() {
    let fixture = two(["report", "report"]);
    let policy = fixture.policy(&EACH.replace("budget_secs = 6", "budget_secs = 60"));
    let (whole, shards, merged) = super::super::sharded::whole_shards_merged(&fixture, &policy, 3);
    assert_eq!(whole.mutants.len(), 4, "{whole:#?}");
    let files: Vec<Vec<&str>> = shards
        .iter()
        .map(|shard| shard.mutants.iter().map(|m| m.file.as_str()).collect())
        .collect();
    assert_eq!(
        files,
        [
            vec!["api/src/age.ts", "api/src/age.ts"],
            vec!["web/src/age.ts", "web/src/age.ts"],
            vec![]
        ]
    );
    // No mutant of JavaScript is counted before it is tested.
    assert_eq!(shards[2].shard.as_ref().unwrap().planned, 0);
    assert!(shards[2].engines.is_empty(), "{:?}", shards[2].engines);
    assert_eq!(
        (
            &merged.verdict,
            &merged.mutants,
            &merged.untested,
            &merged.scope
        ),
        (
            &whole.verdict,
            &whole.mutants,
            &whole.untested,
            &whole.scope
        )
    );
}

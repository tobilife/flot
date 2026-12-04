//! StrykerJS stopped by the budget, and run in a project below the top of
//! the work tree.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::super::Fixture;
use super::{fixture, installing, FAKE};

#[test]
fn what_stryker_tested_before_the_budget_stopped_it_is_judged() {
    let fixture = fixture();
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
        "{ \"name\": \"web\", \"devDependencies\": { \"@stryker-mutator/core\": \"9\" } }\n";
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
    assert!(out.join("install-web.log").is_file());
}

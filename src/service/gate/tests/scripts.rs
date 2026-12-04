//! A change to TypeScript, judged by StrykerJS in a checkout of HEAD
//! outside the work tree, by the gate's configuration, not the
//! repository's.
//!
//! It needs Node and `FLOT_GATE_JS_MODULES`, a `node_modules` holding
//! `@stryker-mutator/core`, `@stryker-mutator/vitest-runner` and `vitest`,
//! so it is ignored unless run by name; CI's `gate-js` job runs it.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

const PACKAGE: &str = r#"{
  "name": "gated",
  "private": true,
  "type": "module",
  "scripts": { "test": "vitest run" },
  "devDependencies": {
    "@stryker-mutator/core": "*",
    "@stryker-mutator/vitest-runner": "*",
    "vitest": "*"
  }
}
"#;

const TESTS: &str = r#"import { expect, test } from "vitest";
import { isAdult } from "./age";

test("an adult is one", () => {
  expect(isAdult(30)).toBe(true);
});
"#;

#[test]
#[ignore = "needs Node and FLOT_GATE_JS_MODULES; CI's gate-js job runs it"]
fn a_change_to_typescript_fails_on_a_weak_test_and_passes_on_a_strong_one() {
    let modules = std::env::var("FLOT_GATE_JS_MODULES")
        .expect("FLOT_GATE_JS_MODULES names a node_modules with StrykerJS and vitest");
    let fixture = Fixture::with(&[
        ("package.json", PACKAGE),
        (".gitignore", "target\nnode_modules\n"),
        // The repository's own configuration, which would mutate nothing.
        (
            "stryker.config.json",
            r#"{ "mutate": [], "testRunner": "none" }"#,
        ),
        ("src/age.ts", "export const ADULT = 18;\n"),
    ]);
    fixture.write(
        "src/age.ts",
        "export const ADULT = 18;\n\nexport function isAdult(age: number): boolean {\n  return age >= ADULT;\n}\n",
    );
    fixture.write("src/age.test.ts", TESTS);
    fixture.commit("isAdult, with a weak test");
    let policy = fixture.policy(&format!(
        "[js]\ninstall = \"ln -s '{modules}' node_modules\"\n"
    ));

    let weak = fixture.gate(&policy, None).unwrap();
    let receipt = &weak.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, ["src/age.ts"]);
    assert_eq!(receipt.scope.left_out, ["src/age.test.ts"]);
    assert!(
        receipt.engines.iter().any(|e| e.starts_with("StrykerJS ")),
        "{:?}",
        receipt.engines
    );
    let missed: Vec<String> = receipt
        .mutants
        .iter()
        .filter(|m| m.result == Tested::Missed)
        .map(|m| format!("{}:{}: {}", m.file, m.line, m.mutation))
        .collect();
    assert!(
        missed.contains(&"src/age.ts:4: EqualityOperator: age > ADULT".to_string()),
        "{missed:?}"
    );
    // Nothing of it is left in the work tree.
    assert_eq!(fixture.git(&["status", "--porcelain", "--ignored"]), "");

    fixture.write(
        "src/age.test.ts",
        &format!("{TESTS}\ntest(\"18 is the edge\", () => {{\n  expect(isAdult(18) && !isAdult(17)).toBe(true);\n}});\n"),
    );
    fixture.commit("test isAdult at 17 and 18");
    let strong = fixture.gate(&policy, None).unwrap();
    let receipt = &strong.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert!(receipt.mutants.len() >= 3, "{receipt:#?}");
}

/// A package of a workspace that names StrykerJS is judged where it is,
/// installed there when it has the nearest lockfile, or none.
#[test]
#[ignore = "needs Node and FLOT_GATE_JS_MODULES; CI's gate-js job runs it"]
fn a_package_below_the_top_is_judged_where_it_is() {
    let modules = std::env::var("FLOT_GATE_JS_MODULES")
        .expect("FLOT_GATE_JS_MODULES names a node_modules with StrykerJS and vitest");
    let fixture = Fixture::with(&[
        (
            "package.json",
            "{ \"name\": \"top\", \"private\": true, \"workspaces\": [\"packages/*\"] }\n",
        ),
        ("packages/age/package.json", PACKAGE),
        (".gitignore", "target\nnode_modules\n"),
        ("packages/age/src/age.ts", "export const ADULT = 18;\n"),
    ]);
    fixture.write(
        "packages/age/src/age.ts",
        "export const ADULT = 18;\n\nexport function isAdult(age: number): boolean {\n  return age >= ADULT;\n}\n",
    );
    fixture.write("packages/age/src/age.test.ts", TESTS);
    fixture.commit("isAdult, with a weak test");
    let policy = fixture.policy(&format!(
        "[js]\ninstall = \"ln -s '{modules}' node_modules\"\n"
    ));
    let weak = fixture.gate(&policy, None).unwrap();
    let receipt = &weak.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, ["packages/age/src/age.ts"]);
    let missed: Vec<String> = receipt
        .mutants
        .iter()
        .filter(|m| m.result == Tested::Missed)
        .map(|m| format!("{}:{}: {}", m.file, m.line, m.mutation))
        .collect();
    assert!(
        missed.contains(&"packages/age/src/age.ts:4: EqualityOperator: age > ADULT".to_string()),
        "{missed:?}"
    );
}

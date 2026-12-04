//! The gate's run of StrykerJS, with a StrykerJS of the test's own that
//! `npx` finds in the checkout's `node_modules/.bin`: what it is given,
//! what its report comes to, and each way it fails. Unix only, where a
//! script is a command `npx` runs.
#![cfg(unix)]

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;
use crate::engine::gate::Step;

use super::super::{gate, Request};
use super::Fixture;

/// A StrykerJS that does as the file `mode` in the checkout says:
/// `report` writes a report of two mutants of the first line of each range
/// it is given, the first caught, the second not; `fail` fails; `sleep`
/// sleeps past any budget.
const FAKE: &str = r#"#!/usr/bin/env node
const fs = require("fs");
if (process.argv[2] === "--version") { console.log("9.9.9"); process.exit(0); }
const config = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
const mode = fs.readFileSync("mode", "utf8").trim();
if (mode === "fail") { console.log("one line\nthe last line said"); process.exit(1); }
if (mode === "sleep") { setTimeout(() => {}, 600000); return; }
const files = {};
for (const range of config.mutate) {
  const [file, lines] = range.split(":");
  const line = Number(lines.split("-")[0]);
  const source = fs.readFileSync(file, "utf8");
  const text = source.split("\n")[line - 1];
  const start = { line, column: text.length - text.trimStart().length + 1 };
  const end = { line, column: text.length + 1 };
  const mutant = (id, status) => ({ id, mutatorName: "Fake", replacement: "true", status, location: { start, end } });
  files[file] = { source, mutants: [mutant("0", "Killed"), mutant("1", "Survived")] };
}
fs.writeFileSync(config.jsonReporter.fileName, JSON.stringify({ schemaVersion: "1.0", files, config }));
"#;

/// The policy's install: the fake StrykerJS, then `mode` written.
fn installing(mode: &str) -> String {
    format!(
        "budget_secs = 20\n[js]\ninstall = \"mkdir -p node_modules/.bin && cp fake.cjs node_modules/.bin/stryker && chmod +x node_modules/.bin/stryker && echo {mode} > mode\"\n"
    )
}

/// A crate that is also a package, whose commit adds `isAdult`.
fn fixture() -> Fixture {
    let fixture = Fixture::with(&[
        (
            "package.json",
            "{ \"name\": \"gated\", \"private\": true }\n",
        ),
        ("fake.cjs", FAKE),
        ("src/age.ts", "export const ADULT = 18;\n"),
    ]);
    fixture.write(
        "src/age.ts",
        "export const ADULT = 18;\nexport function isAdult(age: number): boolean {\n  return age >= ADULT;\n}\n",
    );
    fixture.commit("isAdult");
    fixture
}

#[test]
fn what_stryker_reports_is_judged_in_the_receipt_and_the_checkout_is_removed() {
    let fixture = fixture();
    let out = fixture.outside("out");
    let told = std::sync::Mutex::new(Vec::new());
    let gated = gate(&Request {
        root: fixture.root(),
        base: Some("main"),
        policy: Some(&fixture.policy(&installing("report"))),
        out: Some(&out),
        key: None,
        cache: Some(&fixture.outside("cache")),
        shard: None,
        stop: &Default::default(),
        progress: Some(&|step: &Step| told.lock().unwrap().push(step.to_string())),
    })
    .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, ["src/age.ts"]);
    assert!(receipt.engines.contains(&"StrykerJS 9.9.9".to_string()));
    let said: Vec<(u32, Tested, bool)> = receipt
        .mutants
        .iter()
        .map(|m| (m.line, m.result, m.diff.is_some()))
        .collect();
    // Only a mutant no test caught carries its diff.
    assert_eq!(
        said,
        [(2, Tested::Caught, false), (2, Tested::Missed, true)]
    );
    assert_eq!(
        receipt.mutants[1].diff.as_deref(),
        Some("-    export function isAdult(age: number): boolean {\n+    true\n")
    );
    // The changed lines, and nothing of Rust, were what it was given.
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("stryker-report.json")).unwrap()).unwrap();
    assert_eq!(
        report["config"]["mutate"],
        serde_json::json!(["src/age.ts:2-4"])
    );
    assert_eq!(report["config"]["testRunner"], "command");
    assert!(!out.join("scratch").exists());
    // StrykerJS lists no mutants before it tests them, so no `diff` line.
    let told = told.into_inner().unwrap();
    let led = |tag: &str| told.iter().any(|line| line.starts_with(tag));
    assert!(led("stryker  ") && !led("diff  "), "{told:?}");
}

#[test]
fn stryker_not_installed_failing_or_past_the_budget_is_an_error() {
    let fixture = fixture();
    let error = |policy: &str| -> String {
        let failed = fixture.gate(&fixture.policy(policy), None).err().unwrap();
        format!("{failed:#}")
    };
    let said = error("[js]\ninstall = \"echo installed; exit 3\"");
    assert!(
        said.contains("`echo installed; exit 3`, the policy's `js.install`, failed in a checkout of HEAD; its log, ")
            && said.ends_with("ends:\ninstalled"),
        "{said}"
    );
    let said = error("[js]\ninstall = \"true\"");
    assert!(said.ends_with("StrykerJS is not installed in the project: add @stryker-mutator/core and its test runner's plugin, as @stryker-mutator/vitest-runner, to devDependencies"), "{said}");
    let said = error(&installing("fail"));
    assert!(
        said.contains("StrykerJS failed; its log, ")
            && said.ends_with("one line\nthe last line said"),
        "{said}"
    );
    let said = error(&installing("sleep"));
    assert!(
        said.contains("the gate ran past its budget of 20 s, the policy's `budget_secs`, while StrykerJS tested the mutants, which it reports only once it has tested them all"),
        "{said}"
    );
}

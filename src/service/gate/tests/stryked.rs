//! The gate's run of StrykerJS, with a StrykerJS of the test's own that
//! the gate finds in the checkout's `node_modules/.bin`: what it is given,
//! what its report comes to, and each way it fails. Unix only, where a
//! script is a command.
#![cfg(unix)]

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;
use crate::engine::gate::Step;

use super::super::{gate, Request};
use super::Fixture;

mod projects;

/// A StrykerJS that does as the file `mode` in the checkout says:
/// `report` writes a report of two mutants of the first line of each range
/// it is given, the first caught, the second not; `fail` fails; `sleep`
/// sleeps past any budget; `partial` records, as StrykerJS's event
/// recorder does, those two mutants planned and the first caught, then
/// sleeps past any budget.
const FAKE: &str = r#"#!/usr/bin/env node
const fs = require("fs");
if (process.argv[2] === "--version") { console.log("9.9.9"); process.exit(0); }
const config = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
const mode = fs.readFileSync("mode", "utf8").trim();
if (mode === "fail") { console.log("one line\nthe last line said"); process.exit(1); }
if (mode === "sleep") { setTimeout(() => {}, 600000); return; }
const plans = [];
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
  // A plan counts lines and columns from 0, and names files in full.
  const planned = (id) => ({ id, fileName: process.cwd() + "/" + file, mutatorName: "Fake", replacement: "true",
    location: { start: { line: line - 1, column: start.column - 1 }, end: { line: line - 1, column: end.column - 1 } } });
  plans.push({ plan: "Run", mutant: planned("0") }, { plan: "Run", mutant: planned("1") });
}
if (mode === "partial") {
  const dir = config.eventReporter.baseDir;
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(dir + "/00000-onMutationTestingPlanReady.json", JSON.stringify({ mutantPlans: plans }));
  const first = Object.values(files)[0].mutants[0];
  fs.writeFileSync(dir + "/00001-onMutantTested.json", JSON.stringify({ ...first, fileName: plans[0].mutant.fileName }));
  setTimeout(() => {}, 600000);
  return;
}
fs.writeFileSync(config.jsonReporter.fileName, JSON.stringify({ schemaVersion: "1.0", files, config }));
"#;

/// The policy's install: the fake StrykerJS, then `mode` written; a
/// budget of 8 s for the fakes that sleep, which they wait out, else 60.
fn installing(mode: &str) -> String {
    let budget = if matches!(mode, "sleep" | "partial") {
        8
    } else {
        60
    };
    format!(
        "budget_secs = {budget}\n[js]\ninstall = \"mkdir -p node_modules/.bin && cp fake.cjs node_modules/.bin/stryker && chmod +x node_modules/.bin/stryker && echo {mode} > mode\"\n"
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
    // Rust too, none of its mutants tested.
    fixture.edit(
        "pub fn add",
        "pub fn one() -> u32 {\n    1\n}\n\npub fn add",
    );
    fixture.commit("one");
    let policy = format!("{}[rust]\nexclude_re = [\".\"]\n", installing("report"));
    let (gated, told) = told(&fixture, &policy);
    let gated = gated.unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, ["src/age.ts", "src/lib.rs"]);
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
    let out = gated.path.parent().unwrap();
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("stryker-report.json")).unwrap()).unwrap();
    assert_eq!(
        report["config"]["mutate"],
        serde_json::json!(["src/age.ts:2-4"])
    );
    assert_eq!(report["config"]["testRunner"], "command");
    let out = gated.path.parent().unwrap();
    assert!(!out.join("scratch").exists());
    // cargo-mutants lists the Rust's mutants; StrykerJS lists none before
    // it tests them, so a change to it alone has no `diff` line.
    let led = |told: &[String], tag: &str| told.iter().any(|line| line.starts_with(tag));
    assert!(led(&told, "stryker  ") && led(&told, "diff  "), "{told:?}");
    fixture.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let (_, told) = self::told(&fixture, &installing("report"));
    assert!(led(&told, "stryker  ") && !led(&told, "diff  "), "{told:?}");
    // A change to nothing: no mutant in it.
    let (_, told) = self::told(&Fixture::new(), "");
    assert!(
        told.iter()
            .any(|line| line == "diff  no mutant in the change"),
        "{told:?}"
    );
}

/// The first of two shards of the gate on HEAD by `policy`, and each step
/// it told.
fn told_shard(
    fixture: &Fixture,
    policy: &str,
) -> (anyhow::Result<super::super::Gated>, Vec<String>) {
    told_of(
        fixture,
        policy,
        Some(crate::core::gate::Shard { k: 0, n: 2 }),
    )
}

/// The gate on HEAD by `policy`, and each step it told.
fn told(fixture: &Fixture, policy: &str) -> (anyhow::Result<super::super::Gated>, Vec<String>) {
    told_of(fixture, policy, None)
}

pub(super) fn told_of(
    fixture: &Fixture,
    policy: &str,
    shard: Option<crate::core::gate::Shard>,
) -> (anyhow::Result<super::super::Gated>, Vec<String>) {
    let told = std::sync::Mutex::new(Vec::new());
    let gated = gate(&Request {
        root: fixture.root(),
        base: Some("main"),
        policy: Some(&fixture.policy(policy)),
        out: Some(&fixture.outside("out")),
        key: None,
        cache: Some(&fixture.outside("cache")),
        shard,
        stop: &Default::default(),
        progress: Some(&|step: &Step| told.lock().unwrap().push(step.to_string())),
    });
    (gated, told.into_inner().unwrap())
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
    // Nor is one that says a version and fails.
    let failing = "[js]\ninstall = \"mkdir -p node_modules/.bin && printf '#!/bin/sh\\\\necho 10.1.1\\\\nexit 1\\\\n' > node_modules/.bin/stryker && chmod +x node_modules/.bin/stryker\"";
    let said = error(failing);
    assert!(
        said.contains("StrykerJS is not installed in the project: "),
        "{said}"
    );
    let said = error(&installing("fail"));
    assert!(
        said.contains("StrykerJS failed; its log, ")
            && said.ends_with("one line\nthe last line said"),
        "{said}"
    );
    // StrykerJS takes no shard: refused before anything is tested.
    let (gated, told) = self::told_shard(&fixture, &installing("report"));
    let said = format!("{:#}", gated.err().unwrap());
    assert!(said.ends_with("--shard judges Rust alone for now, and the change has JavaScript or TypeScript the gate judges: run it whole"), "{said}");
    assert!(
        !told.iter().any(|line| line.starts_with("stryker  ")),
        "{told:?}"
    );
    // A package alone: cargo-mutants listing the crate's mutants would
    // spend the 8 s, on a busy runner all of them.
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("no crate");
    let said = error(&installing("sleep"));
    assert!(
        said.contains("the gate ran past its budget of 8 s, the policy's `budget_secs`, while StrykerJS tested the mutants, before it had tested any; its log is "),
        "{said}"
    );
}

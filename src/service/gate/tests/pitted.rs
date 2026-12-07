//! The gate's run of PIT, with a Maven of the test's own, a Python script
//! that reads the profile the gate adds to the POM: what it is given, what
//! its report comes to, and each way it fails. Unix only, where the tests
//! run Python as `python3`.
#![cfg(unix)]

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::super::Gated;
use super::{short, Fixture};

/// A Maven that does as its first argument says. It reads the classes to
/// mutate from the `flot-gate` profile of `pom.xml` and, for each `>=` of
/// their files, writes two mutants to `mutations.xml` where
/// `-Dflot.reports` says: the negation caught, the boundary not. A line
/// with `->` is a lambda PIT's filter of static initializers leaves out:
/// mutated only when the profile turns the filter off, and then only it is.
/// `none` writes no report, as PIT when it makes no mutant; `fail` fails,
/// and `statics-fail` with the filter off; `sleep` sleeps
/// past any budget before it writes, and `statics-sleep` with the filter
/// off; `unstarted` writes the second as not
/// started; `partial` does, then sleeps past any budget.
const FAKE: &str = r#"import os, re, sys, time
mode, args = sys.argv[1], sys.argv[2:]
if args == ["--version"]:
    print("Apache Maven 9.9.9")
    sys.exit(0)
pom = open("pom.xml").read()
print("profile", "<id>flot-gate</id>" in pom, re.findall(r"<threads>(\d+)</threads>", pom))
statics = "<value>-FSTATI</value>" in pom
if mode == "fail" or (mode == "statics-fail" and statics):
    print("one line\nthe last line said")
    sys.exit(1)
if mode == "none":
    sys.exit(0)
if mode == "sleep" or (mode == "statics-sleep" and statics):
    time.sleep(600)
reports = [a.split("=", 1)[1] for a in args if a.startswith("-Dflot.reports=")][0]
targets = re.findall(r"<param>([^<$]+)</param>", pom)
print("targets", " ".join(targets))
out = []
for target in targets:
    package, _, name = target.rpartition(".")
    path = os.path.join("src/main/java", *package.split("."), name + ".java")
    lines = open(path).read().split("\n")
    method = None
    for at, line in enumerate(lines):
        found = re.search(r"boolean (\w+)\(", line)
        method = found.group(1) if found else method
        if ">=" not in line or ("->" in line) != statics:
            continue
        for status, words in (("KILLED", "negated conditional"), ("SURVIVED", "changed conditional boundary")):
            if mode in ("partial", "unstarted") and words.startswith("changed"):
                status = "NOT_STARTED"
            out.append("<mutation detected='x' status='%s'><sourceFile>%s.java</sourceFile><mutatedClass>%s</mutatedClass><mutatedMethod>%s</mutatedMethod><lineNumber>%d</lineNumber><description>%s</description></mutation>" % (status, name, target, method, at + 1, words))
os.makedirs(reports, exist_ok=True)
open(os.path.join(reports, "mutations.xml"), "w").write("<mutations>\n" + "\n".join(out) + "\n</mutations>\n")
if mode == "partial":
    time.sleep(600)
"#;

/// A policy whose Maven is [`FAKE`] in `mode`, with a budget of `budget`
/// seconds.
pub(super) fn policy(mode: &str, budget: u64) -> String {
    format!("budget_secs = {budget}\n[java]\nmaven = \"python3 fake.py {mode}\"\n")
}

/// `minor`, which the change does not touch, though it has a `>=`.
const BASE: &str = "package a;\n\npublic final class Age {\n    public static boolean minor(int age) {\n        return !(age >= 18);\n    }\n";

/// Maven projects at `dirs`, whose commit adds `isAdult` to each, a test,
/// and `package-info.java`, and removes the crate: cargo-mutants listing
/// its mutants would spend the budgets of a few seconds these gates run
/// out of.
pub(super) fn fixture(dirs: &[&str]) -> Fixture {
    let at = |dir: &str, name: &str| match dir {
        "" => name.to_string(),
        dir => format!("{dir}/{name}"),
    };
    let files: Vec<(String, String)> = dirs
        .iter()
        .flat_map(|dir| {
            [
                (
                    at(dir, "pom.xml"),
                    "<project>\n  <artifactId>age</artifactId>\n</project>\n".into(),
                ),
                (at(dir, "fake.py"), FAKE.to_string()),
                (at(dir, "src/main/java/a/Age.java"), format!("{BASE}}}\n")),
            ]
        })
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let fixture = Fixture::with(&files);
    for dir in dirs {
        let age = format!("{BASE}\n    public static boolean isAdult(int age) {{\n        return age >= 18;\n    }}\n}}\n");
        fixture.write(&at(dir, "src/main/java/a/Age.java"), &age);
        fixture.write(
            &at(dir, "src/main/java/a/package-info.java"),
            "/** Ages. */\npackage a;\n",
        );
        fixture.write(
            &at(dir, "src/test/java/a/AgeTest.java"),
            "package a;\nclass AgeTest {}\n",
        );
    }
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("isAdult");
    fixture
}

#[test]
fn the_mutants_of_the_changed_lines_of_the_changed_classes_are_judged() {
    let fixture = fixture(&[""]);
    let gated = fixture
        .gate(&fixture.policy(&policy("report", 60)), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.engines, ["PIT 1.30.2"]);
    let said: Vec<(&str, u32, &str, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.mutation.as_str(), m.result))
        .collect();
    // `minor`'s `>=` is mutated too, but not on a changed line: not judged.
    let file = "src/main/java/a/Age.java";
    assert_eq!(
        said,
        [
            (
                file,
                9,
                "changed conditional boundary in Age.isAdult",
                Tested::Missed
            ),
            (
                file,
                9,
                "negated conditional in Age.isAdult",
                Tested::Caught
            ),
        ]
    );
    assert_eq!(receipt.mutants[0].diff, None);
    assert_eq!(
        receipt.mutants[0].code,
        crate::core::digest::bytes(b"return age >= 18;")
    );
    assert_eq!(receipt.scope.judged, [file]);
    let unproven: Vec<&str> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| u.path.as_str())
        .collect();
    assert_eq!(unproven, ["src/main/java/a/package-info.java"]);
    assert_eq!(receipt.scope.left_out, ["src/test/java/a/AgeTest.java"]);
    let out = gated.path.parent().unwrap();
    let log = std::fs::read_to_string(out.join("pit.log")).unwrap();
    assert_eq!(log, "profile True ['1']\ntargets a.Age\n");
    // Each changed file has a mutant on its changed lines: PIT runs once.
    assert!(!out.join("pit-statics.log").exists());
    assert!(!out.join("scratch").exists());
}

#[test]
fn maven_not_running_pit_failing_or_past_the_budget_is_an_error() {
    let fixture = fixture(&[""]);
    let error = |policy: &str| -> String {
        let failed = fixture.gate(&fixture.policy(policy), None).err().unwrap();
        format!("{failed:#}")
    };
    let said = error("[java]\nmaven = \"echo maven\"");
    assert!(said.ends_with("Maven does not run for the project: install it, or name how to run it in the policy's `java.maven`, as `./mvnw`"), "{said}");
    let said = error("[java]\nmaven = \"echo 'Apache Maven 3'; exit 3; true\"");
    assert!(
        said.contains("Maven does not run for the project"),
        "{said}"
    );
    let said = error(&policy("fail", 60));
    assert!(
        said.contains("PIT failed; its log, ") && said.ends_with("one line\nthe last line said"),
        "{said}"
    );
    let said = error(&policy("unstarted", 60));
    assert!(
        said.ends_with("PIT never tested src/main/java/a/Age.java:9: changed conditional boundary in Age.isAdult"),
        "{said}"
    );
    let (budget, said) = short(
        |budget| error(&policy("sleep", budget)),
        |said| said.contains(", while PIT tested the mutants"),
    );
    assert!(
        said.contains(&format!("the gate ran past its budget of {budget} s, the policy's `budget_secs`, while PIT tested the mutants; its log is ")),
        "{said}"
    );
}

#[test]
fn what_pit_tested_before_the_budget_stopped_it_is_judged_and_a_project_it_never_reached_is_an_error(
) {
    let two = fixture(&["api", "web"]);
    let (budget, failed) = short(
        |budget| {
            let gated = two.gate(&two.policy(&policy("partial", budget)), None);
            format!("{:#}", gated.err().unwrap())
        },
        |failed| failed.ends_with("tested the projects in web"),
    );
    assert!(
        failed.ends_with(&format!("the gate's budget of {budget} s, the policy's `budget_secs`, ran out before PIT tested the projects in web")),
        "{failed}"
    );
    // A project below the top needs nothing at the top.
    let fixture = fixture(&["api"]);
    let (_, gated) = short(
        |budget| fixture.gate(&fixture.policy(&policy("partial", budget)), None),
        |gated| {
            let tested = |gated: &Gated| !gated.envelope.receipt.mutants.is_empty();
            gated.as_ref().is_ok_and(tested)
        },
    );
    let receipt = gated.unwrap().envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    let said: Vec<(&str, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.result))
        .collect();
    assert_eq!(said, [("api/src/main/java/a/Age.java", Tested::Caught)]);
    assert_eq!(
        receipt.untested,
        ["api/src/main/java/a/Age.java:9: changed conditional boundary in Age.isAdult"]
    );
}

mod statics;

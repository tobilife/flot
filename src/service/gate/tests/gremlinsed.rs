//! The gate's run of gremlins, with a gremlins of the test's own, a Python
//! script that reads the lines to mutate as gremlins does, from git: what
//! it is given, what its lines come to, and each way it fails. Unix only,
//! where the tests run Python as `python3`.
#![cfg(unix)]

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::super::Gated;
use super::{short, Fixture};

mod sharded;

/// A gremlins that does as its first argument says. It reads the lines
/// to mutate from `git diff --relative --merge-base HEAD`, as gremlins
/// does, and makes two mutants of each `>=` a line it adds holds. Dry, it
/// lists them; else it says the negation was caught and the boundary was
/// not. `fail` fails; `sleep` sleeps past any budget, dry; `partial`
/// sleeps past any budget once it has said what the first came to.
const FAKE: &str = r#"import subprocess, sys, time
mode, args = sys.argv[1], sys.argv[2:]
if args == ["--version"]:
    print("gremlins version v9.9.9 linux/amd64")
    sys.exit(0)
if mode == "fail":
    print("one line\nthe last line said")
    sys.exit(1)
dry = "--dry-run" in args
if dry and mode == "sleep":
    time.sleep(600)
diff = subprocess.run(["git", "diff", "--relative", "--merge-base", "HEAD"],
                      capture_output=True, text=True, check=True).stdout
found, name, line = [], None, 0
for text in diff.split("\n"):
    if text.startswith("+++ "):
        name = text[6:] if text.startswith("+++ b/") else None
    elif text.startswith("@@ "):
        line = int(text.split("+")[1].split(",")[0].split(" ")[0])
    elif text.startswith("+") and name:
        if name.endswith(".go") and " >= " in text:
            found.append((name, line, text.index(">=")))
        line += 1
    elif text.startswith(" "):
        line += 1
if not dry:
    print("asked", " ".join(a for a in args if a.startswith("--") and a != "--diff" or a.isdigit()))
for name, line, column in found:
    for kind, outcome in (("CONDITIONALS_NEGATION", "KILLED"), ("CONDITIONALS_BOUNDARY", "LIVED")):
        print("%12s %s at %s:%d:%d" % ("RUNNABLE" if dry else outcome, kind, name, line, column), flush=True)
        if mode == "partial" and not dry:
            time.sleep(600)
"#;

/// A policy whose gremlins is [`FAKE`] in `mode`, with a budget of
/// `budget` seconds.
pub(super) fn policy(mode: &str, budget: u64) -> String {
    format!("budget_secs = {budget}\n[go]\ngremlins = \"python3 fake.py {mode}\"\n")
}

/// `Minor`, which the change does not touch, though it has a `>=`.
const BASE: &str =
    "package age\n\nconst Adult = 18\n\nfunc Minor(age int) bool {\n\treturn !(age >= Adult)\n}\n";

/// Go modules at `dirs`, whose commit adds `IsAdult` to each and a test of
/// it, and removes the crate: cargo-mutants listing its mutants would
/// spend the budgets of a few seconds these gates run out of.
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
                    at(dir, "go.mod"),
                    "module example.com/age\n\ngo 1.22\n".into(),
                ),
                (at(dir, "fake.py"), FAKE.to_string()),
                (at(dir, "age/age.go"), BASE.to_string()),
            ]
        })
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let fixture = Fixture::with(&files);
    for dir in dirs {
        let age = format!("{BASE}\nfunc IsAdult(age int) bool {{\n\treturn age >= Adult\n}}\n");
        fixture.write(&at(dir, "age/age.go"), &age);
        fixture.write(&at(dir, "age/age_test.go"), "package age\n");
    }
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("IsAdult");
    fixture
}

#[test]
fn the_mutants_of_the_changed_lines_alone_are_judged() {
    let fixture = fixture(&[""]);
    let gated = fixture
        .gate(&fixture.policy(&policy("report", 60)), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert!(receipt.engines.contains(&"gremlins 9.9.9".to_string()));
    let said: Vec<(&str, u32, &str, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.mutation.as_str(), m.result))
        .collect();
    // `Minor`'s `>=` is not on a changed line: no mutant of it.
    assert_eq!(
        said,
        [
            (
                "age/age.go",
                10,
                "replace >= with < in IsAdult",
                Tested::Caught
            ),
            (
                "age/age.go",
                10,
                "replace >= with > in IsAdult",
                Tested::Missed
            ),
        ]
    );
    assert_eq!(
        receipt.mutants[1].diff.as_deref(),
        Some("-\treturn age >= Adult\n+\treturn age > Adult\n")
    );
    assert_eq!(
        receipt.mutants[1].code,
        crate::core::digest::bytes(b"return age >= Adult")
    );
    assert_eq!(receipt.scope.judged, ["age/age.go"]);
    assert_eq!(receipt.scope.left_out, ["age/age_test.go"]);
    let out = gated.path.parent().unwrap();
    let log = std::fs::read_to_string(out.join("gremlins.log")).unwrap();
    assert!(log.starts_with("asked --invert-logical --invert-loopctrl --invert-bitwise --invert-bwassign --invert-assignments --remove-self-assignments --workers 1\n"), "{log}");
    assert!(!out.join("scratch").exists());
}

#[test]
fn gremlins_not_installed_failing_or_past_the_budget_is_an_error() {
    let fixture = fixture(&[""]);
    let error = |policy: &str| -> String {
        let failed = fixture.gate(&fixture.policy(policy), None).err().unwrap();
        format!("{failed:#}")
    };
    let said = error("[go]\ngremlins = \"echo gremlins\"");
    assert!(said.ends_with("gremlins is not installed for the module: `go install github.com/go-gremlins/gremlins/cmd/gremlins@latest`, or name how to run it in the policy's `go.gremlins`"), "{said}");
    // One that says its version and fails is none either.
    let said = error("[go]\ngremlins = \"echo 'gremlins version 1'; exit 3; true\"");
    assert!(
        said.contains("gremlins is not installed for the module"),
        "{said}"
    );
    let said = error(&policy("fail", 60));
    assert!(
        said.contains(
            "gremlins failed listing the mutants or running the tests unmutated; its log, "
        ) && said.ends_with("one line\nthe last line said"),
        "{said}"
    );
    let (budget, said) = short(
        |budget| error(&policy("sleep", budget)),
        |said| said.contains(", while gremlins listed the mutants and ran the tests unmutated"),
    );
    assert!(
        said.ends_with(&format!("the gate ran past its budget of {budget} s, the policy's `budget_secs`, while gremlins listed the mutants and ran the tests unmutated")),
        "{said}"
    );
}

#[test]
fn what_gremlins_tested_before_the_budget_stopped_it_is_judged_and_a_module_it_never_reached_is_an_error(
) {
    let two = fixture(&["api", "web"]);
    let (budget, failed) = short(
        |budget| {
            let gated = two.gate(&two.policy(&policy("partial", budget)), None);
            format!("{:#}", gated.err().unwrap())
        },
        |failed| failed.ends_with("tested the modules in web"),
    );
    assert!(
        failed.ends_with(&format!("the gate's budget of {budget} s, the policy's `budget_secs`, ran out before gremlins tested the modules in web")),
        "{failed}"
    );
    // A module below the top needs nothing at the top.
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
    assert_eq!(said, [("api/age/age.go", Tested::Caught)]);
    assert_eq!(
        receipt.untested,
        ["api/age/age.go:10: replace >= with > in IsAdult"]
    );
}

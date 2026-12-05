//! The gate's run of mutmut, with a mutmut of the test's own, a Python
//! script: what it is given, what its files come to, and each way it
//! fails. Unix only, where the tests run Python as `python3`.
#![cfg(unix)]

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::super::Gated;
use super::{short, Fixture};

mod sharded;

/// A mutmut that does as the file `mode` in its project says. Asked for
/// no mutant by name, it makes two of each `return` of each file under
/// `src`, returning `None` and its negation, writes them as mutmut 3.10
/// does, and says nothing matches, unless `mode` is `fail`, when it fails,
/// or `sleep`, when it sleeps past any budget; `dirmeta` makes each `.meta`
/// a directory. Asked for mutants by name, it says each returning `None`
/// was caught and each negation was not, unless `mode` is `partial`, when
/// it says the first was caught and sleeps past any budget.
const FAKE: &str = r#"import json, os, sys, time
if sys.argv[1] == "--version":
    print("mutmut, version 9.9.9")
    sys.exit(0)
mode = open("mode").read().strip()
names = [arg for arg in sys.argv[2:] if not arg.startswith("--") and not arg.isdigit()]
if names == ["flot-gate-lists-the-mutants"]:
    if mode == "fail":
        print("one line\nthe last line said")
        sys.exit(2)
    if mode == "sleep":
        time.sleep(600)
    for top, _, files in os.walk("src"):
        for file in files:
            path = os.path.join(top, file)
            lines = open(path).read().split("\n")
            meta = {"exit_code_by_key": {}, "source_span_by_key": {}}
            out = []
            for at, line in enumerate(lines):
                if not line.startswith("    return "):
                    continue
                name = lines[at - 1].split("def ")[1].split("(")[0]
                expr = line[len("    return "):]
                for n, made in ((1, "None"), (2, "not (" + expr + ")")):
                    key = "src." + "x_" + name + "__mutmut_" + str(n)
                    meta["exit_code_by_key"][key] = None
                    meta["source_span_by_key"][key] = [at + 1, 11, at + 1, len(line)]
                    out += ["def x_" + name + "__mutmut_" + str(n) + "(age):", "    return " + made, ""]
                out += ["def x_" + name + "__mutmut_orig(age):", line, ""]
            os.makedirs(os.path.join("mutants", top), exist_ok=True)
            open(os.path.join("mutants", path), "w").write("\n".join(out))
            json.dump(meta, open(os.path.join("mutants", path + ".meta"), "w"))
            if mode == "dirmeta":
                os.remove(os.path.join("mutants", path + ".meta"))
                os.makedirs(os.path.join("mutants", path + ".meta"))
    print("AssertionError: Filtered for specific mutants, but nothing matches")
    sys.exit(1)
print("asked for", " ".join(names))
for top, _, files in os.walk("mutants"):
    for file in [f for f in files if f.endswith(".meta")]:
        path = os.path.join(top, file)
        meta = json.load(open(path))
        for key in meta["exit_code_by_key"]:
            if key in names:
                meta["exit_code_by_key"][key] = 1 if key.endswith("__mutmut_1") else 0
                if mode == "partial" and key != names[0]:
                    meta["exit_code_by_key"][key] = None
        json.dump(meta, open(path, "w"))
if mode == "partial":
    time.sleep(600)
"#;

/// A policy whose install writes `mode` and whose mutmut is [`FAKE`], with
/// a budget of `budget` seconds.
fn policy(mode: &str, budget: u64) -> String {
    format!(
        "budget_secs = {budget}\n[python]\ninstall = \"echo {mode} > mode\"\nmutmut = \"python3 fake.py\"\n"
    )
}

/// The base of a Python project at `dir`: `minor`, which the change does
/// not touch.
fn project(dir: &str) -> Vec<(String, String)> {
    let at = |name: &str| match dir {
        "" => name.to_string(),
        dir => format!("{dir}/{name}"),
    };
    vec![
        (at("pyproject.toml"), "[project]\nname = \"age\"\n".into()),
        (at("fake.py"), FAKE.into()),
        (
            at("src/age.py"),
            "ADULT = 18\n\n\ndef minor(age):\n    return age < ADULT\n".into(),
        ),
    ]
}

/// Python projects at `dirs`, whose commit adds `is_adult` to each and
/// `tools/gen.py`, which their mutmut does not mutate, and removes the
/// crate: cargo-mutants listing its mutants would spend the budgets of a
/// few seconds these gates run out of, on a busy runner all of one.
fn fixture(dirs: &[&str]) -> Fixture {
    let files: Vec<(String, String)> = dirs.iter().flat_map(|dir| project(dir)).collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let fixture = Fixture::with(&files);
    for dir in dirs {
        let at = |name: &str| match *dir {
            "" => name.to_string(),
            dir => format!("{dir}/{name}"),
        };
        let age = "ADULT = 18\n\n\ndef minor(age):\n    return age < ADULT\n\n\ndef is_adult(age):\n    return age >= ADULT\n";
        fixture.write(&at("src/age.py"), age);
        fixture.write(&at("tools/gen.py"), "print(1)\n");
    }
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("is_adult");
    fixture
}

#[test]
fn the_mutants_of_the_changed_lines_are_judged_and_a_file_mutmut_does_not_mutate_is_unproven() {
    let fixture = fixture(&[""]);
    let gated = fixture
        .gate(&fixture.policy(&policy("report", 60)), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert!(receipt.engines.contains(&"mutmut 9.9.9".to_string()));
    let said: Vec<(&str, u32, &str, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.mutation.as_str(), m.result))
        .collect();
    assert_eq!(
        said,
        [
            (
                "src/age.py",
                9,
                "replace return age >= ADULT with return None in is_adult",
                Tested::Caught
            ),
            (
                "src/age.py",
                9,
                "replace return age >= ADULT with return not (age >= ADULT) in is_adult",
                Tested::Missed
            ),
        ]
    );
    assert_eq!(
        receipt.mutants[1].diff.as_deref(),
        Some("-    return age >= ADULT\n+    return not (age >= ADULT)\n")
    );
    assert_eq!(
        receipt.mutants[1].code,
        crate::core::digest::bytes(b"age >= ADULT")
    );
    assert_eq!(receipt.scope.judged, ["src/age.py"]);
    let unproven: Vec<&str> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| u.path.as_str())
        .collect();
    assert_eq!(unproven, ["tools/gen.py"]);
    assert!(receipt.scope.unproven[0]
        .reason
        .starts_with("mutmut does not mutate it"));
    // Only the mutants of the changed lines were asked for, at once as
    // many as the policy says.
    let out = gated.path.parent().unwrap();
    let log = std::fs::read_to_string(out.join("mutmut.log")).unwrap();
    assert_eq!(
        log.trim(),
        "asked for src.x_is_adult__mutmut_1 src.x_is_adult__mutmut_2"
    );
    assert!(!out.join("scratch").exists());
}

#[test]
fn mutmut_not_installed_failing_or_past_the_budget_is_an_error() {
    let fixture = fixture(&[""]);
    let error = |policy: &str| -> String {
        let failed = fixture.gate(&fixture.policy(policy), None).err().unwrap();
        format!("{failed:#}")
    };
    let said = error("[python]\ninstall = \"echo installed; exit 3\"");
    assert!(
        said.contains("`echo installed; exit 3`, the policy's `python.install`, failed in a checkout of HEAD; its log, ")
            && said.ends_with("ends:\ninstalled"),
        "{said}"
    );
    let said = error("[python]\ninstall = \"true\"\nmutmut = \"echo mutmut\"");
    assert!(said.ends_with("mutmut is not installed in the project: add mutmut to its development dependencies, or name how to run it in the policy's `python.mutmut`"), "{said}");
    // One that says its version and fails is none either.
    let said =
        error("[python]\ninstall = \"true\"\nmutmut = \"echo 'mutmut, version 1'; exit 3; true\"");
    assert!(
        said.ends_with("or name how to run it in the policy's `python.mutmut`"),
        "{said}"
    );
    let said = error(&policy("dirmeta", 60));
    assert!(
        said.contains("cannot read ")
            && said.ends_with("mutants/src/age.py.meta: Is a directory (os error 21)"),
        "{said}"
    );
    let said = error(&policy("fail", 60));
    assert!(
        said.contains("mutmut failed making the mutants or running the tests unmutated; its log, ")
            && said.ends_with("one line\nthe last line said"),
        "{said}"
    );
    let (budget, said) = short(
        |budget| error(&policy("sleep", budget)),
        |said| said.contains(", while mutmut made the mutants and ran the tests unmutated"),
    );
    assert!(
        said.ends_with(&format!("the gate ran past its budget of {budget} s, the policy's `budget_secs`, while mutmut made the mutants and ran the tests unmutated")),
        "{said}"
    );
}

#[test]
fn what_mutmut_tested_before_the_budget_stopped_it_is_judged_and_a_project_it_never_reached_is_an_error(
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
        failed.ends_with(&format!("the gate's budget of {budget} s, the policy's `budget_secs`, ran out before mutmut tested the projects in web")),
        "{failed}"
    );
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
    assert_eq!(said, [("api/src/age.py", Tested::Caught)]);
    assert_eq!(
        receipt.untested,
        ["api/src/age.py:9: replace return age >= ADULT with return not (age >= ADULT) in is_adult"]
    );
    let unproven: Vec<&str> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| u.path.as_str())
        .collect();
    assert_eq!(unproven, ["api/tools/gen.py"]);
}

#[test]
fn only_a_change_to_python_with_a_project_above_it_needs_nothing_at_the_top() {
    let fixture = fixture(&["api"]);
    let receipt = fixture
        .gate(&fixture.policy(&policy("report", 60)), None)
        .unwrap()
        .envelope
        .receipt;
    assert_eq!(receipt.scope.judged, ["api/src/age.py"]);
}

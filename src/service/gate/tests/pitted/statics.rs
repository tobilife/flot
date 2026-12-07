//! PIT run again with its filter of static initializers off, for a changed
//! file it made no mutant of: a lambda kept in a static field.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::super::short;
use super::{fixture, policy};

/// `ADULT`, which the change adds on line 6, and `OLD`, which it does not
/// touch.
const RULES: &str = "package a;\n\npublic interface Rules {\n    boolean test(int age);\n\n    Rules ADULT = age -> age >= 18;\n\n    Rules OLD = age -> age >= 65;\n}\n";

#[test]
fn what_pit_leaves_out_as_static_is_mutated_again_and_what_survives_proves_nothing() {
    let fixture = fixture(&[""]);
    fixture.git(&["branch", "-f", "main", "HEAD"]);
    let file = "src/main/java/a/Rules.java";
    fixture.write(
        file,
        &RULES.replace("    Rules ADULT = age -> age >= 18;\n\n", ""),
    );
    fixture.commit("old");
    fixture.git(&["branch", "-f", "main", "HEAD"]);
    fixture.write(file, RULES);
    fixture.commit("adult");
    let gated = fixture
        .gate(&fixture.policy(&policy("report", 60)), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    let said: Vec<(&str, u32, &str, Tested)> = receipt
        .mutants
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.mutation.as_str(), m.result))
        .collect();
    assert_eq!(
        said,
        [(file, 6, "negated conditional in Rules.test", Tested::Caught)]
    );
    let unproven: Vec<(&str, &str)> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), u.reason.as_str()))
        .collect();
    assert_eq!(unproven, [(file, "its mutants on line 6 are of code PIT mutates only with its filter of static initializers (FSTATI) off, and no test caught them: a class's static initializer runs once in a JVM, before PIT puts a mutant in, so they may never have run")]);
    let out = gated.path.parent().unwrap();
    let log = |name: &str| std::fs::read_to_string(out.join(name)).unwrap();
    assert_eq!(log("pit.log"), "profile True ['1']\ntargets a.Rules\n");
    assert_eq!(log("pit-statics.log"), log("pit.log"));
    assert_eq!(fixture.git(&["status", "--porcelain", "--ignored"]), "");

    // PIT failing with the filter off leaves the file unproven, saying so.
    let gated = fixture
        .gate(&fixture.policy(&policy("statics-fail", 60)), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert!(receipt.mutants.is_empty(), "{receipt:#?}");
    let out = gated.path.parent().unwrap();
    let reason = format!("PIT made no mutant of its changed lines, and it failed; its log is {} when PIT ran again to mutate what runs as a class is initialized (its filter FSTATI off)", out.join("pit-statics.log").display());
    let unproven: Vec<(&str, &str)> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), u.reason.as_str()))
        .collect();
    assert_eq!(unproven, [(file, reason.as_str())]);

    // The budget running out as it runs again leaves the file unproven too.
    let reached = |gated: &anyhow::Result<crate::service::gate::Gated>| {
        gated.as_ref().is_ok_and(|gated| {
            let unproven = &gated.envelope.receipt.scope.unproven;
            unproven
                .iter()
                .any(|u| u.reason.contains("the budget ran out"))
        })
    };
    let (_, gated) = short(
        |budget| fixture.gate(&fixture.policy(&policy("statics-sleep", budget)), None),
        reached,
    );
    let receipt = gated.unwrap().envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert_eq!(receipt.scope.unproven.len(), 1, "{receipt:#?}");
    assert_eq!(receipt.scope.unproven[0].reason, "PIT made no mutant of its changed lines, and the budget ran out when PIT ran again to mutate what runs as a class is initialized (its filter FSTATI off)");
}

#[test]
fn no_report_from_a_pit_that_ran_is_no_mutant() {
    let fixture = fixture(&[""]);
    let gated = fixture
        .gate(&fixture.policy(&policy("none", 60)), None)
        .unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert!(receipt.mutants.is_empty(), "{receipt:#?}");
    let unproven: Vec<&str> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| u.path.as_str())
        .collect();
    assert_eq!(
        unproven,
        [
            "src/main/java/a/package-info.java",
            "src/main/java/a/Age.java"
        ]
    );
}

//! The tests near a change run first on the schemata: those of the modules
//! its mutants are in. What they do not catch, the whole of the tests is
//! run on, as before.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::{short, Fixture};

/// `a`, whose own test catches only some of the mutants of `double`, and
/// `b`, whose test catches the rest.
fn fixture(near_test: &str) -> Fixture {
    let fixture = Fixture::new();
    fixture.edit("pub fn add", "pub mod a;\npub mod b;\n\npub fn add");
    fixture.write("src/a.rs", "");
    fixture.write(
        "src/b.rs",
        "#[cfg(test)]\nmod tests {\n    #[test]\n    fn doubles_three() {\n        assert_eq!(super::super::a::double(3), 6);\n    }\n}\n",
    );
    fixture.commit("a and b");
    fixture.git(&["branch", "-f", "main", "HEAD"]);
    fixture.write(
        "src/a.rs",
        &format!("pub fn double(x: u32) -> u32 {{\n    x * 2\n}}\n\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn near() {{\n        {near_test}\n    }}\n}}\n"),
    );
    fixture.commit("double");
    fixture
}

/// The gate's `schemata.log` for `fixture`, which passes.
fn log(fixture: &Fixture) -> String {
    let gated = fixture.gate(&fixture.policy(""), None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap()
}

#[test]
fn when_the_tests_near_catch_every_mutant_the_rest_never_run() {
    let log = log(&fixture("assert_eq!(super::double(3), 6);"));
    assert!(
        log.contains("s  ran the 1 test near the change, which caught 4 mutants\n"),
        "{log}"
    );
    assert!(!log.contains(" unmutated, then "), "{log}");
}

#[test]
fn what_the_tests_near_do_not_catch_all_the_tests_run_on() {
    // `double(0)` is 0 by `x / 2` and by `0` too: only `b`'s test tells.
    let log = log(&fixture("assert_eq!(super::double(0), 0);"));
    assert!(
        log.contains("s  ran the 1 test near the change, which caught 2 mutants\n"),
        "{log}"
    );
    assert!(
        log.contains(" unmutated, then 2 mutants they reached, 2 caught\n"),
        "{log}"
    );
}

#[test]
fn tests_near_that_fail_unmutated_conclude_nothing() {
    let log = log(&fixture(
        "assert!(std::env::var_os(\"FLOT_SCHEMATA_TRACE\").is_none());",
    ));
    assert!(
        log.contains("s  ran the tests near the change, which failed: the tests of "),
        "{log}"
    );
}

/// Before the budget ran out in the whole of the tests, unmutated, what the
/// tests near caught stands, and the rest is untested.
#[test]
fn what_the_tests_near_caught_stands_when_the_budget_runs_out_in_the_rest() {
    let fixture = fixture("assert_eq!(super::double(3), 6);");
    fixture.edit(
        "#[cfg(test)]",
        "pub fn seven() -> u32 {\n    7\n}\n\n#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);\n    }\n\n    #[test]\n    fn waits() {\n        std::thread::sleep(std::time::Duration::from_secs(600));\n    }",
    );
    fixture.commit("seven, and a test that waits");
    fixture.git(&["branch", "-f", "main", "HEAD~2"]);
    let (_, gated) = short(
        |budget| {
            let policy = format!("budget_secs = {budget}\n[rust]\ntimeout_secs = 900");
            fixture.gate(&fixture.policy(&policy), None)
        },
        |gated| {
            gated.as_ref().is_ok_and(|gated| {
                let receipt = &gated.envelope.receipt;
                receipt.mutants.len() == 4 && receipt.untested.len() == 2
            })
        },
    );
    let gated = gated.unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert!(
        receipt
            .mutants
            .iter()
            .all(|m| m.file == "src/a.rs" && m.result == Tested::Caught),
        "{receipt:#?}"
    );
    assert!(
        receipt.untested.iter().all(|m| m.contains("seven")),
        "{:?}",
        receipt.untested
    );
    let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
    assert!(log.contains("s  the gate ran past its budget"), "{log}");
}

#[test]
fn a_binary_whose_tests_catch_every_mutant_leaves_the_others_unrun() {
    let fixture = Fixture::new();
    fixture.edit(
        "pub fn add",
        "pub fn double(x: u32) -> u32 {\n    x * 2\n}\n\npub fn add",
    );
    // A test of the library fails: the test step's to tell, not the gate's.
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);\n    }\n\n    #[test]\n    fn fails() {\n        panic!(\"failed\");\n    }",
    );
    fixture.write(
        "tests/it.rs",
        "#[test]\nfn doubles() {\n    assert_eq!(gated::double(3), 6);\n}\n",
    );
    fixture.commit("double");
    let log = log(&fixture);
    // The binary of the fewest tests runs first, and catches every mutant.
    assert!(
        log.contains("s  ran the 1 test of it-")
            && log.contains(" unmutated, then 4 mutants they reached, 4 caught\n"),
        "{log}"
    );
    assert!(!log.contains("do not pass unmutated"), "{log}");
    assert!(!log.contains("s  ran the 2 tests of "), "{log}");
}

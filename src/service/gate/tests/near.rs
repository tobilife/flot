//! The tests near a change run first on the schemata: those of the modules
//! its mutants are in. What they do not catch, the whole of the tests is
//! run on, as before.

use crate::core::gate::Verdict;

use super::Fixture;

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
    assert!(!log.contains("ran the tests unmutated"), "{log}");
}

#[test]
fn what_the_tests_near_do_not_catch_all_the_tests_run_on() {
    // `double(0)` is 0 by `x / 2` and by `0` too: only `b`'s test tells.
    let log = log(&fixture("assert_eq!(super::double(0), 0);"));
    assert!(
        log.contains("s  ran the 1 test near the change, which caught 2 mutants\n"),
        "{log}"
    );
    assert!(log.contains("s  ran the tests unmutated\n"), "{log}");
    assert!(log.contains("s  ran 2 mutants, 2 caught\n"), "{log}");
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

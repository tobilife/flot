//! A file a `cfg` leaves out of `cargo test` here: no test here can catch
//! a mutant of it, so none is tested, and the file proves nothing.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

#[test]
fn a_file_the_tests_do_not_build_here_is_unproven_and_its_mutants_untested() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn triple(x: u32) -> u32 {\n    x * 3\n}\n\n#[cfg(windows)]\nmod windows;\n\n#[cfg(test)]",
    );
    fixture.write(
        "src/windows.rs",
        "pub fn quad(x: u32) -> u32 {\n    x * 4\n}\n",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);\n    }\n\n    #[test]\n    fn triples() {\n        assert_eq!(super::triple(3), 9);\n    }",
    );
    fixture.commit("triple, and quad on Windows");
    let policy = fixture.policy("");
    let gated = fixture.gate(&policy, None).unwrap();
    let receipt = &gated.envelope.receipt;
    // Its mutants untested, it proves nothing: what the tests caught of
    // the rest does not make a pass.
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert!(
        !receipt.mutants.is_empty()
            && receipt
                .mutants
                .iter()
                .all(|m| m.file == "src/lib.rs" && m.result == Tested::Caught),
        "{receipt:#?}"
    );
    assert_eq!(receipt.scope.judged, ["src/lib.rs"]);
    let unproven: Vec<(&str, &str)> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), u.reason.as_str()))
        .collect();
    assert_eq!(unproven.len(), 1, "{unproven:?}");
    assert_eq!(unproven[0].0, "src/windows.rs");
    assert!(
        unproven[0]
            .1
            .starts_with("`cargo test` does not build it here: "),
        "{unproven:?}"
    );
    let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
    assert!(
        log.ends_with("not built here, so left out: src/windows.rs\n"),
        "{log}"
    );
    // cargo-mutants was given none of its mutants.
    let planned = gated.path.with_file_name("mutants.out/mutants.json");
    let planned = std::fs::read_to_string(planned).unwrap_or_default();
    assert!(!planned.contains("windows.rs"), "{planned}");

    // A change to it alone is unproven.
    fixture.git(&["branch", "-f", "main", "HEAD"]);
    fixture.write(
        "src/windows.rs",
        "pub fn quad(x: u32) -> u32 {\n    x * 5\n}\n",
    );
    fixture.commit("quad is five times");
    let gated = fixture.gate(&policy, None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert!(receipt.mutants.is_empty(), "{receipt:#?}");
}

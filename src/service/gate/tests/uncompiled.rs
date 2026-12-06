//! Code a `cfg` leaves out of `cargo test` here, in a file it compiles: no
//! test here can catch a mutant of it, so its mutants are not tested and
//! the file says why, where cargo-mutants would call them missed.
#![cfg(unix)]

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

#[test]
fn a_mutant_in_code_a_cfg_leaves_out_of_a_built_file_is_unproven_not_missed() {
    let fixture = Fixture::new();
    fixture.edit(
        "#[cfg(test)]",
        "pub fn triple(x: u32) -> u32 {\n    #[cfg(any())]\n    let x = x + 1;\n    if cfg!(any()) {\n        return x / 3;\n    }\n    x * 3\n}\n\n#[cfg(test)]",
    );
    fixture.edit(
        "        assert_eq!(super::add(2, 3), 5);\n    }",
        "        assert_eq!(super::add(2, 3), 5);\n    }\n\n    #[test]\n    fn triples() {\n        assert_eq!(super::triple(3), 9);\n    }",
    );
    fixture.commit("triple, of what a cfg leaves");
    let gated = fixture.gate(&fixture.policy(""), None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert!(
        !receipt.mutants.is_empty()
            && receipt
                .mutants
                .iter()
                .all(|m| !matches!(m.line, 7 | 9) && m.result == Tested::Caught),
        "{receipt:#?}"
    );
    let unproven: Vec<(&str, &str)> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), u.reason.as_str()))
        .collect();
    assert_eq!(
        unproven,
        [("src/lib.rs", "no test here can run the code of its mutants on lines 7, 9: a `cfg` leaves it out, or `cfg!` never runs it, on this platform or with the policy's features; gate it where it is built")],
        "{receipt:#?}"
    );
    let log = std::fs::read_to_string(gated.path.with_file_name("schemata.log")).unwrap();
    assert!(
        log.contains("checked the cfgs of 4 mutants, 4 in code left out"),
        "{log}"
    );
    // cargo-mutants was given none of them.
    let planned = gated.path.with_file_name("mutants.out/mutants.json");
    let planned = std::fs::read_to_string(planned).unwrap_or_default();
    assert!(
        !planned.contains("lib.rs:7:") && !planned.contains("lib.rs:9:"),
        "{planned}"
    );
}
